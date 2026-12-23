"""The way in, as Docker runs it: the binary `lan-map` serves the map, and SIGTERM stops it at once.

The map has no handler for SIGTERM and needs none: the snapshot and the settings are written whole or not at all, so leaving at
once loses nothing. Out of a container SIGTERM with no handler kills a process at once. In its container the map would be PID 1,
where SIGTERM with no handler does nothing: Docker waits ten seconds and kills it, and DSM's proxy answers 502 all that while. So
each service of the compose files must run under an init (`init: true`), which is PID 1 instead and passes the signal on.
"""
import signal
import subprocess
import unittest
from pathlib import Path

from .binary import BASE, Site


class StoppingTest(unittest.TestCase):
    #: "At once": the kernel ends a process with no handler as the signal comes; a second is room for a busy machine.
    AT_ONCE = 1.0

    def test_sigterm_ends_the_map_at_once(self):
        """Death by the signal, code -15: no handler caught it, so none holds the map up. Code 0 would be a handler's."""
        site = Site()
        self.addCleanup(site.close)
        self.assertEqual(site.ask("GET", "/healthz")[0], 200)
        site.process.send_signal(signal.SIGTERM)
        try:
            code = site.process.wait(timeout=self.AT_ONCE)
        except subprocess.TimeoutExpired:
            self.fail(f"the map still runs {self.AT_ONCE} s after SIGTERM")
        self.assertEqual(code, -signal.SIGTERM)


class ComposeFile:
    """A compose file read as far as these tests need it: each service and the plain fields it sets. The standard library reads no
    YAML, and the map's compose files are written plainly: two spaces to a level, a service to a block."""

    def __init__(self, path: Path):
        self.path = path

    def services(self) -> dict:
        """{service: {field: its plain value}}; a field whose value is a list or a table below it reads as ""."""
        services, current, inside = {}, None, False
        for line in self.path.read_text(encoding="utf-8").splitlines():
            if not line.strip() or line.lstrip().startswith("#"):
                continue
            indent = len(line) - len(line.lstrip(" "))
            key, _, value = line.strip().partition(":")
            if indent == 0:
                inside, current = key == "services", None
            elif inside and indent == 2:
                current = services.setdefault(key, {})
            elif current is not None and indent == 4:
                current[key] = value.split(" #", 1)[0].strip().strip("\"'")
        return services


class ComposeTest(unittest.TestCase):
    #: The compose file of the deployment at hand. The public copy has none: there everyone writes their own from the example.
    OWN = BASE / "deploy" / "nas" / "compose.yaml"

    def test_every_service_runs_under_an_init_in_the_example(self):
        """The map and its watcher both: each would be PID 1 of its container, deaf to `docker stop`, without one.

        The Python server caught SIGTERM itself and needed none. The compose files gain `init: true` when the map switches to
        the binary, and this test is red until then."""
        self.each_service_runs_under_an_init(BASE / "compose.example.yaml")

    @unittest.skipUnless(OWN.exists(), "no deploy/nas/compose.yaml: the public copy leaves the deployment's own file out")
    def test_every_service_runs_under_an_init_in_the_deployments_own(self):
        """The same in the compose file the map runs by here."""
        self.each_service_runs_under_an_init(self.OWN)

    def each_service_runs_under_an_init(self, path: Path):
        services = ComposeFile(path).services()
        with self.subTest(path.name):
            self.assertLessEqual({"lan-map", "containers"}, set(services), "both services, as the file was read")
        for service, fields in services.items():
            with self.subTest(f"{path.name}: {service}"):
                self.assertEqual(fields.get("init"), "true", f"{service} in {path.name} has no init")


if __name__ == "__main__":
    unittest.main()
