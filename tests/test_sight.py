"""What a device or a subnet may reach: the five things a network can be in the fog."""
import json
import shutil
import subprocess
import unittest
from pathlib import Path

HARNESS = Path(__file__).resolve().parent / "sight_check.js"
DOORS = Path(__file__).resolve().parent / "doors_check.js"
NODE = shutil.which("node")
ANY = {"protocol": "any", "ports": "any port"}


def number(ip: str) -> int:
    a, b, c, d = (int(part) for part in ip.split("."))
    return ((a * 256 + b) * 256 + c) * 256 + d


def span(network: str) -> list:
    base, bits = network.split("/")
    low = number(base)
    return [low, low + 2 ** (32 - int(bits)) - 1]


def opening(source: str, target: str, **kind) -> dict:
    """An opening from an address or network to an address or network, as /api/map gives it."""
    as_range = lambda text: span(text) if "/" in text else [number(text), number(text)]
    return {"source": source, "target": target, "from": [as_range(source)], "to": [as_range(target)],
            **(kind or ANY)}


def road(source: str, target: str, *openings, width: str = "all") -> dict:
    return {"source": source, "target": target, "width": width, "only": "", "openings": list(openings)}


def device(key: str, name: str, segment: str, ip: str) -> dict:
    return {"key": key, "name": name, "homes": [segment], "online": True,
            "seats": [{"ip": ip, "segment": segment, "online": True}]}


#: The home network as it stands: UPS reaches only the NAS on 8065; NAS reaches only some of Lab.
WORLD = {
    "ends": {"internet": "internet", "router": "router"},
    "segments": [{"key": "ups", "network": "192.168.40.0/24"}, {"key": "nas", "network": "192.168.20.0/24"},
                 {"key": "lab", "network": "192.168.30.0/24"}, {"key": "home", "network": "192.168.88.0/24"}],
    "devices": [device("u", "UPS KSTAR", "ups", "192.168.40.200"), device("n", "NAS", "nas", "192.168.20.10"),
                device("h", "Home Assistant", "nas", "192.168.20.40"), device("s", "GPU box", "lab", "192.168.30.20"),
                device("m", "Mac mini", "lab", "192.168.30.10"), device("p", "phone", "home", "192.168.88.56")],
    "roads": [
        road("ups", "nas", opening("192.168.40.0/24", "192.168.20.10", protocol="tcp", ports="8065"), width="ports"),
        road("ups", "internet", opening("192.168.40.0/24", "0.0.0.0/0"), width="most"),
        road("nas", "lab", opening("192.168.20.0/24", "192.168.30.20", protocol="tcp", ports="7990"),
             opening("192.168.20.0/24", "192.168.30.10")),
        road("nas", "ups", opening("192.168.20.0/24", "192.168.40.0/24")),
        road("lab", "nas", opening("192.168.30.0/24", "192.168.20.0/24", protocol="tcp", ports="443"),
             opening("192.168.30.0/24", "192.168.20.0/24", protocol="udp", ports="53")),
        road("home", "nas", opening("192.168.88.56", "192.168.20.0/24")),
        road("home", "lab", opening("192.168.88.0/24", "192.168.30.0/24"), width="shut"),
    ],
}


