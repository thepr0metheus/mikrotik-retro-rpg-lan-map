"""Letters stay readable on every background of the pages, by day and by night.

The dark theme swaps the ink, the paper and the rest through the variables of `:root`. A background written as a plain
colour does not change with them: at night it stays light under letters that have turned light, and the name of the
picture picked for a device could not be read. So a background is taken from the theme, or has a night of its own.

The wood and the parchment are painted by web/materials.js over plain colours. The plain colour is what is judged here: it is
what a reader sees while there is no painting, and the painting is mixed from it.
"""
import json
import re
import unittest
from pathlib import Path

WEB = Path(__file__).resolve().parent.parent / "web"
#: Grounds no letters lie on, each with the reason.
NO_LETTERS = {".ground": "the sea: the map writes its own words over it, in its own colours",
              ".portrait": "a picture stands on it, on the colour of its own network"}
#: The theme's colours for letters, and the grounds a page may lay under each.
LETTERS = {"--quiet": ("--board", "--paper", "--lifted"), "--good": ("--board", "--paper", "--lifted"),
           "--half": ("--board", "--paper", "--lifted"), "--bad": ("--board", "--paper", "--lifted"),
           "--gold": ("--wood", "--plank", "--dark"), "--pale": ("--wood", "--plank")}
#: The contrast of plain text: WCAG 2, level AA.
ENOUGH = 4.5
#: The same for the outline of a picture.
SEEN = 3


class Style:
    """A stylesheet as the two themes see it: the variables of each, and the background every rule lays under its letters."""

    RULE = re.compile(r"([^{}]+)\{([^{}]*)\}")
    NIGHT = ':root[data-theme="dark"]'

    def __init__(self, text: str):
        #: A theme's variables, by theme: the night keeps the day's where it names none.
        self.themes = {"day": {}, "night": {}}
        #: What is laid under each selector by day, and what the night lays there instead.
        self.laid, self.instead = {}, {}
        #: The letters a rule writes itself; where it writes none they are the page's ink.
        self.letters = {}
        #: The selectors that lay a painting.
        self.painted = set()
        #: What is said of each selector, whatever the theme.
        self.rules = {}
        for selectors, body in self.RULE.findall(re.sub(r"/\*.*?\*/", "", text, flags=re.S)):
            said = {name: value.strip() for name, value in re.findall(r"([\w-]+)\s*:\s*([^;]+)", body)}
            ground = said.get("background-color", said.get("background", "none"))
            for selector in (" ".join(one.split()) for one in selectors.split(",")):
                self.rules.setdefault(selector, set()).update(said)
                if selector in (":root", self.NIGHT):
                    self.themes["day" if selector == ":root" else "night"].update(said)
                    continue
                night, selector = selector.startswith(self.NIGHT + " "), selector.removeprefix(self.NIGHT + " ")
                if ground != "none":
                    (self.instead if night else self.laid)[selector] = ground
                    if said.get("color", "inherit") != "inherit":
                        self.letters[selector] = said["color"]
                if "var(--art-" in said.get("background-image", ""):
                    self.painted.add(selector)
        self.themes["night"] = {**self.themes["day"], **self.themes["night"]}

    def colour(self, value: str, theme: str) -> str:
        """The colour a value comes to in a theme. One that is no `#rrggbb` in the end is an error, never a guess."""
        named = re.fullmatch(r"var\((--[\w-]+)\)", value)
        found = self.themes[theme][named.group(1)] if named else value
        assert re.fullmatch(r"#[0-9a-f]{6}", found), f"no colour this test can read: {value}"
        return found

    def unreadable(self) -> list:
        """Every background its letters cannot be read on: theme, selector, the two colours, their contrast."""
        found = []
        for theme in self.themes:
            for selector, laid in self.laid.items():
                if selector not in NO_LETTERS:
                    ground = self.instead.get(selector, laid) if theme == "night" else laid
                    found += self.faint(f"{theme}: {selector}", self.letters.get(selector, "var(--ink)"), ground, theme)
        return found

    def faint(self, where: str, letters: str, ground: str, theme: str) -> list:
        """The two colours, when one cannot be read on the other."""
        letters, ground = self.colour(letters, theme), self.colour(ground, theme)
        contrast = self.contrast(letters, ground)
        return [] if contrast >= ENOUGH else [f"{where}: {letters} on {ground}, contrast {contrast:.1f}"]

    @staticmethod
    def light(colour: str) -> float:
        """How light a colour is, 0 to 1: WCAG's relative luminance."""
        parts = [int(colour[at:at + 2], 16) / 255 for at in (1, 3, 5)]
        red, green, blue = (part / 12.92 if part <= 0.04045 else ((part + 0.055) / 1.055) ** 2.4 for part in parts)
        return 0.2126 * red + 0.7152 * green + 0.0722 * blue

    @classmethod
    def contrast(cls, one: str, other: str) -> float:
        low, high = sorted((cls.light(one), cls.light(other)))
        return (high + 0.05) / (low + 0.05)


