//! The tests of the watcher: those of tests/test_containers.py that run it — its round over Docker and the disk, its rest, the map's note,
//! a round that fails — then Docker's healthcheck and the command line.

use super::*;
use rules::JsonForm;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::path::Path;

const MAP_ID: &str = "a1b2c3d4e5f60000000000000000000000000000000000000000000000000000";
const SECRET: &str = "hunter2-do-not-leak";
/// 2026-09-28T12:00:00+00:00.
const TAKEN: f64 = 1_790_596_800.0;

/// Time that stands still.
struct Fixed(f64);

impl Clock for Fixed {
    fn now(&self) -> f64 {
        self.0
    }
}

/// Docker's API as the watcher sees it: paths in, JSON out.
struct FakeDocker {
    listed: Value,
    details: BTreeMap<String, Value>,
    /// What docker-window says to `GET /apps`.
    apps: Value,
    fail: bool,
}

impl Docker for FakeDocker {
    fn get(&self, path: &str) -> Result<Value, DockerError> {
        if self.fail {
            return Err(DockerError { words: "socket refused".into() });
        }
        match path {
            "/info" => Ok(
                json!({"Name": "NAS01", "OperatingSystem": "Synology DSM\n (containerized)", "ServerVersion": "24.0.2", "Labels": [SECRET]}),
            ),
            "/containers/json?all=1" => Ok(self.listed.clone()),
            "/apps" => Ok(self.apps.clone()),
            _ => Ok(self.details[path.split('/').nth(2).unwrap()].clone()),
        }
    }
}

/// The map in the host's network, from its compose folder, and a container started without compose; secrets in what must stay inside.
fn docker() -> FakeDocker {
    let labels = json!({"maintainer": SECRET, "com.docker.compose.project": "lan-map", "com.docker.compose.service": "lan-map",
                        "com.docker.compose.project.working_dir": "/volume1/docker/lan-map", "arpa.home.lan.name": "map.lan.example"});
    let listed = json!([
        {"Id": MAP_ID, "Names": ["/lan-map"], "Image": "lan-map:latest", "State": "running", "Labels": labels, "Ports": [],
         "HostConfig": {"NetworkMode": "host"}, "Command": format!("run --token {SECRET}")},
        {"Id": "e".repeat(64), "Names": ["/stray"], "Image": "alpine:3.20", "State": "running", "Labels": {"maintainer": SECRET},
         "Ports": [], "HostConfig": {"NetworkMode": "bridge"}},
    ]);
    let inspected = json!({"State": {"StartedAt": "2026-09-28T09:30:00.123456789Z", "FinishedAt": "0001-01-01T00:00:00Z", "ExitCode": 0},
                           "RestartCount": 0, "Config": {"Env": [format!("TOKEN={SECRET}")]}});
    FakeDocker {
        listed,
        details: BTreeMap::from([(MAP_ID.to_string(), inspected.clone()), ("e".repeat(64), inspected)]),
        apps: json!([]),
        fail: false,
    }
}

/// A folder of the test's own: the folders beside the map's as tests/test_containers.py lays them out, and a data folder.
struct Place {
    root: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("lan-map-watcher-{name}-{}", std::process::id()));
        drop(fs::remove_dir_all(&root));
        let apps = root.join("apps");
        for (name, compose) in
            [("lan-map", "compose.yaml"), ("plane", "docker-compose.yml"), ("chat", "compose.yml"), ("xwiki", "compose.yaml")]
        {
            fs::create_dir_all(apps.join(name)).unwrap();
            fs::write(apps.join(name).join(compose), format!("secret: {SECRET}\n")).unwrap();
        }
        fs::create_dir(apps.join("notes")).unwrap();
        fs::create_dir_all(apps.join("#recycle").join("old")).unwrap();
        fs::write(apps.join("#recycle").join("old").join("compose.yaml"), "x").unwrap();
        fs::create_dir_all(root.join("data")).unwrap();
        Self { root }
    }

    fn apps(&self) -> AppsFolder {
        AppsFolder::new(self.root.join("apps"))
    }

    fn file(&self) -> ContainersFile {
        ContainersFile::at(self.root.join("data").join("containers.json"))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(fs::remove_dir_all(&self.root));
    }
}

const CLOCK: Fixed = Fixed(TAKEN);

fn watcher<'a>(docker: &'a FakeDocker, place: &Place, every: u64) -> Watcher<'a> {
    Watcher::new(docker, Box::new(place.apps()), every, MAP_ID[..12].to_string(), &CLOCK, None)
}

