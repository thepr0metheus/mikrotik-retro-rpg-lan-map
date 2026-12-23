"""The pages around the map — names, services, hardware, containers — read and clicked as a person would."""
import copy
import unittest

from tests.pages import CABINET, LAPTOP, NODE, PHONE, PHONE_AWAY, answers
from tests.visitor import Visits

PAGES = {"index.html": "/", "names.html": "/names.html", "houses.html": "/houses.html", "specs.html": "/specs.html", "docker.html": "/docker.html"}
#: The question a page asks for itself, besides the map.
OWN = {"names.html": "names", "houses.html": "houses", "specs.html": "specs", "docker.html": "containers"}
MAP, NAMES, HOUSES, SPECS, DOCKER = (f"GET /api/{name}?lang=en" for name in ("map", "names", "houses", "specs", "containers"))


@unittest.skipUnless(NODE, "node is not installed: the pages cannot be opened")
class EveryPageTest(Visits):
    """What the five pages share."""

    def test_every_page_is_told_in_every_language(self):
        """No trouble, no key without its words, no hole nobody filled: Visits.visit() looks after it on every visit there is."""
        for page in PAGES:
            for lang in ("en", "ru"):
                with self.subTest(page=page, lang=lang):
                    self.assertGreater(len(self.visit(page, told=answers(cards=True), lang=lang).everything), 200)

    def test_the_bar_is_the_same_everywhere_and_shows_where_one_is(self):
        for page, address in PAGES.items():
            with self.subTest(page):
                ways, here = self.visit(page, ("read", ".tab"), ("get", ".tab[aria-current]", "href")).found
                self.assertEqual((ways, here), (["Network map", "DNS", "Services", "Hardware", "Docker"], [address]))

    def test_another_language_is_asked_of_the_server_too(self):
        for page in PAGES:
            with self.subTest(page):
                seen = self.visit(page, ("pick", "#tongue", "ru"), ("read", ".tab"))
                self.assertEqual(seen.found, [["Карта сети", "DNS", "Сервисы", "Железо", "Docker"]])
                self.assertIn(f"GET /api/{OWN.get(page, 'map')}?lang=ru", seen.asked)
                self.assertEqual(seen.kept["lan-map.lang"], "ru")

    def test_the_night_is_a_habit_of_the_viewer(self):
        for page in PAGES:
            with self.subTest(page):
                seen = self.visit(page, ("get", "html", "data-theme"), ("click", "#theme"), ("get", "html", "data-theme"))
                self.assertEqual((seen.found, seen.kept["lan-map.theme"]), ([["light"], ["dark"]], "dark"))

    def test_the_hour_of_the_snapshot_stands_on_every_page_its_day_too_unless_it_is_today(self):
        for page in PAGES:
            for now, says in (("2026-10-11T10:00:00Z", "snapshot 09:57 UTC"), ("2026-10-13T10:00:00Z", "snapshot 10/11, 09:57 UTC")):
                with self.subTest(page=page, now=now):
                    self.assertEqual(self.visit(page, ("read", "#when"), now=now).found, [[says]])

    def test_a_page_that_gets_no_answer_says_so(self):
        for page, name in OWN.items():
            with self.subTest(page):
                told = answers()
                told[f"GET /api/{name}?lang=en"] = {"refused": 403, "payload": {"error": "the map is not shown to this network"}}
                seen = self.visit(page, ("read", "#scene"), ("read", "#when"), told=told, trouble="the map is not shown to this network")
                self.assertEqual(seen.found, [[""], []], "the bar does not go on saying that the snapshot is being read")

    def test_a_page_with_no_pictures_to_draw_with_says_so(self):
        for page in PAGES:
            with self.subTest(page):
                told = {name: answer for name, answer in answers().items() if "/sprites.json" not in name}
                seen = self.visit(page, ("read", "#when"), told={**told, "GET /sprites.json": {"refused": 500, "payload": ""}}, trouble="the device pictures could not be read: error 500")
                self.assertEqual(seen.found, [[]])

    def test_most_is_more_than_half_and_more_than_one(self):
        """What is said once for them all: of four different days none is what "most" have, nor is one of three."""
        for values, most in ((["a", "a", "b"], "a"), (["a", "a", "b", "b"], ""), (["a", "a", "b", "c", "d"], ""), (["", "", "b"], ""), ([], "")):
            with self.subTest(values):
                names = [record(f"n{order}", ttl=value) for order, value in enumerate(values)]
                told = answers()
                told[NAMES] = {"places": [place("192.168.20.10", *names)] if names else [], "askers": [], "taken": told[MAP]["taken"], "missing": ""}
                same, = self.visit("names.html", ("read", ".same"), told=told).found
                self.assertEqual(same, [f"Most of them: TTL {most}"] if most else [])

    def test_a_page_with_its_answer_and_no_map_is_drawn_all_the_same(self):
        for page in ("names.html", "houses.html", "specs.html"):
            with self.subTest(page):
                told = answers()
                told[MAP] = {"refused": 500, "payload": {"error": "the map broke"}}
                scene, = self.visit(page, ("read", "#scene"), told=told, trouble="the map broke").found
                self.assertGreater(len(scene[0]), 100)

    def test_one_and_the_same_reason_is_not_told_twice(self):
        """With no snapshot at all neither the page's own question nor the map has an answer, and both say why."""
        why = "No snapshot yet: the router was not read."
        for page, name in OWN.items():
            if page == "docker.html":
                continue
            with self.subTest(page):
                told = answers()
                told[MAP] = {"refused": 503, "payload": {"error": why}}
                own = told[f"GET /api/{name}?lang=en"]
                own.update({key: [] for key in ("places", "askers", "known", "unknown", "devices") if key in own}, missing=why, taken="")
                seen = self.visit(page, ("read", ".speech"), ("read", "#when"), told=told)
                self.assertTrue(seen.found[0][0].startswith(why), seen.found)
                self.assertEqual(seen.found[1], [], "there is no hour of what was never taken")


