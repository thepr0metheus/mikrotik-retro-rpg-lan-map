#!/usr/bin/env python3
"""Guard of how the map's Rust is written: the rules of docs/rust-rewrite.md, read off the code.

The owner, 2026-11-03: «study your code, rewrite the back end in Rust, avoid anti-patterns». An agreement is not kept, a guard is. Each rule
has its price on record in the `patterns` skill and the card agents-code-patterns, and the compiler keeps the rest: the lints in Cargo.toml, which
this also holds in place. The same guard stands in the repositories of the home's docs app and of the caravan, whose rewrites came first.

Rules, each read from the code and not from what it says of itself; tests are outside them.
1. A function lives in an `impl`. One outside is listed in FREE_FUNCTIONS with its reason, and `main` needs none.
2. No God object: a file up to FILE_LINES lines, a function up to FUNCTION_LINES. What is over is listed in LONG with its reason.
3. No mutable state at module level: no `static mut`, no `static` of a lock, a cell or an atomic, no `thread_local!`. A `LazyLock<Regex>` is a
   constant, and stays.
4. The clock is a parameter: `SystemTime::now` and `Instant::now` are read in crates/server/src/clock.rs alone. `rules` reads no file, socket,
   thread, process, environment or clock; `wire` no file, thread, process, environment or clock, and holds no socket; `files` holds no socket;
   `outside` reads no file.
5. Absence is named: `unwrap_or_default()`, `unwrap_or(0)` and their kin need `// absent-ok: why` on the line or just above, but for a slice's
   `get` and a `split(...).next()`, whose default cannot happen.
6. No `unsafe` at all, and an `#[allow]` says its reason.
7. Third-party packages: each one in Cargo.lock has its reason in THIRD_PARTY; one listed that is gone is an error too, or the list lies.
8. The lints stand in Cargo.toml, and every crate takes them.
9. One compiler: rust-toolchain.toml's version is the version the Dockerfile builds with.
10. No God object laid out across files: an `impl` of `Exchange` or `App` stands in the files of OWN_FILES alone. A rule of a route goes to `rules`.

Fails on any of them. Its own test: tests/test_rust_contract.py.

Run: python3 tools/check_rust_contract.py
"""
import re
import sys
from pathlib import Path

FILE_LINES = 400
FUNCTION_LINES = 60

#: Functions outside an `impl`: path relative to crates/, then name, with the reason. None, and that is how it should stay.
FREE_FUNCTIONS = {}

#: What is over the length limits: "path" or "path::function", with the reason.
LONG = {}

#: Where the two objects every route sees are written. Each file more was once a way to add to them unseen: 71 and 48 methods, in 5 and 6 files.
OWN_FILES = {
    "Exchange": ("server/src/exchange.rs", "server/src/request_body.rs"),
    "App": ("server/src/app.rs",),
}

#: Each third-party package, with why it is here. A new one fails until it says.
THIRD_PARTY = {
    "serde_json": "JSON of the answers and of data/: a format full of traps, and the package everyone checks",
    "serde_core": "serde_json's own traits",
    "itoa": "serde_json's integers",
    "zmij": "serde_json's floats",
    "memchr": "serde_json's and regex's search for a byte",
    "indexmap": "serde_json's preserve_order: a table keeps the order it was written in, and a file goes back to the disk as it came",
    "equivalent": "indexmap's own",
    "hashbrown": "indexmap's own",
    "foldhash": "hashbrown's own",
    "httparse": "HTTP heads, of the requests the map answers and of the answers of the router and Docker: where attacks live",
    "regex": "the patterns of the router's words, of the proxy's lines and of names: a parser by hand for each is more code to go wrong",
    "regex-automata": "regex's own",
    "regex-syntax": "regex's own",
    "aho-corasick": "regex's own",
    "base64": "the router's Basic authorization: small, with nothing under it",
    "rustls": "TLS to the router: its REST is https only, and the map trusts the router's own certificate and nothing else",
    "rustls-pki-types": "rustls's own: certificates and names",
    "rustls-webpki": "rustls's own: the check of the router's certificate",
    "ring": "rustls's cryptography: the provider that builds without cmake",
    "untrusted": "ring's and webpki's own",
    "cc": "builds ring's C and assembly",
    "find-msvc-tools": "cc's own",
    "shlex": "cc's own",
    "getrandom": "ring's own randomness",
    "cfg-if": "ring's and getrandom's own",
    "libc": "getrandom's own, on Linux and macOS",
    "once_cell": "rustls's own",
    "subtle": "rustls's own: comparison that takes the same time",
    "zeroize": "rustls's own: secrets wiped from memory",
}

