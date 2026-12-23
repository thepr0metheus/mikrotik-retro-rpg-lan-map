//! The tests of the picture: tests/test_view.py over the real snapshot; the parts of tests/test_remembering.py that read the picture; the
//! story of tests/test_scribe.py, told from the real lump; the page of services as tests/test_server.py asks it, as values; and what the
//! server reads besides the lump.

use super::*;
use crate::roads::RuleRef;
use crate::samples::Samples as S;
use crate::scribe::Scribe;
use crate::tongue::Shelf;

const FAR: &str = "203.0.113.5";
const EARLIER: &str = "2026-09-20T05:00:00+00:00";

fn shelf() -> Shelf {
    Shelf::of([
        ("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap()),
        ("ru".to_string(), serde_json::from_str(include_str!("../../../web/lang/ru.json")).unwrap()),
    ])
}

/// Everything a picture borrows, held together: no atlas, nothing before, nothing remembered, English, until a test says otherwise.
struct Easel {
    snapshot: Snapshot,
    before: Option<Snapshot>,
    atlas: Atlas,
    sprites: Sprites,
    tongue: Tongue,
    overseas: Overseas,
    memory: Memory,
}

impl Easel {
    fn of(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            before: None,
            atlas: Atlas::empty(),
            sprites: Sprites::of(&serde_json::from_str(include_str!("../../../web/sprites.json")).unwrap()).unwrap(),
            tongue: shelf().tongue("en"),
            overseas: Overseas::new(),
            memory: Memory::default(),
        }
    }

    fn atlas(mut self, atlas: Atlas) -> Self {
        self.atlas = atlas;
        self
    }

    fn remembering(mut self, name: &str, address: &str) -> Self {
        self.memory = self.memory.learned(&[cached(name, address)], EARLIER);
        self
    }

    fn view(&self) -> View<'_> {
        View::of(&self.snapshot, &self.atlas, &self.sprites, self.before.as_ref(), &self.tongue, &self.overseas, &self.memory)
            .unwrap()
    }

    fn payload(&self) -> Value {
        self.view().payload()
    }
}

fn cached(name: &str, data: &str) -> Value {
    json!({"name": name, "data": data, "type": "A", "ttl": "00:01:00"})
}

fn list<'v>(value: &'v Value, key: &str) -> &'v Vec<Value> {
    value[key].as_array().unwrap()
}

fn fields(table: Value) -> Map<String, Value> {
    table.as_object().unwrap().clone()
}

// --- tests/test_view.py ---------------------------------------------------------------------------------------------------------------

#[test]
fn every_road_leads_somewhere_the_page_knows() {
    let payload = Easel::of(S::fixture()).payload();
    let mut known: BTreeSet<&str> = list(&payload, "segments").iter().map(|segment| segment["key"].as_str().unwrap()).collect();
    known.extend([Roads::INTERNET, Roads::ROUTER]);
    for road in list(&payload, "roads") {
        assert!(known.contains(road["source"].as_str().unwrap()), "{}", road["source"]);
        assert!(known.contains(road["target"].as_str().unwrap()), "{}", road["target"]);
    }
}

#[test]
fn each_shut_piece_comes_with_the_rules_that_shut_it() {
    let payload = Easel::of(S::fixture()).payload();
    let pier = list(&payload, "roads")
        .iter()
        .find(|road| road["source"] == "vlan40_homenet" && road["target"] == Roads::INTERNET)
        .unwrap();
    let parts = list(pier, "shutParts");
    assert!(!parts.is_empty());
    assert_eq!(parts.iter().map(|part| part["where"].as_str().unwrap()).collect::<Vec<_>>().join(", "), pier["shutTo"]);
    for part in parts {
        assert!(!list(part, "by").is_empty(), "a piece shut by nobody: {}", part["where"]);
    }
}

#[test]
fn the_yard_beyond_the_gate_is_marked_and_called_so() {
    let payload = Easel::of(S::fixture()).payload();
    let beyond: Vec<(&str, &str)> = list(&payload, "segments")
        .iter()
        .filter(|segment| segment["outside"] == true)
        .map(|segment| (segment["network"].as_str().unwrap(), segment["title"].as_str().unwrap()))
        .collect();
    assert_eq!(beyond, [("192.168.0.0/24", "beyond the gateway")]);
}

#[test]
fn each_castle_gets_its_own_colour() {
    let payload = Easel::of(S::fixture()).payload();
    let colours: Vec<&str> = list(&payload, "segments").iter().map(|segment| segment["colour"].as_str().unwrap()).collect();
    assert_eq!(colours.iter().collect::<BTreeSet<_>>().len(), colours.len());
}

