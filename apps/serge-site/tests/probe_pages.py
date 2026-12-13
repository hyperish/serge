"""Record how a host answers the site fixture's static export: open question
#5 of docs/04-open-questions.md (Cloudflare Pages and a `docs.html` next to a
`docs/` folder).

    hyve-serge build -p serge-site --site-out <folder>
    wrangler pages deploy <folder>      # needs the user's Cloudflare access
    python3 apps/serge-site/tests/probe_pages.py https://<preview>.pages.dev

Prints, for each address #5 names and a few more, the status, `Location`
and the headers the export's `_headers` sets, without following
redirects, as a Markdown table to paste into the record. Run it against
`static_site.py`'s local server too to compare with the documented rules.
"""

import sys
import urllib.error
import urllib.request

PATHS = [
    "/docs", "/docs/", "/docs.html", "/docs/install", "/docs/install/",
    "/docs/install.html", "/install", "/nope", "/", "/index.html", "/robots.txt",
]
HEADERS = ["Location", "Cache-Control", "X-Robots-Tag", "Content-Security-Policy"]


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args):
        return None


def probe(base, path):
    opener = urllib.request.build_opener(NoRedirect)
    req = urllib.request.Request(base.rstrip("/") + path, headers={"User-Agent": "serge-probe"})
    try:
        with opener.open(req, timeout=15) as r:
            return r.status, r.headers
    except urllib.error.HTTPError as e:
        return e.code, e.headers


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    base = sys.argv[1]
    print("| path | status | " + " | ".join(HEADERS) + " |")
    print("|---|---|" + "---|" * len(HEADERS))
    for path in PATHS:
        status, headers = probe(base, path)
        cells = []
        for name in HEADERS:
            value = headers.get(name) or ""
            cells.append("set" if name == "Content-Security-Policy" and value else value)
        print(f"| `{path}` | {status} | " + " | ".join(cells) + " |")


if __name__ == "__main__":
    main()