#: Named in Cargo.lock and never built: serde_json and serde hold each other's versions in step under a `cfg(any())`, a target that never is, and
#: wasi and windows-* are getrandom's and ring's ways on systems the map never runs on. `cargo tree` does not show them, and GET /api/packages names what is built.
LOCKED_NOT_BUILT = {"serde", "serde_derive", "proc-macro2", "quote", "syn", "unicode-ident", "wasi", "windows-sys", "windows-targets",
                    "windows_aarch64_gnullvm", "windows_aarch64_msvc", "windows_i686_gnu", "windows_i686_gnullvm", "windows_i686_msvc",
                    "windows_x86_64_gnu", "windows_x86_64_gnullvm", "windows_x86_64_msvc"}

#: The list GET /api/packages goes by: the same names, for it tells the check of vulnerabilities what is built.
NOT_BUILT_TOLD = "crates/server/src/packages.rs"

#: The lints every crate takes, as Cargo.toml must keep them.
LINTS = ("missing_docs", "unsafe_code", "unused_must_use", "expect_used", "indexing_slicing", "let_underscore_must_use", "panic",
         "print_stderr", "print_stdout", "todo", "unimplemented", "unwrap_used", "dbg_macro")

#: The file that names the compiler's image.
COMPILER_HOMES = ("Dockerfile",)

CLOCK_READS = re.compile(r"\b(SystemTime|Instant)::now\b")
CLOCK_HOME = "server/src/clock.rs"
GLOBAL_STATE = [
    (re.compile(r"\bstatic\s+mut\b"), "static mut"),
    (re.compile(r"\bstatic\s+[A-Z_0-9]+\s*:[^=]*\b(Mutex|RwLock|OnceLock|Atomic\w+|RefCell|Cell|Condvar)\b"), "a static of a lock, a cell or an atomic"),
    (re.compile(r"\bstatic\s+[A-Z_0-9]+\s*:\s*(std::sync::)?LazyLock<(?!(regex::)?Regex>)"), "a LazyLock of anything but a pattern"),
    (re.compile(r"\bthread_local!"), "thread_local!"),
    (re.compile(r"\blazy_static!"), "lazy_static!"),
]
#: What a layer may not touch, by its crate.
#: `std::net` is not on the list as a whole: an `IpAddr` is a value, and rules compare addresses. What it keeps out is a socket.
_SOCKETS = [("TcpStream", "sockets"), ("TcpListener", "sockets"), ("UdpSocket", "sockets")]
_PURE = [("std::fs", "files"), ("std::io", "input and output"), ("std::thread", "threads"),
         ("std::process", "processes"), ("std::env", "the environment"), ("std::time", "the clock"), *_SOCKETS]
