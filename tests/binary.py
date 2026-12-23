"""The map's server as the HTTP tests meet it: the binary built from crates/, one per test, on a free port over temporary folders.

The tests reach it from 127.0.0.1, which a site trusts as the proxy, so a request speaks for any device through X-Forwarded-For,
as the NAS's proxy does. What the binary would ask of the world it asks of the test's stand-ins (the feature `test-doubles`, each
switched on by a variable LAN_MAP_TEST_*): the time from a file, the doors that open from a list, its own address from a file, the
host's TCP tables and packages from folders. The router is a TLS server of the test's own (FakeRouter), and the container watcher
a thread of the test's own (Watching).

Nothing here imports the Python server, which goes when the port is done: what a test needs it asks by HTTP, reads and writes
under the data folder, or reads off the Rust source where a fact is written once (RustSource).
"""
from __future__ import annotations

import base64
import http.client
import json
import os
import re
import secrets
import shutil
import socket
import socketserver
import ssl
import subprocess
import sys
import tempfile
import threading
import weakref
from datetime import datetime, timezone
from http.server import BaseHTTPRequestHandler
from pathlib import Path

BASE = Path(__file__).resolve().parent.parent
WEB, FIXTURE = BASE / "web", BASE / "fixtures" / "snapshot.json"
#: The server the tests go against, and how it is built: without the feature its stand-ins are not there, and a test would go out
#: into the network and by the wall clock.
SERVER = BASE / "target" / "debug" / "lan-map"
BUILD = "cargo build -p lan-map --features test-doubles"

#: A device of the networks the map is shown to and may be moved from; one of the guests'; and the router, which Lab comes from.
HOME, GUEST, ROUTER_ADDRESS = "192.168.88.10", "192.168.40.7", "192.168.88.1"


class RustSource:
    """Facts the tests need that the Rust source writes once: read where they are written, for a copy kept here would fall behind
    the code it copies. What cannot be found is said, never taken for an empty list."""

    def __init__(self, crates: Path = BASE / "crates"):
        self.crates = crates

    def strings(self, file: str, name: str) -> tuple:
        """The string literals of the constant `name` in `file` (under crates/): a list's, in its order, or a string's one."""
        text = (self.crates / file).read_text(encoding="utf-8")
        found = re.search(rf"\bconst {name}: [^=]+= (.*?);$", text, re.S | re.M)
        if found is None:
            raise LookupError(f"crates/{file} holds no constant {name}")
        return tuple(re.findall(r'"((?:[^"\\]|\\.)*)"', found.group(1)))

    def routes(self) -> set:
        """The server's route table, {(method, path)}, as the rows of crates/server/src/routes/ write it."""
        rows = set()
        for file in sorted((self.crates / "server" / "src" / "routes").glob("*.rs")):
            rows |= set(re.findall(r'Route \{\s*method: "([A-Z]+)",\s*path: "([^"]+)"', file.read_text(encoding="utf-8")))
        if not rows:
            raise LookupError("crates/server/src/routes holds no rows of the route table")
        return rows


class Clock:
    """Time that moves only when a test says so: the server reads it from a file each time it asks."""

    #: Where a site's time stands until its test moves it: 2026-09-21T14:13:20Z, the day after the fixture's snapshot was taken.
    START = 1_790_000_000.0

    def __init__(self, file: Path, now: float = START):
        self.file = file
        self.now = now

    @property
    def now(self) -> float:
        return self._now

    @now.setter
    def now(self, seconds: float) -> None:
        self._now = float(seconds)
        temporary = self.file.with_suffix(".tmp")
        temporary.write_text(repr(self._now), encoding="ascii")
        temporary.replace(self.file)  # whole or not at all: the server reads it at any moment

    def iso(self) -> str:
        """Now as the map and its watcher write a moment: Python's isoformat(timespec="seconds") in UTC."""
        return datetime.fromtimestamp(self._now, timezone.utc).isoformat(timespec="seconds")


