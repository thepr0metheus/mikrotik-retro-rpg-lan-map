//! The tests of `containers`: those of tests/test_containers.py, case for case — the watcher's round with Docker's answers given as values,
//! the map's telling with the dictionaries of web/lang — then the edges of a file broken by hand. Each value as python3.14 gives it.

use super::*;
use crate::json_form::JsonForm;
use crate::listening::Listening;
use crate::tongue::Shelf;
use crate::value_text::ValueText;
use serde_json::json;

/// 2026-09-28T12:00:00+00:00.
const TAKEN: f64 = 1_790_596_800.0;
const MINUTE: f64 = 60.0;
const HOUR: f64 = 3600.0;
const MAP_ID: &str = "a1b2c3d4e5f60000000000000000000000000000000000000000000000000000";
const SECRET: &str = "hunter2-do-not-leak";
const STARTED: &str = "2026-09-28T09:30:00.123456789Z";

/// A row of GET /containers/json, with the fields that must never leave Docker in it too. `compose`: project, service, folder.
#[allow(clippy::too_many_arguments, reason = "the row of tests/test_containers.py, field for field")]
fn listed(
    cid: &str,
    name: &str,
    image: &str,
    state: &str,
    compose: [&str; 3],
    network: &str,
    ports: Value,
    served: &str,
) -> Value {
    let mut labels = json!({"maintainer": SECRET, "com.docker.compose.config-hash": SECRET});
    if !served.is_empty() {
        labels["arpa.home.lan.name"] = json!(served);
    }
    let [project, service, folder] = compose;
    if !project.is_empty() {
        labels["com.docker.compose.project"] = json!(project);
        labels["com.docker.compose.service"] = json!(service);
        labels["com.docker.compose.project.working_dir"] = json!(folder);
    }
    json!({"Id": cid, "Names": [format!("/{name}")], "Image": image, "State": state, "Status": "Up 2 hours",
           "Command": format!("run --token {SECRET}"), "Labels": labels, "Ports": ports, "HostConfig": {"NetworkMode": network},
           "Mounts": [{"Source": format!("/volume1/{SECRET}")}]})
}

fn inspected(health: &str, exit_code: i64, restarts: i64) -> Value {
    let mut state = json!({"StartedAt": STARTED, "FinishedAt": "0001-01-01T00:00:00Z", "ExitCode": exit_code});
    if !health.is_empty() {
        state["Health"] = json!({"Status": health, "Log": [{"Output": SECRET}]});
    }
    json!({"State": state, "RestartCount": restarts, "Config": {"Env": [format!("TOKEN={SECRET}")], "Cmd": ["serve", SECRET]}})
}

/// Docker's answers as the watcher hears them: /info, the list, and each container inspected.
struct Answers {
    info: Value,
    listed: Value,
    inspected: Vec<Value>,
}

fn docker() -> Answers {
    let plane = ["plane", "web", "/volume1/docker/plane"];
    let ports = json!([{"IP": "0.0.0.0", "PrivatePort": 3000, "PublicPort": 8810, "Type": "tcp"},
                       {"IP": "::", "PrivatePort": 3000, "PublicPort": 8810, "Type": "tcp"}, {"PrivatePort": 9000, "Type": "tcp"}]);
    let rows = [
        listed(
            MAP_ID,
            "lan-map",
            "lan-map:latest",
            "running",
            ["lan-map", "lan-map", "/volume1/docker/lan-map"],
            "host",
            json!([]),
            "map.lan.example",
        ),
        listed(&"b".repeat(64), "plane-web", "makeplane/plane-frontend:v0.24.1", "running", plane, "bridge", ports, ""),
        listed(
            &"c".repeat(64),
            "plane-worker",
            "makeplane/plane-backend:v0.24.1",
            "exited",
            ["plane", "worker", "/volume1/docker/plane"],
            "bridge",
            json!([]),
            "",
        ),
        listed(
            &"d".repeat(64),
            "old-chat",
            "mattermost/mattermost:9.1",
            "exited",
            ["chat", "app", "/volume1/docker/chat"],
            "bridge",
            json!([]),
            "",
        ),
        listed(&"e".repeat(64), "stray", "alpine:3.20", "running", ["", "", ""], "bridge", json!([]), ""),
    ];
    Answers {
        info: json!({"Name": "NAS01", "OperatingSystem": "Synology DSM\n (containerized)", "ServerVersion": "24.0.2", "Labels": [SECRET]}),
        listed: Value::Array(rows.to_vec()),
        inspected: vec![
            inspected("healthy", 0, 0),
            inspected("starting", 0, 0),
            inspected("", 137, 3),
            inspected("", 0, 0),
            inspected("", 0, 0),
        ],
    }
}