LAYERS = {
    "rules": _PURE,
    "wire": [("std::fs", "files"), ("std::thread", "threads"), ("std::process", "processes"), ("std::env", "the environment"), ("std::time", "the clock"), *_SOCKETS],
    "files": [*_SOCKETS, ("UnixStream", "sockets")],
    "outside": [("std::fs", "files")],
}
ABSENCE = re.compile(r"\.unwrap_or_default\(\)|\.unwrap_or\(0(\.0)?\)|\.map_or\(0(\.0)?,|\.unwrap_or_else\(\|\|\s*0(\.0)?\)")
ABSENCE_REASON = "// absent-ok:"
#: The ending of a file that holds the tests of a module beside it, when the module would be too long with them.
TESTS_FILE = "_tests.rs"
#: A slice read within its bounds and the first piece of a split have a default that cannot happen.
NO_ABSENCE_THERE = re.compile(r"\.get(_mut)?\(\.\.|\.get(_mut)?\([a-z_.]+\.\.|\.split\(.*\)\.next\(\)")
OWN_IMPL = re.compile(r"^impl(?:<[^>]*>)?\s+(\w+)")
FN_LINE = re.compile(r"^(\s*)(?:pub(?:\([a-z]+\))?\s+)?(?:const\s+)?(?:async\s+)?(?:unsafe\s+)?fn\s+([a-z_0-9]+)")


class Source:
    """One Rust file with its comments and the insides of its strings blanked, so that braces and words count only as code. Lines stay where they
    were."""

    def __init__(self, path, crates):
        self.path = path
        self.rel = path.relative_to(crates).as_posix()
        self.text = path.read_text(encoding="utf-8")
        self.code = self.blanked(self.text)
        self.lines = self.code.split("\n")
        self.raw_lines = self.text.split("\n")
        self.end = self.tests_start()

    @staticmethod
    def blanked(text):
        out, at, size = [], 0, len(text)
        while at < size:
            two = text[at:at + 2]
            letter = text[at]
            if two == "//":
                stop = text.find("\n", at)
                stop = size if stop < 0 else stop
                at = stop
            elif two == "/*":
                stop = text.find("*/", at + 2)
                stop = size if stop < 0 else stop + 2
                out.append(re.sub(r"[^\n]", " ", text[at:stop]))
                at = stop
            elif letter == '"' or (letter == "r" and re.match(r'r#*"', text[at:at + 8]) and not (at and (text[at - 1].isalnum() or text[at - 1] == "_"))):
                at = Source.skip_string(text, at, out)
            elif letter == "b" and two == 'b"':
                out.append("b")
                at += 1
            elif letter == "'":
                literal = re.match(r"'(\\.[^']*|[^\\'])'", text[at:at + 12])
                if literal:
                    out.append(" " * literal.end())
                    at += literal.end()
                else:
                    out.append(letter)
                    at += 1
            else:
                out.append(letter)
                at += 1
        return "".join(out)

    @staticmethod
    def skip_string(text, at, out):
        raw = re.match(r'r(#*)"', text[at:at + 8])
        if raw:
            closing = '"' + raw.group(1)
            stop = text.find(closing, at + raw.end())
            stop = len(text) if stop < 0 else stop + len(closing)
        else:
            stop = at + 1
            while stop < len(text) and text[stop] != '"':
                stop += 2 if text[stop] == "\\" else 1
            stop = min(stop + 1, len(text))
        out.append(re.sub(r"[^\n]", " ", text[at:stop]))
        return stop

    def tests_start(self):
        """The line where the file's tests begin: the rules stop there. A file `<module>_tests.rs` is tests from its first line: its module names it
        under `#[cfg(test)]`, and `check_test_files` holds that."""
        if self.path.name.endswith(TESTS_FILE):
            return 0
        for number, line in enumerate(self.lines):
            if line.strip() == "#[cfg(test)]":
                return number
        return len(self.lines)

    def working_lines(self):
        return list(enumerate(self.lines[:self.end]))

    def functions(self):
        """(name, line, length, column) of each function in the working part, by its braces."""
        found = []
        for number, line in self.working_lines():
            match = FN_LINE.match(line)
            if not match:
                continue
            depth, opened, at = 0, False, number
            while at < self.end:
                for letter in self.lines[at]:
                    if letter == "{":
                        depth += 1
                        opened = True
                    elif letter == "}":
                        depth -= 1
                if opened and depth <= 0:
                    break
                if not opened and self.lines[at].rstrip().endswith(";"):
                    break     # a trait's method without a body
                at += 1
            found.append((match.group(2), number + 1, at - number + 1, len(match.group(1))))
        return found


