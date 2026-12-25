"""Build the site fixture for release and hold its program to a size.

Only `/search` loads the program, and the documents are not in it, so its
size is that of serge's web runtime and one small page. The budget is on
`app_bg.wasm` compressed with brotli at quality 11, as a host serves it
(docs/03-adapters-and-pipeline.md §3.6). When a change goes over it, find
what grew; raise the number only with the reason in the same commit.

Needs node (for its brotli) and Pagefind 1.6.0 on PATH.
"""

import json
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[3]
BUDGET = 130_000

BROTLI = """
const z = require("node:zlib"), fs = require("node:fs");
const quality = {params: {[z.constants.BROTLI_PARAM_QUALITY]: 11}};
console.log(z.brotliCompressSync(fs.readFileSync(process.argv[1]), quality).length);
"""


def main():
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--no-deps"], cwd=ROOT))
    tool = Path(meta["target_directory"]) / "debug" / "hyve-serge"
    subprocess.run(["cargo", "build", "--locked", "-p", "serge-cli"], cwd=ROOT, check=True)
    with tempfile.TemporaryDirectory(prefix="serge-budget-") as scratch:
        site = Path(scratch) / "site"
        subprocess.run([tool, "build", "-p", "serge-site", "--out", Path(scratch) / "bundle", "--site-out", site],
                       cwd=ROOT, check=True)
        [wasm] = site.glob("assets/*/app_bg.wasm")
        raw = wasm.stat().st_size
        size = int(subprocess.check_output(["node", "-e", BROTLI, wasm]))
    print(f"app_bg.wasm: {raw} bytes, {size} with brotli, budget {BUDGET}")
    assert size <= BUDGET, f"the site's program is {size - BUDGET} bytes over its budget"


if __name__ == "__main__":
    main()