fn folders(names: &[(&str, &str)]) -> Vec<(String, String)> {
    names.iter().map(|(folder, compose)| (folder.to_string(), compose.to_string())).collect()
}

#[test]
fn the_windows_list_of_folders_is_told_as_a_mounted_folder_is() {
    let answer = json!([{"folder": "plane", "compose": "docker-compose.yml"}, {"folder": "@eaDir", "compose": "compose.yaml"},
                        {"folder": ".hidden", "compose": "compose.yaml"}, {"folder": "Chat", "compose": "compose.yml"},
                        {"folder": "lan-map", "compose": "compose.yaml"}, {"folder": "#recycle", "compose": "compose.yaml"}]);
    let want = folders(&[("Chat", "compose.yml"), ("lan-map", "compose.yaml"), ("plane", "docker-compose.yml")]);
    assert_eq!(Round::folders_of(&answer).unwrap(), want);
    assert_eq!(Round::folders_of(&json!([])).unwrap(), folders(&[]));
}

#[test]
fn a_list_of_folders_the_window_never_answers_refuses_the_round() {
    for (answer, why) in [
        (json!({"folder": "x"}), "not a list"),
        (json!(["lan-map"]), "a folder that is no table"),
        (json!([{"compose": "compose.yaml"}]), "a folder with no name"),
        (json!([{"folder": "", "compose": "compose.yaml"}]), "a folder name that is no plain name"),
        (json!([{"folder": "a/b", "compose": "compose.yaml"}]), "a folder name that is no plain name"),
        (json!([{"folder": "x"}]), "a folder with no compose file"),
        (json!([{"folder": "x", "compose": "Dockerfile"}]), "a compose file by a name compose does not look for"),
    ] {
        assert_eq!(Round::folders_of(&answer), Err(Unexpected { asked: "/apps".to_string(), why }), "{answer}");
    }
}

/// The round of the watcher of tests/test_containers.py: these folders beside the map's, taken at `TAKEN`, no gate read.
fn round(folders: &[(String, String)], gate: Option<Value>) -> Value {
    let answers = docker();
    let round = Round {
        info: &answers.info,
        listed: &answers.listed,
        inspected: &answers.inspected,
        taken: TAKEN,
        every: 0,
        myself: &MAP_ID[..12],
        folders,
        gate,
    };
    round.snapshot().unwrap()
}

/// The snapshot of the map's side: four folders, each with a compose.yaml.
fn snapshot() -> Value {
    round(
        &folders(&[("chat", "compose.yaml"), ("lan-map", "compose.yaml"), ("plane", "compose.yaml"), ("xwiki", "compose.yaml")]),
        None,
    )
}

fn told(now: f64, snapshot: Value) -> Containers {
    Containers::new(Written::of(snapshot), now)
}

fn fresh() -> Containers {
    told(TAKEN + 5.0 * MINUTE, snapshot())
}

/// `{**base, **changes}`: a field already there keeps its place.
fn with(base: &Value, changes: Value) -> Value {
    let mut merged = base.clone();
    for (key, value) in changes.as_object().unwrap() {
        merged[key] = value.clone();
    }
    merged
}

fn container(snapshot: &Value, name: &str) -> Value {
    snapshot["containers"].as_array().unwrap().iter().find(|one| one["name"] == name).unwrap().clone()
}

fn shelf() -> Shelf {
    let book = |text: &str| serde_json::from_str::<Value>(text).unwrap();
    Shelf::of([
        ("en".to_string(), book(include_str!("../../../web/lang/en.json"))),
        ("ru".to_string(), book(include_str!("../../../web/lang/ru.json"))),
    ])
}

fn en(containers: &Containers) -> String {
    containers.markdown(&shelf().tongue("en"), &Listening::UNASKED)
}

fn ru(containers: &Containers) -> String {
    containers.markdown(&shelf().tongue("ru"), &Listening::UNASKED)
}

fn ports(listening: &[u16]) -> Listening {
    Listening::Ports(listening.iter().copied().collect())
}

