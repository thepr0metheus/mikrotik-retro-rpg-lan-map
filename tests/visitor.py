"""Somebody who opens the map's pages, clicks and reads: node with visit.js in it, one for a whole class of tests."""
from __future__ import annotations

import json
import re
import subprocess
import unittest
from dataclasses import dataclass

from tests.binary import BASE
from tests.pages import NODE, answers


@dataclass(frozen=True)
class Seen:
    """What one visit came to."""
    #: What every step that reads or gets has found, in their order.
    found: list
    #: Everything the page says in the end, in one line.
    everything: str
    trouble: str
    #: What stands after the page's name in the address.
    search: str
    #: What the page asked the server, what it sent him with it, and what it put on the clipboard.
    asked: list
    sent: list
    copied: list
    #: What his browser remembers of the page.
    kept: dict
    #: The keys it said that no dictionary knows.
    unsaid: list


class Visitor:
    """A step is what he does and to what, by a selector; of several like that, the first he sees that says the given words:

    ("click", css, words), ("double", css, words), ("menu", css) the right button, ("pen", css, words) of that line, ("submit", css), ("type", css, value), ("press", css, key),
    ("pick", css, value) from a list, ("tick", css, words, on), ("scroll", css, to), ("select", on) words with the mouse, ("escape",), ("back",)
    ("read", css) what they say, ("get", css, name) their attribute, ("cursor",) the field it stands in
    ("answer", line, payload) the server says something else from now on; {"waits": True} for no answer until the next one
    """

    #: The hour he comes: a few minutes after the made-up network's snapshot was taken.
    NOW = "2026-10-11T10:00:00Z"

    def __init__(self):
        self.node = subprocess.Popen([NODE, str(BASE / "tests" / "visit.js")], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                     text=True, encoding="utf-8")

    def visit(self, page: str, *steps, told: dict | None = None, lang: str = "en", search: str = "", now: str = NOW, hurry: bool = False) -> Seen:
        """`told` is what the server says, as pages.answers() has it. In a `hurry` he does not wait until the page has drawn itself."""
        about = {"page": page, "steps": steps, "answers": answers() if told is None else told, "search": search, "now": now, "hurry": hurry,
                 "remembered": {"lan-map.lang": lang}}
        self.node.stdin.write(json.dumps(about) + "\n")
        self.node.stdin.flush()
        found = json.loads(self.node.stdout.readline())
        if "error" in found:
            raise AssertionError(found["error"])
        return Seen(**found)

    def close(self) -> None:
        self.node.stdin.close()
        self.node.wait(timeout=10)
        self.node.stdout.close()


class Visits(unittest.TestCase):
    """A class of tests with a visitor of its own."""

    #: What only a slip of the page's would ever say: a hole nobody filled, a value that is not there.
    SLIP = re.compile(r"\{\w+\}|\bundefined\b|\bnull\b|\bNaN\b|\[object")

    @classmethod
    def setUpClass(cls):
        cls.visitor = Visitor()
        cls.addClassCleanup(cls.visitor.close)

    def visit(self, page: str, *steps, trouble: str = "", unsaid=(), **about) -> Seen:
        """One visit, on which nothing goes wrong but what the test names: the line of trouble, the keys without words."""
        seen = self.visitor.visit(page, *steps, **about)
        self.assertEqual((seen.trouble if not seen.copied else trouble, seen.unsaid), (trouble, list(unsaid)))
        self.assertNotRegex(seen.everything, self.SLIP)
        return seen
