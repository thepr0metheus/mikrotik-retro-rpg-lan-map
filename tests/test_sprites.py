import json
import shutil
import subprocess
import unittest
from pathlib import Path

#: The one place a picture is described: the page draws from it, the server only knows which kinds exist.
SPRITES = Path(__file__).resolve().parent.parent / "web" / "sprites.json"
HARNESS = Path(__file__).resolve().parent / "sprites_check.js"
NODE = shutil.which("node")


def book() -> dict:
    """The picture book as the page reads it: palette, default kind, icons."""
    return json.loads(SPRITES.read_text(encoding="utf-8"))


def draw() -> dict:
    """What the page would draw: rectangles worked out by the real draughtsman."""
    done = subprocess.run([NODE, str(HARNESS)], capture_output=True, text=True, check=True)
    return json.loads(done.stdout)


@unittest.skipUnless(NODE, "node is not installed: the page's draughtsman cannot be checked")
class DrawingTest(unittest.TestCase):
    """There is one draughtsman and it lives in JS. A test checks its work, never repeats it. The
    book itself — rectangles, colours, the default — is checked in crates/rules/src/sprites.rs."""

    def setUp(self):
        self.book = book()
        self.drawn = draw()

    def test_all_kinds_are_drawn(self):
        self.assertEqual(sorted(self.drawn["kinds"]), sorted(self.book["icons"]))

    def test_each_kind_draws_exactly_its_own_pixels(self):
        for kind, rects in self.drawn["drawn"].items():
            with self.subTest(kind):
                painted = sum(len(row) - row.count(".") for row in self.book["icons"][kind])
                self.assertEqual(sum(rect["width"] * rect["height"] for rect in rects), painted)
                self.assertLessEqual({rect["fill"] for rect in rects}, set(self.book["palette"].values()))

    def test_neighbours_of_one_colour_join_into_one_strip(self):
        for kind, rects in self.drawn["drawn"].items():
            for first in rects:
                touching = [rect for rect in rects if rect["y"] == first["y"] and rect["fill"] == first["fill"]
                            and rect["x"] == first["x"] + first["width"]]
                self.assertEqual(touching, [], f"{kind}: two pieces of one colour side by side")

    def test_an_unknown_kind_draws_the_house(self):
        self.assertEqual(self.drawn["unknown"], self.drawn["drawn"][self.book["default"]])


if __name__ == "__main__":
    unittest.main()