class FakeRouter:
    """A router of the test's own: RouterOS's REST over HTTPS on 127.0.0.1, with a certificate made for it at the start and gone
    with it. It lets in one user with a password of its own, and the site it is handed to logs in as that user.

    It serves its tables at /rest/<path> — the fixture's, unless a test hands it others — and answers a path it has no table for
    with 404 and RouterOS's {"detail": …}. A test may make it refuse every login (`refusing`), keep silent (`silent`: it takes the
    connection and never answers), or be slow (`delay`: seconds before each answer). A table given as bytes is answered with them as
    they are, not as JSON. It writes down every path asked (`asked`)."""

    USER = "lan-map"
    #: The tables a snapshot walk asks, in its order: a walk begins with the first.
    PATHS = RustSource().strings("rules/src/snapshot.rs", "PATHS")

    def __init__(self, tables: dict | None = None):
        self.dir = Path(tempfile.mkdtemp(prefix="lan-map-router-"))
        self.cert, key = self.dir / "router.pem", self.dir / "router-key.pem"
        subprocess.run(["openssl", "req", "-x509", "-newkey", "ec", "-pkeyopt", "ec_paramgen_curve:prime256v1", "-nodes",
                        "-days", "2", "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
                        "-keyout", str(key), "-out", str(self.cert)], check=True, capture_output=True)
        self.password = secrets.token_hex(8)
        self.login = "Basic " + base64.b64encode(f"{self.USER}:{self.password}".encode("utf-8")).decode("ascii")
        self.tables = tables if tables is not None else json.loads(FIXTURE.read_text(encoding="utf-8"))["tables"]
        self.refusing = False
        self.silent = False
        self.delay = 0.0
        self.asked: list = []
        #: What went wrong on a connection: a map that hung up halfway, or turned the certificate down. The test sees it in the map's
        #: answer; it is kept here for whoever wants to know more.
        self.errors: list = []
        self.closing = threading.Event()
        self.lock = threading.Lock()
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(self.cert, key)
        self.server = RouterServer(self, context)
        self.port = self.server.server_address[1]
        self.thread = threading.Thread(target=self.server.serve_forever, daemon=True)
        self.thread.start()

    @property
    def walks(self) -> int:
        """How many snapshot walks began here."""
        with self.lock:
            return self.asked.count(self.PATHS[0])

    def heard(self, path: str) -> str:
        """The table a request path names, written down: /rest/ip/address is ip/address; another path is no table, ""."""
        table = path.removeprefix("/rest/") if path.startswith("/rest/") else ""
        with self.lock:
            self.asked.append(table)
        return table

    def answer(self, table: str, authorization: str | None) -> tuple:
        """(status, body) as RouterOS gives them for one table."""
        if self.refusing or authorization != self.login:
            return 401, {"error": 401, "message": "Unauthorized"}
        if table in self.tables:
            return 200, self.tables[table]
        return 404, {"error": 404, "message": "Not Found", "detail": f"no such command or directory ({table})"}

    def close(self) -> None:
        self.closing.set()
        self.server.shutdown()
        self.server.server_close()
        self.thread.join(timeout=10)
        shutil.rmtree(self.dir, ignore_errors=True)


class RouterServer(socketserver.ThreadingTCPServer):
    """The fake router's socket: a thread to a connection, and TLS begun in that thread, so that one slow handshake holds up no
    other."""

    daemon_threads = True
    block_on_close = False

    def __init__(self, router: FakeRouter, context: ssl.SSLContext):
        self.router, self.context = router, context
        super().__init__(("127.0.0.1", 0), RouterHandler)

    def get_request(self):
        connection, address = self.socket.accept()
        return self.context.wrap_socket(connection, server_side=True, do_handshake_on_connect=False), address

    def handle_error(self, request, client_address) -> None:
        self.router.errors.append(sys.exc_info()[1])


class RouterHandler(BaseHTTPRequestHandler):
    """One GET as RouterOS's REST answers it."""

    protocol_version = "HTTP/1.1"
    server: RouterServer

    def setup(self) -> None:
        self.request.do_handshake()
        super().setup()

    def do_GET(self) -> None:
        router = self.server.router
        table = router.heard(self.path)
        if router.silent:
            router.closing.wait()
            self.close_connection = True
            return
        router.closing.wait(router.delay)
        status, payload = router.answer(table, self.headers.get("Authorization"))
        # A table given as bytes goes out as they are: a router whose answer is not JSON.
        body = payload if isinstance(payload, bytes) else json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, format, *args) -> None:
        """The map's answers say what the router did; its own lines would only crowd the test's output."""


class Watching:
    """A pretend container watcher: it answers the map's note as the real one does — takes the note away first, then writes a
    snapshot taken after it, by the site's clock."""

    #: The note the map leaves in the data folder they share, and the snapshot the watcher writes beside it.
    NOTE, SNAPSHOT = "containers.ask", "containers.json"

    def __init__(self, data: Path, clock: Clock):
        self.data, self.clock = data, clock
        self.rounds = 0
        self.stopping = threading.Event()
        self.thread = threading.Thread(target=self.run, daemon=True)
        self.thread.start()

    def run(self) -> None:
        note = self.data / self.NOTE
        while not self.stopping.wait(0.02):
            if note.exists():
                note.unlink()
                written = self.data / f"{self.SNAPSHOT}.tmp"
                written.write_text(json.dumps({
                    "taken": self.clock.iso(), "every": 3600,
                    "host": {"name": "NAS01"}, "apps": "", "folders": [], "containers": []}), encoding="utf-8")
                written.replace(self.data / self.SNAPSHOT)  # whole or not at all, as the map reads it at any moment
                self.rounds += 1

    def stop(self) -> None:
        self.stopping.set()
        self.thread.join(timeout=5)