#[test]
fn the_one_in_two_subnets_is_marked_as_standing_in_both() {
    let payload = Easel::of(S::fixture()).payload();
    let twins: Vec<&Value> = list(&payload, "devices").iter().filter(|device| device["twin"] == true).collect();
    assert_eq!(twins.len(), 1);
    assert_eq!(list(twins[0], "homes").len(), 2);
}

/// Python's `Atlas(...)` as written by hand: a kind stays as it is written, as `with_device` keeps it.
#[test]
fn the_atlas_names_a_castle_and_a_device() {
    let atlas = Atlas::empty()
        .with_segment("bridge_main", &fields(json!({"title": "Home", "colour": "#123456"})))
        .with_device("192.168.88.200", &fields(json!({"name": "NAS", "kind": "NAS"})));
    let payload = Easel::of(S::fixture()).atlas(atlas).payload();
    let home = list(&payload, "segments").iter().find(|segment| segment["key"] == "bridge_main").unwrap();
    assert_eq!((&home["title"], &home["colour"]), (&json!("Home"), &json!("#123456")));
    assert!(list(&payload, "devices").iter().any(|device| device["name"] == "NAS" && device["kind"] == "NAS"));
}

#[test]
fn a_kind_without_a_picture_is_named_not_hidden() {
    let atlas = Atlas::empty().with_device("192.168.88.200", &fields(json!({"kind": "тостер"})));
    let payload = Easel::of(S::fixture()).atlas(atlas).payload();
    let toaster = list(&payload, "devices").iter().find(|device| device["kind"] == "тостер").unwrap();
    assert_eq!(toaster["known"], false);
    assert!(list(&payload, "notes").iter().any(|note| note.as_str().unwrap().contains("тостер")));
}

// --- tests/test_remembering.py, the picture's part ------------------------------------------------------------------------------------

/// A home with one laptop talking to FAR, and whatever the router's cache holds.
fn world(cache: Value) -> Snapshot {
    S::snapshot(json!({
        "ip/address": [S::home(), S::lab()], "interface/list/member": S::members(), "ip/dhcp-server": S::servers(),
        "ip/dhcp-server/lease": [S::lease("192.168.88.10", "home", "AA:BB:CC:00:00:10", "laptop")],
        "ip/firewall/connection": [{"src-address": "192.168.88.10:51234", "dst-address": format!("{FAR}:443"), "protocol": "tcp"}],
        "ip/dns/cache": cache,
    }))
}

fn walks_to(payload: &Value, address: &str) -> Vec<Value> {
    let trips = payload["traffic"]["trips"].as_object().unwrap();
    trips.values().flat_map(|walks| walks.as_array().unwrap()).filter(|walk| walk["to"] == address).cloned().collect()
}

#[test]
fn the_map_signs_an_address_from_memory_once_the_cache_let_go() {
    let payload = Easel::of(world(json!([]))).remembering("far.example.com", FAR).payload();
    let walks = walks_to(&payload, FAR);
    assert_eq!(walks.len(), 1);
    assert_eq!((&walks[0]["name"], &walks[0]["remembered"]), (&json!("far.example.com"), &json!(true)));
}

#[test]
fn the_cache_now_outranks_memory() {
    let payload = Easel::of(world(json!([cached("now.example.com", FAR)]))).remembering("then.example.com", FAR).payload();
    let walks = walks_to(&payload, FAR);
    assert_eq!(walks.len(), 1);
    assert_eq!((&walks[0]["name"], &walks[0]["remembered"]), (&json!("now.example.com"), &json!(false)));
}

/// Nobody signs anything: the moment the router's name is remembered, it is known.
#[test]
fn an_address_with_a_name_moves_from_unknown_to_known_by_itself() {
    let unknown = Easel::of(world(json!([]))).view().houses();
    assert_eq!((&unknown["unknown"][0]["ip"], list(&unknown, "unknown").len()), (&json!(FAR), 1));
    let known = Easel::of(world(json!([]))).remembering("far.example.com", FAR).view().houses();
    assert_eq!(known["unknown"], json!([]));
    let line = &known["known"][0];
    assert_eq!((&line["who"], &line["by"], list(&known, "known").len()), (&json!("example.com"), &json!("memory"), 1));
}

// --- tests/test_scribe.py: the story, told from the real lump --------------------------------------------------------------------------

/// The telling is built from a real snapshot: an invented one hides what life looks like.
fn story() -> (Value, String, Tongue) {
    let easel = Easel::of(S::fixture());
    let payload = easel.payload();
    let text = Scribe::of(&payload, &easel.tongue).markdown();
    (payload, text, easel.tongue)
}

