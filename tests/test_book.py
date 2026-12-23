"""The map's own page: the bar over it and the book beside it, read and clicked as a person would. The map itself is in test_map.py."""
import copy
import json
import unittest

from tests.binary import BASE
from tests.pages import CABINET, IPAD, LAPTOP, NODE, PHONE, answers
from tests.visitor import Visits

MAP, IN_RUSSIAN = "GET /api/map?lang=en", "GET /api/map?lang=ru"
#: The snapshot of a day before, as the shelf offers it and as the page asks for it.
YESTERDAY, THEN = {"name": "1", "taken": "2026-10-10T20:03:00+00:00"}, f"{MAP}&at=1"
KNOCK = "POST /api/ports"
#: What a knock finds when nothing opens.
SHUT = {"ip": "", "from": "192.168.20.10", "open": [], "knocked": 3, "took": 0.1}
#: The snapshot before the made-up network's own, a day and a half earlier.
BEFORE = "2026-10-09T20:03:00+00:00"


def device(world: dict, key: str) -> dict:
    return next(one for one in world[MAP]["devices"] if one["key"] == key)


def words(lang: str) -> dict:
    return json.loads((BASE / "web" / "lang" / f"{lang}.json").read_text(encoding="utf-8"))


def with_news(*news, before: str = BEFORE) -> dict:
    """`news` are (kind, what, the device's key or nothing)."""
    world = answers()
    world[MAP]["changes"] = {"before": before, "news": [{"kind": kind, "what": what, "device": key} for kind, what, key in news]}
    return world


