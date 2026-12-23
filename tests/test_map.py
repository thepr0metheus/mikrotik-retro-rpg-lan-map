import re
import unittest
from itertools import combinations, product

from tests.pages import NAS, NODE, answers, check

#: Where the pages ask for the map.
MAP = "GET /api/map?lang=en"
#: Doors as a board lists them. The second line is the longest a board may have: 60 letters.
DOORS = "tcp 443\nudp 19134 — a game server of the children, the third of them"


def apart(one: dict, other: dict) -> bool:
    """Two rectangles do not lie one on another. Side by side is apart, and so are two units over the edge: a thing is drawn on
    whole pixels of two units, so each of the two may stand a unit off the place it found."""
    return (one["x"] + one["width"] <= other["x"] + 2 or other["x"] + other["width"] <= one["x"] + 2
            or one["y"] + one["height"] <= other["y"] + 2 or other["y"] + other["height"] <= one["y"] + 2)


def roomy() -> dict:
    """The map lives on the NAS, whose castle was moved up over the router's square, and the tall one next to it aside."""
    world = answers(NAS)
    world[MAP]["layout"].update(field=[1900, 1000], places={"router": [754, 500], "vlan20_nas": [754, 126], "bridge_main": [200, 300]})
    return world


def crowded() -> dict:
    """The made-up network on the smallest island there is."""
    world = answers()
    world[MAP]["layout"]["field"] = [700, 500]
    return world


def moved() -> dict:
    """A layout saved before the stands were stands: places kept from the corner of the sign that stood there."""
    world = answers(NAS)
    world[MAP]["layout"]["places"] = {"router": [500.0, 400.0], "docker": [-86.0, 5.8], "notices": [-40.0, -300.0]}
    return world


def wordy() -> dict:
    """Networks with names longer than their castles are wide: the boards with them stick out, and one of them where DSM's stand would go."""
    world = answers()
    for segment in world[MAP]["segments"]:
        segment["title"] += " of the house"
    return world


def unread() -> dict:
    """Every road of the guests is one the map could not read."""
    world = answers()
    guests = next(one["key"] for one in world[MAP]["segments"] if one["title"] == "Guests")
    for road in world[MAP]["roads"]:
        if guests in (road["source"], road["target"]):
            road["width"] = "puzzle"
    return world


def silent() -> dict:
    """No word from the container watcher, none from DSM's gate, and nobody on the roads."""
    world = answers()
    world[MAP]["docker"] = {"missing": "containers.none"}
    world[MAP]["gate"] = {"missing": "gate.no-snapshot", "doors": [], "firewall": {}}
    world[MAP]["traffic"], world[MAP]["signpost"] = None, []
    return world


