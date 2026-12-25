"""Export the site fixture as a static site and use it in Chrome.

The folder is served the way Cloudflare Pages documents serving one
(docs/03-adapters-and-pipeline.md §3.6): `_redirects` first, then the HTML
file for a path (`/docs` is `docs.html`, `/docs.html` and `/x/index.html`
redirect to the address without them), other files as they are, and
`404.html` for the rest; `_headers` rules in order, `! Name` detaching a
header an earlier rule set. What Pages itself answers is open question #5's
fixture; this checks the folder against the documented rules.

Static pages must load no wasm, and links between them are document
loads. The hydrated page keeps the server's nodes, `#serge-root` text and
title through hydration, and then searches the documents with the Pagefind
index of the export, which it loads at the first search. No page breaks the
CSP.

The build needs Pagefind 1.6.0 on PATH
(`cargo install pagefind --version =1.6.0 --locked`).
"""

import http.server
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "apps/serge-playground/tests/browser"))
from projects import request  # noqa: E402

TYPES = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript",
    ".mjs": "text/javascript",
    ".wasm": "application/wasm",
    ".css": "text/css",
    ".svg": "image/svg+xml",
    ".xml": "application/xml",
    ".txt": "text/plain; charset=utf-8",
    ".json": "application/json",
}


def read_headers(site):
    """`_headers` as [(pattern, [(name, value | None)])], in file order."""
    rules, current = [], None
    for line in (site / "_headers").read_text().splitlines():
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        if not line[0].isspace():
            current = (line.strip(), [])
            rules.append(current)
        elif line.strip().startswith("! "):
            current[1].append((line.strip()[2:].strip(), None))
        else:
            name, value = line.strip().split(":", 1)
            current[1].append((name.strip(), value.strip()))
    return rules


def matches(pattern, host, path):
    if pattern.startswith("https://"):
        rule_host, _, rule_path = pattern[len("https://"):].partition("/")
        # `:project.pages.dev` and the like never match 127.0.0.1.
        if rule_host != host:
            return False
        pattern = "/" + rule_path
    if pattern.endswith("*"):
        return path.startswith(pattern[:-1])
    return path == pattern


def handler(site):
    redirects = {}
    for line in (site / "_redirects").read_text().splitlines():
        if line.strip() and not line.startswith("#"):
            source, target, code = line.split()
            redirects.setdefault(source, (target, int(code)))
    rules = read_headers(site)

    class Pages(http.server.BaseHTTPRequestHandler):
        def log_message(self, *args):
            pass

        def send(self, status, body=b"", kind=None, location=None):
            headers = {}
            path = self.path.split("?")[0]
            for pattern, lines in rules:
                if matches(pattern, self.headers.get("Host", ""), path):
                    for name, value in lines:
                        if value is None:
                            headers.pop(name.lower(), None)
                        elif name.lower() in headers:
                            headers[name.lower()] = (name, headers[name.lower()][1] + ", " + value)
                        else:
                            headers[name.lower()] = (name, value)
            self.send_response(status)
            for name, value in headers.values():
                self.send_header(name, value)
            if kind:
                self.send_header("Content-Type", kind)
            if location:
                self.send_header("Location", location)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)

        def file(self, rel):
            p = (site / rel).resolve()
            if site.resolve() in p.parents and p.is_file():
                return p
            return None

        def do_GET(self):
            path = self.path.split("?")[0]
            if path in redirects:
                target, code = redirects[path]
                return self.send(code, location=target)
            if path.endswith("/index.html"):
                return self.send(308, location=path[: -len("index.html")])
            if path.endswith(".html"):
                return self.send(308, location=path[: -len(".html")])
            rel = path.lstrip("/")
            if path == "/":
                found = self.file("index.html")
            elif path.endswith("/"):
                found = self.file(rel + "index.html")
                if not found and self.file(rel[:-1] + ".html"):
                    return self.send(308, location=path[:-1])
            else:
                found = self.file(rel + ".html") or self.file(rel)
                if not found and self.file(rel + "/index.html"):
                    return self.send(308, location=path + "/")
            if found:
                return self.send(200, found.read_bytes(), TYPES.get(found.suffix, "application/octet-stream"))
            return self.send(404, (site / "404.html").read_bytes(), TYPES[".html"])

    return Pages


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def fetch(url):
    """(status, headers, body) without following redirects."""
    opener = urllib.request.build_opener(NoRedirect)
    try:
        with opener.open(url, timeout=10) as r:
            return r.status, r.headers, r.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, e.headers, e.read().decode()