class ReadableTest(unittest.TestCase):
    def setUp(self):
        self.style = Style((WEB / "style.css").read_text(encoding="utf-8"))

    def test_letters_are_readable_on_every_background_by_day_and_by_night(self):
        self.assertGreater(len(self.style.laid), 30, "the stylesheet was not read")
        self.assertEqual(self.style.unreadable(), [])

    def test_quiet_and_coloured_words_are_readable_wherever_they_are_laid(self):
        for theme in self.style.themes:
            for letters, grounds in LETTERS.items():
                for ground in grounds:
                    with self.subTest(theme=theme, letters=letters, ground=ground):
                        self.assertEqual(self.style.faint("", f"var({letters})", f"var({ground})", theme), [])

    def test_a_ground_without_letters_is_still_there(self):
        for selector in NO_LETTERS:
            self.assertIn(selector, self.style.laid)

    def test_under_every_painting_with_letters_lies_a_plain_colour(self):
        """Where the painting never came — an old browser, a script that failed — golden letters would lie on nothing."""
        bare = {one for one in self.style.painted if "::" not in one} - set(self.style.laid)
        self.assertGreater(len(self.style.painted), 8)
        self.assertEqual(bare, set())

    def test_the_paintings_are_mixed_from_the_colours_of_the_theme(self):
        """web/materials.js keeps the theme's colours once more, for a brush cannot read a style sheet: the two are one."""
        times = re.search(r"static TIMES = \{(.*?)\n  \};", (WEB / "materials.js").read_text(encoding="utf-8"), flags=re.S).group(1)
        rows = re.findall(r"'(:root[^']*)': \{([^}]*)\}", times)
        self.assertEqual([root for root, _ in rows], [":root", Style.NIGHT])
        for theme, (_, row) in zip(("day", "night"), rows):
            colours = dict(re.findall(r"(\w+): '(#[0-9a-f]{6})'", row))
            self.assertEqual(sorted(colours), ["board", "edge", "paper", "plank", "wood"])
            for name, colour in colours.items():
                with self.subTest(theme=theme, name=name):
                    self.assertEqual(colour, self.style.themes[theme][f"--{name}"])

    def test_a_pale_picture_of_a_device_does_not_melt_into_the_page(self):
        """The walls of the plain house are of the parchment's own colour: a roof and a door hung in the air. By day a picture has a
        rim, by night it brings the yard it was drawn for."""
        walls = json.loads((WEB / "sprites.json").read_text(encoding="utf-8"))["palette"]["w"]
        self.assertIn("filter", self.style.rules[".kind"])
        for ground in ("--board", "--paper", "--lifted", "--picked"):
            with self.subTest(ground):
                laid = self.style.colour(f"var({ground})", "day")
                self.assertLess(Style.contrast(walls, laid), SEEN, "seen by itself: the rim is not needed")
                self.assertGreaterEqual(Style.contrast(self.style.colour("var(--rim)", "day"), laid), SEEN)
        self.assertGreater(Style.contrast(self.style.instead[".kind"], self.style.colour("var(--board)", "night")), SEEN)

    def test_the_tone_of_a_word_is_a_colour_and_nothing_else(self):
        """A tone is a class of the word: `how half`. Once one was called as a box of the book is, and the word got the box's margins."""
        scripts = "".join(script.read_text(encoding="utf-8") for script in sorted(WEB.glob("*.js")))
        tones = set(re.findall(r"'(\w+)'", "".join(re.findall(r"static TONES = \{([^}]*)\}", scripts))))
        self.assertEqual(tones, {"good", "half", "bad"})
        for selector, said in self.style.rules.items():
            if tones & set(selector.split()[-1].split(".")):
                with self.subTest(selector):
                    self.assertEqual(said, {"color"})

    def test_a_light_background_the_night_forgot_is_named(self):
        """The check can go red: a background from the theme, one with a night of its own, one the night forgot, letters of a
        rule's own that are lost on its own ground."""
        style = Style("""
            :root { --ink: #2d2417; --paper: #f6edd8; --wood: #5f3f27; }
            .page { background: var(--paper); }
            .news, .picked { background: #e8d9a8; }
            .bar { background-color: var(--wood); background-image: var(--art-wood); color: #ffd34d; }
            .lost { background-color: var(--wood); color: #7a5230; }
            :root[data-theme="dark"] { --ink: #ece3cf; --paper: #1e2531; }
            :root[data-theme="dark"] .news { background: #2b3a2a; }
        """)
        self.assertEqual(style.unreadable(), ["day: .lost: #7a5230 on #5f3f27, contrast 1.4", "night: .picked: #ece3cf on #e8d9a8, contrast 1.1",
                                              "night: .lost: #7a5230 on #5f3f27, contrast 1.4"])
        self.assertEqual(style.painted, {".bar"})


if __name__ == "__main__":
    unittest.main()