@unittest.skipUnless(NODE, "node is not installed: the page cannot be drawn")
class DrawnMapTest(unittest.TestCase):
    """The page's own scripts draw the made-up network in demo/ as the real server tells it."""

    @classmethod
    def setUpClass(cls):
        cls.worlds = {"plain": answers(), "home": answers(NAS), "roomy": roomy(), "crowded": crowded(), "moved": moved(),
                      "wordy": wordy(), "unread": unread(), "silent": silent()}
        cls.found = check("map_check.js", {"worlds": cls.worlds, "asks": ["plain"], "doors": DOORS})

    def painted(self, world: str, kind: str) -> list:
        return [one["given"] for one in self.found[world]["painted"] if one["kind"] == kind]

    def test_the_page_draws_every_world_and_says_only_words_it_has(self):
        for name, found in self.found.items():
            with self.subTest(name):
                self.assertEqual((found["trouble"], found["unsaid"]), ("", []))
                self.assertEqual(len(found["castles"]), 6)
                self.assertGreaterEqual(len(self.painted(name, "Keep")), 6)

    def test_what_nobody_moved_stands_on_nothing(self):
        """Castles off one another, off the square and on the grass; stands off the castles and their names, the roads and one another."""
        for name in ("plain", "home", "roomy", "wordy", "unread", "silent"):
            found = self.found[name]
            castles = {one["key"]: one["area"] for one in found["castles"]}
            stands = {key: one for key, one in found["stands"].items()}
            ground = {**{f"castle {key}": box for key, box in castles.items()}, **{f"stand {key}": box for key, box in stands.items()},
                      "square": found["square"]}
            for (one, first), (other, second) in combinations(ground.items(), 2):
                with self.subTest(world=name, one=one, other=other):
                    self.assertTrue(apart(first, second), (first, second))
            for castle, (key, box) in product(found["castles"], stands.items()):
                with self.subTest(world=name, stand=key, name=castle["key"]):
                    self.assertTrue(apart(box, castle["plate"]), (box, castle["plate"]))
            for road in found["roads"]:
                for piece in road["ground"]:
                    for key, box in stands.items():
                        with self.subTest(world=name, stand=key, road=road["key"]):
                            self.assertTrue(apart(box, piece), (box, piece))

    def test_a_castle_with_no_room_left_is_still_ashore(self):
        """On an island too small for them two castles may meet, but none stands in the sea."""
        field, castles = self.found["crowded"]["field"], self.found["crowded"]["castles"]
        self.assertFalse(all(apart(one["area"], other["area"]) for one, other in combinations(castles, 2)))
        for one in castles:
            with self.subTest(one["key"]):
                area = one["area"]
                self.assertGreaterEqual(min(area["x"], area["y"]), 38)
                self.assertLessEqual(area["x"] + area["width"], field["width"] - 38)

    def test_a_saved_place_holds_whatever_stands_there(self):
        """The layout of a map drawn before the stands: each stands by the corner that was saved, even on a road."""
        found = self.found["moved"]
        nas = next(one for one in found["castles"] if one["key"] == "vlan20_nas")
        docker = found["stands"]["docker"]["foot"]
        self.assertEqual((docker["x"], docker["y"]), (round((nas["box"]["x"] - 86 + 67) / 2),
                                                      round((nas["box"]["y"] + nas["box"]["height"] + 5.8 + 135) / 2)))
        self.assertEqual((found["square"]["x"] + found["square"]["width"] / 2, found["square"]["y"] + found["square"]["height"] / 2),
                         (500, 400))
        names = found["stands"]["notices"]["foot"]
        corner = (found["square"]["x"] + found["square"]["width"], found["square"]["y"] + found["square"]["height"])
        self.assertEqual((names["x"], names["y"]), (round((corner[0] - 40 - 2) / 2), round((corner[1] - 300 + 106) / 2)))

    def test_the_docker_stand_and_dsms_keep_by_the_house_the_map_lives_in(self):
        """Docker's below its lower left corner, DSM's to the right of it. With no house of its own they go by the square."""
        found = self.found["roomy"]
        nas = next(one for one in found["castles"] if one["key"] == "vlan20_nas")["area"]
        docker, gate = found["stands"]["docker"], found["stands"]["gate"]
        self.assertTrue(0 <= docker["y"] - nas["y"] - nas["height"] < 60 and docker["x"] < nas["x"], (docker, nas))
        self.assertTrue(0 <= gate["x"] - nas["x"] - nas["width"] < 60 and gate["y"] < nas["y"] + nas["height"], (gate, nas))

    def test_the_gate_is_where_the_road_comes_in(self):
        for name in ("plain", "roomy", "moved"):
            found = self.found[name]
            self.assertGreater(len({castle["gate"]["side"] for castle in found["castles"]}), 1)
            roads = {road["key"]: road for road in found["roads"]}
            for castle in found["castles"]:
                with self.subTest(world=name, castle=castle["key"]):
                    start, box, gate = roads[castle["key"]]["points"][0], castle["box"], castle["gate"]
                    where = {"left": (box["x"], gate["at"]), "right": (box["x"] + box["width"], gate["at"]),
                             "top": (gate["at"], box["y"]), "foot": (gate["at"], box["y"] + box["height"])}
                    self.assertEqual((start["x"], start["y"]), where[gate["side"]])

    def test_no_cart_rides_through_the_guardian_or_under_the_routers_name(self):
        """His fists reach 23 pixels to each side, his head 47 above his feet; the name hangs below them."""
        for name in ("plain", "roomy", "moved"):
            found = self.found[name]
            box = found["guardian"]
            feet = box["y"] + box["feet"]
            for way in found["ways"]:
                for step in way["steps"]:
                    x, y = step["x"] / 2, step["y"] / 2
                    if abs(x - box["x"]) < 26 and feet - 47 < y < box["y"] + box["label"] + 13:
                        self.fail(f"{name}: from {way['from']} to {way['to']} a cart rides through ({x}, {y})")

    def test_a_way_across_the_square_joins_the_two_roads(self):
        found = self.found["plain"]
        gates = {road["key"]: road["points"][0] for road in found["roads"]}
        self.assertEqual(len(found["ways"]), len(gates) * (len(gates) - 1))
        for way in found["ways"]:
            with self.subTest(way=(way["from"], way["to"])):
                for step, gate in ((way["steps"][0], gates[way["from"]]), (way["steps"][-1], gates[way["to"]])):
                    self.assertLess(abs(step["x"] - gate["x"]) + abs(step["y"] - gate["y"]), 2)

    def test_a_road_nobody_could_read_is_not_cobbled(self):
        """Cobbles say the map knows what may pass. The guests' road is one it does not."""
        self.assertEqual(len(self.painted("plain", "Road")), len(self.found["plain"]["roads"]))
        self.assertEqual(len(self.painted("unread", "Road")), len(self.found["unread"]["roads"]) - 1)

    def test_a_flag_goes_up_where_nothing_is_known(self):
        state = {kind: self.painted("silent", kind)[0][1] for kind in ("DockerStand", "GateStand")}
        self.assertEqual([one["flag"] for one in state.values()], [True, True])
        self.assertEqual(state["GateStand"]["icons"], ["unknown"])
        self.assertIn("?", self.found["silent"]["stands"]["docker"]["text"])
        self.assertFalse(self.painted("plain", "DockerStand")[0][1]["flag"])

    def test_a_cart_carries_its_riders_picture_or_a_crate(self):
        """The map knows every rider of the made-up network; one it does not know rides as a crate, never as an empty cart."""
        carts = self.painted("plain", "Cart")
        self.assertTrue(carts)
        self.assertTrue(all(load and load["rows"] for _, load in carts))
        self.assertEqual(self.found["silent"]["carts"], [])

    def test_no_line_of_a_board_sticks_out_over_its_edge(self):
        """Fonts differ in how wide their letters are, so each line is told what place to take: that of its letters, as the board counts them."""
        boards = self.found["plain"]["boards"]
        self.assertGreater(len(boards), 10)
        self.assertEqual(max(line["letters"] for line in boards[-1]["lines"]), 60)
        for board in boards:
            with self.subTest(board["words"]):
                self.assertTrue(board["lines"])
                for line in board["lines"]:
                    self.assertGreaterEqual(line["from"] - board["from"], 10.9)
                    self.assertGreaterEqual(board["to"] - line["to"], 10.9)
                    self.assertAlmostEqual((line["to"] - line["from"]) / line["letters"], 8.6)
                    self.assertEqual(line["how"], "spacingAndGlyphs", "letters moved together and not narrowed would lie on one another")

    def test_a_saved_picture_shows_no_layer_that_is_switched_off(self):
        """Whoever hides the houses to show the picture to somebody would send all their names with it."""
        pictures = self.found["plain"]["pictures"]
        whole = pictures["whole"]
        self.assertEqual(set(whole), {"roads", "devices", "notes", "carts"})
        self.assertTrue(all(whole.values()), whole)
        for layer in whole:
            with self.subTest(layer):
                self.assertEqual(pictures[layer], {**whole, layer: 0})

    def test_the_nearer_cart_is_drawn_over_the_farther_and_the_held_one_never_leaves(self):
        queue = self.found["plain"]["queue"]
        self.assertEqual((queue["rows"], queue["drawn"], queue["left"]), ([10, 20, 30, 40], [10, 20, 30, 40], 0))

    def test_carts_turn_the_way_they_ride_and_the_guardian_watches(self):
        roll = self.found["plain"]["roll"]
        views = {}
        for one in roll["seen"]:
            key, view = one.rsplit(" ", 1)
            views.setdefault(key, set()).add(view)
        self.assertTrue(any(len(seen) > 1 for seen in views.values()), views)
        x, y = map(float, re.match(r"translate\((\S+) (\S+)\)", roll["eye"]).groups())
        self.assertGreater(abs(x) + abs(y), 0)
        self.assertLessEqual((abs(x), abs(y)), (roll["gaze"]["x"], roll["gaze"]["y"]))


if __name__ == "__main__":
    unittest.main()