// --- WatcherTest, the round without its files ------------------------------------------------------------------------------------------

/// Environment, command lines, mounts, other labels, health logs, compose files: none.
#[test]
fn nothing_secret_leaves_docker() {
    assert!(!JsonForm::TEXT.write(&snapshot()).contains(SECRET));
}

#[test]
fn a_container_is_told_by_its_own_fields() {
    let web = container(&snapshot(), "plane-web");
    assert_eq!(
        [&web["project"], &web["service"], &web["image"], &web["state"], &web["health"]],
        [&json!("plane"), &json!("web"), &json!("makeplane/plane-frontend:v0.24.1"), &json!("running"), &json!("starting")]
    );
    assert_eq!(web["ports"], json!(["8810\u{2192}3000/tcp"]), "published once, the unpublished one not at all");
    assert_eq!(web["host_ports"], json!([8810]), "the host's side, once");
    assert_eq!(web["finished"], json!(""), "Docker's year one means never");
}

#[test]
fn the_folders_beside_the_maps_are_found_by_the_watchers_own_labels() {
    let snapshot = round(
        &folders(&[
            ("chat", "compose.yml"),
            ("lan-map", "compose.yaml"),
            ("plane", "docker-compose.yml"),
            ("xwiki", "compose.yaml"),
        ]),
        None,
    );
    assert_eq!(snapshot["apps"], json!("/volume1/docker"));
    let names: Vec<&Value> = snapshot["folders"].as_array().unwrap().iter().map(|one| &one["folder"]).collect();
    assert_eq!(names, [&json!("chat"), &json!("lan-map"), &json!("plane"), &json!("xwiki")]);
    assert_eq!(
        snapshot["host"],
        json!({"name": "NAS01", "os": "Synology DSM (containerized)", "docker": "24.0.2"}),
        "one line each: DSM breaks its own OperatingSystem in two"
    );
}

#[test]
fn the_one_label_of_the_homes_own_is_copied_only_when_it_reads_as_a_name() {
    let snapshot = snapshot();
    assert_eq!(
        (&container(&snapshot, "lan-map")["served"], &container(&snapshot, "plane-web")["served"]),
        (&json!("map.lan.example"), &json!(""))
    );
    let label = |text: &str| Round::served(json!({"arpa.home.lan.name": text}).as_object());
    assert_eq!(label(&format!("x; {SECRET}")), "");
    assert_eq!(label(" Vault.LAN.example "), "vault.lan.example");
    assert_eq!(
        Round::served(json!({"arpa.home.lan.name": null}).as_object()),
        "none",
        "Python's str(None), lowered, reads as a name"
    );
}

/// What the gate part holds is tested beside the gate; here, that the round carries it when it was read.
#[test]
fn the_same_round_carries_dsms_gate_when_it_was_read() {
    assert!(snapshot().get("gate").is_none());
    let gate = json!({"missing": "gate.not-mounted", "doors": [], "firewall": {"missing": "gate.firewall-not-mounted"}});
    assert_eq!(round(&[], Some(gate.clone()))["gate"], gate);
}

#[test]
fn the_snapshot_lies_in_the_file_as_the_python_watcher_wrote_it() {
    // The head of `json.dump(snapshot, ensure_ascii=False, indent=1)` of the same round, as python3.14 wrote it.
    let written = JsonForm::TEXT.indented(1).write(&snapshot());
    let head = "{\n \"taken\": \"2026-09-28T12:00:00+00:00\",\n \"every\": 0,\n \"host\": {\n  \"name\": \"NAS01\",\n  \"os\": \"Synology DSM (containerized)\",\n  \"docker\": \"24.0.2\"\n },\n \"apps\": \"/volume1/docker\",\n \"folders\": [\n  {\n   \"folder\": \"chat\",\n   \"compose\": \"compose.yaml\"\n  },";
    assert!(written.starts_with(head), "{written}");
    let order: Vec<&str> = written.lines().filter_map(|line| line.strip_prefix("   \"name\": ")).collect();
    assert_eq!(
        order,
        ["\"stray\",", "\"old-chat\",", "\"lan-map\",", "\"plane-web\",", "\"plane-worker\","],
        "by project, service, name"
    );
}