@unittest.skipUnless(NODE, "node is not installed: the fog's rules cannot be checked")
class SightTest(unittest.TestCase):
    def look(self, **who) -> dict:
        done = subprocess.run([NODE, str(HARNESS), json.dumps(WORLD), json.dumps(who)],
                              capture_output=True, text=True, check=True)
        return json.loads(done.stdout)

    def test_a_subnet_that_reaches_one_machine_sees_that_machine_alone_through_the_dark(self):
        seen = self.look(segment="ups")
        self.assertEqual(seen["ups"], {"state": "home"})
        self.assertEqual(seen["nas"], {"state": "hosts", "hosts": [
            {"device": "n", "name": "NAS", "ip": "192.168.20.10", "ports": ["tcp 8065"]}]})
        self.assertEqual(seen["internet"], {"state": "open"})
        self.assertEqual((seen["lab"], seen["home"]), ({"state": "shut"}, {"state": "shut"}))

    def test_machines_reached_on_every_port_show_through_with_no_ports_written(self):
        hosts = self.look(segment="nas")["lab"]["hosts"]
        self.assertEqual({host["name"]: host["ports"] for host in hosts}, {"GPU box": ["tcp 7990"], "Mac mini": []})

    def test_a_whole_network_on_some_ports_is_striped_with_the_ports(self):
        self.assertEqual(self.look(segment="lab")["nas"], {"state": "ports", "ports": ["tcp 443", "udp 53"]})

    def test_a_rule_for_one_device_is_not_the_subnets_reach_but_is_told_apart(self):
        seen = self.look(segment="home")
        self.assertEqual(seen["nas"], {"state": "some", "members": ["phone"],
                                       "others": [{"device": "p", "name": "phone", "verdict": {"state": "open"}}]})
        self.assertEqual(seen["lab"], {"state": "shut"}, "a road the router keeps shut reaches nothing")

    def test_a_devices_own_rule_stands_beside_what_the_whole_subnet_has(self):
        """The guests reach the NAS on one port, and one phone of theirs on another as well: the
        subnet's view keeps both, the phone's own apart."""
        world = {**WORLD, "roads": [road("ups", "nas",
                                         opening("192.168.40.0/24", "192.168.20.10", protocol="tcp", ports="8065"),
                                         opening("192.168.40.200", "192.168.20.10", protocol="tcp", ports="5001"),
                                         width="ports")]}
        done = subprocess.run([NODE, str(HARNESS), json.dumps(world), json.dumps({"segment": "ups"})],
                              capture_output=True, text=True, check=True)
        nas = json.loads(done.stdout)["nas"]
        self.assertEqual(nas["state"], "hosts")
        self.assertEqual([(host["name"], host["ports"]) for host in nas["hosts"]], [("NAS", ["tcp 8065"])])
        self.assertEqual(nas["others"], [{"device": "u", "name": "UPS KSTAR", "verdict": {"state": "hosts", "hosts": [
            {"device": "n", "name": "NAS", "ip": "192.168.20.10", "ports": ["tcp 5001"]}]}}])

    def test_a_device_reaches_what_its_own_address_passes(self):
        self.assertEqual(self.look(device="p")["nas"], {"state": "open"})
        self.assertEqual(self.look(device="u")["nas"]["state"], "hosts")
        self.assertEqual(self.look(device="m")["nas"], {"state": "ports", "ports": ["tcp 443", "udp 53"]})

    def test_a_rule_handed_out_in_pieces_still_reaches_the_whole_network(self):
        """The router splits "the whole of Lab" where one machine has rules of its own: .0–.19,
        .20 and .21–.255 are one network together, not three machines."""
        pieces = [opening("192.168.20.0/24", "192.168.30.0/28"), opening("192.168.20.0/24", "192.168.30.16/28"),
                  opening("192.168.20.0/24", "192.168.30.32/27"), opening("192.168.20.0/24", "192.168.30.64/26"),
                  opening("192.168.20.0/24", "192.168.30.128/25")]
        world = {**WORLD, "roads": [road("nas", "lab", *pieces)]}
        done = subprocess.run([NODE, str(HARNESS), json.dumps(world), json.dumps({"segment": "nas"})],
                              capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(done.stdout)["lab"], {"state": "open"})
        gap = {**WORLD, "roads": [road("nas", "lab", *pieces[:2], *pieces[3:])]}
        done = subprocess.run([NODE, str(HARNESS), json.dumps(gap), json.dumps({"segment": "nas"})],
                              capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(done.stdout)["lab"]["state"], "hosts", "a gap in the pieces is not the whole")

    def test_ports_come_in_the_order_of_their_numbers(self):
        """udp 53 before udp 123: sorted as text, 4752 would come before 53."""
        kinds = [("udp", "123"), ("udp", "4752"), ("udp", "53"), ("udp", "67-68"), ("icmp", "any port"), ("tcp", "53")]
        openings = [opening("192.168.30.0/24", "192.168.20.0/24", protocol=protocol, ports=ports)
                    for protocol, ports in kinds]
        world = {**WORLD, "roads": [road("lab", "nas", *openings, width="ports")]}
        done = subprocess.run([NODE, str(HARNESS), json.dumps(world), json.dumps({"segment": "lab"})],
                              capture_output=True, text=True, check=True)
        self.assertEqual(json.loads(done.stdout)["nas"]["ports"],
                         ["icmp", "tcp 53", "udp 53", "udp 67-68", "udp 123", "udp 4752"])

    def test_with_no_road_at_all_a_network_is_shut(self):
        self.assertEqual(self.look(device="s")["ups"], {"state": "shut"})



@unittest.skipUnless(NODE, "node is not installed: the board's doors cannot be checked")
class DoorsTest(unittest.TestCase):
    """A machine's doors on the fog's board and in the details: one to a line, each with what its note says it is."""

    def ask(self, labels=(), notes=()) -> dict:
        done = subprocess.run([NODE, str(DOORS), json.dumps({"labels": list(labels), "notes": list(notes)})],
                              capture_output=True, text=True, check=True)
        return json.loads(done.stdout)

    def doors(self, *labels) -> list:
        return [(door["label"], door["group"]) for door in self.ask(labels=labels)["doors"]]

    def test_ports_said_together_stand_one_to_a_line(self):
        self.assertEqual(self.doors("tcp 5223, 5443"), [("tcp 5223", "tcp 5223, 5443"), ("tcp 5443", "tcp 5223, 5443")])

    def test_a_short_range_is_written_out_door_by_door_and_each_remembers_its_range(self):
        self.assertEqual(self.doors("tcp 25565-25567"), [
            ("tcp 25565", "tcp 25565-25567"), ("tcp 25566", "tcp 25565-25567"), ("tcp 25567", "tcp 25565-25567")])
        self.assertEqual([label for label, _ in self.doors("udp 67-68")], ["udp 67", "udp 68"])

    def test_a_long_range_stays_a_range_and_a_label_with_no_ports_stays_as_it_is(self):
        """No board lists 65,000 doors; icmp and a protocol on any port have no doors to count."""
        self.assertEqual([label for label, _ in self.doors("udp 0-52, 54-61, 69-122", "icmp", "tcp")],
                         ["udp 0-52", "udp 54", "udp 55", "udp 56", "udp 57", "udp 58", "udp 59", "udp 60", "udp 61",
                          "udp 69-122", "icmp", "tcp"])

    def test_a_note_is_said_whole_when_it_fits_and_by_what_it_names_when_it_does_not(self):
        long_note = "прокси DSM: сайты *.example.org. Гостям открыт ради Vaultwarden (vault.example.org)"
        rambling = "a note that goes on and on without ever naming what it is before a colon would"
        self.assertEqual(self.ask(notes=["Minecraft Java, minecraft-server", long_note, rambling, "", None])["gists"],
                         ["Minecraft Java, minecraft-server", "прокси DSM",
                          "a note that goes on and on without ever nam…", "", ""])


if __name__ == "__main__":
    unittest.main()
