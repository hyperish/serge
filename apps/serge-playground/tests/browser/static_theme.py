"""Open the built playground's pages and the site fixture's static export in
headless Chrome, with and without JS.

Each page must follow the OS light or dark theme from its first frame,
because serge.css is a render-blocking link in the head and the theme is a
media query. That holds for a `static` page too, which loads no wasm at all.
Hydration must not change the colours. On a 375px phone viewport no page,
and no screen the hydrated app's nav opens, may scroll sideways or break a
short word across lines (docs/05-implementation-plan.md §5, M2).

Chrome is driven over its DevTools pipe (--remote-debugging-pipe), so the
check needs Chrome but no ChromeDriver. Set CHROME_BIN to choose the binary,
SERGE_BUNDLE_DIR and SERGE_SITE_DIR to check a playground bundle or a site
folder that is already built, and SERGE_SCREENSHOT_DIR to keep a PNG of
every case.
"""
import base64
import functools
import http.server
import json
import os
from pathlib import Path
import select
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[4]
sys.path.insert(0, str(ROOT / "apps/serge-site/tests"))
from static_site import handler as pages_handler  # noqa: E402

# serge's built-in palette (crates/serge-style/src/theme.rs).
THEMES = {
    "light": {"background": "rgb(244, 245, 247)", "text": "rgb(29, 31, 36)", "surface": "rgb(255, 255, 255)"},
    "dark": {"background": "rgb(21, 23, 28)", "text": "rgb(232, 234, 239)", "surface": "rgb(31, 34, 41)"},
}
PHONE = {"width": 375, "height": 812, "deviceScaleFactor": 2, "mobile": True}
# The playground's nav links: once hydrated, the router shows each screen
# without asking the static host for it.
SCREENS = ["Counter", "Todos", "Editor", "Saved", "Telemetry", "Sign in", "Home"]

PROBE = r"""(() => {
  const css = (el, p) => el ? getComputedStyle(el).getPropertyValue(p) : null;
  const doc = document.documentElement;
  const root = document.getElementById('serge-root');
  const head = [...document.head.children];
  const sheet = head.findIndex(e => e.matches('link[rel=stylesheet][href$="/serge.css"]'));
  const script = head.findIndex(e => e.matches('script'));
  return {
    prerendered: !!root && root.hasAttribute('data-serge-prerendered'),
    nodes: root ? root.querySelectorAll('[class^="serge-"]').length : 0,
    sheetFirst: sheet >= 0 && (script < 0 || sheet < script),
    sheetMedia: sheet >= 0 ? head[sheet].media : null,
    background: css(document.body, 'background-color'),
    text: css(document.body, 'color'),
    widgetText: css(document.querySelector('.serge-text:not([style])'), 'color'),
    card: css(document.querySelector('.serge-card'), 'background-color'),
    scrollWidth: doc.scrollWidth,
    clientWidth: doc.clientWidth,
    wide: [...(root ? root.querySelectorAll('*') : [])]
      .filter(e => e.getBoundingClientRect().right > doc.clientWidth + 0.5)
      .slice(0, 5).map(e => e.className || e.tagName),
    // A short word on more than one line: a row squeezed its children.
    broken: [...(root ? root.querySelectorAll('.serge-text, .serge-link, .serge-button, .serge-heading, .serge-code, .serge-table-cell') : [])]
      .filter(e => /^\S{1,16}$/.test(e.textContent))
      .filter(e => {
        // Of each text by itself: an element inside has a box of its own,
        // whose padding would look like another line.
        const texts = document.createTreeWalker(e, NodeFilter.SHOW_TEXT);
        const range = document.createRange();
        while (texts.nextNode()) {
          range.selectNodeContents(texts.currentNode);
          if (new Set([...range.getClientRects()].map(r => Math.round(r.top))).size > 1) return true;
        }
        return false;
      })
      .map(e => e.textContent),
  };
})()"""


def chrome_binary():
    for candidate in [os.environ.get("CHROME_BIN"), "google-chrome", "google-chrome-stable", "chromium",
                      "chromium-browser",
                      "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"]:
        if candidate and (path := shutil.which(candidate) or (Path(candidate).exists() and candidate)):
            return str(path)
    raise SystemExit("Chrome was not found; set CHROME_BIN")


