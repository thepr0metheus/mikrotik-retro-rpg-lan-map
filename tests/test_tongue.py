"""The dictionaries, checked as strictly as the code.

A missing line is not a crash: the map says the key out loud and carries on. That is the right
behaviour at three in the morning and the wrong one in a repository, so the gap is caught here
instead. Everything a page or a server can ask for must be written down, in every language.

Here: every key spelled out in the server's sources (crates/) and the page's (web/) is in
English, and every language says the same things with the same holes. The keys the server
builds from its own tables — doors, the lines of a card, pictures, widths, findings, sightings —
are checked in Rust beside those tables (crates/rules/src/words_tests.rs, roads_tests.rs), and
how a phrase is said and a language chosen in crates/rules/src/tongue.rs.
"""
import json
import re
import shutil
import subprocess
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
#: Where the dictionaries live: the page is served from the same folder, and the server reads them.
HOME = ROOT / "web" / "lang"
#: The language the map is written in: a key missing elsewhere is looked up here.
PLAIN = "en"
#: Keys spelled out in the source: Rust's `Said::of("…")` and `say("…")`, the page's `say("…")`.
WRITTEN = re.compile(r"""(?:Said(?:::|\.)of|\bsay)\(\s*["']([a-zA-Z0-9._-]+)["']""")
MARKED = re.compile(r'data-say[a-z-]*="([a-zA-Z0-9._-]+)"')
HOLE = re.compile(r"\{(\w+)\}")
LINKS = Path(__file__).resolve().parent / "lang_check.js"
NODE = shutil.which("node")


def book(code: str) -> dict:
    return json.loads((HOME / f"{code}.json").read_text(encoding="utf-8"))


def known() -> list:
    """Every language on the shelf, English first, then by the name each gives itself: as the
    server lists them at /api/langs."""
    found = [{"code": path.stem, "name": book(path.stem).get("lang.name", path.stem)}
             for path in sorted(HOME.glob("*.json")) if book(path.stem)]
    return sorted(found, key=lambda one: (one["code"] != PLAIN, one["name"]))


def server_code(path: Path) -> str:
    """A source file of the server without its tests: they stand last, after `#[cfg(test)]`, and
    speak of keys no dictionary needs."""
    return path.read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests")[0]


def asked_for() -> set:
    """Every key named outright in the map's own files: the server's sources, tests aside, and the
    page's scripts and pages."""
    found = set()
    for path in (ROOT / "crates").glob("*/src/**/*.rs"):
        if not path.name.endswith("_tests.rs"):
            found |= set(WRITTEN.findall(server_code(path)))
    for path in (ROOT / "web").glob("*.js"):
        found |= set(WRITTEN.findall(path.read_text(encoding="utf-8")))
    for page in (ROOT / "web").glob("*.html"):
        found |= set(MARKED.findall(page.read_text(encoding="utf-8")))
    return found


class ShelfTest(unittest.TestCase):
    def test_english_comes_first_and_every_language_names_itself(self):
        shelf = known()
        self.assertTrue(shelf, "there is not a single dictionary")
        self.assertEqual(shelf[0]["code"], PLAIN)
        for one in shelf:
            with self.subTest(one["code"]):
                self.assertNotEqual(one["name"], one["code"], "the language has no name of its own")

    def test_every_language_says_the_same_things(self):
        """A key missing from a translation shows English; a key missing from English shows itself."""
        plain = book(PLAIN)
        for one in known():
            if one["code"] == PLAIN:
                continue
            with self.subTest(one["code"]):
                words = book(one["code"])
                self.assertEqual(set(words), set(plain), "the dictionaries have drifted apart")

    def test_the_holes_in_a_phrase_are_the_same_in_every_language(self):
        """A hole the translation forgot would show up as literal braces on the page."""
        plain = book(PLAIN)
        for one in known():
            words = book(one["code"])
            for key, text in plain.items():
                with self.subTest(lang=one["code"], key=key):
                    self.assertEqual(set(HOLE.findall(words.get(key, ""))), set(HOLE.findall(text)))


class EverythingIsWrittenDownTest(unittest.TestCase):
    """The point of this file: nothing the map can say may be missing from the dictionary."""

    def setUp(self):
        self.plain = book(PLAIN)

    def have(self, keys, about: str):
        for key in sorted(keys):
            with self.subTest(key):
                self.assertIn(key, self.plain, about)

    def test_every_key_named_in_the_source_is_in_the_dictionary(self):
        self.have(asked_for(), "the code asks for a phrase that was never written")


def linked(codes) -> dict:
    """How the page links a text in each of these languages, worked out by the real lang.js."""
    done = subprocess.run([NODE, str(LINKS), json.dumps(codes)], capture_output=True, text=True, check=True)
    return json.loads(done.stdout)


@unittest.skipUnless(NODE, "node is not installed: the page's links cannot be checked")
class LinkingTest(unittest.TestCase):
    """The book and the robot on the pier, and the page of containers, open their texts in the page's language."""

    def test_english_asks_for_nothing(self):
        self.assertEqual(linked([PLAIN]), {PLAIN: "/llms.txt"})

    def test_every_other_language_asks_for_itself_and_the_server_answers_in_it(self):
        codes = [one["code"] for one in known() if one["code"] != PLAIN]
        self.assertTrue(codes, "a single dictionary: there is no other language to ask for")
        for code, link in linked(codes).items():
            with self.subTest(code):
                self.assertEqual(link, f"/llms.txt?lang={code}")
                self.assertTrue(book(code), "the server would answer this language in English")


if __name__ == "__main__":
    unittest.main()