@unittest.skipUnless(NODE, "node is not installed: the page cannot be opened")
class JournalTest(Visits):
    """What stands in the book while nothing is chosen."""

    def test_nothing_to_compare_with_is_not_nothing_new(self):
        for before, says in (("", "Nothing to compare with yet: there is no earlier snapshot."), (BEFORE, "Nothing has changed since the last snapshot.")):
            with self.subTest(before):
                seen = self.visit("index.html", ("read", ".speech"), ("read", "#fresh"), told=with_news(before=before))
                self.assertEqual(seen.found, [[says], []])

    def test_the_guardian_counts_the_news_and_says_since_when(self):
        """The day too, for that snapshot was not taken on the day of this one."""
        told = with_news(("came-online", "MacBook", LAPTOP), ("came-online", "NAS", CABINET), ("device-gone", "Old printer", ""))
        speech, badge = self.visit("index.html", ("read", ".speech"), ("read", "#fresh"), told=told).found
        self.assertEqual(speech, ["Since the snapshot of 10/09, 20:03 UTC: back on the network — 2, gone — 1."])
        self.assertEqual(badge, ["3"])

    def test_news_lead_to_those_who_are_still_there(self):
        told = with_news(("came-online", "MacBook", LAPTOP), ("device-gone", "Old printer", ""), ("rule-new", "home: everywhere", ""))
        rows, leading = self.visit("index.html", ("read", "#journal .fact"), ("read", "#journal button.fact"), told=told).found
        self.assertEqual(rows[:3], ["MacBook 192.168.88.10 · back on the network", "Old printer gone", "home: everywhere a new rule"])
        self.assertIn(rows[0], leading)
        self.assertFalse(set(rows[1:3]) & set(leading))
        seen = self.visit("index.html", ("click", "#journal .fact", "MacBook"), ("read", "#details h2"), told=told)
        self.assertEqual(seen.found, [["MacBook"]])

    def test_news_of_one_kind_do_not_repeat_it_on_every_row(self):
        told = with_news(("came-online", "MacBook", LAPTOP), ("came-online", "NAS", CABINET))
        rows, = self.visit("index.html", ("read", "#journal .fact"), told=told).found
        self.assertEqual(rows[:2], ["MacBook 192.168.88.10", "NAS 192.168.20.10"])

    def test_after_a_power_cut_the_first_rows_are_seen_and_the_rest_are_counted(self):
        everyone = [("came-online", one["name"], one["key"]) for one in answers()[MAP]["devices"]]
        told = with_news(*everyone)
        rows, folded = self.visit("index.html", ("read", "#journal .fact"), ("click", "#journal .rest summary"), ("read", "#journal .rest .fact"),
                                  told=told).found
        names = [name for _, name, _ in everyone]
        self.assertEqual([row.split(" 192.")[0] for row in rows[:7]], [*names[:6], f"{len(names) - 6} more"])
        self.assertEqual([row.split(" 192.")[0] for row in folded[1:]], names[6:])

    def test_every_kind_of_news_has_words_for_one_and_for_many(self):
        """The kinds the server may name: crates/rules/src/changes.rs."""
        kinds = ("castle-came", "castle-gone", "device-came", "device-gone", "came-online", "went-offline", "rule-new", "rule-gone")
        for lang in ("en", "ru"):
            with self.subTest(lang):
                told = with_news(*((kind, f"what {kind}", "") for kind in kinds))
                told["GET /api/map?lang=ru"]["changes"] = told[MAP]["changes"]
                self.assertEqual(self.visit("index.html", ("read", "#fresh"), told=told, lang=lang).found, [["8"]])

    def test_findings_are_gathered_by_kind_and_of_rules_it_is_the_rules_that_are_counted(self):
        told = answers()
        dead = next(one for one in told[MAP]["findings"] if one["kind"] == "dead-rule")
        dead["rules"] = [{**dead["rules"][0], "index": index, "id": f"*{index}"} for index in (20, 21, 22)]
        check, info = self.shelves(told)
        self.assertEqual(check, ["Open, never walked 1 road", "Never fired once 3 rules"])
        self.assertEqual(info, ["Swapped address 5 roads", "Notes of the map 1", "Who sees the map 2 of 5"])

    def test_an_unknown_kind_of_finding_is_not_passed_over(self):
        told = answers()
        told[MAP]["findings"] = [{**told[MAP]["findings"][0], "kind": "brand-new"}]
        seen = self.visit("index.html", ("read", "#journal .part"), told=told, unsaid=["find.short.brand-new"])
        self.assertIn("find.short.brand-new 1 road", seen.found[0][0])

    def test_with_nothing_found_the_shelf_says_so(self):
        told = answers()
        told[MAP]["findings"] = []
        self.assertEqual(self.shelves(told)[0], [])
        self.assertIn("Worth a look No findings.", self.visit("index.html", told=told).everything)

    def shelves(self, told: dict) -> list:
        """The rows under "worth a look", and those under "good to know"."""
        rows, parts = self.visit("index.html", ("read", "#journal .part .fact"), ("read", "#journal .part"), told=told).found
        return [[row for row in rows if row in part] for part in parts]

    def test_a_rule_that_never_fired_is_told_with_the_line_that_removes_it(self):
        """The line can be read before it is run: a click on the rule shows it, and a click on the button only copies."""
        command = '/ip firewall filter remove [find comment="IoT: to Home Assistant"]'
        lines = ("read", "#details .command")
        seen = self.visit("index.html", ("click", "#journal .fact", "Never fired once"), ("read", "#details .rule"), ("click", "#details .mini"), lines,
                          ("click", "#details .rule"), lines)
        self.assertEqual(seen.found, [["IoT: to Home Assistant rule 20 ⧉"], [], [command]])
        self.assertEqual(seen.copied, [command])
        self.assertEqual(seen.trouble, f"copied: {command[:57]}…")

    def test_how_many_lines_a_button_holds_is_said_before_and_after_they_are_copied(self):
        """A road two rules opened: whoever runs what was copied removes them both."""
        told = answers()
        road = next(one for one in told[MAP]["findings"] if one["kind"] == "mossy")
        road["rules"] = [{**road["rules"][0], "id": f"*{index}", "command": f"/ip firewall filter remove *{index}"} for index in (7, 8)]
        both = "/ip firewall filter remove *7\n/ip firewall filter remove *8"
        seen = self.visit("index.html", ("click", "#journal .fact", "Open, never walked"), ("read", "#details .mini"), ("get", "#details .mini", "title"),
                          ("click", "#details .mini"), ("click", "#details .rule"), ("read", "#details .command"), told=told)
        self.assertEqual(seen.found, [["⧉ 2"], ["Copy for the router: 2\u00a0lines"], [both.replace("\n", " ")]])
        self.assertEqual(seen.copied, [both])
        self.assertTrue(seen.trouble.startswith("copied, 2 lines: /ip firewall"), seen.trouble)

    def test_a_line_of_trouble_that_is_being_selected_is_not_put_away(self):
        """What the clipboard would not take stands there to be copied by hand, and the click that ends a selection is a click too."""
        told = answers()
        told[MAP]["move"] = {"allowed": False, "address": "192.168.10.21", "reason": "ask the owner"}
        line = "you may look, but not move things: ask the owner"
        seen = self.visit("index.html", ("select", True), ("click", "#trouble"), ("read", "#trouble"), ("select", False), ("click", "#trouble"), ("read", "#trouble"), told=told)
        self.assertEqual(seen.found, [[line], []])

    def test_the_rules_a_router_comes_with_are_warned_of_wherever_they_may_be_removed(self):
        told = answers()
        dead = next(one for one in told[MAP]["findings"] if one["kind"] == "dead-rule")
        warning = "The defconf rules are better left alone"
        for kind, comment, warned in (("dead-rule", "IoT: to Home Assistant", False), ("dead-rule", "defconf: drop invalid", True), ("puzzle", "defconf: fasttrack", True)):
            with self.subTest(kind=kind, comment=comment):
                told[MAP]["findings"] = [{**dead, "kind": kind, "rules": [{**dead["rules"][0], "comment": comment}]}]
                leaf, = self.visit("index.html", ("click", "#journal .part .fact"), ("read", "#details"), told=told).found
                self.assertEqual(warning in leaf[0], warned, leaf)

    def test_the_maps_own_notes_do_not_reassure(self):
        """Among them is what the map could not read of the rules: there the picture and the router may differ."""
        leaf, = self.visit("index.html", ("click", "#journal .fact", "Notes of the map"), ("read", "#details .who p")).found
        self.assertEqual(leaf, ["What the map could not read or set aside. Here real access may differ from the picture."])

    def test_with_no_snapshot_at_all_the_journal_and_the_bar_do_not_pretend_to_read_one(self):
        why = "no snapshot yet: the router did not answer"
        refused = {"refused": 503, "payload": {"error": why}}
        told = {**answers(), MAP: refused, "POST /api/refresh": refused}
        # The buttons of the map are there all the same, and there is nothing for them to draw.
        seen = self.visit("index.html", ("read", "#journal"), ("read", "#when"), ("type", "#seek", "nas"), ("click", "#in"), ("click", "#zoom"), told=told, trouble=why)
        self.assertEqual(seen.found, [["There is nothing to tell yet: no snapshot has come."], []])

    def test_whoever_is_refused_the_map_is_told_why_and_not_that_there_is_no_snapshot(self):
        for status, why in ((403, "the map is not shown to this network"), (500, "something broke")):
            with self.subTest(status):
                told = {**answers(), MAP: {"refused": status, "payload": {"error": why}}}
                seen = self.visit("index.html", ("read", "#journal"), ("read", "#when"), told=told, trouble=why)
                self.assertEqual(seen.found, [[f"The map did not open: {why}"], []])
                self.assertNotIn("POST /api/refresh", seen.asked, "a fresh snapshot would be refused as well")

    def test_a_rule_with_no_line_to_hand_over_has_no_button(self):
        told = answers()
        for finding in told[MAP]["findings"]:
            for rule in finding["rules"]:
                rule["command"] = ""
        seen = self.visit("index.html", ("click", "#journal .fact", "Never fired once"), ("read", "#details .rule"), ("read", "#details .mini"), told=told)
        self.assertEqual(seen.found, [["IoT: to Home Assistant rule 20"], []])

    def test_roads_of_one_rule_to_one_place_are_one_line(self):
        rows, = self.visit("index.html", ("click", "#journal .fact", "Swapped address"), ("read", "#details .rule")).found
        self.assertEqual(len(rows), 1)
        self.assertIn("Home, Guests, NAS, IoT, VPN → beyond the gateway", rows[0])

    def test_who_sees_the_map_is_ticked_and_sent(self):
        kept = {"show": ["192.168.88.0/24", "192.168.10.0/24"], "move": {"allowed": True, "address": "192.168.88.10", "reason": ""}}
        told = {**answers(), "PUT /api/settings": kept}
        eye = ("click", "#journal .fact", "Who sees the map")
        seen = self.visit("index.html", eye, ("get", "#details input", "checked"), ("tick", "#details label", "NAS", False),
                          ("tick", "#details label", "Guests", True), ("click", "#details button", "Save"),
                          ("click", ".bookmark", "Journal"), ("read", "#journal .fact"), told=told)
        self.assertEqual(seen.found[0], [True, False, True, False, False])
        self.assertEqual(seen.sent, [["PUT /api/settings", {"show": ["192.168.88.0/24", "192.168.10.0/24"]}]])
        self.assertIn("Who sees the map 2 of 5", seen.found[1])

    def test_what_is_opened_in_the_journal_stays_open_when_the_settings_come(self):
        """They are asked for after the map, and the journal is then written anew."""
        everyone = [("came-online", one["name"], one["key"]) for one in answers()[MAP]["devices"]]
        settings = answers()["GET /api/settings"]
        told = {**with_news(*everyone), "GET /api/settings": {"waits": True}}
        rest = ("get", "#journal .rest", "open")
        seen = self.visit("index.html", ("click", "#journal .rest summary"), ("scroll", "#journal", 120), ("answer", "GET /api/settings", settings), rest,
                          ("get", "#journal", "scrollTop"), ("read", "#journal .fact"), told=told)
        self.assertEqual(seen.found[:2], [[True], [120]])
        self.assertIn("Who sees the map 2 of 5", seen.found[2])

    def test_whoever_may_not_move_things_is_not_asked_who_sees_the_map(self):
        told = answers()
        told[MAP]["move"] = {"allowed": False, "address": "192.168.10.21", "reason": "ask the owner"}
        seen = self.visit("index.html", told=told, trouble="you may look, but not move things: ask the owner")
        self.assertNotIn("Who sees the map", seen.everything)
        self.assertNotIn("GET /api/settings", seen.asked)