class Chrome:
    """A headless Chrome and its DevTools protocol over fds 3 and 4."""

    def __init__(self, profile):
        commands, self._to_chrome = os.pipe()
        self._from_chrome, replies = os.pipe()

        def pipes():
            # Fresh copies first, so neither end is closed by the other's dup2.
            read, write = os.dup(commands), os.dup(replies)
            os.dup2(read, 3)
            os.dup2(write, 4)

        self.proc = subprocess.Popen(
            [chrome_binary(), "--headless=new", "--remote-debugging-pipe", "--no-first-run",
             "--disable-dev-shm-usage",
             "--no-default-browser-check", "--disable-extensions", "--hide-scrollbars",
             f"--user-data-dir={profile}", "about:blank"],
            preexec_fn=pipes, close_fds=False, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(commands)
        os.close(replies)
        self._buffer = b""
        self._id = 0
        self._events = []

    def close(self):
        self.proc.terminate()
        self.proc.wait(timeout=10)
        os.close(self._to_chrome)
        os.close(self._from_chrome)

    def _read(self, timeout):
        end = time.monotonic() + timeout
        while b"\0" not in self._buffer:
            left = end - time.monotonic()
            if left <= 0 or not select.select([self._from_chrome], [], [], left)[0]:
                raise TimeoutError("no message from Chrome")
            chunk = os.read(self._from_chrome, 1 << 16)
            if not chunk:
                raise RuntimeError("Chrome closed the DevTools pipe")
            self._buffer += chunk
        message, self._buffer = self._buffer.split(b"\0", 1)
        return json.loads(message)

    def send(self, method, params=None, session=None, timeout=30):
        self._id += 1
        message = {"id": self._id, "method": method, "params": params or {}}
        if session:
            message["sessionId"] = session
        os.write(self._to_chrome, json.dumps(message).encode() + b"\0")
        while True:
            reply = self._read(timeout)
            if reply.get("id") == self._id:
                if "error" in reply:
                    raise RuntimeError(f"{method}: {reply['error']}")
                return reply["result"]
            self._events.append(reply)

    def wait_for(self, method, session, timeout=30):
        end = time.monotonic() + timeout
        while True:
            for i, event in enumerate(self._events):
                if event.get("method") == method and event.get("sessionId") == session:
                    return self._events.pop(i)
            self._events.append(self._read(max(end - time.monotonic(), 0.01)))

    def page(self):
        target = self.send("Target.createTarget", {"url": "about:blank"})["targetId"]
        session = self.send("Target.attachToTarget", {"targetId": target, "flatten": True})["sessionId"]
        for method in ["Page.enable", "Runtime.enable"]:
            self.send(method, session=session)
        return target, session


def evaluate(chrome, session, expression, wait=False):
    result = chrome.send("Runtime.evaluate",
                         {"expression": expression, "returnByValue": True, "awaitPromise": wait}, session)
    if "exceptionDetails" in result:
        raise RuntimeError(result["exceptionDetails"])
    return result["result"].get("value")


def open_page(chrome, url, theme, js):
    target, session = chrome.page()
    chrome.send("Emulation.setDeviceMetricsOverride", PHONE, session)
    chrome.send("Emulation.setEmulatedMedia",
                {"features": [{"name": "prefers-color-scheme", "value": theme}]}, session)
    chrome.send("Emulation.setScriptExecutionDisabled", {"value": not js}, session)
    if js:
        # Record the body colour on every frame from the first, to catch a
        # theme flash while the Wasm module starts.
        chrome.send("Page.addScriptToEvaluateOnNewDocument", {"source": """
            window.__frames = [];
            const frame = () => {
              if (document.body) window.__frames.push(getComputedStyle(document.body).backgroundColor);
              if (window.__frames.length < 600) requestAnimationFrame(frame);
            };
            requestAnimationFrame(frame);"""}, session)
    chrome.send("Page.navigate", {"url": url}, session)
    chrome.wait_for("Page.loadEventFired", session)
    if js:
        end = time.monotonic() + 30
        while evaluate(chrome, session, PROBE)["prerendered"]:
            if time.monotonic() > end:
                raise AssertionError(f"{url} did not hydrate")
            time.sleep(0.05)
    return target, session


def fits(probe, case):
    assert probe["scrollWidth"] <= probe["clientWidth"], (
        f"{case}: scrolls sideways ({probe['scrollWidth']} > {probe['clientWidth']}): {probe['wide']}")
    assert not probe["broken"], f"{case}: words broken across lines: {probe['broken']}"


def screenshot(chrome, session, shots, name):
    if shots:
        png = chrome.send("Page.captureScreenshot", {"format": "png"}, session)["data"]
        (shots / f"{name}.png").write_bytes(base64.b64decode(png))


def follow_nav(chrome, session, theme, shots):
    """Opens every screen from the nav and checks that it fits 375px."""
    for label in SCREENS:
        clicked = evaluate(chrome, session, f"""(() => {{
            const link = [...document.querySelectorAll('a.serge-link')]
              .find(a => a.textContent.trim() === {json.dumps(label)});
            if (link) link.click();
            return !!link;
        }})()""")
        assert clicked, f"no nav link {label!r}"
        # Let the router and the screen's first effects run.
        time.sleep(0.3)
        evaluate(chrome, session, "new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r)))", wait=True)
        probe = evaluate(chrome, session, PROBE)
        where = evaluate(chrome, session, "location.pathname")
        case = f"{where} via {label!r} ({theme}, JS on)"
        assert probe["background"] == THEMES[theme]["background"], f"{case}: body {probe['background']}"
        fits(probe, case)
        screenshot(chrome, session, shots, f"nav-{where.strip('/').replace('/', '-') or 'home'}-{theme}")
        print(f"ok  {case}: {probe['scrollWidth']}px wide")


def kind(html):
    """How a built page is delivered: `hydrate`, `static` (server HTML and no
    wasm) or `shell` (a CSR shell, with no server HTML)."""
    if "data-serge-prerendered" in html:
        return "hydrate"
    return "shell" if '<div id="serge-root"></div>' in html else "static"


def check(chrome, base, path, theme, js, shots, delivery="hydrate", nav=True, prefix=""):
    target, session = open_page(chrome, base + path, theme, js)
    try:
        probe = evaluate(chrome, session, PROBE)
        colours = THEMES[theme]
        case = f"{prefix}{path} ({delivery}, {theme}, JS {'on' if js else 'off'})"
        # A CSR shell has no server HTML: without JS only its colours show.
        assert (probe["nodes"] > 0) == (delivery != "shell" or js), f"{case}: {probe['nodes']} serge widgets"
        assert probe["prerendered"] == (delivery == "hydrate" and not js), f"{case}: prerendered={probe['prerendered']}"
        assert probe["sheetFirst"] and probe["sheetMedia"] in ("", "all"), f"{case}: serge.css is not a blocking head link"
        assert probe["background"] == colours["background"], f"{case}: body {probe['background']}"
        assert probe["text"] == colours["text"], f"{case}: text {probe['text']}"
        if probe["widgetText"] is not None:
            assert probe["widgetText"] == colours["text"], f"{case}: .serge-text {probe['widgetText']}"
        if probe["card"] is not None:
            assert probe["card"] == colours["surface"], f"{case}: .serge-card {probe['card']}"
        fits(probe, case)
        if js:
            frames = evaluate(chrome, session, "window.__frames")
            assert frames and set(frames) == {colours["background"]}, f"{case}: body colours by frame {set(frames)}"
        name = prefix + (path.strip("/").removesuffix(".html").replace("/", "-") or "home")
        screenshot(chrome, session, shots, f"{name}-{theme}-{'js' if js else 'nojs'}")
        print(f"ok  {case}: {probe['background']}, {probe['scrollWidth']}px wide")
        if js and nav:
            follow_nav(chrome, session, theme, shots)
    finally:
        chrome.send("Target.closeTarget", {"targetId": target})


class Files(http.server.SimpleHTTPRequestHandler):
    """The bundle as a static host serves it."""

    extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map,
                      ".wasm": "application/wasm", ".js": "text/javascript"}

    def log_message(self, *_):
        pass


