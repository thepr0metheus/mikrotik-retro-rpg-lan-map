//! The tests of where the house goes: tests/test_destinations.py, case for case, with its values; then the order of names equal but for
//! case, a name that leaves no domain, and the page of services whole.

use super::*;
use crate::json_form::JsonForm;
use crate::overseas::Whose;
use crate::traffic::{Called, Walk};

/// A walk to the sea, as `tests/test_destinations.py` writes one: nameless, houseless, once.
struct Sample(Trip);

impl Sample {
    fn to(address: &str) -> Self {
        let walk = Walk {
            to: address.to_string(),
            called: Called::Unnamed,
            road: Roads::INTERNET.to_string(),
            port: "443".to_string(),
            protocol: "tcp".to_string(),
            count: 1,
        };
        Self(Trip { walk, about: None, whose: Whose { house: None, guessed: true, by: None } })
    }

    fn named(mut self, name: &str) -> Self {
        self.0.walk.called = Called::Now(name.to_string());
        self
    }

    fn remembered(mut self, name: &str) -> Self {
        self.0.walk.called = Called::Remembered(name.to_string());
        self
    }

    fn house(mut self, house: &'static str, by: By) -> Self {
        self.0.whose = Whose { house: Some(house), guessed: by != By::Name, by: Some(by) };
        self
    }

    fn times(mut self, count: usize) -> Self {
        self.0.walk.count = count;
        self
    }

    fn at(mut self, road: &str) -> Self {
        self.0.walk.road = road.to_string();
        self
    }
}

/// The one who walks in these tests, unless a test says who.
const WALKER: &str = "192.168.88.10";

fn all(walks: Vec<(&str, Vec<Sample>)>) -> Destinations {
    Destinations::of(
        &walks.into_iter().map(|(ip, walks)| (ip.to_string(), walks.into_iter().map(|walk| walk.0).collect())).collect(),
    )
}

fn of(walks: Vec<Sample>) -> Destinations {
    all(vec![(WALKER, walks)])
}

/// The known lines as Python's page read them: it never said who goes there, and the tests of that stand apart.
fn known(walks: Vec<Sample>) -> Value {
    let mut lines = of(walks).payload()["known"].clone();
    for line in lines.as_array_mut().unwrap() {
        line.as_object_mut().unwrap().remove("visitors").unwrap();
    }
    lines
}

fn who(walks: Vec<Sample>) -> Vec<String> {
    of(walks).known.into_iter().map(|one| one.who).collect()
}

// --- tests/test_destinations.py: KnownTest --------------------------------------------------------------------------------------------

#[test]
fn a_house_named_by_a_name_is_the_answer() {
    assert_eq!(
        known(vec![Sample::to("142.250.1.1").named("rr2.sn-x.googlevideo.com").house("YouTube", By::Name)]),
        json!([{"who": "YouTube", "by": "name", "count": 1, "addresses": 1}])
    );
}

/// A hundred hostnames of one service make one line.
#[test]
fn a_name_without_a_house_is_grouped_by_its_domain() {
    assert_eq!(
        known(vec![
            Sample::to("34.149.66.165").remembered("http-intake.logs.us5.datadoghq.com"),
            Sample::to("34.149.66.166").named("browser-intake.us5.datadoghq.com").times(2),
        ]),
        json!([{"who": "datadoghq.com", "by": "name", "count": 3, "addresses": 2}])
    );
}

/// The name was given to this very address, the block only to the street.
#[test]
fn a_remembered_name_outranks_the_block() {
    assert_eq!(
        known(vec![Sample::to("34.149.66.165").remembered("http-intake.logs.us5.datadoghq.com").house("Google", By::Block)]),
        json!([{"who": "datadoghq.com", "by": "memory", "count": 1, "addresses": 1}])
    );
}

#[test]
fn the_block_is_the_last_answer_and_says_so() {
    assert_eq!(
        known(vec![Sample::to("142.251.151.6").house("Google", By::Block)]),
        json!([{"who": "Google", "by": "block", "count": 1, "addresses": 1}])
    );
}

#[test]
fn a_line_says_the_surest_way_any_of_its_walks_was_known() {
    let lines = known(vec![
        Sample::to("142.251.151.6").house("Google", By::Block),
        Sample::to("142.250.1.1").named("www.google.com").house("Google", By::Name),
    ]);
    assert_eq!(lines[0]["by"], "name");
}

#[test]
fn the_busiest_come_first() {
    assert_eq!(
        who(vec![
            Sample::to("1.1.1.1").house("Cloudflare", By::Block),
            Sample::to("17.57.1.1").house("Apple", By::Block).times(5)
        ]),
        ["Apple", "Cloudflare"]
    );
}

// --- tests/test_destinations.py: UnknownTest ------------------------------------------------------------------------------------------