#[test]
fn the_folders_beside_the_maps_are_found_by_the_watchers_own_labels() {
    let (docker, place) = (docker(), Place::new("folders"));
    let snapshot = watcher(&docker, &place, 0).snapshot().unwrap();
    assert_eq!(snapshot["apps"], json!("/volume1/docker"));
    assert_eq!(
        snapshot["folders"],
        json!([{"folder": "chat", "compose": "compose.yml"}, {"folder": "lan-map", "compose": "compose.yaml"},
               {"folder": "plane", "compose": "docker-compose.yml"}, {"folder": "xwiki", "compose": "compose.yaml"}])
    );
    assert_eq!(
        snapshot["host"],
        json!({"name": "NAS01", "os": "Synology DSM (containerized)", "docker": "24.0.2"}),
        "one line each"
    );
    assert_eq!(snapshot["taken"], json!("2026-09-28T12:00:00+00:00"));
    assert!(!JsonForm::TEXT.write(&snapshot).contains(SECRET), "nothing secret leaves Docker, and no compose file is opened");
}

/// docker-window lists the folders' names, so the watcher mounts none of them: the same folders, in the same order, DSM's own passed
/// over, and nothing else in the snapshot changes.
#[test]
fn told_so_the_folders_come_from_the_window_and_tell_the_same() {
    let (mut docker, place) = (docker(), Place::new("window"));
    docker.apps = json!([{"folder": "xwiki", "compose": "compose.yaml"}, {"folder": "#recycle", "compose": "compose.yaml"},
                         {"folder": "plane", "compose": "docker-compose.yml"}, {"folder": "lan-map", "compose": "compose.yaml"},
                         {"folder": "chat", "compose": "compose.yml"}]);
    let mounted = watcher(&docker, &place, 0).snapshot().unwrap();
    let listed = Watcher::new(&docker, Box::new(WindowFolders::new(&docker)), 0, MAP_ID[..12].to_string(), &CLOCK, None)
        .snapshot()
        .unwrap();
    assert_eq!(listed, mounted);
}

#[test]
fn a_window_that_lists_the_folders_as_it_never_does_is_a_missed_round() {
    let (mut docker, place) = (docker(), Place::new("window-odd"));
    docker.apps = json!({"folder": "lan-map"});
    let missed =
        Watcher::new(&docker, Box::new(WindowFolders::new(&docker)), 0, String::new(), &CLOCK, None).snapshot().unwrap_err();
    assert!(matches!(missed, Missed::Unexpected(Unexpected { why: "not a list", .. })), "{missed}");
    drop(place);
}

/// What the gate part holds is tested beside the gate; here, that the round reads it.
#[test]
fn the_same_round_reads_dsms_gate_when_told_where_it_is() {
    let (docker, place) = (docker(), Place::new("gate"));
    assert!(watcher(&docker, &place, 0).snapshot().unwrap().get("gate").is_none());
    let gone = place.root.join("not-mounted");
    let gate = GateFiles::new(gone.join("nginx"), gone.join("firewall.d"));
    let reading =
        Watcher::new(&docker, Box::new(place.apps()), 0, MAP_ID[..12].to_string(), &CLOCK, Some(gate)).snapshot().unwrap();
    assert_eq!(reading["gate"]["missing"], json!("gate.not-mounted"));
}

