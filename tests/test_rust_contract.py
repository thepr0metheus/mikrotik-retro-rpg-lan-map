"""The guard of how the Rust is written must be able to go red: a guard that cannot is an ornament (the skill `patterns`). Each rule, broken once in a
small tree of its own."""
import shutil
import tempfile
import unittest
from pathlib import Path

from tools.check_rust_contract import FILE_LINES, FUNCTION_LINES, LINTS, Guard

LOCK = '[[package]]\nname = "serde_json"\nversion = "1"\nsource = "registry+x"\n'
WORKSPACE = "\n".join(f'{lint} = "deny"' for lint in LINTS) + "\n"
MANIFEST = "[lints]\nworkspace = true\n"
CLEAN = "//! A crate.\n\n/// A thing.\npub struct Thing;\n\nimpl Thing {\n    /// One.\n    pub fn one() -> u32 {\n        1\n    }\n}\n"


class GuardTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(tempfile.mkdtemp(prefix="lan-map-guard-"))
        self.addCleanup(shutil.rmtree, self.root, ignore_errors=True)
        (self.root / "Cargo.lock").write_text(LOCK, encoding="utf-8")
        (self.root / "Cargo.toml").write_text(WORKSPACE, encoding="utf-8")
        (self.root / "rust-toolchain.toml").write_text('channel = "1.99.1"\n', encoding="utf-8")
        for crate in ("rules", "wire", "files", "server"):
            self.source(f"{crate}/src/lib.rs", CLEAN)
            (self.root / "crates" / crate / "Cargo.toml").write_text(MANIFEST, encoding="utf-8")

    def source(self, rel, text):
        path = self.root / "crates" / rel
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")

    def problems(self, third_party=None):
        guard = Guard(self.root, free={}, long={}, third_party={"serde_json": "why"} if third_party is None else third_party)
        guard.run()
        return guard.problems

    def assertSays(self, words, **kwargs):
        problems = self.problems(**kwargs)
        self.assertTrue(any(words in problem for problem in problems), problems)

    def test_a_clean_tree_is_clean(self):
        self.assertEqual(self.problems(), [])

    def test_a_function_outside_an_impl(self):
        self.source("files/src/lib.rs", CLEAN + "\npub fn loose() {}\n")
        self.assertSays("stands outside an impl")

    def test_main_stands_where_it_stands(self):
        self.source("server/src/main.rs", "fn main() {}\n")
        self.assertEqual(self.problems(), [])

    def test_a_file_too_long(self):
        self.source("files/src/long.rs", "//! Long.\n" + "// a line\n" * (FILE_LINES + 1))
        self.assertSays("lines, the limit is")

    def test_tests_in_a_file_of_their_own_are_out_of_the_rules(self):
        self.source("files/src/thing.rs", '//! A thing.\n\n#[cfg(test)]\n#[path = "thing_tests.rs"]\nmod tests;\n')
        self.source("files/src/thing_tests.rs", "//! Its tests.\n\n#[test]\nfn loose() {\n    panic!();\n}\n")
        self.assertEqual(self.problems(), [])

    def test_a_file_named_as_tests_that_nothing_brings_in_under_cfg_test(self):
        self.source("files/src/escape_tests.rs", "//! Not tests at all.\n\npub fn loose() {}\n")
        self.assertSays("named as tests, and no module beside it brings it in")

    def test_the_list_of_what_is_not_built_is_one(self):
        self.source("server/src/packages.rs", 'const NOT_BUILT: [&\'static str; 1] = ["syn"];\n')
        self.assertSays("NOT_BUILT and LOCKED_NOT_BUILT differ")

    def test_a_function_too_long(self):
        body = "    let x = 1;\n" * (FUNCTION_LINES + 1)
        self.source("files/src/long.rs", f"struct A;\nimpl A {{\n    fn long() {{\n{body}    }}\n}}\n")
        self.assertSays("this is how a handler reached")

    def test_state_at_module_level(self):
        for line in ("static mut COUNT: u32 = 0;", "static SEEN: Mutex<u32> = Mutex::new(0);", "static HITS: AtomicU32 = AtomicU32::new(0);",
                     "static MANY: LazyLock<Mutex<u32>> = LazyLock::new(|| Mutex::new(0));", "thread_local! { static A: u32 = 0; }"):
            with self.subTest(line):
                self.source("files/src/state.rs", line + "\n")
                self.assertSays("state is a field of an object")

    def test_a_pattern_is_a_constant_and_stays(self):
        self.source("files/src/state.rs", "static NAME: LazyLock<Regex> = LazyLock::new(|| Pattern::of(r\"a\"));\n")
        self.assertEqual(self.problems(), [])

    def test_the_clock_is_read_in_one_place(self):
        self.source("files/src/when.rs", "struct A;\nimpl A {\n    fn now() {\n        std::time::SystemTime::now();\n    }\n}\n")
        self.assertSays("reads the clock")
        self.source("files/src/when.rs", "//! Nothing.\n")
        self.source("server/src/clock.rs", "struct A;\nimpl A {\n    fn now() {\n        std::time::SystemTime::now();\n    }\n}\n")
        self.assertEqual(self.problems(), [])

    def test_rules_touch_nothing(self):
        self.source("rules/src/io.rs", "use std::fs;\n")
        self.assertSays("rules touches files")

    def test_wire_holds_no_socket(self):
        self.source("wire/src/peer.rs", "use std::net::TcpStream;\n")
        self.assertSays("wire touches sockets")

    def test_absence_is_named(self):
        unnamed = "struct A;\nimpl A {\n    fn a(b: Option<u32>) -> u32 {\n        b.unwrap_or(0)\n    }\n}\n"
        self.source("files/src/absent.rs", unnamed)
        self.assertSays("a default stands in")
        self.source("files/src/absent.rs", unnamed.replace("b.unwrap_or(0)", "// absent-ok: none is none\n        b.unwrap_or(0)"))
        self.assertEqual(self.problems(), [])

    def test_a_word_in_a_string_or_a_comment_is_no_code(self):
        self.source("rules/src/words.rs", '//! std::fs is not touched here.\nconst A: &str = "std::fs and SystemTime::now and unsafe";\n')
        self.assertEqual(self.problems(), [])

    def test_no_unsafe_and_an_allow_says_why(self):
        self.source("files/src/bad.rs", "struct A;\nimpl A {\n    fn a() {\n        unsafe {}\n    }\n}\n")
        self.assertSays("unsafe")
        self.source("files/src/bad.rs", "#[allow(dead_code)]\nstruct A;\n")
        self.assertSays("an allow with no reason")
        self.source("files/src/bad.rs", '#[allow(dead_code, reason = "why")]\nstruct A;\n')
        self.assertEqual(self.problems(), [])

    def test_the_tests_of_a_file_are_outside_the_rules(self):
        self.source("files/src/tested.rs", CLEAN + "\n#[cfg(test)]\nmod tests {\n    fn helper() {\n        std::time::Instant::now();\n    }\n}\n")
        self.assertEqual(self.problems(), [])

    def test_a_package_without_a_reason_and_a_reason_without_a_package(self):
        self.assertSays("with no reason", third_party={})
        self.assertSays("the list lies", third_party={"serde_json": "why", "gone": "why"})

    def test_the_lints_stand(self):
        (self.root / "Cargo.toml").write_text(WORKSPACE.replace('panic = "deny"', 'panic = "warn"'), encoding="utf-8")
        self.assertSays('panic is not "deny"')
        (self.root / "Cargo.toml").write_text(WORKSPACE, encoding="utf-8")
        (self.root / "crates" / "wire" / "Cargo.toml").write_text("[package]\n", encoding="utf-8")
        self.assertSays("does not take the workspace's lints")

    def test_an_object_every_route_sees_is_written_in_its_own_files(self):
        self.source("server/src/app.rs", "//! The app.\n\nimpl App {\n    fn one() {}\n}\n")
        self.source("server/src/exchange.rs", "//! A request.\n\nimpl<'a> Exchange<'a> {\n    fn one() {}\n}\n")
        self.assertEqual(self.problems(), [])
        self.source("server/src/routes/mine.rs", "//! A route.\n\nimpl Exchange<'_> {\n    fn two() {}\n}\n")
        self.assertSays("server/src/routes/mine.rs:3: an impl of Exchange outside its files")
        self.source("server/src/routes/mine.rs", "//! A route.\n\nimpl App {\n    fn two() {}\n}\n")
        self.assertSays("an impl of App outside its files")
        self.source("server/src/routes/mine.rs", "//! A route.\n\nimpl From<Thing> for App {\n    fn from(_: Thing) -> Self {}\n}\n")
        self.assertEqual(self.problems(), [], "what is read about an object is its own business")

    def test_one_compiler(self):
        (self.root / "Dockerfile").write_text("FROM rust:1.98.0-alpine\n", encoding="utf-8")
        self.assertSays("builds with rust:1.98.0")
        (self.root / "Dockerfile").write_text("FROM rust:1.99.1-alpine\n", encoding="utf-8")
        self.assertEqual(self.problems(), [])


if __name__ == "__main__":
    unittest.main()