@functools.cache
def cli():
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=ROOT))
    subprocess.run(["cargo", "build", "--locked", "-p", "serge-cli"], cwd=ROOT, check=True)
    return Path(meta["target_directory"]) / "debug" / "hyve-serge"


def build(out):
    subprocess.run([cli(), "build", "--debug", "-p", "serge-playground", "--out", out], cwd=ROOT, check=True)


def build_site(scratch):
    """The site fixture's static export folder (docs/03-adapters-and-pipeline.md §3.6)."""
    site = scratch / "site-folder"
    subprocess.run([cli(), "build", "--debug", "-p", "serge-site", "--out", scratch / "site-bundle",
                    "--site-out", site], cwd=ROOT, check=True)
    return site


def serve(handler):
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    return server, f"http://127.0.0.1:{server.server_address[1]}"


def check_search_without_js(chrome, base):
    """The search page works in the browser only: without JS it says so and
    leads to the sitemap instead of showing a box that does nothing."""
    shown = """[...document.querySelectorAll('input, .serge-no-script')].map(e => e.checkVisibility())"""
    for js, want in ((False, [True, False]), (True, [False, True])):
        target, session = open_page(chrome, base + "/search", "light", js)
        seen = evaluate(chrome, session, shown)
        assert seen == want, f"/search with js={js}: [no-script message, input] visible is {seen}"
        link = evaluate(chrome, session, "document.querySelector('.serge-no-script a').getAttribute('href')")
        assert link == "/sitemap.xml", link
        chrome.send("Target.closeTarget", {"targetId": target})