#[test]
fn the_watchers_own_folder_is_found_by_its_hostname_and_without_one_there_is_none() {
    let answers = docker();
    let snapshot = |myself: &str| {
        Round {
            info: &answers.info,
            listed: &answers.listed,
            inspected: &answers.inspected,
            taken: TAKEN,
            every: 60,
            myself,
            folders: &[],
            gate: None,
        }
        .snapshot()
        .unwrap()["apps"]
            .clone()
    };
    assert_eq!((snapshot(&MAP_ID[..12]), snapshot("ffff"), snapshot("")), (json!("/volume1/docker"), json!(""), json!("")));
}

#[test]
fn an_answer_docker_never_gives_refuses_the_round() {
    let answers = docker();
    let refused = |info: &Value, listed: &Value, inspected: &[Value]| {
        Round { info, listed, inspected, taken: TAKEN, every: 0, myself: "", folders: &[], gate: None }
            .snapshot()
            .unwrap_err()
            .to_string()
    };
    assert_eq!(refused(&json!([]), &answers.listed, &answers.inspected), "/info: not a table");
    assert_eq!(refused(&answers.info, &json!({}), &[]), "/containers/json?all=1: not a list");
    assert_eq!(
        refused(&answers.info, &json!([{"Names": ["/x"]}]), &[json!({})]),
        "/containers/json?all=1: a container with no Id"
    );
    assert_eq!(refused(&answers.info, &json!([{"Id": "abc"}]), &[json!(null)]), "/containers/abc/json: not a table");
    assert_eq!(
        refused(&answers.info, &json!([{"Id": "abc"}]), &[]),
        "/containers/json?all=1: a container listed and not inspected"
    );
    assert_eq!(
        Round::inspections(&json!([{"Id": "abc"}, {"Id": "def"}])).unwrap(),
        ["/containers/abc/json", "/containers/def/json"]
    );
}

#[test]
fn a_container_with_little_said_is_told_as_python_told_it() {
    // `Watcher.container` of these, as python3.14 gave it.
    let ports = json!([{"PublicPort": 8080}, {"IP": "127.0.0.1", "PublicPort": 8443, "PrivatePort": 443, "Type": "udp"}, {"PublicPort": 8080}, "x"]);
    let listed = json!({"Id": "abc", "Names": [], "Labels": null, "Ports": ports, "HostConfig": "host"});
    let inspected =
        json!({"State": {"StartedAt": "", "FinishedAt": "2026-09-28T10:00:00Z", "ExitCode": null}, "RestartCount": null});
    let told = Round::container(listed.as_object().unwrap(), inspected.as_object().unwrap());
    assert_eq!(
        Value::Object(told),
        json!({"name": "?", "project": "", "service": "", "folder": "", "image": "", "state": "", "health": "", "started": "",
               "finished": "2026-09-28T10:00:00Z", "exit_code": null, "restarts": null, "network": "",
               "ports": ["8080\u{2192}None/tcp", "127.0.0.1:8443\u{2192}443/udp"], "host_ports": [8080, 8443], "served": ""})
    );
}

#[test]
fn docker_time_takes_nanoseconds_and_a_z() {
    assert_eq!(Iso::read(STARTED), Some(1_790_587_800.123_456));
    assert_eq!((Iso::read(""), Iso::read("yesterday")), (None, None));
}

// --- ContainersTest ---------------------------------------------------------------------------------------------------------------------

#[test]
fn projects_are_told_by_how_much_of_them_runs() {
    let states: Vec<(String, &str)> =
        fresh().projects().iter().map(|entry| (ValueText::of(&entry.project), entry.state().code())).collect();
    let want = [("chat", "stopped"), ("lan-map", "running"), ("plane", "partly"), ("xwiki", "not-started")];
    assert_eq!(states, want.map(|(project, state)| (project.to_string(), state)));
}

#[test]
fn a_container_without_compose_is_told_apart() {
    let fresh = fresh();
    let names: Vec<&Value> = fresh.loose().into_iter().filter_map(|one| one.get("name")).collect();
    assert_eq!(names, [&json!("stray")]);
}

/// For a watcher on a schedule: three rounds missed mean it is not running.
#[test]
fn three_intervals_old_is_stale_and_says_so() {
    let hourly = with(&snapshot(), json!({"every": 3600}));
    let (fresh, old) = (told(TAKEN + 5.0 * MINUTE, hourly.clone()), told(TAKEN + 3.0 * HOUR + MINUTE, hourly));
    assert_eq!((fresh.stale(), old.stale()), (false, true));
    assert!(en(&old).contains("Stale: this snapshot is 3h 1m old"));
    assert!(!en(&fresh).contains("Stale"));
    assert!(en(&fresh).contains("taken every 60 min"));
}