class Site:
    """A live map on a free port: the binary, started for one test, talked to exactly as a browser would.

    `data` — the data folder, a fresh one of its own when none is given; `proxies` — whose X-Forwarded-For is believed; `base` —
    the folder it runs in, which holds web/, config/ and VERSION; `router` — the router it walks to, with its user, password and
    certificate (with none, it has no password and walks nowhere); `proc_net` — the folder standing for /proc/net (with none, the
    map has nowhere to look); `watcher_wait` — seconds a refresh waits for the container watcher; `route_toward` — the router's
    address when the map is to find its own by the real route toward it, as in service, rather than from the test's file."""

    #: Who is shown the map, who may move things on it, and who may not though inside: the networks of HOME, GUEST and the router.
    SHOW, MOVE, DENY = "192.168.88.0/24,192.168.20.0/24", "192.168.88.0/24", "192.168.88.1/32"
    #: The line the map says once it listens; it ends with `; test doubles` when its stand-ins are built in.
    LISTENING, DOUBLED = "INFO the map listens on ", "; test doubles"
    #: How long a binary may take to start, and how many free ports it may be offered: another program may take one first.
    START_WAIT, TRIES = 10.0, 3

    def __init__(self, data: Path | None = None, *, proxies=("127.0.0.0/8",), base: Path = BASE,
                 router: FakeRouter | None = None, proc_net: Path | None = None, watcher_wait: float | None = None,
                 route_toward: str | None = None):
        if not SERVER.is_file():
            # No test can go on, and a test that fails goes on to the next one: the whole run stops here.
            sys.stderr.write(f"{SERVER}: no such file. The HTTP tests go against the server built from crates/:\n    {BUILD}\n")
            sys.stderr.flush()
            os._exit(2)
        if router is not None and route_toward is not None:
            raise ValueError("a site walks to its fake router or finds its way toward another address, not both")
        self.dir = Path(tempfile.mkdtemp(prefix="lan-map-site-"))
        self.data = Path(data) if data is not None else self.dir / "data"
        self.data.mkdir(parents=True, exist_ok=True)
        self.router, self.proc_net = router, proc_net
        self.clock = Clock(self.dir / "clock")
        self.doors_file = self.dir / "doors.json"
        self.doors = ()
        self.here_file = self.dir / "here" if route_toward is None else None
        #: The root the system's packages are read under: empty, so that the answer is the binary's whatever machine runs it.
        self.root = self.dir / "root"
        self.root.mkdir()
        environment = {name: value for name, value in os.environ.items() if not name.startswith("LAN_MAP_")}
        environment.update({
            "LAN_MAP_HOST": "127.0.0.1", "LAN_MAP_DATA_DIR": str(self.data),
            "LAN_MAP_SHOW_NETWORKS": self.SHOW, "LAN_MAP_MOVE_NETWORKS": self.MOVE, "LAN_MAP_MOVE_DENY": self.DENY,
            "LAN_MAP_TRUSTED_PROXIES": ",".join(proxies), "LAN_MAP_REFRESH_MINUTES": "0", "LAN_MAP_NAMES_MINUTES": "0",
            "LAN_MAP_TEST_CLOCK": str(self.clock.file), "LAN_MAP_TEST_DOORS": str(self.doors_file),
            "LAN_MAP_TEST_PROC_NET": str(proc_net) if proc_net is not None else "", "LAN_MAP_TEST_ROOT": str(self.root)})
        if self.here_file is not None:
            environment["LAN_MAP_TEST_HERE"] = str(self.here_file)
        if router is not None:
            environment.update({"LAN_MAP_ROUTER_HOST": f"127.0.0.1:{router.port}", "LAN_MAP_ROUTER_USER": router.USER,
                                "LAN_MAP_ROUTER_PASSWORD": router.password, "LAN_MAP_ROUTER_CERT": str(router.cert)})
        if route_toward is not None:
            environment["LAN_MAP_ROUTER_HOST"] = route_toward
        if watcher_wait is not None:
            environment["LAN_MAP_TEST_WATCHER_WAIT"] = repr(float(watcher_wait))
        try:
            self.start(environment, base)
        except BaseException:
            shutil.rmtree(self.dir, ignore_errors=True)  # nobody holds a site that did not start, to close it
            raise

    # --- the process ----------------------------------------------------------------------------
    def start(self, environment: dict, base: Path) -> None:
        """The binary as the image runs it, by its environment, on a port picked here: the map refuses port 0. It says on stderr
        when it listens, and everything it says is kept (`journal`)."""
        for _ in range(self.TRIES):
            self.port = self.free_port()
            environment["LAN_MAP_PORT"] = str(self.port)
            self.journal = []
            self.started = None
            self.listening = threading.Event()
            self.process = subprocess.Popen([str(SERVER)], cwd=base, env=environment, stdin=subprocess.DEVNULL,
                                            stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, encoding="utf-8",
                                            errors="replace")
            # A test that fails before its close leaves no server behind.
            weakref.finalize(self, self.process.kill)
            self.reader = threading.Thread(target=self.keep_journal, daemon=True)
            self.reader.start()
            self.listening.wait(self.START_WAIT)
            if self.started is not None or not any("Address already in use" in line for line in self.journal):
                break
            self.process.wait(timeout=10)
            self.reader.join(timeout=10)  # its journal is done before the next one begins
        if self.started is None:
            self.process.kill()
            raise RuntimeError(f"the map did not start on port {self.port}:\n" + "\n".join(self.journal))
        if not self.started.rstrip().endswith(self.DOUBLED):
            self.process.kill()
            raise RuntimeError(f"{SERVER} has no test doubles, and a test would reach the network and the wall clock: {BUILD}")
        if f" on 127.0.0.1:{self.port}," not in self.started:
            self.process.kill()
            raise RuntimeError(f"the map listens elsewhere than on port {self.port}: {self.started}")

    def keep_journal(self) -> None:
        """Drains stderr, or a full pipe would stop the map, and notes the line that says it listens."""
        for line in self.process.stderr:
            self.journal.append(line.rstrip("\n"))
            if line.startswith(self.LISTENING) and self.started is None:
                self.started = line
                self.listening.set()
        self.listening.set()  # it ended: whoever waits for it to listen waits no more

    @staticmethod
    def free_port() -> int:
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            return probe.getsockname()[1]

    def close(self) -> None:
        self.process.terminate()
        self.process.wait(timeout=10)
        self.reader.join(timeout=10)
        self.process.stderr.close()
        shutil.rmtree(self.dir, ignore_errors=True)

    # --- the stand-ins --------------------------------------------------------------------------
    @property
    def doors(self) -> tuple:
        """The ports that count as open wherever the map knocks: a test never enters the network."""
        return tuple(json.loads(self.doors_file.read_text(encoding="utf-8")))

    @doors.setter
    def doors(self, ports) -> None:
        temporary = self.doors_file.with_suffix(".tmp")
        temporary.write_text(json.dumps(sorted(ports)), encoding="utf-8")
        temporary.replace(self.doors_file)

    @property
    def knocked(self) -> list:
        """Every address the map knocked at, in order: the map writes each beside the doors (doors.asked) before it knocks."""
        asked = self.doors_file.with_suffix(".asked")
        return asked.read_text(encoding="utf-8").split() if asked.exists() else []

    @property
    def here(self) -> str:
        """The map's own address as its file says it: "" while there is no file, as when no route can be told."""
        file = self.here_known()
        return file.read_text(encoding="utf-8").strip() if file.exists() else ""

    @here.setter
    def here(self, address: str) -> None:
        temporary = self.here_known().with_suffix(".tmp")
        temporary.write_text(address, encoding="utf-8")
        temporary.replace(self.here_file)

    def here_known(self) -> Path:
        """The file the map reads its own address from; a map that finds it by the real route has none."""
        if self.here_file is None:
            raise AttributeError("this map finds its own address by the real route toward its router, not from a file")
        return self.here_file

    # --- asking ---------------------------------------------------------------------------------
    def ask(self, method, path, body=None, who=HOME, origin="own"):
        """(status, the body as JSON, or as text when it is none) of one request from `who`; a body goes as JSON from the map's
        own page, or from a foreign one."""
        headers = {"X-Forwarded-For": who} if who else {}
        raw = None
        if body is not None:
            raw = json.dumps(body)
            headers["Content-Type"] = "application/json"
            headers["Origin"] = f"http://127.0.0.1:{self.port}" if origin == "own" else "http://foreign.example"
        link = http.client.HTTPConnection("127.0.0.1", self.port, timeout=5)
        try:
            link.request(method, path, raw, headers)
            answer = link.getresponse()
            payload = answer.read().decode("utf-8")
        finally:
            link.close()
        try:
            return answer.status, json.loads(payload)
        except json.JSONDecodeError:
            return answer.status, payload