#[test]
fn the_story_says_when_it_was_taken() {
    let (payload, text, _) = story();
    assert!(text.contains(payload["taken"].as_str().unwrap()));
}

#[test]
fn the_story_names_every_network_with_its_addresses() {
    let (payload, text, _) = story();
    for segment in list(&payload, "segments") {
        assert!(text.contains(segment["network"].as_str().unwrap()), "{}", segment["key"]);
        assert!(text.contains(segment["title"].as_str().unwrap()), "{}", segment["key"]);
    }
}

/// Listing the bans is pointless: there are more of them than permissions, and one rule.
#[test]
fn the_story_leaves_closed_roads_out_and_says_they_are_closed() {
    let (payload, text, _) = story();
    assert!(list(&payload, "roads").iter().any(|road| road["width"] == "shut"), "the sample should hold shut roads");
    assert!(text.contains("Whatever is not in this table is forbidden"));
}

#[test]
fn the_story_holds_every_open_road() {
    let (payload, text, tongue) = story();
    for road in list(&payload, "roads").iter().filter(|road| road["width"] != "shut") {
        let target = Scribe::of(&payload, &tongue).title(road["target"].as_str().unwrap());
        assert!(text.contains(&target), "{}→{}", road["source"], road["target"]);
    }
}

#[test]
fn the_story_lists_devices_with_their_addresses() {
    let (payload, text, _) = story();
    let named: Vec<&str> =
        list(&payload, "devices").iter().map(|device| device["name"].as_str().unwrap()).filter(|name| !name.is_empty()).collect();
    for name in named.iter().take(5) {
        assert!(text.contains(name), "{name}");
    }
}

#[test]
fn the_story_says_what_was_not_understood_out_loud() {
    assert!(story().1.contains("What the map could not read"));
}

#[test]
fn the_story_points_at_the_machine_readable_twin() {
    assert!(story().1.contains("/api/map"));
}

#[test]
fn the_story_is_markdown_with_tables() {
    let text = story().1;
    assert!(text.starts_with("# "));
    assert!(text.contains("|---|"));
}

// --- tests/test_server.py's page of services and signpost, as values -------------------------------------------------------------------

/// The fixture with live connections in it: the fixture itself holds none.
fn with_walk(source: &str, targets: &[&str], cache: &[(&str, &str)]) -> Snapshot {
    let mut payload = S::fixture().payload();
    let links: Vec<Value> = targets
        .iter()
        .map(
            |target| json!({"src-address": format!("{source}:51234"), "dst-address": format!("{target}:443"), "protocol": "tcp"}),
        )
        .collect();
    payload["tables"]["ip/firewall/connection"] = Value::Array(links);
    payload["tables"]["ip/dns/cache"] =
        cache.iter().map(|(name, data)| json!({"name": name, "data": data, "type": "A"})).collect();
    Snapshot::from_payload(&payload).unwrap()
}

/// Nothing on it is typed: every line is a far end of the live walks, named or not.
#[test]
fn the_page_of_houses_lists_who_is_known_and_who_is_not() {
    let taken =
        with_walk("192.168.88.2", &["213.157.200.141", "203.0.113.9"], &[("rr2.sn-h5bupjvh.googlevideo.com", "213.157.200.141")]);
    let houses = Easel::of(taken).view().houses();
    let visitors = json!([{"ip": "192.168.88.2", "count": 1}]);
    assert_eq!(houses["known"], json!([{"who": "YouTube", "by": "name", "count": 1, "addresses": 1, "visitors": visitors}]));
    assert_eq!(houses["unknown"], json!([{"ip": "203.0.113.9", "count": 1, "visitors": visitors}]));
    assert_eq!(houses["missing"], "");
    assert_eq!(houses["taken"], S::fixture().taken());
}

/// That cache stands in a provider's own network, and it is still YouTube.
#[test]
fn a_name_the_router_resolved_beats_a_guess_by_range() {
    let taken = with_walk("192.168.88.2", &["213.157.200.141"], &[("rr2.sn-h5bupjvh.googlevideo.com", "213.157.200.141")]);
    let payload = Easel::of(taken).payload();
    let walk = &walks_to(&payload, "213.157.200.141")[0];
    assert_eq!(walk["name"], "rr2.sn-h5bupjvh.googlevideo.com");
    assert_eq!((&walk["house"], &walk["guessed"]), (&json!("YouTube"), &json!(false)));
}