def record(name: str, **about) -> dict:
    return {"name": f"{name}.lan.example", "type": "A", "ttl": "", "comment": "", "disabled": False, "pattern": False, "subdomains": False, **about}


def place(to: str, *names: dict, where: str = "device", who: str = "NAS", segment: str = "NAS") -> dict:
    return {"to": to, "where": where, "who": who, "segment": segment, "names": list(names)}


@unittest.skipUnless(NODE, "node is not installed: the pages cannot be opened")
class NamesPageTest(Visits):
    def names(self, *places: dict, askers=(), steps=(), **about) -> list:
        told = answers()
        told[NAMES] = {"places": list(places), "askers": list(askers), "taken": told[MAP]["taken"], "missing": "", **about}
        return self.visit("names.html", *steps, told=told).found

    def test_only_a_name_the_nas_opens_a_page_by_is_a_link(self):
        """Behind the rest there may be no page at all. map and vault are served by DSM in demo/, printer is not; a name switched off
        leads nowhere."""
        found = self.names(place("192.168.20.10", record("map"), record("printer"), record("vault", disabled=True)),
                           steps=[("read", ".notice"), ("get", "a.notice", "href")])
        self.assertEqual(found, [["map", "printer", "vault switched off"], ["https://map.lan.example/"]])

    def test_what_most_names_share_is_said_once_and_the_odd_one_says_its_own(self):
        names = [record(name, ttl="5m", comment=f"home CA: {name}.lan.example -> NAS") for name in ("git", "map", "photos")]
        speech, notices, same = self.names(place("192.168.20.10", *names, record("vault", ttl="1d", comment="kept by hand")),
                                           steps=[("read", ".speech"), ("read", ".notice"), ("read", ".same")])
        self.assertEqual(speech, ["The router itself knows 4 names. Add “.lan.example” to the short ones."])
        self.assertEqual(notices, ["git", "map", "photos", "vault TTL 1d · kept by hand"])
        self.assertEqual(same, ["Most of them: TTL 5m · home CA: … -> NAS"])

    def test_a_name_that_lacks_what_most_have_says_that_it_does(self):
        """Said under the board of most of them, it would be read of this one too."""
        names = [record(name, ttl="5m", comment="written by the home CA") for name in ("git", "map", "photos")]
        notices, = self.names(place("192.168.20.10", *names, record("vault")), steps=[("read", ".notice")])
        self.assertEqual(notices, ["git", "map", "photos", "vault no TTL · no note"])

    def test_a_long_note_is_seen_whole_on_a_notice_of_two(self):
        notes = {"map": "", "photos": "by the bridge", "vault": "kept by hand: the gate asks for a password first, and then for a code"}
        notices, kinds = self.names(place("192.168.20.10", *(record(name, comment=note) for name, note in notes.items())),
                                    steps=[("read", ".notice"), ("get", ".notice", "class")])
        self.assertEqual(notices, [f"{name} {note}".strip() for name, note in notes.items()])
        self.assertEqual(kinds, ["notice", "notice", "notice wide"])

    def test_a_name_of_one_word_is_not_told_to_be_ended_like_the_rest(self):
        names = [record("git"), record("map"), {**record("tower"), "name": "tower"}]
        speech, notices = self.names(place("192.168.20.10", *names), steps=[("read", ".speech"), ("read", ".notice")])
        self.assertIn("Add “.lan.example” to the short ones.", speech[0])
        self.assertEqual(notices, ["git", "map", "tower the whole name"])

    def test_names_that_lead_to_nobody_hang_apart_and_first(self):
        lost, held = self.names(place("192.168.20.10", record("map")), place("192.168.88.77", record("old-nas"), where="nobody", who="", segment="Home"),
                                steps=[("read", ".lost"), ("read", ".held")])
        self.assertTrue(lost[0].startswith("Leading to nobody ") and lost[0].endswith("Nobody 192.168.88.77 · Home old-nas"), lost)
        self.assertEqual(held, ["map NAS 192.168.20.10 · NAS"])

    def test_an_answer_outside_the_house_is_nobodys_address(self):
        found = self.names(place("shop.example.com", record("shop", type="CNAME"), where="beyond", who="", segment=""), steps=[("read", ".notice")])
        self.assertEqual(found, [["shop.lan.example CNAME CNAME record shop.example.com"]])

    def test_whoever_asks_somebody_else_for_names_stands_apart(self):
        def asker(name, servers, router):
            return {"network": f"{name}/24", "segment": name, "servers": servers, "router": router}
        ours, other, unset = asker("home", ["192.168.88.1"], True), asker("guests", ["1.1.1.1"], False), asker("iot", [], None)
        for askers, says in (([ours], "Every network asks the router for names: home"),
                             ([ours, other], "These ask the router for names: home guests DNS: 1.1.1.1 — not the router alone: whoever asks another "
                                             "server misses the names above"),
                             ([unset], "No network asks the router for names: iot DHCP hands out no DNS server here")):
            with self.subTest(says):
                self.assertEqual(self.names(place("192.168.20.10", record("map")), askers=askers, steps=[("read", ".askers")]), [[says]])

    def test_a_router_with_no_names_and_one_nobody_read_are_told_apart(self):
        self.assertEqual(self.names(steps=[("read", ".speech")]), [["The router holds no names of its own in this snapshot."]])
        self.assertEqual(self.names(steps=[("read", ".speech")], missing="The names were not read."), [["The names were not read."]])


