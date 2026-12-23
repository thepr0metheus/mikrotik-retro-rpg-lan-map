import copy
import re
import unittest
from pathlib import Path

from tests.pages import IPAD, LAPTOP, NODE, PHONE, PHONE_AWAY, answers, check

STYLE = Path(__file__).resolve().parent.parent / "web" / "style.css"

#: Where the page asks for the map.
MAP = "GET /api/map?lang=en"
#: The networks of the made-up home. Whoever looks lives in the guests'.
HOME, GUESTS, NAS, IOT, VPN, BEYOND = "bridge_main", "vlan10_guests", "vlan20_nas", "vlan30_iot", "back-to-home-vpn", "ether1"
INTERNET = "internet"
#: The machine that stands in three of them.
UPS = "02:00:00:00:01:0A"
SHUT, OPEN = {"state": "shut"}, {"state": "open"}
#: Every network open, for a look at one of them alone.
CLEAR = {GUESTS: {"state": "home"}, **{key: OPEN for key in (HOME, NAS, IOT, VPN, BEYOND, INTERNET)}}
#: A name there is no room for: the caption is cut, and is as long as a caption can be.
LONG = "A name with no room for it"
#: Enough machines at home for a second column of houses.
MANY = 11


def told() -> dict:
    """The made-up home with more machines in it, all of those with long names, and with one machine in several networks."""
    world = answers()
    devices = world[MAP]["devices"]
    at_home = [one for one in devices if one["homes"] == [HOME]]
    more = [{**copy.deepcopy(at_home[0]), "key": f"02:00:00:00:77:{order:02}"} for order in range(MANY - len(at_home))]
    for one in at_home + more:
        one["name"] = LONG
    devices += more
    next(one for one in devices if one["key"] == UPS)["homes"] = [NAS, IOT, VPN]
    return world


def only(world: dict, network: str, *orders: int, ports: tuple = ()) -> dict:
    """The verdict that some machines of a network alone may be reached: they are told by their number in the yard."""
    there = [one for one in world[MAP]["devices"] if network in one["homes"]]
    return {"state": "hosts", "hosts": [{"device": there[order]["key"], "name": there[order]["name"], "ip": "192.168.0.1", "ports": list(ports)}
                                        for order in orders]}