#[test]
fn the_file_is_written_whole_and_readable_by_the_map() {
    let (docker, place) = (docker(), Place::new("whole"));
    let file = place.file();
    let mut sleep = |_| ControlFlow::Break(());
    watcher(&docker, &place, 0).run(&file, true, &mut sleep).unwrap();
    let written: Value = serde_json::from_str(&fs::read_to_string(file.path()).unwrap()).unwrap();
    assert_eq!(written, watcher(&docker, &place, 0).snapshot().unwrap());
    assert_eq!(fs::metadata(file.path()).unwrap().permissions().mode() & 0o777, 0o644);
    let names: Vec<String> = fs::read_dir(place.root.join("data"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, [ContainersFile::FILE]);
}

#[test]
fn a_round_that_fails_leaves_the_last_snapshot_alone() {
    let (docker, place) = (docker(), Place::new("fails"));
    let file = place.file();
    file.write(&watcher(&docker, &place, 0).snapshot().unwrap()).unwrap();
    let before = fs::read_to_string(file.path()).unwrap();
    let broken = FakeDocker { listed: json!([]), details: BTreeMap::new(), apps: json!([]), fail: true };
    let mut rounds = Vec::new();
    let mut sleep = |seconds| {
        rounds.push(seconds);
        ControlFlow::Break(()) // one round is all this test needs
    };
    Watcher::new(&broken, Box::new(place.apps()), 0, String::new(), &CLOCK, None).run(&file, false, &mut sleep).unwrap();
    assert_eq!((fs::read_to_string(file.path()).unwrap(), rounds), (before, vec![Watcher::STEP]));
    let once = Watcher::new(&broken, Box::new(place.apps()), 0, String::new(), &CLOCK, None)
        .run(&file, true, &mut |_| ControlFlow::Continue(()));
    assert!(matches!(once, Err(Missed::Docker(error)) if error.words == "socket refused"));
}

/// Zero is no schedule: the watcher naps until the note, however long. On a schedule it naps no longer than its interval.
#[test]
fn with_no_schedule_only_a_note_wakes_the_watcher_and_on_one_the_hour_does_too() {
    let (docker, place) = (docker(), Place::new("rest"));
    let file = place.file();
    let mut naps = Vec::new();
    let mut sleep = |seconds| {
        naps.push(seconds);
        if naps.len() == 1000 {
            file.ask("asked").unwrap();
        }
        ControlFlow::Continue(())
    };
    assert_eq!(watcher(&docker, &place, 0).rest(&file, &mut sleep), ControlFlow::Continue(()));
    assert_eq!(naps.len(), 1000, "a thousand naps, and only the note ended them");
    file.take_note().unwrap();
    naps.clear();
    let mut sleep = |seconds| {
        naps.push(seconds);
        ControlFlow::Continue(())
    };
    assert_eq!(watcher(&docker, &place, 3 * Watcher::STEP).rest(&file, &mut sleep), ControlFlow::Continue(()));
    assert_eq!(naps.len(), 3, "on a schedule: three naps make the interval");
}

/// The watcher rests in short naps and looks for the map's note between them; the note is taken away before the round that answers it.
#[test]
fn a_note_from_the_map_wakes_the_watcher_long_before_the_hour() {
    let (docker, place) = (docker(), Place::new("note"));
    let file = place.file();
    let mut naps = Vec::new();
    let mut sleep = |seconds| {
        naps.push(seconds);
        if naps.len() == 3 {
            file.ask("2026-09-28T09:30:00+00:00").unwrap();
        }
        if naps.len() == 4 { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    };
    watcher(&docker, &place, 3600).run(&file, false, &mut sleep).unwrap();
    assert_eq!(naps, [Watcher::STEP; 4], "three naps, the note, a second round, a nap");
    assert!(!file.asked());
}

#[test]
fn the_check_says_whether_dockers_socket_takes_a_connection_and_asks_nothing() {
    let place = Place::new("check");
    let socket = place.root.join("docker.sock");
    assert_eq!(Watcher::check(&DockerApi::new(socket.clone())), ExitCode::FAILURE);
    let listener = UnixListener::bind(&socket).unwrap();
    assert_eq!(Watcher::check(&DockerApi::new(socket.clone())), ExitCode::SUCCESS);
    drop(listener);
    let check = Orders::read(&["--check".to_string(), "--socket".to_string(), socket.display().to_string()]).unwrap();
    assert!(check.check && check.socket == socket);
    assert_eq!(fs::read_dir(place.root.join("data")).unwrap().count(), 0, "nothing written");
}

fn orders(args: &[&str]) -> Result<Orders, String> {
    Orders::read(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>())
}

#[test]
fn apps_window_is_a_flag_with_no_value() {
    assert!(orders(&["--apps-window"]).unwrap().apps_window);
    assert!(!orders(&[]).unwrap().apps_window);
    assert!(orders(&["--apps-window=yes"]).is_err());
}

#[test]
fn the_command_line_reads_as_argparse_read_it() {
    assert_eq!(orders(&[]).unwrap(), Orders::default());
    assert_eq!(Orders::default().out, PathBuf::from("/app/data/containers.json"));
    let asked =
        orders(&["--every", "3600", "--once", "--apps=/srv/apps", "--out", "/tmp/c.json", "--nginx", "/n", "--firewall", "/f"])
            .unwrap();
    assert_eq!(
        (asked.every(), asked.once, asked.apps.as_path(), asked.out.as_path()),
        (3600, true, Path::new("/srv/apps"), Path::new("/tmp/c.json"))
    );
    assert_eq!((asked.nginx.as_path(), asked.firewall.as_path()), (Path::new("/n"), Path::new("/f")));
    // A schedule is a minute at the shortest; none for 0 or less.
    for (every, seconds) in [("0", 0), ("30", 60), ("-5", 0), (" 90 ", 90)] {
        assert_eq!(orders(&["--every", every]).unwrap().every(), seconds, "{every}");
    }
    assert!(orders(&["--help"]).unwrap().help);
    for wrong in [&["--every"][..], &["--every", "hourly"], &["--loud"], &["--once=yes"], &["stray"]] {
        assert!(orders(wrong).is_err(), "{wrong:?}");
    }
}