@unittest.skipUnless(NODE, "node is not installed: the pages cannot be opened")
class HousesPageTest(Visits):
    PHONE, AWAY, MAC, NOBODY = "192.168.88.12", "192.168.216.2", "192.168.88.10", "192.168.88.250"

    def houses(self, known=(), unknown=(), steps=(), **about) -> list:
        """`known` are (who, how it is known, {address: count}), `unknown` are (address, {address: count})."""
        told = answers()
        world = told[MAP]
        # A phone at home and over the VPN: two addresses of one device.
        away = next(one for one in world["devices"] if one["key"] == PHONE_AWAY)
        next(one for one in world["devices"] if one["key"] == PHONE)["seats"] += away["seats"]
        world["devices"].remove(away)

        def visitors(many):
            return {"visitors": [{"ip": ip, "count": count} for ip, count in many.items()], "count": sum(many.values())}
        told[HOUSES] = {"known": [{"who": who, "by": by, "addresses": 1, **visitors(many)} for who, by, many in known],
                        "unknown": [{"ip": ip, **visitors(many)} for ip, many in unknown], "taken": world["taken"], "missing": "", **about}
        return self.visit("houses.html", *steps, told=told).found

    def test_an_arrow_is_as_long_as_its_share_of_the_busiest(self):
        found = self.houses([("Google", "name", {self.MAC: 1200}), ("Steam", "name", {self.MAC: 300})],
                            steps=[("read", ".speech"), ("read", ".arrow"), ("get", ".arrow", "style")])
        self.assertEqual(found[:2], [["The house is talking to 2 services, most of all to Google. The number on an arrow is its connections; beside it is who "
                                      "goes there."], ["Google 1,200", "Steam 300"]])
        self.assertEqual([style["--share"] for style in found[2]], ["1.000", "0.250"])

    def test_how_many_addresses_a_service_answers_from_is_said_when_there_are_several(self):
        told = answers()
        one = {"by": "name", "visitors": [{"ip": self.MAC, "count": 4}], "count": 4}
        told[HOUSES] = {"known": [{**one, "who": "Google", "addresses": 3}, {**one, "who": "Steam", "addresses": 1}], "unknown": [], "taken": told[MAP]["taken"],
                        "missing": ""}
        beside, = self.visit("houses.html", ("read", ".beside"), told=told).found
        self.assertEqual(beside, ["MacBook 4 3 addresses", "MacBook 4"])

    def test_a_device_with_two_addresses_is_one_visitor(self):
        found = self.houses([("Google", "name", {self.MAC: 4, self.PHONE: 3, self.AWAY: 2, self.NOBODY: 1})], steps=[("read", ".visitor")])
        self.assertEqual(found, [["Phone 5", "MacBook 4", f"{self.NOBODY} 1"]])

    def test_a_guess_is_said_to_be_one_and_a_name_the_router_gave_is_not(self):
        beside, why = self.houses([("Google", "name", {self.MAC: 3}), ("Meta", "block", {self.MAC: 2}), ("Akamai", "memory", {self.MAC: 1})],
                                  steps=[("read", ".beside"), ("get", ".beside small", "title")])
        self.assertEqual(beside, ["MacBook 3", "MacBook 2 by address range", "MacBook 1 from memory"])
        self.assertEqual(why, ["The router gave no name: whose it is, the map tells by the range the address is from.",
                               "The router named this address in the last two weeks, not now."])

    def test_the_nameless_stand_by_those_who_go_there(self):
        found = self.houses(unknown=[("203.0.113.1", {self.MAC: 2}), ("203.0.113.2", {self.MAC: 1, self.PHONE: 1})],
                            steps=[("read", ".speech"), ("read", ".panel h3"), ("read", ".panel .fact")])
        self.assertEqual(found, [["The house is talking only to those nobody could name."], ["Nameless 2"],
                                 ["MacBook 203.0.113.1 ×2 203.0.113.2 2", "Phone 203.0.113.2 1"]])

    def test_nobody_out_there_and_nothing_read_are_told_apart(self):
        self.assertEqual(self.houses(steps=[("read", ".speech")]), [["Nobody out there in this snapshot."]])
        self.assertEqual(self.houses(steps=[("read", ".speech")], missing="The walks were not read."), [["The walks were not read."]])