@unittest.skipUnless(NODE, "node is not installed: the page cannot be opened")
class DetailsTest(Visits):
    """What was chosen on the map, told in the book."""

    def test_the_book_turns_to_what_is_chosen_and_back_by_the_cross(self):
        seen = self.visit("index.html", ("get", ".bookmark[aria-current]", "data-open"), ("click", f'[data-device="{LAPTOP}"]'),
                          ("get", ".bookmark[aria-current]", "data-open"), ("read", "#details h2"), ("click", "#details .shut"),
                          ("get", ".bookmark[aria-current]", "data-open"), ("read", "#details"))
        self.assertEqual(seen.found, [["journal"], ["details"], ["MacBook"], ["journal"], []])

    def test_where_a_device_may_go_is_a_row_for_each_network_with_its_exceptions_counted(self):
        told = answers()
        guest = next(one["key"] for one in told[MAP]["devices"] if one["name"] == "Old iPad")
        rows, tones = self.visit("index.html", ("click", f'[data-device="{guest}"]'), ("read", "#details .part .fact"), ("get", "#details .how", "class"),
                                 told=told).found
        access = [row for row in rows if " 192.168." in row][:6]
        self.assertTrue(any(row.startswith("NAS 192.168.20.x shut, except") for row in access), access)
        self.assertTrue(any(row == "IoT 192.168.30.x shut" for row in access), access)
        self.assertIn("how bad", tones)
        self.assertIn("how good", tones)

    def test_a_heading_over_exceptions_is_none_of_them(self):
        """The guests' network: two ways through to the NAS, one of them for one device alone, under that device's name."""
        seen = self.visit("index.html", ("click", ".castle", "Guests"), ("read", "#details .part summary"), ("read", "#details .theirs"),
                          ("click", "#details summary", "NAS 192.168.20.x"), ("read", "#details .theirs"))
        self.assertIn("NAS 192.168.20.x shut, except 2", seen.found[0])
        self.assertEqual([len(theirs) for theirs in seen.found[1:]], [0, 1], "a click away, and one device has a way of its own")

    def test_a_name_and_pictures_are_saved_one_after_another_and_the_fold_stays_open(self):
        """They wait under a fold; the leaf is told anew after each, and a fold shut every time would have to be opened every time."""
        told = {**answers(), "PUT /api/device": {}, "POST /api/ports": SHUT}
        renamed = answers()
        device(renamed, LAPTOP)["name"] = "Work laptop"
        pictures = ("read", "#details .kinds button")
        #: How far down the leaf is read: by a computer, where it is scrolled by itself, and on a phone, where the whole page is.
        read = ("get", "#details", "scrollTop"), ("get", "#details", "above")
        seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), pictures, ("click", "#details summary", "Name, picture and more"),
                          ("scroll", "#details", 300), ("type", "#details .naming input", "  Work laptop "), ("answer", MAP, renamed[MAP]),
                          ("click", "#details .naming button", "Save"), ("read", "#details h2"), ("get", "#details .naming input", "value"), ("click", "#details .kinds button", "camera"),
                          ("click", "#details .tools button", "Pin"), *read, ("click", f'[data-device="{PHONE}"]'), pictures, *read, told=told)
        self.assertEqual(seen.found[:5], [[], ["Work laptop"], ["Work laptop"], [300], [300]])
        self.assertEqual(seen.found[5:], [[], [0], [0]], "another device is a leaf of its own: nothing is open on it, and it is read from its beginning")
        saved = [["PUT /api/device", {"device": LAPTOP, **fields}] for fields in ({"name": "Work laptop"}, {"kind": "camera"}, {"pinned": True})]
        self.assertEqual(seen.sent, [["POST /api/ports", {"ip": "192.168.88.10"}], *saved, ["POST /api/ports", {"ip": "192.168.88.12"}]],
                         "a leaf told anew is no reason to knock again")

    def test_a_house_clicked_again_is_read_on_from_where_it_was(self):
        choose, open_folds = ("click", f'[data-device="{LAPTOP}"]'), ("get", "#details .folded", "open")
        seen = self.visit("index.html", choose, ("click", "#details summary", "Name, picture and more"), ("scroll", "#details", 300), choose, open_folds,
                          ("get", "#details", "scrollTop"), ("get", "#details", "above"), told={**answers(), KNOCK: SHUT})
        self.assertEqual(seen.found, [[True], [300], [300]])

    def test_a_choice_dropped_and_made_again_is_a_leaf_from_its_beginning(self):
        choose, above = ("click", f'[data-device="{LAPTOP}"]'), ("get", "#details", "above")
        seen = self.visit("index.html", choose, ("click", "#details summary", "Name, picture and more"), ("scroll", "#details", 300), ("click", "#details .shut"),
                          choose, ("read", "#details .kinds button"), above, told={**answers(), "POST /api/ports": SHUT})
        self.assertEqual(seen.found, [[], [0]])

    def test_a_note_is_written_on_a_line_of_access_and_escape_leaves_it_as_it_was(self):
        told = answers()
        guest = next(one["key"] for one in told[MAP]["devices"] if one["name"] == "Old iPad")
        line, note = "192.168.20.10 tcp 443", "the photos"
        told |= {"PUT /api/port": {"key": line, "note": note}, "POST /api/ports": SHUT}
        pen, field, lines = ("click", "#details .but .pen"), "#details .but input", ("read", "#details .but li")
        seen = self.visit("index.html", ("click", f'[data-device="{guest}"]'), ("click", "#details summary", "NAS 192.168.20.x"), lines,
                          pen, ("type", field, "a slip"), ("press", field, "Escape"), lines, pen, ("type", field, f" {note} "), ("press", field, "Enter"), lines,
                          told=told)
        before, escaped, written = seen.found
        self.assertEqual(before, [f"{line} / NAS ✎", "192.168.20.10 tcp 5001 / NAS ✎"])
        self.assertEqual(escaped, before)
        self.assertEqual(written, [f"{line} / NAS — {note} ✎", before[1]])
        self.assertEqual(seen.sent[1:], [["PUT /api/port", {"key": line, "note": note}]])

    def test_walks_to_one_place_are_one_row_and_a_guess_is_said_only_when_nothing_is_sure(self):
        told = answers()
        walks = [{"to": to, "where": "internet", "port": "443", "protocol": "tcp", "count": count, "about": "https", "name": "", "house": "Apple",
                  "guessed": by != "name", "by": by, "remembered": by == "memory"} for to, count, by in
                 (("17.0.0.1", 2, "block"), ("17.0.0.2", 3, "memory"))]
        told[MAP]["traffic"]["trips"]["192.168.88.10"] = walks
        choose = ("click", f'[data-device="{LAPTOP}"]')
        rows, = self.visit("index.html", choose, ("read", "#details .opens .fact"), told=told).found
        self.assertIn("Apple by address range, from memory 5", rows)
        walks[0]["by"], walks[0]["guessed"] = "name", False
        rows, = self.visit("index.html", choose, ("read", "#details .opens .fact"), told=told).found
        self.assertIn("Apple 5", rows)

    def test_a_card_nobody_wrote_and_one_that_does_not_read_are_told_apart(self):
        told = answers(cards=True)
        device(told, PHONE)["specs"] = None
        for key, says, way in ((CABINET, "Hardware Intel Celeron J4125 · 4 cores 8 GB DDR4 8 TB HDD 8 TB HDD 500 GB SSD NVMe", "The whole card"),
                               ("02:00:00:00:01:04", "Hardware not filled in", ""), (PHONE, "Hardware the file of characteristics does not read", "")):
            with self.subTest(says):
                parts, hrefs = self.visit("index.html", ("click", f'[data-device="{key}"]'), ("read", "#details .part"),
                                          ("get", "#details a.button", "href"), told=told).found
                hardware = next(part for part in parts if part.startswith("Hardware"))
                self.assertTrue(hardware.startswith(says) and way in hardware, hardware)
                self.assertEqual(hrefs, [f"/specs.html?device={key.replace(':', '%3A')}"])

    def test_the_doors_that_answered_are_told_and_the_knock_is_repeated_by_a_button_alone(self):
        opened = {"ip": "192.168.88.10", "from": "192.168.88.5", "knocked": 30, "took": 0.2, "open": [{"port": 22, "name": "ssh", "about": "door.22"}]}
        told = {**answers(), "POST /api/ports": opened}
        choose = ("click", f'[data-device="{LAPTOP}"]')
        # A proper name is no word of the dictionary: see Door in crates/rules/src/ports.rs.
        seen = self.visit("index.html", choose, ("read", "#details .doors .fact"), ("click", "#details .shut"), choose, ("read", "#details .doors .fact"),
                          told=told, unsaid=["ssh"])
        self.assertEqual(seen.found[0], seen.found[1])
        self.assertTrue(seen.found[0][0].startswith("ssh ") and seen.found[0][0].endswith(" 22"), seen.found[0])
        self.assertEqual(len(seen.sent), 1, "a second look is not a second knock")

    def test_a_house_clicked_twice_is_knocked_at_once(self):
        """And one left and come back to before the answer: a knock is a deed in the network."""
        told = {**answers(), KNOCK: {"waits": True}}
        house, doors = f'[data-device="{LAPTOP}"]', ("read", "#details .doors")
        seen = self.visit("index.html", ("double", house), doors, ("click", f'[data-device="{PHONE}"]'), ("click", house), ("answer", KNOCK, SHUT), doors, told=told)
        self.assertEqual(seen.sent, [[KNOCK, {"ip": "192.168.88.10"}], [KNOCK, {"ip": "192.168.88.12"}]])
        self.assertEqual(seen.found[0], ["knocking at the doors…"])
        self.assertTrue(seen.found[1][0].startswith("Not one door opened knocked from 192.168.20.10, 3 doors"), seen.found[1])

    def test_a_late_answer_is_not_told_of_another_house(self):
        """The laptop is slow to answer, and by then the phone is being looked at; the laptop's doors are told on its own leaf."""
        opened = {"ip": "192.168.88.10", "from": "192.168.88.5", "knocked": 30, "took": 0.2, "open": [{"port": 22, "name": "ssh", "about": "door.22"}]}
        waits, doors = {"waits": True}, ("read", "#details .doors")
        house, phone = f'[data-device="{LAPTOP}"]', f'[data-device="{PHONE}"]'
        seen = self.visit("index.html", ("click", house), ("click", phone), ("answer", KNOCK, {"by": "ip", "192.168.88.10": opened, "192.168.88.12": waits}), doors,
                          ("click", house), doors, told={**answers(), KNOCK: {"by": "ip", "192.168.88.10": waits, "192.168.88.12": waits}}, unsaid=["ssh"])
        self.assertEqual(seen.found[0], ["knocking at the doors…"])
        self.assertTrue(seen.found[1][0].startswith("ssh "), seen.found[1])

    def test_a_device_that_changed_its_address_meanwhile_is_told_of_the_new_one_alone(self):
        """The answer about the address it had is of no use, and the button knocks where it is now."""
        old, new = "192.168.88.10", "192.168.88.99"
        opened = {"ip": old, "from": "192.168.88.5", "knocked": 30, "took": 0.2, "open": [{"port": 22, "name": "ssh", "about": "door.22"}]}
        moved = answers()
        device(moved, LAPTOP)["seats"][0]["ip"] = new
        doors = ("read", "#details .doors")
        seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("answer", MAP, moved[MAP]), ("click", "#refresh"), doors,
                          ("answer", KNOCK, {"by": "ip", old: opened, new: SHUT}), doors, ("click", "#details .doors button"), doors,
                          told={**answers(), KNOCK: {"by": "ip", old: {"waits": True}, new: SHUT}, "POST /api/refresh": {}})
        for order, says in enumerate(seen.found):
            with self.subTest(order):
                self.assertTrue(says[0].startswith("Not one door opened"), says)
        self.assertEqual([about["ip"] for line, about in seen.sent if line == KNOCK], [old, new, new])

    def test_while_the_map_knocks_again_it_does_not_say_that_nothing_opened(self):
        again, doors = ("click", "#details .doors button"), ("read", "#details .doors")
        seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("answer", KNOCK, {"waits": True}), again, doors, told={**answers(), KNOCK: SHUT})
        self.assertEqual((seen.found, len(seen.sent)), ([["knocking at the doors…"]], 2))

    def test_a_knock_that_failed_says_why_and_is_made_again_by_a_click_or_the_button(self):
        broken = {"refused": 502, "payload": {"error": "the network is unreachable"}}
        house, again, doors = f'[data-device="{LAPTOP}"]', ("click", "#details .doors button", "knock again"), ("read", "#details .doors")
        seen = self.visit("index.html", ("click", house), doors, ("click", house), again, ("click", "#refresh"), ("answer", KNOCK, SHUT), again, doors,
                          told={**answers(), KNOCK: broken, "POST /api/refresh": {}})
        self.assertEqual(seen.found[0], ["the knock failed: the network is unreachable knock again"])
        self.assertTrue(seen.found[1][0].startswith("Not one door opened"), seen.found[1])
        self.assertEqual([line for line, _ in seen.sent].count(KNOCK), 4, "a fresh snapshot is no reason to knock")

    def test_an_address_is_told_whether_it_is_online_when_it_was_seen_and_how_it_is_known(self):
        """In words, under the lamp: a phone has no pointer to ask with, and not everybody tells green from grey."""
        told = answers()
        device(told, LAPTOP)["seats"] = [{"ip": "192.168.88.10", "segment": "bridge_main", "online": True, "last": "3m53s", "seen": ["lease", "arp"]},
                                         {"ip": "192.168.216.9", "segment": "back-to-home-vpn", "online": False, "last": "", "seen": ["peer"]}]
        seats, = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details .seat"), told=told).found
        self.assertEqual(seats, ["192.168.88.10 Home online · seen 3m 53s ago · a DHCP lease, the router's ARP table", "192.168.216.9 VPN offline · a VPN peer"])

    def test_a_device_with_no_address_is_not_said_to_be_knocked_at(self):
        told = answers()
        device(told, LAPTOP)["seats"] = []
        seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details h2"), ("read", "#details h3"), told=told)
        self.assertEqual((seen.found[0], seen.sent), (["MacBook"], []))
        self.assertNotIn("Doors", seen.found[1])

    def test_a_road_says_that_the_name_is_changed_on_the_way(self):
        rows, = self.visit("index.html", ("click", ".castle", "Guests"), ("menu", ".lane"), ("click", ".menu button", "Show the rules"), ("read", "#details .part .fact")).found
        self.assertTrue(any("the name is changed on the way" in row for row in rows), rows)

    def test_a_device_beyond_the_gate_is_not_knocked_at(self):
        beyond = next(one["key"] for one in answers()[MAP]["devices"] if one["name"] == "Provider's router")
        seen = self.visit("index.html", ("click", f'[data-device="{beyond}"]'), ("read", "#details h3"))
        self.assertEqual(seen.sent, [])
        self.assertNotIn("Doors", seen.found[0])


