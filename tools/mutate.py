"""We break the code on purpose and watch whether the tests go red. A watchman who never
goes red is no watchman.

    python3 tools/mutate.py breakages.json

The file is a list of breakages: [{"file": "crates/rules/src/roads.rs", "old": "...", "new": "...",
"what": "..."}]. They are applied one at a time, the tests are run — the Rust ones, then the
binary is built with its test doubles and the HTTP tests go against it — and the file is put back.

Bytecode is switched off on purpose: a replacement of equal length within the same second
leaves the old .pyc, and then the tests check something other than what is on disk. We have
been caught by that once already.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
from pathlib import Path

BASE = Path(__file__).resolve().parent.parent


def run_tests() -> subprocess.CompletedProcess:
    """Every test, the first red one ending the run: Rust's, then the HTTP tests on the binary."""
    env = {**os.environ, "PYTHONDONTWRITEBYTECODE": "1"}
    for command in (["cargo", "test", "--workspace", "--quiet"],
                    ["cargo", "build", "--quiet", "-p", "lan-map", "--features", "test-doubles"],
                    [sys.executable, "-B", "-m", "unittest", "discover", "-s", "tests", "-t", "."]):
        done = subprocess.run(command, capture_output=True, text=True, cwd=BASE, env=env)
        if done.returncode:
            return done
    return done


def failures(done: subprocess.CompletedProcess) -> list:
    """The tests that went red: Python's FAIL and ERROR lines, cargo's failed tests, or a build
    that did not compile."""
    lines = (done.stdout + done.stderr).splitlines()
    red = {line.split("(")[0].removeprefix("FAIL: ").removeprefix("ERROR: ").strip()
           for line in lines if line.startswith(("FAIL:", "ERROR:"))}
    red |= {line.removeprefix("test ").removesuffix(" ... FAILED").strip()
            for line in lines if line.startswith("test ") and line.endswith("FAILED")}
    if not red and any(line.startswith("error") for line in lines):
        red.add("the code does not compile")
    return sorted(red)


def main(argv) -> int:
    if len(argv) != 2:
        print(__doc__, file=sys.stderr)
        return 2
    breakages = json.loads(Path(argv[1]).read_text(encoding="utf-8"))
    green = run_tests()
    if green.returncode:
        print("the tests are red before any breakage — fix them first")
        print("\n".join(failures(green)))
        return 1
    survived = 0
    for breakage in breakages:
        file = BASE / breakage["file"]
        saved = file.read_text(encoding="utf-8")
        seen = saved.count(breakage["old"])
        if seen != 1:
            print(f"{breakage['what']}: the piece occurs {seen} times — the breakage did not apply")
            survived += 1
            continue
        file.write_text(saved.replace(breakage["old"], breakage["new"]), encoding="utf-8")
        try:
            done = run_tests()
        finally:
            file.write_text(saved, encoding="utf-8")
        if done.returncode:
            print(f"RED    {breakage['what']}: {', '.join(failures(done)[:3])}")
        else:
            print(f"GREEN  {breakage['what']}: nobody noticed the breakage")
            survived += 1
    return 1 if survived else 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv))