@unittest.skipUnless(NODE, "node is not installed: the pages cannot be opened")
class SpecsPageTest(Visits):
    """The cards of demo/, and the phone's second one: tests/pages.py."""

    def cards(self, *steps, search: str = "", **told):
        return self.visit("specs.html", *steps, told={**answers(cards=True), **told}, search=search)

    def test_the_heroes_stand_by_what_they_are_and_the_rest_wait_for_a_card(self):
        speech, heads, heroes, chips = self.cards(("read", ".speech"), ("read", "h3"), ("read", ".hero"), ("read", ".chip")).found
        self.assertEqual(speech, ["7 of 20 have a card. Click one to see all of it."])
        self.assertEqual(heads, ["Computers, servers, routers 4", "Phones and tablets 2", "No card yet 13"])
        self.assertEqual(heroes, ["Desktop 192.168.88.11 AMD Ryzen 7 7700 · 8 cores 32 GB DDR5 2 TB", "Home Assistant 192.168.20.40 Rockchip RK3566 · 4 cores 4 GB 32 GB",
                                  "MacBook 192.168.88.10 Apple M1 · 8 cores 16 GB 251 GB", "NAS 192.168.20.10 Intel Celeron J4125 · 4 cores 8 GB DDR4 2 × 8 TB + 500 GB",
                                  "Phone 192.168.88.12 192.168.216.2 6 cores 6 GB", "Tablet 192.168.88.13 Apple M1 · 8 cores 8 GB"])
        self.assertEqual(len(chips), 13)

    def test_with_no_card_written_the_page_says_so(self):
        self.assertEqual(self.visit("specs.html", ("read", ".speech")).found, [["No cards yet: nobody has written anything down."]])

    def test_a_card_tells_its_lines_and_the_day_of_the_one_that_has_another(self):
        lines, days, foot = self.cards(("click", ".hero", "NAS"), ("read", ".fact-of"), ("read", ".fact-of .day"), ("read", ".pane .quiet")).found
        self.assertEqual(lines[:4], ["Model DS920+", "System (OS) DSM", "System version 7.2 2026-10-08", "Processor Intel Celeron J4125"])
        self.assertIn("Disks 8 TB HDD 8 TB HDD 500 GB SSD NVMe", lines)
        self.assertEqual(days, ["2026-10-08"])
        self.assertIn("Most lines were written on 2026-10-01; the last change is of 2026-10-08 09:57 UTC, owner", foot)

    def test_the_foot_of_a_card_does_not_vouch_for_lines_older_than_itself(self):
        """One line put right today must not make the rest look as fresh; and a line from before lines had days says it has none."""
        def day(one):
            return {"day": one, "told": f"{one} 09:57 UTC, owner"}
        old, late, none, last = day("2026-10-01"), day("2026-10-08"), {"day": "no date", "told": ""}, "2026-10-08 09:57 UTC, owner"
        for lines, days, says in (
                ((late, late, late, late), [], f"Written {last}"),
                ((old, old, late, late), ["2026-10-01"] * 2 + ["2026-10-08"] * 2, f"Last change: {last}"),
                ((none, none, none, late), ["2026-10-08"], f"Which day most lines were written is not known; the last change is of {last}"),
                ((none, none, none, none), [], f"Which day most lines were written is not known; the last change is of {last}"),
                ((late, late, late, none), ["no date"], f"Written {last}"),
                ((late,), ["2026-10-08"], f"Last change: {last}")):
            with self.subTest(days=[one["day"] for one in lines]):
                told = answers(cards=True)
                nas = next(one for one in told[SPECS]["devices"] if one["device"] == CABINET)
                dates = dict(zip(("model", "os", "os_version", "cpu"), lines))
                nas.update(cells={**{key: "whatever it is" for key in dates}, "written": last}, dates=dates)
                seen = self.cards(("click", ".hero", "NAS"), ("read", ".fact-of .day"), ("read", ".pane .quiet"), **told)
                self.assertEqual(seen.found[0], days)
                self.assertIn(says, seen.found[1])

    def test_a_card_with_no_stamp_of_its_own_opens_and_says_that_it_has_none(self):
        """The map always writes one; a card put into the file by hand may have none, for its lines or for itself."""
        none, day = {"day": "no date", "told": ""}, {"day": "2026-10-01", "told": "2026-10-01 09:57 UTC, owner"}
        for lines, days in (((none, none), []), ((none,), ["no date"]), ((day, day, none), ["no date"])):
            with self.subTest(days=[one["day"] for one in lines]):
                told = answers(cards=True)
                nas = next(one for one in told[SPECS]["devices"] if one["device"] == CABINET)
                dates = dict(zip(("model", "os", "os_version"), lines))
                nas.update(cells={key: "whatever it is" for key in dates}, dates=dates)
                seen = self.cards(("click", ".hero", "NAS"), ("read", ".fact-of .day"), ("read", ".pane .quiet"), **told)
                self.assertEqual(seen.found[0], days)
                self.assertIn("The day of the last change is not written down", seen.found[1])

    def test_the_open_card_is_in_the_address_and_the_address_opens_a_card(self):
        """The map's details lead here so, and the link may be sent to somebody."""
        seen = self.cards(("click", ".hero", "NAS"), ("read", ".pane h2"))
        self.assertEqual((seen.found, seen.search), ([["NAS"]], f"?device={CABINET.replace(':', '%3A')}"))
        seen = self.cards(("read", ".pane h2"), ("click", ".pane .shut"), ("read", ".pane h2"), search=seen.search)
        self.assertEqual((seen.found, seen.search), ([["NAS"], []], ""))

    def test_two_cards_of_one_machine_lead_to_one_another(self):
        seen = self.cards(("click", ".hero", "Phone"), ("read", ".pane .seat"), ("click", ".pane .deeds button", "Also at 192.168.216.2"), ("read", ".pane .seat"),
                          ("read", ".pane .deeds button"))
        self.assertEqual(seen.found, [["192.168.88.12 online"], ["192.168.216.2 online"], ["Change", "Also at 192.168.88.12"]])
        self.assertEqual(seen.search, f"?device={PHONE_AWAY}")

    def test_two_of_one_name_are_one_machine_only_when_their_model_is_written(self):
        told = answers(cards=True)
        for one in told[SPECS]["devices"]:
            if one["device"] in (PHONE, PHONE_AWAY):
                del one["specs"]["model"], one["cells"]["model"]
        deeds, = self.cards(("click", ".hero", "Phone"), ("read", ".pane .deeds button"), **told).found
        self.assertEqual(deeds, ["Change"])

    def test_only_the_lines_that_changed_are_sent_and_the_card_is_read_anew(self):
        fresh = copy.deepcopy(answers(cards=True)[SPECS])
        next(one for one in fresh["devices"] if one["device"] == CABINET)["cells"]["os_version"] = "7.3"
        seen = self.cards(("click", ".hero", "NAS"), ("click", ".pane .deeds button", "Change"), ("type", '[name="os_version"]', "7.3"),
                          ("type", '[name="model"]', ""), ("type", '[name="cores"]', "4"), ("answer", SPECS, fresh), ("submit", ".pane form"),
                          ("read", ".pane .leaf"), **{"PUT /api/specs": {}})
        self.assertEqual(seen.sent, [["PUT /api/specs", {"device": CABINET, "os_version": "7.3", "model": ""}]])
        self.assertIn("Written. Model DS920+", seen.found[0][0])
        self.assertIn("System version 7.3", seen.found[0][0])

    def test_a_disk_is_sent_in_the_smallest_unit_and_one_taken_away_is_gone(self):
        """16.1 TB is 16100 GB, not 16100.000000000002."""
        seen = self.cards(("click", ".hero", "MacBook"), ("click", ".pane .deeds button", "Change"), ("click", '[data-rows="disks"] button', "+ disk"),
                          ("click", '[data-rows="disks"] .item button', "remove"), ("type", '[data-rows="disks"] .number', "16.1"),
                          ("pick", '[data-rows="disks"] .unit', "1000"), ("submit", ".pane form"), **{"PUT /api/specs": {}})
        self.assertEqual(seen.sent, [["PUT /api/specs", {"device": LAPTOP, "disks": [{"size_gb": 16100}]}]])

    def test_a_card_as_it_was_is_not_sent_and_a_refusal_is_told_in_the_form(self):
        change = (("click", ".hero", "NAS"), ("click", ".pane .deeds button", "Change"))
        seen = self.cards(*change, ("submit", ".pane form"), ("read", ".keep"))
        self.assertEqual((seen.sent, seen.found), ([], [["Save Nothing changed."]]))
        seen = self.cards(*change, ("type", '[name="os"]', "Linux"), ("submit", ".pane form"), ("read", ".keep"), ("get", '.keep button', "disabled"),
                          **{"PUT /api/specs": {"refused": 403, "payload": {"error": "not from this network"}}})
        self.assertEqual(seen.found, [["Save not from this network"], [False]])

    def test_a_half_written_card_is_shut_by_its_cross_alone(self):
        """A click beside the window, Escape, a phone's way back are slips of the hand: they must not lose what was written."""
        change = (("click", ".hero", "NAS"), ("click", ".pane .deeds button", "Change"))
        for slip, times in ((("click", "dialog"), 2), (("escape",), 2), (("back",), 1)):
            with self.subTest(slip):
                self.assertEqual(self.cards(*change, slip, ("read", ".pane h2")).found, [[]], "nothing written: any way out will do")
                seen = self.cards(*change, ("type", '[name="os"]', "Linux"), *[slip] * times, ("read", ".pane h2"), ("click", ".pane .shut"),
                                  ("read", ".pane h2"))
                self.assertEqual(seen.found, [["NAS"], []])

    def test_a_device_without_a_card_opens_with_the_form(self):
        found = self.cards(("click", ".chip", "Printer"), ("read", ".pane .leaf"), ("get", '.pane [name="name"]', "value")).found
        self.assertTrue(found[0][0].startswith("Printer 192.168.30.22 online × No card yet. Fill in whatever you know. An empty field wipes its line."), found)
        self.assertEqual(found[1], ["Printer"])

    def test_the_table_has_a_row_for_each_device_and_a_column_for_each_line(self):
        told = answers(cards=True)[SPECS]
        seen = self.cards(("click", ".lead button", "As one table"), ("read", ".sheet thead th"), ("read", ".sheet tbody tr"), ("click", ".sheet tr", "DS920+"),
                          ("read", ".pane h2"), ("click", ".pane .shut"), ("click", ".lead button", "As cards"), ("read", ".hero"))
        heads, rows, opened, heroes = seen.found
        self.assertEqual((len(heads), heads[0], heads[-1]), (len(told["fields"]) + 2, "Device", "Written"))
        self.assertEqual(len(rows), len(told["devices"]))
        self.assertTrue(any(row.startswith("NAS 192.168.20.10 DS920+ 2026-10-01 ") for row in rows), rows)
        self.assertEqual((opened, len(heroes)), (["NAS"], 6))