@unittest.skipUnless(NODE, "node is not installed: the page cannot be opened")
class LeafTest(Visits):
    """What lies open in the book when the world changes: another language, a fresh snapshot, an old one, a thing just saved."""

    GUESTS = "vlan10_guests"
    #: The door two of them have a way of their own to, as its note is kept.
    DOOR = "192.168.20.10 tcp 5001"
    FORBIDDEN = "you may look, but not move things: ask the owner"
    REFRESH = "POST /api/refresh"

    @staticmethod
    def leaves(lang: str) -> dict:
        """Everything the details may lie open on, and how one comes to it in this language."""
        said = words(lang)

        def entry(key: str) -> list:
            return [("click", ".bookmark", said["journal.title"]), ("click", "#journal .part .fact", said[key])]
        return {"device": [("click", f'[data-device="{LAPTOP}"]')], "castle": [("click", f'[data-move="{LeafTest.GUESTS}"]')], "roads": [("click", ".lane")],
                "shut": [("menu", ".lane"), ("click", ".menu button", said["menu.what-shuts-it"])], "router": [("click", '[data-move="router"]')],
                "gate": [("click", '[data-move="gate"]')], "sea": [("click", '[data-move="internet"]')], "found": [("type", "#seek", "nas")],
                "finding": entry("find.short.mossy"), "notes": entry("notes.title"), "watchers": entry("watchers.title")}

    def each(self, told: dict, *, lang: str = "en", first=(), then=(), back=(), names=None) -> dict:
        """Every leaf opened in turn on one visit, and what it says once `then` is done; `back` undoes that before the next."""
        names = names or list(self.leaves(lang))
        steps = [step for name in names for step in (*self.leaves(lang)[name], *then, ("read", "#details"), *back, ("click", "#details .shut"))]
        return dict(zip(names, (leaf for leaf, in self.visit("index.html", *first, *steps, told=told, lang=lang).found)))

    @staticmethod
    def told(then: dict | None = None) -> dict:
        """The made-up network with nothing opening to a knock and, when there is one, a snapshot of the day before."""
        told = {**answers(), KNOCK: SHUT}
        if then:
            told |= {THEN: {**then, "taken": YESTERDAY["taken"]}, "GET /api/history": {"kept": [{"name": "2", "taken": then["taken"]}, YESTERDAY]}}
        return told

    def two_ways(self) -> dict:
        """The same with two of the guests having a way of their own to one and the same door: its note stands twice on their network's leaf."""
        told = {**self.told(), "POST /api/refresh": {}}
        road = next(one for one in told[MAP]["roads"] if (one["source"], one["target"]) == (self.GUESTS, "vlan20_nas"))
        alone = next(one for one in road["openings"] if one["from"][0][0] == one["from"][0][1])
        spot = next(seat["ip"] for one in told[MAP]["devices"] for seat in one["seats"] if one["name"] == "Guest phone")
        number = sum(int(part) << shift for part, shift in zip(spot.split("."), (24, 16, 8, 0)))
        road["openings"].append({**copy.deepcopy(alone), "from": [[number, number]]})
        return told

    @staticmethod
    def day_before() -> dict:
        """Yesterday half of the names were others, a road was not there, and the map had something else to say."""
        then = answers()[MAP]
        for order, one in enumerate(then["devices"]):
            one.update(name=f"{one['name']} of old", online=order % 2 == 0 or one["key"] == LAPTOP)
        for segment in then["segments"]:
            segment["title"] += " of old"
        then["roads"] = [one for one in then["roads"] if (one["source"], one["target"]) != ("bridge_main", "vlan30_iot")]
        then["notes"] = ["something else was not read"]
        then["gate"]["taken"] = YESTERDAY["taken"]
        then["findings"] = [{**one, "rules": [{**rule, "packets": 7} for rule in one["rules"]]} for one in then["findings"]]
        return then

    def test_told_anew_in_another_language_it_is_the_leaf_opened_in_that_language(self):
        straight = self.each(self.told(), lang="ru")
        for name, leaf in self.each(self.told(), then=[("pick", "#tongue", "ru")], back=[("pick", "#tongue", "en")]).items():
            with self.subTest(name):
                self.assertEqual(leaf, straight[name])
                self.assertGreater(len(leaf), 20)

    def test_told_anew_over_an_old_snapshot_it_is_the_leaf_opened_over_it(self):
        told, yesterday = self.told(self.day_before()), ("pick", "#shelf", "1")
        now, straight = self.each(told), self.each(told, first=[yesterday])
        for name, leaf in self.each(told, then=[yesterday], back=[("pick", "#shelf", "")]).items():
            with self.subTest(name):
                self.assertEqual(leaf, straight[name])
                if name not in ("sea", "watchers"):
                    self.assertNotEqual(leaf, now[name])

    def test_what_is_gone_is_put_away_and_nobody_is_knocked_at(self):
        """A device, a network, its roads, a finding that was not there then: the choice is dropped, the journal lies open, and the line of
        trouble says what was put away. Who sees the map is none of the snapshot's business: it may not be changed any more, and that is said."""
        then = answers()[MAP]
        gone = [one["key"] for one in then["segments"] if one["key"] in (self.GUESTS, "bridge_main")]
        then.update(devices=[one for one in then["devices"] if one["key"] != LAPTOP], segments=[one for one in then["segments"] if one["key"] not in gone],
                    roads=[one for one in then["roads"] if not {one["source"], one["target"]} & set(gone)], findings=[], notes=[],
                    traffic=None, move={"allowed": False, "address": "192.168.10.21", "reason": "ask the owner"})
        names = ("device", "castle", "roads", "shut", "finding", "notes", "watchers")
        steps = [step for name in names for step in (*self.leaves("en")[name], ("read", "#details h2"), ("pick", "#shelf", "1"), ("read", "#trouble"),
                                                     ("get", ".bookmark[aria-current]", "data-open"), ("click", ".bookmark", "Details"), ("read", "#details"),
                                                     ("pick", "#shelf", ""))]
        seen = self.visit("index.html", *steps, told=self.told(then))
        for order, name in enumerate(names):
            with self.subTest(name):
                (what,), said, *rest = seen.found[order * 4:order * 4 + 4]
                self.assertEqual(said, [self.FORBIDDEN if name == "watchers" else f"{what}: this snapshot has no such thing, so the details are closed"])
                self.assertEqual(rest, [["journal"], [words("en")["details.hint"]]])
        self.assertEqual([line for line, _ in seen.sent], [KNOCK], "once, while the device was there")

    def test_a_road_gone_while_its_menu_was_open_is_not_told_of(self):
        """Nobody has read of it yet, so there is nothing to put away and nothing to say."""
        then = {**answers()[MAP], "roads": []}
        seen = self.visit("index.html", ("menu", ".lane"), ("pick", "#shelf", "1"), ("click", ".menu button", "Show the rules"),
                          ("get", ".bookmark[aria-current]", "data-open"), told=self.told(then))
        self.assertEqual(seen.found, [["journal"]])

    def test_ticks_half_set_do_not_vanish_without_a_word(self):
        """The settings are asked for with every snapshot, and this time they do not come."""
        busy = {"refused": 502, "payload": {"error": "the map is busy"}}
        seen = self.visit("index.html", *self.leaves("en")["watchers"], ("tick", "#details label", "NAS", False), ("answer", "GET /api/settings", busy),
                          ("click", "#refresh"), ("get", ".bookmark[aria-current]", "data-open"), told={**self.told(), self.REFRESH: {}}, trouble="the map is busy")
        self.assertEqual(seen.found, [["journal"]])

    def test_until_the_present_has_come_back_a_house_is_of_the_day_before(self):
        """The present is chosen, and the house is clicked at once: its address of yesterday may be another's now."""
        told = self.told(answers()[MAP])
        next(one for one in told[THEN]["devices"] if one["key"] == LAPTOP)["seats"][0]["ip"] = "192.168.88.77"
        house, doors = ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details .doors")
        seen = self.visit("index.html", ("pick", "#shelf", "1"), ("answer", MAP, {"waits": True}), ("pick", "#shelf", ""), house, doors, ("read", "#when"),
                          ("answer", MAP, answers()[MAP]), doors, ("read", "#when"), told=told)
        self.assertEqual(seen.found[:2], [["An old snapshot remembers no doors: the map can knock only now."], ["looking back"]])
        self.assertTrue(seen.found[2][0].startswith("Not one door opened"), seen.found[2])
        self.assertEqual((seen.found[3], seen.sent), ([], [[KNOCK, {"ip": "192.168.88.10"}]]))

    def test_over_an_old_snapshot_nobody_is_knocked_at(self):
        """An address may have been another's then; and what stands open now is no news of yesterday."""
        house, doors = ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details .doors")
        seen = self.visit("index.html", ("pick", "#shelf", "1"), house, doors, ("pick", "#shelf", ""), doors, told=self.told(answers()[MAP]))
        self.assertEqual(seen.found[0], ["An old snapshot remembers no doors: the map can knock only now."])
        self.assertTrue(seen.found[1][0].startswith("Not one door opened"), seen.found[1])
        self.assertEqual(seen.sent, [[KNOCK, {"ip": "192.168.88.10"}]], "back in the present the open leaf is told whole")
        seen = self.visit("index.html", ("pick", "#shelf", "1"), house, told=self.told(answers()[MAP]))
        self.assertEqual(seen.sent, [])

    def test_nobody_looks_through_the_eyes_of_what_is_gone(self):
        """A device is chosen, or a network, then a road; and in the snapshot of the day before there was neither of the two."""
        clouds = ("get", ".cloud", "data-state")
        for chosen in (f'[data-device="{IPAD}"]', f'[data-move="{self.GUESTS}"]'):
            with self.subTest(chosen):
                then = answers()[MAP]
                then.update(devices=[one for one in then["devices"] if self.GUESTS not in one["homes"]],
                            segments=[one for one in then["segments"] if one["key"] != self.GUESTS],
                            roads=[one for one in then["roads"] if self.GUESTS not in (one["source"], one["target"])])
                seen = self.visit("index.html", ("click", chosen), ("click", ".lane"), clouds, ("pick", "#shelf", "1"), clouds, ("read", "#details h2"),
                                  told=self.told(then))
                self.assertEqual((sorted(seen.found[0]), seen.found[1]), (["hosts", "shut", "shut", "shut", "shut"], []))
                self.assertEqual(len(seen.found[2]), 1, "the road is there, and is still told of")

    def test_what_is_opened_on_it_stays_open_in_whatever_language(self):
        seen = self.visit("index.html", ("click", f'[data-move="{self.GUESTS}"]'), ("click", "#details summary", "NAS 192.168.20.x"), ("scroll", "#details", 90),
                          ("pick", "#tongue", "ru"), ("get", "#details details", "open"), ("get", "#details", "scrollTop"), ("read", "#details .theirs"), told=self.told())
        folds, top, theirs = seen.found
        self.assertEqual((folds.count(True), top, len(theirs)), (1, [90], 1))

    def test_a_name_half_written_is_not_swept_away_by_a_fresh_snapshot(self):
        """The map asks for one by itself when it is opened on an old one, and it comes half a minute later."""
        fresh = answers()
        device(fresh, LAPTOP)["online"] = False
        field = "#details .naming input"
        seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("click", "#details summary", "Name, picture and more"), ("type", field, "Work lap"),
                          ("answer", MAP, fresh[MAP]), ("click", "#refresh"), ("get", field, "value"), ("cursor",), ("get", field, "selectionStart"),
                          ("read", "#details h2"), told={**self.told(), "POST /api/refresh": {}})
        self.assertEqual(seen.found, [["Work lap"], "name", [8], ["MacBook"]])

    def test_a_name_nobody_touched_follows_the_snapshot(self):
        """Even with the cursor in it, or it would be written back over the new one."""
        fresh = answers()
        device(fresh, LAPTOP)["name"] = "Renamed elsewhere"
        field = "#details .naming input"
        for cursor, steps in (("", []), ("name", [("type", field, "MacBook")])):
            with self.subTest(cursor=cursor):
                seen = self.visit("index.html", ("click", f'[data-device="{LAPTOP}"]'), ("click", "#details summary", "Name, picture and more"), *steps,
                                  ("answer", MAP, fresh[MAP]), ("click", "#refresh"), ("get", field, "value"), ("cursor",),
                                  told={**self.told(), "POST /api/refresh": {}})
                self.assertEqual(seen.found, [["Renamed elsewhere"], cursor])

    def test_a_note_half_written_is_not_swept_away_either_and_stands_on_its_own_line(self):
        """The second of two lines about one door is being written."""
        line, fields = ("read", "#details .theirs"), "#details .theirs input"
        seen = self.visit("index.html", ("click", f'[data-move="{self.GUESTS}"]'), ("click", "#details summary", "NAS 192.168.20.x"), line,
                          ("pen", "#details .theirs", "Old iPad"), ("type", fields, "the pho"),
                          ("click", "#refresh"), line, ("get", fields, "value"), ("cursor",), told=self.two_ways())
        before, after, values, cursor = seen.found
        self.assertEqual([one.split(":")[0] for one in before], ["for Guest phone", "for Old iPad"])
        self.assertEqual((after[0], values, cursor), (before[0], ["the pho"], self.DOOR))

    def test_a_note_once_saved_stands_on_every_line_about_that_door(self):
        """And when a snapshot has come while it was being saved, on the leaf told anew: there it does not wait to be saved once more."""
        kept, saves = {"key": self.DOOR, "note": "the photos"}, "PUT /api/port"
        notes, fields = ("read", "#details .note"), "#details .theirs input"
        write = (("click", f'[data-move="{self.GUESTS}"]'), ("click", "#details summary", "NAS 192.168.20.x"), ("pen", "#details .theirs", "Old iPad"),
                 ("type", fields, "the photos"), ("press", fields, "Enter"))
        for meanwhile in ((), (("click", "#refresh"),)):
            with self.subTest(meanwhile=meanwhile):
                seen = self.visit("index.html", *write, *meanwhile, ("answer", saves, kept), notes, ("get", fields, "value"),
                                  told={**self.two_ways(), saves: {"waits": True}})
                self.assertEqual(sorted(seen.found[0]), ["— the photos ✎"] * 2 + ["✎"], "and on no line about another door")
                self.assertEqual(seen.found[1], [])

    def test_a_note_is_not_written_on_where_it_may_not_be_changed_any_more(self):
        told = self.two_ways()
        told[MAP]["ports"] = {self.DOOR: "the photos"}
        fresh = {**copy.deepcopy(told[MAP]), "move": {"allowed": False, "address": "192.168.10.21", "reason": "ask the owner"}}
        fields = "#details .theirs input"
        seen = self.visit("index.html", ("click", f'[data-move="{self.GUESTS}"]'), ("click", "#details summary", "NAS 192.168.20.x"),
                          ("pen", "#details .theirs", "Old iPad"), ("type", fields, "the photos and films"), ("answer", MAP, fresh), ("click", "#refresh"),
                          ("read", "#details .theirs"), ("get", fields, "value"), told=told, trouble=self.FORBIDDEN)
        self.assertEqual([one.split(" / ")[1] for one in seen.found[0]], ["NAS — the photos"] * 2)
        self.assertEqual(seen.found[1], [])

    def test_ticks_not_yet_sent_are_kept_and_the_rest_follow_the_settings(self):
        """Somebody else has let the guests in meanwhile."""
        told = {**self.told(), "POST /api/refresh": {}}
        settings = told["GET /api/settings"]
        ticks = ("get", "#details input", "checked")
        seen = self.visit("index.html", *self.leaves("en")["watchers"], ticks, ("tick", "#details label", "NAS", False),
                          ("answer", "GET /api/settings", {**settings, "show": [*settings["show"], "192.168.10.0/24"]}), ("click", "#refresh"), ticks, ("cursor",), told=told)
        self.assertEqual(seen.found, [[True, False, True, False, False], [True, True, False, False, False], ""], "nor is the cursor taken from where it was")

    def test_ticks_once_sent_follow_the_settings_again(self):
        kept = {**answers()["GET /api/settings"], "show": ["192.168.88.0/24"]}
        told = {**self.told(), "POST /api/refresh": {}, "PUT /api/settings": kept}
        seen = self.visit("index.html", *self.leaves("en")["watchers"], ("tick", "#details label", "NAS", False), ("click", "#details button", "Save"),
                          ("answer", "GET /api/settings", {**kept, "show": ["192.168.88.0/24", "192.168.20.0/24"]}), ("click", "#refresh"),
                          ("get", "#details input", "checked"), told=told)
        self.assertEqual(seen.found, [[True, False, True, False, False]])

    def test_a_network_renamed_is_told_by_its_new_name(self):
        fresh = answers()
        next(one for one in fresh[MAP]["segments"] if one["key"] == self.GUESTS)["title"] = "Visitors"
        board = f'[data-move="{self.GUESTS}"]'
        seen = self.visit("index.html", ("click", board), ("menu", board), ("type", ".menu input", "Visitors"), ("answer", MAP, fresh[MAP]),
                          ("click", ".menu button", "ok"), ("read", "#details h2"), told={**self.told(), "PUT /api/segment": {}})
        self.assertEqual(seen.found, [["Visitors"]])

    def test_when_everything_is_shown_the_leaf_no_longer_tells_where_one_may_go(self):
        said = words("en")
        leaf, clouds = ("read", "#details h3"), ("get", ".cloud", "data-cloud")
        seen = self.visit("index.html", ("click", f'[data-device="{IPAD}"]'), leaf, clouds, ("menu", "#map"), ("click", ".menu button", said["tool.show-everything"]),
                          leaf, clouds, told=self.told())
        self.assertIn(said["device.reach"], seen.found[0])
        self.assertEqual(len(seen.found[1]), 5)
        self.assertNotIn(said["device.reach"], seen.found[2])
        self.assertEqual(seen.found[3], [], "and the clouds are gone from the map")

    def test_a_network_with_no_castle_is_told_of_too(self):
        """The VPN shows as a tunnel while nobody is known to be in it."""
        told = self.told()
        told[MAP]["devices"] = [one for one in told[MAP]["devices"] if "back-to-home-vpn" not in one["homes"]]
        seen = self.visit("index.html", ("click", ".lane"), ("read", "#details h2"), ("read", "#details .part .fact"), told=told)
        self.assertEqual(seen.found[0], ["VPN"])
        self.assertTrue(any(row.startswith("Home ") for row in seen.found[1]), seen.found[1])