def check_http(base):
    status, headers, html = fetch(base + "/docs/install")
    assert status == 200 and "<title>Install · Serge site</title>" in html, (status, html)
    assert headers["Cache-Control"] == "no-cache", headers
    assert "default-src 'self'" in headers["Content-Security-Policy"], headers
    status, _, search = fetch(base + "/search")
    module = search.split('<script type="module" src="')[1].split('"')[0]
    status, headers, _ = fetch(base + module)
    assert status == 200 and headers["Cache-Control"] == "public, max-age=31536000, immutable", headers
    status, headers, _ = fetch(base + "/install")
    assert (status, headers["Location"]) == (301, "/docs/install"), (status, headers)
    status, headers, _ = fetch(base + "/docs.html")
    assert (status, headers["Location"]) == (308, "/docs"), (status, headers)
    status, _, body = fetch(base + "/nope")
    assert status == 404 and "This page is not here" in body, (status, body)
    status, _, robots = fetch(base + "/robots.txt")
    assert status == 200 and "Sitemap: https://site.serge.example/sitemap.xml" in robots
    return search


def chrome(driver, base, search_html):
    options = {"args": ["--headless", "--disable-dev-shm-usage"]}
    if binary := os.environ.get("CHROME_BIN"):
        options["binary"] = binary
    caps = {"browserName": "chrome", "goog:chromeOptions": options, "goog:loggingPrefs": {"browser": "ALL"}}
    session = request(driver + "/session", "POST", {"capabilities": {"alwaysMatch": caps}})
    url = driver + "/session/" + session["sessionId"]

    def post(path, data):
        return request(url + path, "POST", data)

    def js(script, *args):
        return post("/execute/sync", {"script": script, "args": list(args)})

    def element(xpath):
        found = post("/element", {"using": "xpath", "value": xpath})
        return "/element/" + found["element-6066-11e4-a52e-4f735466cecf"]

    def click(label):
        post(element(f"//a[normalize-space(.)='{label}']") + "/click", {})

    def until(check, what):
        deadline = time.monotonic() + 20
        while time.monotonic() < deadline:
            if check():
                return
            time.sleep(0.1)
        raise AssertionError("timed out: " + what)

    def title():
        return js("return document.title")

    # What the base stylesheet decides, which a page without it gets from
    # the browser's defaults (an 8px body margin, a serif font).
    def look():
        return js("""const b = getComputedStyle(document.body);
            const root = getComputedStyle(document.getElementById('serge-root'));
            const link = document.querySelector('#serge-root a.serge-link');
            return [b.marginTop, b.fontFamily, b.backgroundColor, b.color, b.lineHeight,
                    root.display, root.minHeight, link && getComputedStyle(link).textDecorationLine]""")

    try:
        post("/timeouts", {"implicit": 10000, "pageLoad": 20000})
        # Static pages: no module script, and a link is a document load.
        post("/url", {"url": base + "/docs/install"})
        assert title() == "Install · Serge site", title()
        assert js("return document.querySelectorAll('script[type=module]').length") == 0
        assert js("return document.body.innerText").count("Only in the static install guide") == 1
        loaded = js("return performance.getEntriesByType('resource').map(e => e.name)")
        assert not [u for u in loaded if u.split("?")[0].endswith((".wasm", ".js", ".mjs"))], loaded
        static_look = look()
        assert static_look[0] == "0px" and "system-ui" in static_look[1], static_look
        js("window.stillHere = true")
        click("Docs")
        until(lambda: title() == "Docs · Serge site", "the docs page")
        assert js("return window.stillHere === undefined"), "a static link did not load the page"
        assert js("return location.pathname") == "/docs"

        # The first Tab shows the link past the navigation; Enter follows it.
        def keys(*values):
            down = [{"type": t, "value": v} for v in values for t in ("keyDown", "keyUp")]
            post("/actions", {"actions": [{"type": "key", "id": "keyboard", "actions": down}]})

        skip = "return (e => [e.textContent, e.getBoundingClientRect().width])(document.querySelector('a.serge-skip-link'))"
        post("/url", {"url": base + "/docs/routing"})
        assert js(skip) == ["Skip to content", 1], js(skip)
        keys("\ue004")
        assert js("return document.activeElement.textContent") == "Skip to content"
        assert js(skip)[1] > 50, js(skip)
        keys("\ue007")
        until(lambda: js("return location.hash") == "#content", "the skip link's target")

        # The image is there at its own shape, and nothing moved for it.
        until(lambda: js("return document.querySelector('img').complete"), "the image")
        size = js("const i = document.querySelector('img'); return [i.naturalWidth, i.clientWidth / i.clientHeight]")
        assert size[0] > 0 and abs(size[1] - 4) < 0.05, size
        moved = js("""return new Promise(done => {
            let sum = 0;
            new PerformanceObserver(l => l.getEntries().forEach(e => { sum += e.value; }))
                .observe({type: 'layout-shift', buffered: true});
            setTimeout(() => done(sum), 200);
        })""")
        assert moved == 0, f"the page moved while it loaded: {moved}"

        # A disclosure opens with no script of the app.
        shown = "return document.querySelector('details p').checkVisibility()"
        assert js(shown) is False
        post(element("//summary[normalize-space(.)='Where a page is not drawn']") + "/click", {})
        assert js(shown) is True

        # A page from Markdown: its code has the theme's colours and its
        # list of parts leads into it.
        post("/url", {"url": base + "/docs/markdown"})
        colours = js("""return ['.language-rust .serge-kw', '.language-rust', '.language-toml .serge-str']
            .map(s => getComputedStyle(document.querySelector(s)).color)""")
        assert len(set(colours)) == 3, colours
        click("What the build checks")
        until(lambda: js("return location.hash") == "#what-the-build-checks", "the part of the page")
        click("the Linux part of the install guide")
        until(lambda: js("return location.pathname + location.hash") == "/docs/install#linux", "the linked part")

        # The hydrated page: capture a server node before the wasm runs.
        post("/goog/cdp/execute", {"cmd": "Page.addScriptToEvaluateOnNewDocument", "params": {
            "source": """new MutationObserver((_, obs) => {
                const t = document.querySelector('#serge-root .serge-text');
                if (t) { window.serverNode = t; obs.disconnect(); }
            }).observe(document, {subtree: true, childList: true});"""
        }})
        post("/url", {"url": base + "/search"})
        element("//div[@id='serge-root' and not(@data-serge-prerendered)]")
        assert title() == "Search · Serge site", title()
        server_text = js("""const d = new DOMParser().parseFromString(arguments[0], 'text/html');
            return d.getElementById('serge-root').textContent""", search_html)
        assert js("return document.getElementById('serge-root').textContent") == server_text
        assert js("return window.serverNode?.isConnected === true"), "hydration replaced the server's nodes"
        asked = "return performance.getEntriesByType('resource').filter(e => e.name.includes('/pagefind/')).length"
        assert js(asked) == 0, "the index was loaded before anyone searched"
        field = element("//input[@placeholder='Search']")

        def empty():
            """As a person does: WebDriver's own clear sends no `input` event."""
            js("document.querySelector('input').select()")
            post(field + "/value", {"text": "\ue003"})

        post(field + "/value", {"text": "hash"})
        element("//div[@role='status' and normalize-space(.)='1 page for “hash”']")
        element("//li/a[@href='/docs/markdown' and normalize-space(.)='Pages in Markdown']")
        assert js("return document.querySelector('li strong').textContent") == "hash"
        empty()
        element("//div[@role='status' and normalize-space(.)='Type a word to search the documents.']")
        assert js("return document.querySelectorAll('li').length") == 0
        post(field + "/value", {"text": "qqqqxx"})
        element("//div[@role='status' and normalize-space(.)='No page has “qqqqxx”.']")
        empty()
        post(field + "/value", {"text": "routes"})
        element("//li/a[@href='/docs/routing']")
        assert title() == "Search · Serge site"
        # The static page looks as the page the wasm styled does.
        assert look() == static_look, (look(), static_look)
        # The client does not draw static pages: a result loads its page.
        js("window.stillHere = true")
        click("Routing")
        until(lambda: title() == "Routing · Serge site", "the page a search found")
        assert js("return window.stillHere === undefined")

        post("/url", {"url": base + "/nope"})
        assert title() == "Not found · Serge site", title()
        element("//main[@id='content']/h1[normalize-space(.)='This page is not here']")

        logs = post("/se/log", {"type": "browser"})
        bad = [e["message"] for e in logs if e["level"] == "SEVERE" and "/nope" not in e["message"]]
        assert not bad, bad
    finally:
        request(url, "DELETE")