@unittest.skipUnless(NODE, "node is not installed: the page cannot be drawn")
class CloudsTest(unittest.TestCase):
    """The page's own scripts draw the clouds over the made-up home, looked at through the eyes of its guests."""

    #: Which machines at home are open, in turn: the first of a column, the last, two neighbours, every other one, all but one.
    PATTERNS = ((0,), (5,), (7, 8), (0, 2, 4, 6, 8, 10), (1, 3, 5, 7, 9), tuple(order for order in range(MANY) if order != 3))
    #: Every network has clouds of its own, and they come of its key: these numbers stand for the keys of other homes. The last
    #: are clouds that once lay on the open house beside them, two pixels of it.
    OTHERS = (*zip(range(1, 9973, 831), PATTERNS * 2), (2412, PATTERNS[2]))
    #: Where the home stands, in turn. A place is kept to a tenth, and a picture stands on a whole pixel, two units of the map:
    #: so the clouds are up to a unit aside of the houses.
    PLACES = ((310, 330), (310.5, 331), (310.9, 330.9), (311.5, 330.5))

    @classmethod
    def setUpClass(cls):
        world = told()
        guests = {"watching": GUESTS}
        every = {**CLEAR, HOME: only(world, HOME, 1, ports=("tcp 8009",)), NAS: {"state": "ports", "ports": ["tcp 443", "tcp 5000"]},
                 IOT: {"state": "some", "members": ["Old iPad"]}, BEYOND: SHUT, INTERNET: {"state": "ports", "ports": ["udp 53"]}}
        looks = {
            "nobody": {},
            "guests": {**guests, "hover": [f'[data-device="{UPS}"]']},
            "guests again": guests,
            "every verdict": {**guests, "verdicts": every, "hover": [f'[data-move="{HOME}"]', f'[data-device="{PHONE}"]']},
            "home moved": {**guests, "verdicts": every, "places": {HOME: [310, 330]}},
            "nobody again": {},
            "guests anew": guests,
            "a search": {**guests, "asked": "phone"},
            "a pin": {**guests, "pinned": [PHONE, IPAD]},
            "no houses": {**guests, "asked": "phone", "pinned": [LAPTOP], "layers": {"devices": False}},
            "no verdict": {**guests, "verdicts": {key: OPEN for key in CLEAR if key not in (HOME, INTERNET)}},
            "a verdict unknown": {**guests, "verdicts": {**CLEAR, HOME: {"state": "half"}}},
            "folded": {**guests, "verdicts": {**CLEAR, HOME: every[HOME]}, "folded": [HOME]},
            "nobody at home": {**guests, "verdicts": {**CLEAR, HOME: every[HOME]}, "empty": [HOME], "pinned": [PHONE]},
            "all at home open": {**guests, "verdicts": {**CLEAR, HOME: only(world, HOME, *range(MANY))}},
        }
        for turn, (seed, orders) in enumerate(cls.OTHERS):
            other = {**guests, "seed": seed, "places": {HOME: cls.PLACES[turn % len(cls.PLACES)]}}
            looks[f"seed {seed}, some"] = {**other, "verdicts": {**CLEAR, HOME: only(world, HOME, *orders)}}
            looks[f"seed {seed}, none"] = {**other, "verdicts": {**{key: SHUT for key in CLEAR}, GUESTS: {"state": "home"}}}
        cls.asked = looks
        found = check("clouds_check.js", {"told": world, "looks": looks})
        cls.looks, cls.fronts, cls.unsaid = found["looks"], found["fronts"], found["unsaid"]

    def clouds(self, look: str, what: str) -> dict:
        return {one["key"]: one[what] for one in self.looks[look]["clouds"]}

    def gathered(self, look: str) -> list:
        """The networks over which clouds have just gathered, in the order of their turns."""
        return [one["key"] for one in sorted(self.looks[look]["clouds"], key=lambda one: one["turn"] or 0) if one["turn"] is not None]

    def test_every_look_is_drawn_and_says_only_words_the_page_has(self):
        self.assertEqual(({name: one["trouble"] for name, one in self.looks.items() if one["trouble"]}, self.unsaid), ({}, []))

    def test_with_nobody_looking_there_is_not_a_cloud(self):
        for look in ("nobody", "nobody again"):
            self.assertEqual((self.looks[look]["clouds"], self.looks[look]["boards"], self.looks[look]["locks"]), ([], [], []))

    def test_the_page_lays_clouds_by_what_it_works_out_itself(self):
        """The guests reach one machine of the NAS network, and the internet."""
        self.assertEqual(self.clouds("guests", "state"), {HOME: "shut", BEYOND: "shut", VPN: "shut", IOT: "shut", NAS: "hosts"})

    def test_each_verdict_has_clouds_of_its_own(self):
        """The machines at home stand in two columns of six and five, and the second is open: that leaves three clouds."""
        self.assertEqual(self.clouds("every verdict", "pictures"), {
            HOME: ["Heap", "Heap", "Heap", "Rampart"], NAS: ["Mist"], IOT: ["Mist"], BEYOND: ["Heap", "Rampart"], INTERNET: ["Mist"]})

    def test_the_boards_over_the_clouds_say_which_network_it_is_and_what_is_open_there(self):
        boards = self.looks["every verdict"]["boards"]
        for words in ("Home · 192.168.88.x", "tcp 8009", "NAS · 192.168.20.x", "tcp 443, tcp 5000", "IoT · 192.168.30.x", "Old iPad",
                      "beyond the gateway · 192.168.1.x", "udp 53", "the internet"):
            with self.subTest(words):
                self.assertEqual(sum(words in board for board in boards), 1, boards)
        self.assertEqual(len(boards), 9)

    def test_a_padlock_hangs_on_the_name_of_a_shut_network_and_of_no_other(self):
        for look in ("guests", "every verdict"):
            found = self.looks[look]
            shut = [found["plates"][one["key"]] for one in found["clouds"] if one["state"] == "shut"]
            self.assertEqual(len(found["locks"]), len(shut))
            for plate, lock in zip(shut, found["locks"]):
                with self.subTest(look=look, plate=plate):
                    self.assertAlmostEqual(lock["x"] + lock["width"] / 2, plate["x"] + plate["width"] / 2, delta=2)
                    self.assertTrue(-6 < lock["y"] - plate["y"] - plate["height"] < 0, "by its shackle, on the lower edge")

    def test_what_nobody_knows_of_is_shut_and_never_open(self):
        for look, networks in (("no verdict", {HOME, INTERNET}), ("a verdict unknown", {HOME})):
            with self.subTest(look):
                self.assertEqual(self.clouds(look, "state"), {key: "shut" for key in networks})
                self.assertEqual(len(self.looks[look]["locks"]), 1)

    def test_the_pier_has_its_padlock_on_the_cloud_and_keeps_its_words(self):
        """It has no board for one to hang on."""
        self.assertEqual(self.clouds("no verdict", "pictures")[INTERNET], ["Heap", "Padlock"])
        self.assertTrue(any("the internet" in board for board in self.looks["no verdict"]["boards"]))

    def test_a_yard_with_no_houses_to_tell_apart_is_all_in_clouds(self):
        """Something in it may be reached: so there is no padlock, and the board says what."""
        for look in ("folded", "nobody at home"):
            with self.subTest(look):
                self.assertEqual((self.clouds(look, "pictures"), self.clouds(look, "state")), ({HOME: ["Heap", "Rampart"]}, {HOME: "hosts"}))
                self.assertEqual(self.looks[look]["locks"], [])
                self.assertTrue(any("tcp 8009" in board for board in self.looks[look]["boards"]))

    def test_where_everyone_at_home_may_be_reached_there_is_still_a_mist(self):
        """It is not the whole network that is open."""
        self.assertEqual(self.clouds("all at home open", "pictures"), {HOME: ["Mist"]})

    def test_clouds_hide_every_house_and_every_name_of_a_shut_network_wherever_they_drift_to(self):
        """And round the house of a machine that stands in other networks too, the frames that say in which."""
        looks = [name for name in self.looks if name.endswith("none")] + ["guests"]
        for look in looks:
            found = self.looks[look]
            shut = [one["key"] for one in found["clouds"] if one["state"] == "shut" and one["key"] != INTERNET]
            self.assertGreaterEqual(len(shut), 4)
            for network in shut:
                for house in found["houses"][network]:
                    self.assertEqual(len(house["frames"]), 2 if house["key"] == UPS else 0)
                    for what, (always, _, pixels) in (("picture", house["picture"]), ("name", house["name"]), *(("frame", one) for one in house["frames"])):
                        with self.subTest(look=look, network=network, house=house["key"], what=what):
                            self.assertEqual(always, pixels)

    def test_small_clouds_hide_the_machines_that_are_shut_and_keep_off_those_that_are_open(self):
        for look in [name for name in self.looks if name.endswith("some")] + ["every verdict"]:
            open_ones = {host["device"] for host in self.asked[look]["verdicts"][HOME]["hosts"]}
            houses = self.looks[look]["houses"][HOME]
            self.assertEqual(len(houses), MANY)
            for house in houses:
                for what in ("picture", "name"):
                    with self.subTest(look=look, house=house["key"], what=what):
                        always, ever, pixels = house[what]
                        self.assertEqual(*((ever, 0) if house["key"] in open_ones else (always, pixels)))

    def test_a_mist_hides_no_name(self):
        for look, networks in (("every verdict", (NAS, IOT)), ("all at home open", (HOME,))):
            for house in (house for network in networks for house in self.looks[look]["houses"][network]):
                with self.subTest(look=look, house=house["key"]):
                    self.assertEqual(house["name"][1], 0)
                    self.assertLess(house["picture"][1], house["picture"][2] / 4, "and of a picture only the edge")

    def test_the_castle_itself_stays_in_sight(self):
        """The clouds puff over the walls, but of each wall at least a third is left wherever they drift to."""
        for name, look in self.looks.items():
            for network, walls in look["walls"].items():
                for wall, hidden in walls.items():
                    with self.subTest(look=name, network=network, wall=wall):
                        self.assertLess(hidden, 0.7)

    def test_no_cloud_lies_behind_the_words_beside_the_pier(self):
        """They are white, and so are the clouds."""
        self.assertEqual({name: look["lost"] for name, look in self.looks.items() if look["lost"]}, {})

    def test_whoever_is_pinned_or_searched_for_stands_over_the_clouds_in_their_own_place(self):
        """A click goes through to the house under it: aside of its place it would open somebody else. A guest's own machine is in sight as it is."""
        for look, over in (("a search", {PHONE, PHONE_AWAY}), ("a pin", {PHONE}), ("guests", set())):
            with self.subTest(look):
                aloft = self.looks[look]["aloft"]
                self.assertEqual((len(aloft), {house["key"] for house in aloft}), (len(over), over))
                self.assertEqual([house["at"] for house in aloft], [house["own"] for house in aloft])

    def test_who_is_not_on_the_map_is_not_over_the_clouds_either(self):
        """The one is away from home, and in the other look the houses are switched off."""
        self.assertEqual((self.looks["nobody at home"]["aloft"], self.looks["no houses"]["aloft"]), ([], []))

    def test_clouds_gather_when_they_come_and_lie_still_when_the_map_is_drawn_again(self):
        self.assertEqual([one["turn"] for one in self.looks["guests"]["clouds"]], list(range(5)))
        self.assertEqual(self.gathered("guests again"), [])
        self.assertEqual(self.gathered("every verdict"), [HOME, IOT, NAS, INTERNET], "over what was shut and is shut they stay")
        self.assertEqual(self.gathered("home moved"), [])
        self.assertEqual(set(self.gathered("guests anew")), set(self.gathered("guests")))

    def test_clouds_drift_by_the_pages_own_clock(self):
        """Drawn again, they are new elements of the page: by a clock of their own they would jump back to where they began."""
        for name, look in self.looks.items():
            self.assertAlmostEqual(-look["since"], look["clock"], places=2, msg=name)

    def test_clouds_are_laid_from_the_top_of_the_map_down(self):
        """What is nearer to us lies over what is farther."""
        for look in ("guests", "guests anew"):
            levels = [self.looks[look]["plates"][one["key"]]["y"] for one in self.looks[look]["clouds"]]
            self.assertEqual(levels, sorted(levels))

    def test_a_click_goes_through_the_clouds_and_the_boards_over_them(self):
        """To the network under them: that is how the eyes are turned to it."""
        self.assertEqual({look["catching"] for look in self.looks.values()}, {0})

    def test_clouds_are_not_painted_anew_when_the_castle_under_them_is_moved(self):
        """That is done many times a second, and a heap is the dearest picture of all."""
        self.assertEqual(self.looks["guests again"]["painted"], [])
        self.assertIn("Heap", self.looks["every verdict"]["painted"])
        painted = self.looks["home moved"]["painted"]
        self.assertIn("Keep", painted)
        self.assertFalse({"Heap", "Mist"} & set(painted), painted)

    def test_the_front_wall_and_the_gate_over_the_clouds_are_the_castles_own(self):
        """With a gate on any side, and with none."""
        self.assertEqual(len(self.fronts), 5)
        for front in self.fronts:
            with self.subTest(front["side"]):
                self.assertEqual((front["other"], front["shadows"]), (0, 0), "a shadow laid twice would be twice as dark")
                self.assertGreater(front["pixels"], 2000)
                painted, pixels = front["way"]
                self.assertEqual((painted, pixels > 0), (pixels, front["side"] in ("left", "right")), "a side gate is not to be buried")

    def test_clouds_lie_over_the_houses_and_under_the_carts_and_the_boards(self):
        """A cart comes out of a gate in the front wall, and that wall is drawn over the clouds once more."""
        for name, look in self.looks.items():
            self.assertEqual(look["layers"], ["island", "roads", "castles", "devices", "clouds", "carts", "notes", "boards"], name)

    def test_clouds_part_while_the_pointer_is_on_the_castle_or_on_a_house_in_it(self):
        self.assertEqual(self.looks["every verdict"]["parted"], [[[HOME], []], [[HOME], []]])

    def test_clouds_part_over_every_network_a_machine_stands_in(self):
        """All its houses light up when one of them is pointed at."""
        [[over, after]] = self.looks["guests"]["parted"]
        self.assertEqual((sorted(over), after), (sorted((NAS, IOT, VPN)), []))

    def test_the_style_sheet_keeps_its_part(self):
        """Parted clouds are seen through. New ones do not come out of nothing, for a browser may hold them there. For whoever asked they lie still."""
        style = STYLE.read_text(encoding="utf-8")
        for rule, least, most in ((r"\.cloud\.parted \{ opacity: ([\d.]+)", 0, 0.3), (r"@keyframes gather \{ from \{ opacity: ([\d.]+)", 0.3, 1)):
            with self.subTest(rule):
                self.assertTrue(least <= float(re.search(rule, style)[1]) <= most)
        self.assertRegex(style, r"@media \(prefers-reduced-motion: reduce\) \{ \.drift, \.cloud\.fresh \{ animation: none; \} \}")


if __name__ == "__main__":
    unittest.main()