/// One reckoning for both: the signpost's planks are the top of the known list.
#[test]
fn the_signpost_names_the_busiest_far_ends_as_the_services_page_does() {
    let taken =
        with_walk("192.168.88.2", &["213.157.200.141", "203.0.113.9"], &[("rr2.sn-h5bupjvh.googlevideo.com", "213.157.200.141")]);
    let easel = Easel::of(taken);
    let view = easel.view();
    let known: Vec<Value> = list(&view.houses(), "known").iter().map(|one| one["who"].clone()).collect();
    assert_eq!(known, [json!("YouTube")]);
    assert_eq!(list(&view.payload(), "signpost"), &known);
}

/// A blank plank rather than a guessed name, and the reason there is nothing to read.
#[test]
fn with_no_connections_the_signpost_names_nobody() {
    let view_of = Easel::of(S::fixture());
    let view = view_of.view();
    assert_eq!(view.payload()["signpost"], json!([]));
    assert_eq!(view.houses()["missing"], "live connections were not taken in this snapshot");
}

// --- what the server reads besides the lump ------------------------------------------------------------------------------------------

/// The gate, the list of addresses and the page of services read the very network, roads and walks the lump was drawn from.
#[test]
fn the_server_reads_what_the_lump_was_drawn_from() {
    let taken = with_walk("192.168.88.2", &["213.157.200.141", "203.0.113.9"], &[]);
    let easel = Easel::of(taken);
    let view = easel.view();
    let network = Network::of(&easel.snapshot, &easel.atlas).unwrap();
    assert_eq!(view.network(), &network);
    assert_eq!(view.roads(), &Roads::of(&easel.snapshot, &network).unwrap());
    let payload = view.payload();
    let trips: Vec<&String> = payload["traffic"]["trips"].as_object().unwrap().keys().collect();
    assert_eq!(view.trips().keys().collect::<Vec<_>>(), trips);
    assert_eq!(view.destinations(), &Destinations::of(view.trips()));
    assert_eq!(view.houses(), view.destinations().houses(view.network().taken.as_str(), ""));
}

/// Each code that stands for a word has that word in every language, said in the picture's own; nothing else turns into one. English
/// spells "nobody" as its code, so the words are checked in Russian, where no code reads as a word.
#[test]
fn a_code_that_stands_for_a_word_becomes_one_in_every_language() {
    let shelf = shelf();
    let mut easel = Easel::of(S::fixture());
    easel.tongue = shelf.tongue("ru");
    let view = easel.view();
    for (code, key) in View::PLAIN {
        for language in ["en", "ru"] {
            assert!(shelf.tongue(language).has(key), "{language}: {key}");
        }
        assert_eq!(view.word(code), shelf.tongue("ru").say(key, &[]));
        assert_ne!(view.word(code), code, "{code}");
    }
    assert_eq!(view.word("192.168.88.0/24"), "192.168.88.0/24");
    assert_eq!(view.word("443"), "443");
}

/// By the caption when it is the only one, which a human can search for safely; by the id when two rules share it; none without an id.
#[test]
fn a_rule_is_removed_by_its_caption_only_when_no_other_rule_shares_it() {
    let rule = |comment: &str, id: &str| json!({"chain": "forward", "action": "drop", "comment": comment, ".id": id});
    let taken =
        S::snapshot(json!({"ip/firewall/filter": [rule("twin", "*1"), rule("twin", "*2"), rule("alone", "*3"), rule("", "*4")]}));
    let easel = Easel::of(taken);
    let view = easel.view();
    let named = |comment: &str, id: &str| RuleRef {
        table: Table::Filter,
        index: 0,
        action: "drop".into(),
        comment: comment.into(),
        packets: 1,
        id: id.into(),
    };
    assert_eq!(view.command(&named("alone", "*3")).as_deref(), Some("/ip firewall filter remove [find comment=\"alone\"]"));
    assert_eq!(view.command(&named("twin", "*1")).as_deref(), Some("/ip firewall filter remove *1"));
    assert_eq!(view.command(&named("", "*4")).as_deref(), Some("/ip firewall filter remove *4"));
    assert_eq!(view.command(&named("alone", "")), None);
    assert_eq!(view.rule(&named("alone", ""))["command"], "");
    let counted = |comment: &str, many: usize| ((Table::Filter, comment.to_string()), many);
    assert_eq!(view.comments(), &BTreeMap::from([counted("alone", 1), counted("twin", 2)]));
}