def main():
    driver_bin = os.environ["CHROMEDRIVER"]
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=ROOT))
    tool = Path(meta["target_directory"]) / "debug" / "hyve-serge"
    subprocess.run(["cargo", "build", "--locked", "-p", "serge-cli"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="serge-static-") as scratch:
        site = Path(scratch) / "site"
        subprocess.run([tool, "build", "--debug", "-p", "serge-site", "--out", Path(scratch) / "bundle",
                        "--site-out", site], cwd=ROOT, check=True)
        server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler(site))
        threading.Thread(target=server.serve_forever, daemon=True).start()
        base = f"http://127.0.0.1:{server.server_address[1]}"
        port = 9515 + os.getpid() % 400
        driver = subprocess.Popen([driver_bin, f"--port={port}"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        try:
            address = f"http://127.0.0.1:{port}"
            deadline = time.monotonic() + 20
            while True:
                try:
                    request(address + "/status", "GET")
                    break
                except Exception:
                    if time.monotonic() > deadline:
                        raise
                    time.sleep(0.2)
            search = check_http(base)
            chrome(address, base, search)
        finally:
            driver.terminate()
            server.shutdown()
    print("Static export: files, redirects, headers, static and hydrated pages in Chrome passed.")


if __name__ == "__main__":
    main()