/// No schedule, no rounds to miss: a day-old snapshot is as old as the last question, and the time at the top says when that was. A
/// snapshot from before the field was hourly.
#[test]
fn a_watcher_that_answers_only_when_asked_is_never_stale() {
    let snapshot = snapshot();
    assert_eq!(snapshot["every"], json!(0));
    let old = told(TAKEN + 24.0 * HOUR, snapshot.clone());
    assert!(!old.stale());
    let text = ru(&old);
    assert!(text.contains(
        "Снимок 2026-09-28T12:00:00+00:00. Его снимает сторож контейнеров карты по запросу: при своём запуске и по `POST /api/refresh`."
    ));
    assert!(!text.contains("Устарело"));
    let mut older = snapshot;
    older.as_object_mut().unwrap().shift_remove("every");
    assert!(told(TAKEN + 24.0 * HOUR, older).stale());
}

#[test]
fn a_snapshot_without_a_readable_time_is_stale() {
    assert!(told(TAKEN, with(&snapshot(), json!({"taken": "soon"}))).stale());
}

#[test]
fn no_file_is_no_snapshot_not_an_empty_host() {
    let told = Containers::new(Written::NoFile, TAKEN);
    assert_eq!(told.api(&Listening::UNASKED)["missing"], json!("containers.none"));
    assert!(en(&told).contains("No snapshot yet"));
}

