"""Compare committed revisions using the same CPU harness and existing fixtures."""
import os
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
        env = dict(os.environ, CARGO_TARGET_DIR=str(root / "finterlab/target/bench"))
        cmd = ["cargo", "test", "--locked", "--release", "--lib", "compare_outline", "--", "--nocapture"]
        for _ in range(5):
            subprocess.run(cmd, cwd=mod, env=env, check=True)
