"""Write a page of the site fixture while `hyve-serge dev --web` shows it.

A copy of `apps/serge-site` in a workspace of its own is served and opened in
Chrome (docs/03-adapters-and-pipeline.md §3.6, 개발 서버의 페이지):

- `/docs/install`, a `static` page from Markdown, is there with its styles
  and loads no program;
- saving its file shows the new text in the open page;
- a page that does not compile, and an app that compiles but cannot be
  exported, leave the last good build, the program included;
- `/search`, a `hydrate` page, is drawn once by the program;
- any other address is the app's 404 page.

    CHROMEDRIVER=<path> python3 apps/serge-cli/tests/dev_pages.py <hyve-serge>
"""

import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import time
import urllib.error
import urllib.request

from reload import ROOT, running, until
from projects import request

TEXT = "Only in the static install guide"


def copy_site(path):
    """The site alone in a workspace at `path`, on this checkout's crates.

    It shares this checkout's target folder, so it has a name of its own and
    new files: Cargo would take the site's builds for the copy's, and the
    copy's for the site's.
    """
    app = path / "site"
    shutil.copytree(ROOT / "apps/serge-site", app, ignore=shutil.ignore_patterns("tests"),
                    copy_function=shutil.copyfile)
    manifest = (app / "Cargo.toml").read_text()
    manifest = manifest.replace('name = "serge-site"', 'name = "serge-dev-pages-test"')
    (app / "Cargo.toml").write_text(manifest.replace("../../crates", str(ROOT / "crates")))
    root = (ROOT / "Cargo.toml").read_text()
    root = re.sub(r"(?m)^members = .*$", 'members = ["site"]', root)
    root = re.sub(r'path = "([^"]+)"', lambda m: f'path = "{(ROOT / m[1]).resolve()}"', root)
    # Without the dependencies only the other packages use, which Cargo warns
    # about at every build.
    head, deps = root.split("[workspace.dependencies]\n")
    deps, tail = deps.split("\n[", 1)
    used = [d for d in deps.splitlines() if f"\n{d.split(' = ')[0]}.workspace" in manifest]
    (path / "Cargo.toml").write_text(head + "\n".join(["[workspace.dependencies]", *used, "", "[" + tail]))
    # The versions of this checkout, not the newest ones.
    shutil.copy(ROOT / "Cargo.lock", path)
    return app


def fetch(url):
    try:
        with urllib.request.urlopen(url, timeout=10) as r:
            return r.status, r.read()
    except urllib.error.HTTPError as e:
        return e.code, e.read()