/// The filter and the address translation number their rules apart, and one caption may stand in both. The line goes to the table the rule
/// stands in, and what the other table holds changes nothing in it.
#[test]
fn a_rule_is_removed_from_its_own_table() {
    let row = |chain: &str, action: &str, comment: &str, id: &str| json!({"chain": chain, "action": action, "comment": comment, ".id": id});
    let pass = |comment: &str, id: &str| row("forward", "accept", comment, id);
    let rename = |comment: &str, id: &str| row("srcnat", "masquerade", comment, id);
    let payload = Easel::of(S::snapshot(json!({
        "ip/address": [S::home(), S::lab()], "interface/list/member": S::members(),
        "ip/firewall/filter": [pass("vpn", "*7"), pass("twin", "*8")],
        "ip/firewall/nat": [rename("vpn", "*7"), rename("twin", "*8"), rename("twin", "*9"), rename("", "*A")],
    })))
    .payload();
    let lines = |of: &Value, key: &str| {
        list(of, key).iter().map(|rule| rule["command"].as_str().unwrap().to_string()).collect::<Vec<_>>()
    };
    let renaming = [
        "/ip firewall nat remove [find comment=\"vpn\"]",
        "/ip firewall nat remove *8",
        "/ip firewall nat remove *9",
        "/ip firewall nat remove *A",
    ];
    let road =
        list(&payload, "roads").iter().find(|road| road["source"] == "vlan20_lab" && road["target"] == "bridge_main").unwrap();
    assert_eq!(lines(road, "renamed"), renaming);
    assert_eq!(lines(&road["openings"][0], "rules"), ["/ip firewall filter remove [find comment=\"vpn\"]"]);
    let findings: Vec<&Value> = list(&payload, "findings").iter().filter(|finding| finding["kind"] == "renamed").collect();
    assert!(!findings.is_empty());
    assert!(findings.iter().all(|finding| lines(finding, "rules") == renaming));
}

/// The journal gathers the changes by kind and leads to the device that changed: neither is to be guessed from a sentence.
#[test]
fn a_change_says_what_kind_it_is_and_whose() {
    let lease = |status: &str| S::lease_with("192.168.88.10", "home", "AA:BB:CC:00:00:01", "phone", json!({"status": status}));
    let world = |lease: Value, rules: Value| {
        S::snapshot(json!({"ip/address": [S::home()], "ip/dhcp-server": S::servers(), "interface/list/member": S::members(),
                           "ip/dhcp-server/lease": [lease], "ip/firewall/filter": rules}))
    };
    let mut easel = Easel::of(world(lease("bound"), json!([S::rule("drop", "forward", "1", json!({"comment": "nobody"}))])));
    easel.before = Some(world(lease("waiting"), json!([])));
    for (code, back, rule) in
        [("en", "phone (192.168.88.10)", "forward drop «nobody»"), ("ru", "phone (192.168.88.10)", "forward drop «nobody»")]
    {
        easel.tongue = shelf().tongue(code);
        let changes = easel.payload()["changes"].clone();
        assert_eq!(list(&changes, "lines").len(), 2);
        assert_eq!(
            changes["news"],
            json!([{"kind": "came-online", "what": back, "device": "AA:BB:CC:00:00:01"}, {"kind": "rule-new", "what": rule, "device": ""}])
        );
    }
}

/// A finding on a road names its ends as the lump names every road; one about rules alone has no road, and says so.
#[test]
fn a_finding_names_the_road_it_speaks_of() {
    let payload = Easel::of(S::fixture()).payload();
    let ends = |road: &Value| (road["source"].clone(), road["target"].clone());
    let roads: Vec<(Value, Value)> = list(&payload, "roads").iter().map(ends).collect();
    let (on_roads, on_rules): (Vec<&Value>, Vec<&Value>) = list(&payload, "findings")
        .iter()
        .partition(|finding| ["no-rule", "mossy", "renamed"].contains(&finding["kind"].as_str().unwrap()));
    assert!(!on_roads.is_empty() && !on_rules.is_empty());
    assert!(on_roads.iter().all(|finding| roads.contains(&ends(&finding["road"]))));
    assert!(on_rules.iter().all(|finding| finding["road"].is_null()));
}

/// A snapshot before that cannot be read is a refusal, as this one's would be: never a picture with a hole in it.
#[test]
fn a_snapshot_before_that_cannot_be_read_is_a_refusal() {
    let mut easel = Easel::of(S::fixture());
    easel.before = Some(S::snapshot(json!({"ip/address": [{"interface": "bridge_main", "network": "192.168.88.0"}]})));
    let refused = View::of(
        &easel.snapshot,
        &easel.atlas,
        &easel.sprites,
        easel.before.as_ref(),
        &easel.tongue,
        &easel.overseas,
        &easel.memory,
    )
    .unwrap_err();
    assert!(refused.0.contains("address"), "{}", refused.0);
}