#[test]
fn the_text_answers_is_it_there_already() {
    let text = en(&fresh());
    for line in [
        "# What runs on NAS01",
        "| plane | web | plane-web | makeplane/plane-frontend:v0.24.1 | running | starting | 2h 29m | 8810\u{2192}3000/tcp |",
        "| lan-map | lan-map | lan-map | lan-map:latest | running | healthy | 2h 29m | host network |",
        "| plane | worker | plane-worker | makeplane/plane-backend:v0.24.1 | exited (137) |",
        "| xwiki | /volume1/docker/xwiki | compose.yaml | no containers |",
        "| chat | /volume1/docker/chat | compose.yaml | stopped |",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
    assert!(!text.contains(SECRET));
}

/// Two apps in the host's network beside the map: one named like its proxy name, one whose label names a door the proxy does not have;
/// Forgejo in Docker's own network, with a label; plane, named like its door but with no label; and a name led on to another machine.
fn with_proxy() -> Containers {
    let snapshot = snapshot();
    let (host, bridge) = (container(&snapshot, "lan-map"), container(&snapshot, "plane-web"));
    let extra = [
        with(
            &host,
            json!({"name": "photos", "project": "photos", "service": "photos", "folder": "/volume1/docker/photos", "served": ""}),
        ),
        with(
            &host,
            json!({"name": "vaultwarden", "project": "vaultwarden", "service": "vaultwarden", "folder": "/volume1/docker/vaultwarden",
                           "served": "vault.lan.example"}),
        ),
        with(
            &bridge,
            json!({"name": "git_forgejo", "project": "forgejo", "service": "forgejo", "folder": "/volume1/docker/forgejo",
                             "image": "codeberg.org/forgejo/forgejo:14.0.2", "ports": ["2222\u{2192}22/tcp", "3000\u{2192}3000/tcp"],
                             "host_ports": [2222, 3000], "served": "git.lan.example"}),
        ),
    ];
    let gate = json!({"missing": "", "firewall": {"missing": "", "on": false, "profile": "default", "rules": 0}, "doors": [
        {"name": "photos.lan.example", "ports": [443], "to": "http://127.0.0.1:18140", "profile": null},
        {"name": "map.lan.example", "ports": [443], "to": "http://localhost:18091", "profile": null},
        {"name": "caravan.lan.example", "ports": [443], "to": "http://192.168.30.20:7990", "profile": null},
        {"name": "git.lan.example", "ports": [443], "to": "http://localhost:3000", "profile": null},
        {"name": "plane.lan.example", "ports": [443], "to": "http://localhost:8810", "profile": null}]});
    let mut containers = snapshot["containers"].as_array().unwrap().clone();
    containers.extend(extra);
    told(TAKEN + 5.0 * MINUTE, with(&snapshot, json!({"containers": containers, "gate": gate})))
}

fn proxies(api: &Value) -> Vec<(Value, Value)> {
    api["projects"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|entry| entry["containers"].as_array().unwrap())
        .map(|one| (one["name"].clone(), one["proxy"].clone()))
        .collect()
}

fn proxy_of(api: &Value, name: &str) -> Value {
    proxies(api).into_iter().find(|(have, _)| have == name).unwrap().1
}

/// lan-map by its label, photos by its name; vaultwarden's label names no door, and no door is guessed for it; a container in Docker's own
/// network has its ports from Docker.
#[test]
fn a_container_in_the_hosts_network_gets_its_port_by_label_or_by_its_one_name() {
    let api = with_proxy().api(&Listening::UNASKED);
    assert_eq!(
        (proxy_of(&api, "lan-map"), proxy_of(&api, "photos")),
        (json!({"name": "map.lan.example", "port": 18091}), json!({"name": "photos.lan.example", "port": 18140}))
    );
    assert_eq!((proxy_of(&api, "vaultwarden"), proxy_of(&api, "plane-web")), (Value::Null, Value::Null));
    let rows: Vec<(Value, Value, Value)> = api["proxied"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| (row["port"].clone(), row["name"].clone(), row["nas"].clone()))
        .collect();
    let want = [
        (3000, "git.lan.example", true),
        (7990, "caravan.lan.example", false),
        (8810, "plane.lan.example", true),
        (18091, "map.lan.example", true),
        (18140, "photos.lan.example", true),
    ];
    assert_eq!(rows, want.map(|(port, name, nas)| (json!(port), json!(name), json!(nas))));
}

/// Forgejo publishes its ports and says its name by label: its door is the label's. Plane's name fits a door, but a project in Docker's own
/// network is many containers: no door.
#[test]
fn a_label_names_the_door_in_dockers_own_network_too_and_a_name_alone_does_not() {
    let api = with_proxy().api(&Listening::UNASKED);
    assert_eq!(proxy_of(&api, "git_forgejo"), json!({"name": "git.lan.example", "port": 3000}));
    assert_eq!(proxy_of(&api, "plane-web"), Value::Null);
    let text = ru(&with_proxy());
    assert!(text.contains("| forgejo | forgejo | git_forgejo | codeberg.org/forgejo/forgejo:14.0.2 | работает | запускается | 2 ч 29 мин | 2222\u{2192}22/tcp, 3000\u{2192}3000/tcp; за прокси DSM: 3000 (git.lan.example) |"), "{text}");
    assert!(text.contains("| plane | web | plane-web | makeplane/plane-frontend:v0.24.1 | работает | запускается | 2 ч 29 мин | 8810\u{2192}3000/tcp |"));
}

#[test]
fn the_text_lists_the_ports_behind_the_proxy_port_name_where() {
    let text = en(&with_proxy());
    for line in [
        "## Behind DSM's reverse proxy",
        "| 18091 | map.lan.example | the NAS itself |",
        "| 7990 | caravan.lan.example | another machine, 192.168.30.20 |",
        "| lan-map | lan-map | lan-map | lan-map:latest | running | healthy | 2h 29m | host network; behind DSM's proxy: 18091 (map.lan.example) |",
        "| vaultwarden | vaultwarden | vaultwarden | lan-map:latest | running | healthy | 2h 29m | host network |",
    ] {
        assert!(text.contains(line), "{line}\n{text}");
    }
}

fn free(snapshot: Value, listening: &Listening) -> FreeAnswer {
    told(TAKEN + 5.0 * MINUTE, snapshot).free_port(listening)
}

/// The snapshot with these names behind the proxy, and these containers beside the rest.
fn with_gate(doors: Value, extra: Vec<Value>) -> Value {
    let snapshot = snapshot();
    let mut containers = snapshot["containers"].as_array().unwrap().clone();
    containers.extend(extra);
    with(&snapshot, json!({"containers": containers, "gate": {"missing": "", "doors": doors}}))
}

/// 18150 behind the proxy, 18160 published by Docker, 18170 listened on: 18180 is free. What the host listens on is told nowhere, neither
/// in JSON nor in words.
#[test]
fn the_free_port_is_none_of_the_proxys_none_of_dockers_and_none_the_host_listens_on() {
    let bridge = container(&snapshot(), "plane-web");
    let busy = with(&bridge, json!({"name": "busy", "ports": ["18160\u{2192}80/tcp"], "host_ports": [18160]}));
    let snapshot = with_gate(
        json!([{"name": "new.lan.example", "ports": [443], "to": "http://127.0.0.1:18150", "profile": null}]),
        vec![busy],
    );
    let listening = ports(&[18170, 5432]);
    let answer = free(snapshot.clone(), &listening);
    assert_eq!((answer.port, answer.listening, &answer.missing), (Some(18180), Some(true), &json!("")));
    let told = told(TAKEN + 5.0 * MINUTE, snapshot);
    let text = told.markdown(&shelf().tongue("ru"), &listening);
    assert!(text.contains("## Порт для нового приложения"));
    assert!(text.contains("Следующий свободный порт: 18180. Его нет в таблице «За обратным прокси DSM» и среди портов Docker, и машина его сейчас не слушает."));
    let all = format!("{}{text}", JsonForm::TEXT.write(&told.api(&listening)));
    assert!(!all.contains("18170") && !all.contains("5432"));
}

#[test]
fn without_the_hosts_tables_the_port_is_named_but_not_called_free() {
    let snapshot = with_gate(json!([]), Vec::new());
    let answer = free(snapshot.clone(), &Listening::UNASKED);
    assert_eq!((answer.port, answer.listening, &answer.missing), (Some(18150), Some(false), &json!("free-port.no-tables")));
    let text = ru(&told(TAKEN, snapshot));
    assert!(text.contains("Следующий порт, которого нет в таблице «За обратным прокси DSM» и среди портов Docker: 18150. Слушает ли его машина, карта не знает. Таблиц TCP своей машины (/proc/net/tcp) карта не видит."));
    assert!(!text.contains("свободный порт: 18150"));
}

/// A port behind the proxy is taken while its app is stopped, and neither Docker nor the host can tell. A watcher older than its reading of
/// the proxy is the same.
#[test]
fn without_a_reading_of_the_proxy_no_port_is_named() {
    let unread = with(&snapshot(), json!({"gate": {"missing": "gate.not-mounted"}}));
    let answer = free(unread.clone(), &ports(&[]));
    assert_eq!((answer.port, answer.listening, &answer.missing), (None, None, &json!("gate.not-mounted")));
    assert_eq!(free(snapshot(), &ports(&[])).missing, json!("gate.not-read"));
    let text = told(TAKEN, unread).markdown(&shelf().tongue("en"), &ports(&[]));
    assert!(
        text.contains("The map names no free port. DSM on the NAS: its nginx folder is not mounted for the watcher"),
        "{text}"
    );
}

#[test]
fn a_snapshot_older_than_the_host_ports_names_no_port() {
    let snapshot = with_gate(json!([]), Vec::new());
    let old: Vec<Value> = snapshot["containers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let mut one = one.clone();
            one.as_object_mut().unwrap().shift_remove("host_ports");
            one
        })
        .collect();
    let answer = free(with(&snapshot, json!({"containers": old})), &ports(&[]));
    assert_eq!((answer.port, &answer.missing), (None, &json!("free-port.old-snapshot")));
}

