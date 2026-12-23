# The map's server in Rust

The server moves from Python to Rust. The owner's word, 2026-11-03: «делай, переписывай. изучай свой код, переписывай Back
часть на Rust, избегай антипатернов». The house rule is the home's scheme `apps-rust-backend`: an old project is ported only
when the owner names it, by layers, in its own branch, compared with the old server on a copy of the live data, and laid out
in one deploy.

The work goes on in the branch `rust`. The Python server lives in git until that deploy: going back is deploying the commit
before it.

What stays as it is:

- the page (`web/`): the browser runs only JavaScript, and its JS checks (`tests/*.js`) stay;
- the scripts (`scripts/`, `tools/`);
- addresses, the words of every answer, and the files in `data/`: neither the page, nor agents, nor the data on the NAS may
  tell the difference. A file the new server writes is read by the old one: that is the way back.

## How it is built

A workspace at the root; dependencies only go down: `rules` from nobody, the rest from it, `server` from all. The model is
the port of the home's docs app (its own `docs/rust-rewrite.md`): its `wire`, `JsonForm`, `Iso`, `Letters`, `Quoted`,
`AtomicFile`, `Locked`, process, `Exchange` and `Answer` were taken from there and fitted to the map.

| Crate | What it knows | What it never touches |
|---|---|---|
| `rules` | what the router's tables mean, who reaches whom, the words of every answer: pure types and values | files, sockets, threads, the environment, the clock |
| `wire` | HTTP/1.1 on a stream of bytes | the map, sockets, files, the clock |
| `files` | everything on disk: the snapshot and its shelf, the atlas, the layout, the cards, the names remembered, the settings, the dictionaries | sockets, HTTP |
| `outside` | what is asked beyond the process: the router's REST over TLS, Docker's socket, a device's doors, the route toward the router | files, routes |
| `server` (package and binary `lan-map`) | routes, the app, the rounds, the container watcher, the process. The one place that reads the clock: `clock.rs` | |

The check, all of it clean:

```bash
export PATH="/opt/homebrew/opt/rustup/bin:$PATH"
cargo fmt && cargo build -p lan-map --features test-doubles && cargo test --workspace && cargo clippy --workspace --all-targets
python3 tools/check_rust_contract.py
python3 -m unittest discover -s tests -t .
```

The binary built with `test-doubles` takes the tests' stand-ins from variables, each `LAN_MAP_TEST_*`: the clock from a
file (`CLOCK`), the doors that open from a list (`DOORS`), the map's own address from a file (`HERE`), the host's TCP
tables and the system's packages from folders (`PROC_NET`, `ROOT`), how long the watcher is waited for (`WATCHER_WAIT`).
Its start line ends with `; test doubles`. The image never has the feature.

`tools/check_rust_contract.py` is the guard: what can be broken, it checks itself (`tests/test_rust_contract.py` breaks
each rule and sees it go red).

## Where each Python module goes

| Python | Rust | Notes |
|---|---|---|
| `tongue.py` | `rules::said`, `rules::tongue`; the dictionaries are read by `files::dictionaries` | no module-level cache: the shelf is an object the app holds |
| `settings.py` | `rules::settings` (from a map of the environment), the password file read by `files` | |
| `access.py`, `audience.py` | `rules::access` (`Doorman`, `Verdict`), `rules::audience`, the file by `files::audience` | |
| `snapshot.py` | `rules::snapshot` (tables, secrets, paths), `files::snapshots` (latest, before, shelf, scrub) | |
| `routeros.py` | `outside::router` | TLS that trusts the router's own certificate alone |
| `model.py`, `atlas.py`, `changes.py` | `rules::model`, `rules::atlas`, `rules::changes`; the atlas file by `files` | |
| `spans.py`, `roads.py`, `ports.py` | `rules::spans`, `rules::roads`, `rules::ports`; knocking by `outside::knocker` | |
| `traffic.py`, `memory.py`, `destinations.py`, `overseas.py`, `names.py` | `rules::…` of the same names; the memory file by `files` | |
| `gate.py`, `containers.py`, `listening.py`, `packages.py` | `rules::…`; Docker's socket by `outside::docker`; files read by `files` | the watcher is `lan-map containers` |
| `specs.py`, `layout.py`, `sprites.py` | `rules::…`; files by `files` | |
| `view.py`, `scribe.py` | `rules::view`, `rules::scribe` | |
| `api_spec.py` | `server::api_spec` | read off the route table, `server::route::Routes::all`, where each route says what it does, what it reads and whom it turns away |
| `refresh.py`, `rounds.py`, `server.py`, `__main__.py` | `server`: `refresh`, `rounds`, `walks`, `pictures`, `desk`, `cards`, `doors`, `remembering`, `routes/*`, `process` | `MapApp`'s methods are split by what they change: no object knows everything |

## How a Python class becomes Rust

As in the docs app: a class with state is a `struct` with an `impl`; one without state, an empty `struct` with an `impl` — no free
functions; `None` is `Option`, an exception a `Result`; a kind of two or three words an `enum`; a third `if kind ==` a table
of objects; a lock over data `Locked<T>`; a module-level cache a field of an object; `re.compile` a
`static NAME: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r"..."))`; time a parameter, read in `server/src/clock.rs` alone.

A phrase (`Said`) travels inside the map and turns into words only at the edge, in the asker's language, exactly as now.

## The traps of the port

The ones the docs app met, and the map's own:

1. **Lengths and slices** of text by letters, through `Letters`. `str.split()`, `strip()`, `splitlines()` through `Letters`.
2. **Regular expressions**: no look-around in `regex`; `fullmatch` is `^(?:...)$`.
3. **JSON in `data/`** byte for byte as Python writes it: `JsonForm::TEXT.indented(1)`; parsing by hand on
   `serde_json::Value`, so that a field the code does not know is not lost on writing. Answers may differ in spaces only.
4. **Words of answers** to the letter, from the same dictionaries in `web/lang/`.
5. **Sorting** is stable; strings compare by code points.
6. **Addresses** as Python's `ipaddress` writes and compares them, IPv6 included; a v4-mapped v6 address is the v4 one.
7. **Floats** as Python's `repr`.

## Tests

- A module's rules: `#[test]` beside it, ported from `tests/test_<module>.py`.
- Through HTTP (`tests/test_server.py` and the like): on the binary. Nothing of the server's language in `tests/`: what a
  test needs it asks by HTTP or reads and writes under the data folder. The router is a TLS server of the test's own,
  with a certificate the test makes; time, a device's doors, the map's own address and the host's tables go by the test's
  word (`test-doubles`, `tests/binary.py`).
- Break the code on purpose at least once: a test that does not go red checks nothing.

## Journal

- 2026-11-03. Branch `rust`. The workspace, the guard and the foundations taken from the docs app.
- 2026-11-03. The rules ported module by module, each with its Python tests and their values; the server's routes but the
  map's picture, the houses, the containers and the refresh. Over the fixture and over a copy of the live data (read
  only, without the router's password) the Python and the Rust maps give the same answers and write the same files, byte
  for byte. Deliberate differences: a colour with a newline after it, which Python's `re.match` let through, is refused;
  hand-broken files that made Python answer 500 are refused with their reason; `/api/packages` lists the crates of the
  build and Alpine's packages.
- 2026-12-23. One more deliberate difference. The line that removes a srcnat rule goes to the `nat` table. The Python map,
  and this one after it, sent it to the filter, where the same id names another rule: run as it stood, it would have
  removed that one. `view_golden_tests.rs` names the difference in `put_right`, and the rest is still byte for byte.