class Guard:
    """The rules, over one tree of the repository: the tests give it a small tree of their own."""

    def __init__(self, root, free=None, long=None, third_party=None):
        self.root = Path(root)
        self.crates = self.root / "crates"
        self.free = FREE_FUNCTIONS if free is None else free
        self.long = LONG if long is None else long
        self.third_party = THIRD_PARTY if third_party is None else third_party
        self.problems = []

    def sources(self):
        return [Source(path, self.crates) for path in sorted(self.crates.glob("*/src/**/*.rs"))]

    def check_test_files(self, sources):
        """A file named as tests is out of every rule, so it must be what its name says: a sibling brings it in under `#[cfg(test)]`."""
        for source in sources:
            if not source.path.name.endswith(TESTS_FILE):
                continue
            named = f'#[cfg(test)]\n#[path = "{source.path.name}"]'
            if not any(other.path.parent == source.path.parent and named in other.text for other in sources):
                self.problems.append(f"{source.rel}: named as tests, and no module beside it brings it in under #[cfg(test)]: {named!r}")

    def check_functions(self, source):
        if source.end > FILE_LINES and source.rel not in self.long:
            self.problems.append(f"{source.rel}: {source.end} lines, the limit is {FILE_LINES}: split it by what changes for one reason, or say why in LONG")
        for name, line, length, column in source.functions():
            if length > FUNCTION_LINES and f"{source.rel}::{name}" not in self.long:
                self.problems.append(f"{source.rel}:{line}: fn {name} is {length} lines, the limit is {FUNCTION_LINES}: this is how a handler reached 5000")
            if column == 0 and name != "main" and name not in self.free.get(source.rel, {}):
                self.problems.append(f"{source.rel}:{line}: fn {name} stands outside an impl: objects by default, or its reason in FREE_FUNCTIONS")

    def check_own_files(self, source):
        for number, line in source.working_lines():
            match = OWN_IMPL.match(line)
            if match and match.group(1) in OWN_FILES and source.rel not in OWN_FILES[match.group(1)]:
                self.problems.append(f"{source.rel}:{number + 1}: an impl of {match.group(1)} outside its files: put the rule in `rules`, who asks in `Asker`, a text in `Texts`, or say why in OWN_FILES")

    def check_state(self, source):
        for number, line in source.working_lines():
            for pattern, words in GLOBAL_STATE:
                if pattern.search(line):
                    self.problems.append(f"{source.rel}:{number + 1}: {words}: state is a field of an object with one owner")

    def check_layers(self, source):
        crate = source.rel.split("/", 1)[0]
        for number, line in source.working_lines():
            if CLOCK_READS.search(line) and source.rel != CLOCK_HOME:
                self.problems.append(f"{source.rel}:{number + 1}: reads the clock: the clock is a parameter ({CLOCK_HOME})")
            for word, what in LAYERS.get(crate, ()):
                if word in line:
                    self.problems.append(f"{source.rel}:{number + 1}: {crate} touches {what}: {word}")

    def check_absence(self, source):
        for number, line in source.working_lines():
            if not ABSENCE.search(line) or NO_ABSENCE_THERE.search(line):
                continue
            said = source.raw_lines[number] + " " + (source.raw_lines[number - 1] if number else "")
            if ABSENCE_REASON not in said:
                self.problems.append(f"{source.rel}:{number + 1}: a default stands in for what is absent: {line.strip()[:90]} — name the state, or say `{ABSENCE_REASON} why`")

    def check_unsafe(self, source):
        for number, line in source.working_lines():
            if re.search(r"\bunsafe\b", line):
                self.problems.append(f"{source.rel}:{number + 1}: unsafe: the map needs none")
            if re.search(r"#!?\[allow\(", line) and "reason" not in line:
                self.problems.append(f"{source.rel}:{number + 1}: an allow with no reason: #[allow(lint, reason = \"…\")]")

    def check_third_party(self):
        lock = self.root / "Cargo.lock"
        if not lock.exists():
            self.problems.append("Cargo.lock is missing: a build would take whatever is newest")
            return
        packages = re.findall(r'\[\[package\]\]\nname = "([^"]+)"\nversion = "[^"]+"\nsource = "registry', lock.read_text(encoding="utf-8"))
        if not packages:
            self.problems.append("Cargo.lock names no third-party package: this reading of it is broken")
        for name in sorted(set(packages) - set(self.third_party) - LOCKED_NOT_BUILT):
            self.problems.append(f"Cargo.lock has {name}, with no reason in THIRD_PARTY: a new package is other people's code to watch")
        for name in sorted(set(self.third_party) - set(packages)):
            self.problems.append(f"THIRD_PARTY names {name}, which Cargo.lock no longer has: the list lies")
        told = self.root / NOT_BUILT_TOLD
        if told.exists():
            said = re.search(r"NOT_BUILT: \[&'static str; \d+\] =\s*\[([^\]]*)\]", told.read_text(encoding="utf-8"))
            names = set(re.findall(r'"([^"]+)"', said.group(1))) if said else None
            if names != LOCKED_NOT_BUILT:
                self.problems.append(f"{NOT_BUILT_TOLD}: NOT_BUILT and LOCKED_NOT_BUILT differ: GET /api/packages would name what is not built, or hide what is")

    def check_lints(self):
        workspace = (self.root / "Cargo.toml").read_text(encoding="utf-8")
        for lint in LINTS:
            if not re.search(rf'^{lint} = "deny"$', workspace, re.M):
                self.problems.append(f'Cargo.toml: {lint} is not "deny"')
        for manifest in sorted(self.crates.glob("*/Cargo.toml")):
            if not re.search(r"^\[lints\]\nworkspace = true$", manifest.read_text(encoding="utf-8"), re.M):
                self.problems.append(f"{manifest.relative_to(self.root)}: does not take the workspace's lints")

    def check_compiler(self):
        said = re.search(r'^channel = "([0-9.]+)"$', (self.root / "rust-toolchain.toml").read_text(encoding="utf-8"), re.M)
        if not said:
            self.problems.append("rust-toolchain.toml names no exact version: two builds could compile two ways")
            return
        for rel in COMPILER_HOMES:
            home = self.root / rel
            images = re.findall(r"\brust:([0-9.]+[0-9])", home.read_text(encoding="utf-8")) if home.exists() else []
            for image in images:
                if image != said.group(1):
                    self.problems.append(f"{rel}: builds with rust:{image}, rust-toolchain.toml says {said.group(1)}")

    def run(self):
        found = self.sources()
        if not found:
            self.problems.append("crates/ holds no source: nothing is guarded")
        for source in found:
            self.check_functions(source)
            self.check_own_files(source)
            self.check_state(source)
            self.check_layers(source)
            self.check_absence(source)
            self.check_unsafe(source)
        self.check_test_files(found)
        self.check_third_party()
        self.check_lints()
        self.check_compiler()
        return found


def main():
    guard = Guard(Path(__file__).resolve().parent.parent)
    found = guard.run()
    if guard.problems:
        print(f"rust contract: FAILED, {len(guard.problems)}")
        for problem in guard.problems:
            print(f"  - {problem}")
        return 1
    print(f"rust contract: ok, {len(found)} files, {sum(len(source.functions()) for source in found)} functions")
    return 0


if __name__ == "__main__":
    sys.exit(main())
