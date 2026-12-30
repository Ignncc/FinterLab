"""Compare committed revisions using the same CPU harness and existing fixtures."""
import os
import json
from pathlib import Path
import subprocess
import sys
import tempfile

root = Path(__file__).resolve().parents[1]
for rev in sys.argv[1:] or ["HEAD"]:
    with tempfile.TemporaryDirectory() as tmp:
        tree = Path(tmp)
        archive = subprocess.check_output(["git", "archive", rev, "finterlab", "ci/plan"], cwd=root)
        subprocess.run(["tar", "-x"], input=archive, cwd=tree, check=True)
        mod = tree / "finterlab"
        (tree / "dist").symlink_to(root / "dist")
        (mod / ".horizon").symlink_to(root / "finterlab/.horizon")
        with (mod / "src/outline.rs").open("a") as code:
            code.write("\n" + (root / "tools/outline_bench.rs").read_text())
        print(rev, flush=True)
        env = dict(os.environ)
        env.setdefault("CARGO_TARGET_DIR", str(root / "finterlab/target/bench"))
        cmd = ["cargo", "test", "--locked", "--release", "--lib", "--no-run", "--message-format=json-render-diagnostics"]
        events = subprocess.check_output(cmd, cwd=mod, env=env, text=True)
        binary, = (e["executable"] for e in map(json.loads, events.splitlines())
                   if e.get("executable") and e["profile"]["test"])
        for _ in range(5):
            subprocess.run([binary, "compare_outline", "--nocapture"], cwd=mod, env=env, check=True)