#[test]
fn what_nothing_can_name_is_listed_not_passed_over() {
    let payload = of(vec![Sample::to("46.49.10.17").times(2), Sample::to("84.200.39.139")]).payload();
    let line = |ip: &str, count: usize| json!({"ip": ip, "count": count, "visitors": [{"ip": WALKER, "count": count}]});
    assert_eq!(payload["unknown"], json!([line("46.49.10.17", 2), line("84.200.39.139", 1)]));
    assert_eq!(payload["known"], json!([]));
}

/// An address at home is named by whoever lives at it, not by this page.
#[test]
fn a_walk_at_home_is_neither() {
    assert_eq!(of(vec![Sample::to("192.168.20.10").at("vlan20_nas")]).payload(), json!({"known": [], "unknown": []}));
}

#[test]
fn the_list_stops_where_it_would_turn_into_a_log() {
    let walks = (1..60).map(|last| Sample::to(&format!("203.0.113.{last}"))).collect();
    assert_eq!(of(walks).unknown.len(), Destinations::UNKNOWN_MOST);
}

// --- who goes there -------------------------------------------------------------------------------------------------------------------

/// Each line says whose its connections are, the busiest first; one who goes there by several addresses or hostnames is one visitor.
#[test]
fn a_line_says_who_goes_there_and_how_often() {
    let found = all(vec![
        ("192.168.88.10", vec![Sample::to("142.250.1.1").named("www.google.com").house("Google", By::Name)]),
        (
            "192.168.88.11",
            vec![
                Sample::to("142.250.1.1").named("mail.google.com").house("Google", By::Name).times(2),
                Sample::to("142.251.151.6").house("Google", By::Block).times(3),
                Sample::to("203.0.113.9"),
            ],
        ),
        ("192.168.88.12", vec![Sample::to("203.0.113.9").times(4), Sample::to("192.168.20.10").at("vlan20_nas")]),
    ])
    .payload();
    assert_eq!(
        found["known"],
        json!([{"who": "Google", "by": "name", "count": 6, "addresses": 2,
                "visitors": [{"ip": "192.168.88.11", "count": 5}, {"ip": "192.168.88.10", "count": 1}]}])
    );
    assert_eq!(
        found["unknown"],
        json!([{"ip": "203.0.113.9", "count": 5,
                "visitors": [{"ip": "192.168.88.12", "count": 4}, {"ip": "192.168.88.11", "count": 1}]}])
    );
}

// --- what Rust must keep as Python kept it ------------------------------------------------------------------------------------------

/// Equally busy lines stand by their names whatever the case: by bytes, "Cloudflare" would come before "apple.com".
#[test]
fn equally_busy_lines_stand_by_name_whatever_the_case() {
    assert_eq!(
        who(vec![
            Sample::to("1.1.1.1").house("Cloudflare", By::Block),
            Sample::to("2.2.2.2").named("zeta.com"),
            Sample::to("3.3.3.3").named("www.apple.com"),
        ]),
        ["apple.com", "Cloudflare", "zeta.com"]
    );
}

/// Names equal but for case keep the order they were met in, as Python's counter kept them.
#[test]
fn names_equal_but_for_case_keep_the_order_they_were_met() {
    assert_eq!(who(vec![Sample::to("1.1.1.1").named("zoom"), Sample::to("2.2.2.2").house("Zoom", By::Block)]), ["zoom", "Zoom"]);
    assert_eq!(who(vec![Sample::to("2.2.2.2").house("Zoom", By::Block), Sample::to("1.1.1.1").named("zoom")]), ["Zoom", "zoom"]);
}

/// A name of dots leaves no domain: nothing names the far end, and the block is not asked after a name, as Python never asked it.
#[test]
fn a_name_that_leaves_no_domain_names_nobody() {
    let payload = of(vec![Sample::to("1.1.1.1").named(".").house("Cloudflare", By::Block)]).payload();
    let line = json!({"ip": "1.1.1.1", "count": 1, "visitors": [{"ip": WALKER, "count": 1}]});
    assert_eq!(payload, json!({"known": [], "unknown": [line]}));
}

/// Nothing to list is the empty page of Python's `Destinations()`; the page of services says when and why, after the lists.
#[test]
fn the_page_of_services_holds_the_lists_then_when_and_why() {
    assert_eq!(Destinations::default().payload(), json!({"known": [], "unknown": []}));
    let houses = of(vec![Sample::to("203.0.113.9")]).houses("2026-09-20T05:35:49+00:00", "");
    assert_eq!(
        JsonForm::TEXT.write(&houses),
        concat!(
            r#"{"known": [], "unknown": [{"ip": "203.0.113.9", "count": 1, "visitors": [{"ip": "192.168.88.10", "count": 1}]}], "#,
            r#""taken": "2026-09-20T05:35:49+00:00", "missing": ""}"#
        )
    );
}
