"""The map's pages, run in node (browser.js) over what the real server says of the made-up network in demo/."""
from __future__ import annotations

import json
import shutil
import subprocess
import tempfile
from datetime import datetime
from functools import lru_cache
from pathlib import Path

from tests.binary import BASE, Site

NODE = shutil.which("node")
DEMO = BASE / "demo"
#: The NAS of the made-up network: the house the map lives in, when a test says it lives somewhere.
NAS = "192.168.20.10"
#: What the pages ask: what is said in a language is asked for in both of the map's own.
SAID = ("/api/map", "/api/names", "/api/houses", "/api/specs", "/api/containers")
PLAIN = ("/api/langs", "/api/history", "/api/settings")

#: Some of its devices, by their keys: the NAS, a laptop, a phone, a guest's old iPad, and the phone that comes over the VPN.
CABINET, LAPTOP, PHONE, IPAD, PHONE_AWAY = "02:00:00:00:01:09", "02:00:00:00:01:00", "02:00:00:00:01:02", "02:00:00:00:01:08", "192.168.216.2"
#: The card that makes the two phones one, written down twice: at home and over the VPN it has two addresses.
TWIN = {"device": PHONE_AWAY, "by": "owner", "name": "Phone", "model": "iPhone 15", "os": "iOS", "cores": 6, "ram_gb": 6}


@lru_cache(maxsize=None)
def told(here: str = "", cards: bool = False) -> str:
    """What the server says of demo/ a minute after its snapshot, by question, as JSON. `here` is the map's own address; without
    `cards` nobody has written any."""
    with tempfile.TemporaryDirectory(prefix="lan-map-demo-") as folder:
        data = Path(folder) / "data"
        shutil.copytree(DEMO, data)
        if not cards:
            (data / "specs.json").unlink()
        site = Site(data)
        try:
            taken = datetime.fromisoformat(json.loads((DEMO / "snapshot.json").read_text(encoding="utf-8"))["taken"]).timestamp()
            site.clock.now = taken + 60
            if cards:
                status, answer = site.ask("PUT", "/api/specs", TWIN)
                if status != 200:
                    raise RuntimeError(f"the twin's card: {answer}")
            if here:
                site.here = here
            questions = [*PLAIN, *(f"{path}?lang={lang}" for path in SAID for lang in ("en", "ru"))]
            answers = {}
            for question in questions:
                status, answers[f"GET {question}"] = site.ask("GET", question)
                if status != 200:
                    raise RuntimeError(f"{question} answered {status}")
            return json.dumps(answers)
        finally:
            site.close()


def answers(here: str = "", cards: bool = False) -> dict:
    """The same, as a dict of the test's own to change."""
    return json.loads(told(here, cards))


def check(script: str, given) -> dict:
    """What tests/<script> found, handed `given`: it opens the pages and prints facts, and the test judges them."""
    done = subprocess.run([NODE, str(BASE / "tests" / script)], input=json.dumps(given), capture_output=True, text=True)
    if done.returncode:
        raise AssertionError(f"{script} stopped:\n{done.stderr.strip()[-3000:]}")
    return json.loads(done.stdout)