def exercise(path, exe):
    app = copy_site(path)
    page_file, lib = app / "content/docs/install.md", app / "src/lib.rs"
    page_text, lib_text = page_file.read_text(), lib.read_text()
    log, driver_log = path / "dev.log", path / "driver.log"
    with running([exe, "dev", "--web", "--port", "0"], app, log) as stage:
        def output():
            value = log.read_text()
            if stage.poll() is not None:
                raise RuntimeError(value[-3000:])
            return value

        base = until(lambda: re.search(r"serving .+ at (http://[^ ]+)/", output()), 600)[1]
        with running([os.environ.get("CHROMEDRIVER", "chromedriver"), "--port=0"], path, driver_log):
            port = until(lambda: re.search(r"started successfully on port (\d+)", driver_log.read_text()))[1]
            options = {"args": ["--headless", "--disable-dev-shm-usage"]}
            if binary := os.environ.get("CHROME_BIN"):
                options["binary"] = binary
            caps = {"browserName": "chrome", "goog:chromeOptions": options, "goog:loggingPrefs": {"browser": "ALL"}}
            driver = f"http://127.0.0.1:{port}"
            session = request(driver + "/session", "POST", {"capabilities": {"alwaysMatch": caps}})
            page = driver + "/session/" + session["sessionId"]

            def js(script):
                return request(page + "/execute/sync", "POST", {"script": script, "args": []})

            def open_page(address):
                request(page + "/url", "POST", {"url": base + address})

            def shown():
                return js("return document.body?.innerText") or ""

            def save(file, text):
                """Saves `file`; returns the rebuilds and failures so far."""
                before = output()
                file.write_text(text)
                return before.count("hyve-serge: rebuilt"), before.count("hyve-serge: rebuild failed")

            try:
                # The page nobody could see: no program, but its styles.
                open_page("/docs/install")
                assert js("return document.title") == "Install · Serge site", shown()
                assert TEXT in shown(), shown()
                loaded = js("return performance.getEntriesByType('resource').map(e => e.name)")
                assert not [u for u in loaded if u.split("?")[0].endswith((".wasm", ".js"))], loaded
                look = "return [getComputedStyle(document.body).marginTop, getComputedStyle(document.body).fontFamily]"
                margin, font = js(look)
                assert margin == "0px" and "system-ui" in font, (margin, font)

                # A save reaches the open page.
                js("window.before = true")
                save(page_file, page_text.replace(TEXT, "Saved once: " + TEXT))
                started = time.monotonic()
                until(lambda: "Saved once: " + TEXT in shown())
                took = time.monotonic() - started
                assert js("return window.before === undefined"), "the page was not loaded again"

                # A mistake in the text, then one only the export finds.
                program = fetch(base + "/app_bg.wasm")
                rebuilt, failed = save(page_file, page_text.replace("## On Linux", "# On Linux"))
                until(lambda: output().count("rebuild failed") == failed + 1)
                # Said once, though the page is compiled for two targets.
                assert output().count("the text has a level 1 heading") == 1, output()[-3000:]
                page_file.write_text(page_text.replace(TEXT, "Saved twice: " + TEXT))
                until(lambda: "Saved twice: " + TEXT in shown())
                assert '"@context"' in lib_text
                rebuilt, failed = save(lib, lib_text.replace('{"@context"', '{"@context', 1))
                until(lambda: output().count("rebuild failed") == failed + 1)
                assert "page export failed" in output().rsplit("rebuilt in", 1)[1], output()[-3000:]
                assert output().count("hyve-serge: rebuilt") == rebuilt
                status, html = fetch(base + "/docs/install")
                assert status == 200 and "Saved twice: " + TEXT in html.decode(), (status, html)
                assert fetch(base + "/app_bg.wasm") == program
                assert "Saved twice: " + TEXT in shown()
                lib.write_text(lib_text)
                page_file.write_text(page_text)
                until(lambda: "Saved" not in shown() and TEXT in shown())

                # The page with a program: the exported HTML, drawn over once.
                open_page("/search")
                until(lambda: js("return !document.querySelector('[data-serge-prerendered]')"))
                assert js("return document.title") == "Search · Serge site"
                assert shown().count("Search the site") == 1, shown()
                assert js("return document.querySelectorAll('main').length") == 1
                # From there a `static` page is a document of its own.
                js("window.before = true; [...document.querySelectorAll('a')].find(a => a.textContent === 'Docs').click()")
                until(lambda: js("return document.title") == "Docs · Serge site")
                assert js("return window.before === undefined")

                status, html = fetch(base + "/nope")
                assert status == 404 and "This page is not here" in html.decode(), (status, html)
                open_page("/nope")
                assert "This page is not here" in shown(), shown()
                logs = request(page + "/se/log", "POST", {"type": "browser"})
                bad = [e["message"] for e in logs if e["level"] == "SEVERE" and "/nope" not in e["message"]]
                assert not bad, bad
            finally:
                request(page, "DELETE")
    return took


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="serge-dev-pages-") as scratch:
        took = exercise(Path(scratch).resolve(), str(Path(sys.argv[1]).resolve()))
    print(f"Pages of the dev server: styles, saves ({took:.1f} s), last good build, search and 404 passed.")