#[test]
fn with_every_port_taken_the_text_says_so() {
    let everything: Vec<u16> = (18150..18991).step_by(10).collect();
    assert_eq!(free(with_gate(json!([]), Vec::new()), &ports(&everything)).missing, json!("free-port.none-left"));
    let text = told(TAKEN, with_gate(json!([]), Vec::new())).markdown(&shelf().tongue("ru"), &ports(&everything));
    assert!(text.contains("Свободного порта от 18150 до 18990 с шагом 10 нет: все заняты."));
}

#[test]
fn with_no_snapshot_the_free_port_says_why() {
    assert_eq!(
        Containers::new(Written::NoFile, TAKEN).api(&Listening::UNASKED)["free_port"]["missing"],
        json!("containers.none")
    );
    assert_eq!(
        Containers::new(Written::Unreadable, TAKEN).free_port(&Listening::UNASKED).missing,
        json!("containers.unreadable")
    );
}

#[test]
fn with_no_reading_of_the_proxy_the_text_says_why() {
    let text = en(&told(TAKEN, with(&snapshot(), json!({"gate": {"missing": "gate.not-mounted"}}))));
    assert!(text.contains("## Behind DSM's reverse proxy"));
    assert!(text.contains("its nginx folder is not mounted for the watcher"));
}