@unittest.skipUnless(NODE, "node is not installed: the page cannot be opened")
class ShelfTest(Visits):
    """The bar of the map: which snapshot is looked at, and when it was taken."""

    KEPT = [{"name": "3", "taken": "2026-10-11T09:57:01+00:00"}, {"name": "2", "taken": "2026-10-11T07:12:00+00:00"},
            {"name": "1", "taken": "2026-10-10T20:03:00+00:00"}]

    def test_the_hour_is_seen_with_nothing_to_choose_from(self):
        seen = self.visit("index.html", ("read", "#when"), ("read", "#shelf"))
        self.assertEqual(seen.found, [["snapshot 09:57 UTC"], []])

    def test_the_shelf_offers_each_snapshot_once_by_its_day_and_hour(self):
        """The freshest is the one the map stands on: it is called "now"."""
        told = {**answers(), "GET /api/history": {"kept": self.KEPT}}
        seen = self.visit("index.html", ("read", "#shelf option"), ("read", "#when"), told=told)
        self.assertEqual(seen.found, [["now · 09:57 UTC", "10/11, 07:12", "10/10, 20:03"], []])

    def test_looking_back_is_said_in_the_bar_and_by_the_guardian(self):
        told = {**answers(), "GET /api/history": {"kept": self.KEPT}}
        told["GET /api/map?lang=en&at=1"] = {**told[MAP], "taken": self.KEPT[2]["taken"]}
        seen = self.visit("index.html", ("pick", "#shelf", "1"), ("read", "#when"), ("read", ".speech"), ("get", ".back", "class"), told=told)
        when, speech, back = seen.found
        self.assertEqual(when, ["looking back"])
        self.assertTrue(speech[0].startswith("This is an old snapshot, of 10/10, 20:03 UTC."), speech)
        self.assertEqual(len(back), 1)

    def test_a_snapshot_that_would_not_come_is_not_the_one_looked_at(self):
        """It has fallen off the shelf since the page read the list: the shelf goes back to what is shown, and offers it no more."""
        why = "no such snapshot"
        told = {**answers(), KNOCK: SHUT, "GET /api/history": {"kept": self.KEPT}, THEN: {"refused": 404, "payload": {"error": why}}}
        told[f"{MAP}&at=2"] = {**told[MAP], "taken": self.KEPT[1]["taken"]}
        shelf, when, offers = ("get", "#shelf", "value"), ("read", "#when"), ("read", "#shelf option")
        dropped, asked_for = ("answer", "GET /api/history", {"kept": self.KEPT[:2]}), ("pick", "#shelf", "1")
        seen = self.visit("index.html", dropped, asked_for, shelf, when, offers, ("get", ".back", "class"), ("read", ".speech"),
                          ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details .doors"), told=told, trouble=why)
        self.assertEqual(seen.found[:5], [[""], [], ["now · 09:57 UTC", "10/11, 07:12"], [], ["Nothing to compare with yet: there is no earlier snapshot."]])
        self.assertTrue(seen.found[5][0].startswith("Not one door opened"), seen.found[5])
        seen = self.visit("index.html", ("pick", "#shelf", "2"), dropped, asked_for, shelf, when, told=told, trouble=why)
        self.assertEqual(seen.found, [["2"], ["looking back"]], "another old one is still looked at")

    def test_it_is_the_last_snapshot_asked_for_that_is_shown_whichever_comes_last(self):
        """That of the day before is slow to come, and by then the present is wanted again."""
        told = {**answers(), KNOCK: SHUT, "GET /api/history": {"kept": self.KEPT}, THEN: {"waits": True}}
        then = copy.deepcopy(answers())
        device(then, LAPTOP)["name"] = "MacBook of old"
        for late in (then[MAP], {"refused": 404, "payload": {"error": "no such snapshot"}}):
            with self.subTest(late=late.get("payload")):
                seen = self.visit("index.html", ("pick", "#shelf", "1"), ("pick", "#shelf", ""), ("answer", THEN, late), ("read", "#when"), ("get", ".back", "class"),
                                  ("click", f'[data-device="{LAPTOP}"]'), ("read", "#details h2"), told=told)
                self.assertEqual((seen.found, seen.sent), ([[], [], ["MacBook"]], [[KNOCK, {"ip": "192.168.88.10"}]]))

    def test_what_comes_late_is_told_of_the_snapshot_shown_and_not_of_the_one_asked_for(self):
        """An old snapshot is on its way when the shelf's list and the settings come: neither the bar nor the guardian looks back yet."""
        waits, shelf, settings = {"waits": True}, "GET /api/history", "GET /api/settings"
        told = {**answers(), shelf: {"kept": self.KEPT}, THEN: waits, "POST /api/refresh": {}}
        seen = self.visit("index.html", ("answer", shelf, waits), ("answer", settings, waits), ("click", "#refresh"), ("pick", "#shelf", "1"),
                          ("answer", shelf, told[shelf]), ("answer", settings, told[settings]), ("read", "#when"), ("read", ".speech"), ("get", "#shelf", "value"), told=told)
        self.assertEqual(seen.found, [[], ["Nothing to compare with yet: there is no earlier snapshot."], ["1"]])

    def test_another_language_chosen_before_the_map_has_come_does_not_leave_it_without_a_fresh_snapshot(self):
        """Opened on one the server calls old, or with none at all, the page asks for a fresh one: whichever of the two answers said so."""
        waits, none = {"waits": True}, {"refused": 503, "payload": {"error": "no snapshot has come yet"}}
        old = {**answers()[IN_RUSSIAN], "refresh_on_open": True}
        for first, last, speaks in ((answers()[MAP], old, 1), (none, none, 0)):
            with self.subTest(first=first.get("payload")):
                told = {**answers(), MAP: waits, IN_RUSSIAN: waits, "POST /api/refresh": {}}
                seen = self.visit("index.html", ("pick", "#tongue", "ru"), ("answer", MAP, first), ("read", ".speech"), ("answer", IN_RUSSIAN, last), ("read", ".speech"),
                                  told=told, hurry=True, trouble=last.get("payload", {}).get("error", ""))
                self.assertEqual((len(seen.found[0]), len(seen.found[1])), (0, speaks))
                self.assertEqual(seen.asked.count("POST /api/refresh"), 1)


if __name__ == "__main__":
    unittest.main()