def container(name: str, state: str = "running", **about) -> dict:
    return {"name": name, "project": "", "service": name, "folder": "", "image": f"{name}:1", "state": state, "health": "", "started": "2026-10-09T08:00:00Z",
            "finished": "", "exit_code": 0, "restarts": 0, "network": "", "ports": [], "host_ports": [], "served": "", "proxy": None, **about}


def project(name: str, *containers: dict, **about) -> dict:
    running = sum(one["state"] == "running" for one in containers)
    state = "not-started" if not containers else "stopped" if not running else "running" if running == len(containers) else "partly"
    return {"project": name, "folder": f"/volume1/docker/{name}", "compose": "compose.yaml", "containers": list(containers), "running": running, "state": state,
            **about}


@unittest.skipUnless(NODE, "node is not installed: the pages cannot be opened")
class DockerPageTest(Visits):
    FREE = {"port": 18150, "first": 18150, "last": 18990, "step": 10, "listening": True, "missing": ""}

    def docker(self, *projects: dict, steps=(), loose=(), **about) -> list:
        told = answers()
        told[DOCKER].update({"projects": list(projects), "loose": list(loose), "free_port": self.FREE, **about})
        return self.visit("docker.html", *steps, told=told).found

    def test_what_runs_and_what_does_not_stand_on_quays_of_their_own(self):
        idle = container("old", "exited", finished="2026-10-05T10:00:00Z")
        found = self.docker(project("empty"), project("half", container("web", host_ports=[8443, 8080]), container("api", host_ports=[8080]), idle), project("asleep", idle),
                            project("whole", container("a", proxy={"name": "whole.lan.example", "port": 8000}), container("b")), loose=[container("alone")],
                            steps=[("read", ".speech"), ("read", "h3"), ("read", ".crate")])
        self.assertEqual(found[0], ["2 of 5 are running. None is unhealthy. A free port for a new one: 18150."])
        self.assertEqual(found[1], ["Running 2", "Stopped or incomplete 3"])
        self.assertEqual(found[2], ["whole whole.lan.example 2 of 2", "alone no door outside · no compose", "half ports 8080, 8443 2 of 3",
                                    "asleep stopped October 5", "empty no containers"])

    def test_a_port_dsm_leads_a_name_to_is_told_by_that_name(self):
        """Only when it leads to the NAS itself: the same number on another machine is somebody else's door."""
        for nas, says in ((True, "app app.lan.example"), (False, "app port 8080")):
            with self.subTest(nas=nas):
                found = self.docker(project("app", container("web", ports=["8080:80"], host_ports=[8080])),
                                    proxied=[{"port": 8080, "name": "app.lan.example", "host": "192.168.30.5", "nas": nas}], steps=[("read", ".crate")])
                self.assertEqual(found, [[says]])

    def test_the_sick_stand_first_and_are_counted(self):
        """A stopped one is not sick: what Docker last thought of its health is long past."""
        stopped = container("c", "exited", health="unhealthy", finished="2026-10-05T10:00:00Z")
        found = self.docker(project("well", container("a", health="healthy")), project("ill", container("b", health="unhealthy")), project("asleep", stopped),
                            steps=[("read", ".speech"), ("read", ".crate")])
        self.assertIn("2 of 3 are running. Unhealthy: 1.", found[0][0])
        self.assertEqual(found[1], ["ill no door outside unhealthy", "well no door outside", "asleep stopped October 5"])

    def test_what_the_map_says_to_agents_is_told_here_without_their_marks(self):
        """In /llms.txt a command stands between backticks; on a page they are dirt."""
        speech, = self.docker(missing="containers.none", taken="", host={}, steps=[("read", ".speech")])
        self.assertNotIn("`", speech[0])
        self.assertIn("It is the service containers in the map's compose project.", speech[0])

    def test_a_stale_snapshot_is_said_to_be_one_before_anything_else(self):
        speech, = self.docker(project("a", container("a")), stale=True, steps=[("read", ".speech")])
        self.assertTrue(speech[0].startswith("The snapshot is stale: the watcher is not running. 1 of 1 are running."), speech)

    def test_no_snapshot_is_told_by_its_reason_and_no_numbers(self):
        for missing, says in (("containers.none", "No snapshot yet"), ("containers.unreadable", "The snapshot does not read")):
            with self.subTest(missing):
                speech, crates = self.docker(missing=missing, taken="", host={}, steps=[("read", ".speech"), ("read", ".crate")])
                self.assertTrue(speech[0].startswith(says), speech)
                self.assertNotIn(" of ", speech[0].split(".")[0])
                self.assertEqual(crates, [])

    def test_a_free_port_is_named_as_free_only_when_the_host_was_asked(self):
        for free, says in (({"port": 18160}, "A free port for a new one: 18160."),
                           ({"port": 18160, "listening": False, "missing": "free-port.no-tables"},
                            "Port 18160 may be free for a new one: no container has it, but whether anything else on the NAS does, the map does not know."),
                           ({"port": None, "missing": "free-port.none-left"}, "No port from 18150 to 18990 in steps of 10 is free: all are taken."),
                           ({"port": None, "missing": "free-port.old-snapshot"}, "Take a fresh one: POST /api/refresh.")):
            with self.subTest(says):
                self.assertIn(says, self.docker(project("a", container("a")), free_port={**self.FREE, **free}, steps=[("read", ".speech")])[0][0])

    def test_a_project_opens_with_its_containers_the_running_ones_first(self):
        whole = project("shop", container("cron", "exited", finished="2025-12-28T10:00:00Z", exit_code=1), container("draft", "created", started=""),
                        container("web", health="healthy", network="host", proxy={"name": "shop.lan.example", "port": 8000}, image="shop@sha256:0123456789abcdef"))
        head, deeds, rows = self.docker(whole, steps=[("click", ".crate", "shop"), ("read", ".pane .who"), ("get", ".pane .deeds a", "href"),
                                                      ("read", ".pane .part .fact")])
        self.assertEqual(head, ["shop 1 of 3 · shop.lan.example /volume1/docker/shop/compose.yaml"])
        self.assertEqual(deeds, ["https://shop.lan.example/"])
        self.assertEqual(rows, ["web shop 01234567 host network · shop.lan.example running since October 9 healthy",
                                "cron cron:1 stopped December 28, 2025 exit code 1", "draft draft:1 created, not started"])

    def test_the_same_list_as_text_is_offered_in_the_language_of_the_page(self):
        for lang, address in (("en", "/containers.md"), ("ru", "/containers.md?lang=ru")):
            with self.subTest(lang):
                self.assertEqual(self.visit("docker.html", ("get", ".foot a", "href"), lang=lang).found, [[address]])


if __name__ == "__main__":
    unittest.main()