def check_site(chrome, site, shots):
    """Every page of the static export, served as a Pages-like host serves it
    (`/docs` is `docs.html`). Its static pages load no wasm."""
    server, base = serve(pages_handler(site))
    try:
        files = sorted(site.rglob("*.html"))
        assert files, f"no pages in {site}"
        hydrated = []
        for file in files:
            path = "/" + file.relative_to(site).as_posix().removesuffix(".html")
            path = path.removesuffix("index")
            delivery = kind(file.read_text())
            if delivery == "hydrate":
                hydrated.append(path)
            for theme in THEMES:
                check(chrome, base, path, theme, js=False, shots=shots, delivery=delivery, prefix="site")
        assert any(kind(f.read_text()) == "static" for f in files), "the site has no static page"
        check_search_without_js(chrome, base)
        for path in hydrated:
            for theme in THEMES:
                check(chrome, base, path, theme, js=True, shots=shots, nav=False, prefix="site")
        return len(files)
    finally:
        server.shutdown()


def main():
    with tempfile.TemporaryDirectory(prefix="serge-theme-") as scratch:
        scratch = Path(scratch)
        bundle = Path(os.environ.get("SERGE_BUNDLE_DIR") or scratch / "site")
        if "SERGE_BUNDLE_DIR" not in os.environ:
            build(bundle)
        pages = sorted(p for p in bundle.rglob("*.html") if "assets" not in p.parts)
        assert pages, f"no pages in {bundle}"
        shots = Path(os.environ["SERGE_SCREENSHOT_DIR"]) if os.environ.get("SERGE_SCREENSHOT_DIR") else None
        if shots:
            shots.mkdir(parents=True, exist_ok=True)

        site = Path(os.environ["SERGE_SITE_DIR"]) if os.environ.get("SERGE_SITE_DIR") else build_site(scratch)

        chrome = Chrome(scratch / "profile")
        server, base = serve(functools.partial(Files, directory=str(bundle)))
        try:
            for page in pages:
                path = "/" + page.relative_to(bundle).as_posix()
                path = path.removesuffix("index.html")
                for theme in THEMES:
                    check(chrome, base, path, theme, js=False, shots=shots, delivery=kind(page.read_text()))
            # The home page also hydrates: the colours stay, frame by frame,
            # and every screen it links to fits the phone.
            for theme in THEMES:
                check(chrome, base, "/", theme, js=True, shots=shots)
            site_pages = check_site(chrome, site, shots)
        finally:
            server.shutdown()
            chrome.close()
        print(f"{len(pages)} playground pages and {site_pages} pages of the static site export follow the OS"
              " theme without JS and do not scroll sideways at 375px; hydrated pages keep their colours"
              " from the first frame, and /search says without JS that it needs it.")


if __name__ == "__main__":
    main()