#[test]
fn the_text_speaks_russian_when_asked() {
    let text = ru(&fresh());
    for line in ["# Что работает на NAS01", "## Есть, но не запущены", "сеть хоста"] {
        assert!(text.contains(line), "{line}");
    }
}

// --- a file broken by hand ------------------------------------------------------------------------------------------------------------

#[test]
fn json_that_is_no_table_is_a_file_that_does_not_read() {
    for value in [json!([]), json!(null), json!("snapshot"), json!(5)] {
        assert_eq!(Written::of(value.clone()), Written::Unreadable, "{value}");
    }
    assert_eq!(Written::of(json!({})).missing(), None);
}

#[test]
fn a_schedule_that_is_no_number_makes_the_snapshot_stale_and_says_so() {
    let odd = told(TAKEN + MINUTE, with(&snapshot(), json!({"every": "hourly"})));
    assert!(odd.stale());
    assert_eq!(odd.api(&Listening::UNASKED)["every"], json!("hourly"), "echoed as written");
    assert!(en(&odd).contains("taken every ? min"), "{}", en(&odd));
}

#[test]
fn items_that_are_no_tables_are_passed_over_and_the_rest_is_told() {
    let mut containers = snapshot()["containers"].as_array().unwrap().clone();
    containers.extend([json!("stray text"), json!(null)]);
    let odd = with(
        &snapshot(),
        json!({"containers": containers, "folders": [{"folder": "chat", "compose": "compose.yaml"}, 7], "host": null}),
    );
    let told = told(TAKEN + MINUTE, odd);
    assert_eq!(told.containers().len(), 5);
    assert_eq!(
        told.summary(),
        json!({"missing": "", "host": "", "running": 3, "idle": 1, "unhealthy": 0, "stale": false, "taken": "2026-09-28T12:00:00+00:00"})
    );
    assert!(en(&told).contains("# What runs on ?"));
}

#[test]
fn the_summary_counts_what_the_yard_shows() {
    assert_eq!(
        fresh().summary(),
        json!({"missing": "", "host": "NAS01", "running": 3, "idle": 2, "unhealthy": 0, "stale": false, "taken": "2026-09-28T12:00:00+00:00"})
    );
    assert_eq!(
        Containers::new(Written::Unreadable, TAKEN).summary(),
        json!({"missing": "containers.unreadable", "host": "", "running": 0, "idle": 0, "unhealthy": 0, "stale": false, "taken": ""})
    );
}

/// Docker may call a container unhealthy after a clean stop, and a container stopped by hand is no trouble. The flag by the yard is for the
/// ones that run.
#[test]
fn a_stopped_container_raises_no_flag_and_a_running_one_does() {
    let ill = |name: &str, state: &str| {
        with(&container(&snapshot(), "lan-map"), json!({"name": name, "state": state, "health": "unhealthy"}))
    };
    let flagged = |extra: Vec<Value>| told(TAKEN, with_gate(json!([]), extra)).summary()["unhealthy"].clone();
    assert_eq!(flagged(vec![ill("stopped", "exited")]), 0);
    assert_eq!(flagged(vec![ill("stopped", "exited"), ill("running", "running")]), 1);
}

#[test]
fn a_path_is_read_as_pathlib_reads_it() {
    // `Path(text).name` and `str(Path(text).parent)` as python3.14 gives them.
    for (text, name, parent) in [
        ("/volume1/docker/lan-map", "lan-map", "/volume1/docker"),
        ("/volume1/docker/lan-map/", "lan-map", "/volume1/docker"),
        ("lan-map", "lan-map", "."),
        ("/", "", "/"),
        ("", "", "."),
        ("//a/b", "b", "//a"),
        ("///a/b", "b", "/a"),
        ("a//b/./c", "c", "a/b"),
        ("./a", "a", "."),
        ("..", "..", "."),
        ("/a/..", "..", "/a"),
        ("//", "", "//"),
        ("//a", "a", "//"),
        (".", "", "."),
        ("/volume1", "volume1", "/"),
    ] {
        assert_eq!((PosixPath::name(text), PosixPath::parent(text)), (name.to_string(), parent.to_string()), "{text:?}");
    }
}
