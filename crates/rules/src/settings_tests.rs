//! The settings' rules: `tests/test_settings.py`, its files given as a table of texts. The same cases on a real disk are
//! `files::password_file`'s.

use super::*;
use crate::tongue::Shelf;

const BASE: &str = "/opt/lan-map";

/// Files as a table: a path's text, or the system's words for why it cannot be read. A path it does not hold is not there.
struct Texts(Vec<(&'static str, Result<&'static str, &'static str>)>);

impl TextReader for Texts {
    fn read_text(&self, path: &str) -> Result<String, String> {
        match self.0.iter().find(|(have, _)| *have == path) {
            Some((_, Ok(text))) => Ok((*text).to_string()),
            Some((_, Err(why))) => Err((*why).to_string()),
            None => Err("No such file or directory".to_string()),
        }
    }
}

fn env(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs.iter().map(|(name, value)| ((*name).to_string(), (*value).to_string())).collect()
}

fn settings(pairs: &[(&str, &str)]) -> Result<Settings, Said> {
    Settings::from_env(&env(pairs), Path::new(BASE), true, &Texts(vec![]))
}

fn english() -> crate::tongue::Tongue {
    Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())]).tongue("en")
}

fn nets(texts: &[&str]) -> Vec<Network> {
    texts.iter().map(|text| Network::parse(text).unwrap()).collect()
}

#[test]
fn defaults_point_at_the_home_router() {
    let settings = settings(&[("LAN_MAP_ROUTER_PASSWORD", "x")]).unwrap();
    assert_eq!((settings.router_host.as_str(), settings.router_user.as_str()), ("192.168.88.1", "lan-map"));
    assert_eq!(settings.router_cert, Path::new(BASE).join("config").join("router-cert.pem"));
    assert_eq!(settings.data_dir, Path::new(BASE).join("data"));
    assert_eq!(settings.router_password.as_deref(), Some("x"));
    assert_eq!(
        (settings.host.as_str(), settings.port, settings.refresh_minutes, settings.names_minutes),
        ("127.0.0.1", 8080, 0, 0)
    );
    assert_eq!(settings.show, nets(&["192.168.88.0/24", "192.168.20.0/24"]));
    assert_eq!(settings.move_networks, nets(&["192.168.88.0/24"]));
    assert_eq!(settings.deny, nets(&["192.168.88.1/32"]));
    assert_eq!(settings.trusted_proxies, nets(&["127.0.0.0/8"]));
}

#[test]
fn password_from_a_file() {
    for text in ["LAN_MAP_ROUTER_PASSWORD=секрет\n", "# комментарий\n\nсекрет\n", "# подсказка\nLAN_MAP_ROUTER_PASSWORD=секрет\n"]
    {
        let disk = Texts(vec![("/home/owner/router.env", Ok(text))]);
        let found =
            Settings::from_env(&env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", "/home/owner/router.env")]), Path::new(BASE), true, &disk);
        assert_eq!(found.unwrap().router_password.as_deref(), Some("секрет"), "{text}");
    }
}

#[test]
fn without_a_password_it_says_what_to_set() {
    let refused = settings(&[]).err().unwrap();
    assert_eq!(refused, Said::of("settings.no-password"));
    assert!(english().tell(&refused).contains("LAN_MAP_ROUTER_PASSWORD_FILE"));
}

#[test]
fn an_empty_file_is_not_a_password() {
    let disk = Texts(vec![("router.env", Ok("# только подсказка\n\n"))]);
    let refused = Settings::password(&env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", "router.env")]), &disk).unwrap_err();
    assert_eq!(refused, Said::of("settings.password-file-empty").with("where", "router.env"));
}

#[test]
fn a_missing_file_says_so() {
    let refused = Settings::password(&env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", "/нет/такого")]), &Texts(vec![])).unwrap_err();
    assert_eq!(refused.key(), "settings.password-unreadable");
    assert_eq!(english().tell(&refused), "cannot read the password file /нет/такого: No such file or directory");
}

#[test]
fn a_line_is_read_as_the_map_always_read_it() {
    for (text, password) in [
        ("  LAN_MAP_ROUTER_PASSWORD= с пробелом  \r\n", Some(" с пробелом")),
        ("LAN_MAP_ROUTER_PASSWORD=\nвторая\n", Some("вторая")),
        ("LAN_MAP_ROUTER_PASSWORD=#не комментарий", Some("#не комментарий")),
        ("\u{1c}#\u{2028}  пароль\u{a0}", Some("пароль")),
        ("LAN_MAP_ROUTER_PASSWORD=a=b", Some("a=b")),
        ("lan_map_router_password=x", Some("lan_map_router_password=x")),
        ("\n\n# одни комментарии\n", None),
        ("", None),
    ] {
        assert_eq!(Settings::password_in(text), password, "{text:?}");
    }
}

#[test]
fn the_variable_wins_over_the_file_and_an_empty_one_is_none() {
    let disk = Texts(vec![("router.env", Ok("из файла"))]);
    let both = env(&[("LAN_MAP_ROUTER_PASSWORD", "прямо"), ("LAN_MAP_ROUTER_PASSWORD_FILE", "router.env")]);
    assert_eq!(Settings::password(&both, &disk).as_deref(), Ok("прямо"));
    let empty = env(&[("LAN_MAP_ROUTER_PASSWORD", ""), ("LAN_MAP_ROUTER_PASSWORD_FILE", "router.env")]);
    assert_eq!(Settings::password(&empty, &disk).as_deref(), Ok("из файла"));
    let nowhere = env(&[("LAN_MAP_ROUTER_PASSWORD", ""), ("LAN_MAP_ROUTER_PASSWORD_FILE", "")]);
    assert_eq!(Settings::password(&nowhere, &disk), Err(Said::of("settings.no-password")));
}

#[test]
fn the_page_lives_without_a_password_and_says_it_has_none() {
    let found = Settings::from_env(&env(&[]), Path::new(BASE), false, &Texts(vec![])).unwrap();
    assert_eq!(found.router_password, None);
    let broken = env(&[("LAN_MAP_ROUTER_PASSWORD_FILE", "/run/secrets/router")]);
    let disk = Texts(vec![("/run/secrets/router", Err("Permission denied"))]);
    assert_eq!(Settings::from_env(&broken, Path::new(BASE), false, &disk).unwrap().router_password, None);
    assert_eq!(
        Settings::from_env(&broken, Path::new(BASE), true, &disk).err(),
        Some(Said::of("settings.password-unreadable").with("where", "/run/secrets/router").with("why", "Permission denied"))
    );
}

#[test]
fn what_compose_sets_is_read() {
    let settings = settings(&[
        ("LAN_MAP_ROUTER_PASSWORD", "x"),
        ("LAN_MAP_ROUTER_HOST", "10.0.0.1"),
        ("LAN_MAP_DATA_DIR", "/data"),
        ("LAN_MAP_ROUTER_CERT", "/config/router.pem"),
        ("LAN_MAP_HOST", "0.0.0.0"),
        ("LAN_MAP_PORT", "18091"),
        ("LAN_MAP_REFRESH_MINUTES", " 15\n"),
        ("LAN_MAP_NAMES_MINUTES", "5"),
        ("LAN_MAP_SHOW_NETWORKS", " 192.168.88.5/24, ,fd00::/8,"),
        ("LAN_MAP_MOVE_DENY", ""),
    ])
    .unwrap();
    assert_eq!((settings.router_host.as_str(), settings.host.as_str(), settings.port), ("10.0.0.1", "0.0.0.0", 18091));
    assert_eq!(
        (settings.data_dir.as_path(), settings.router_cert.as_path()),
        (Path::new("/data"), Path::new("/config/router.pem"))
    );
    assert_eq!((settings.refresh_minutes, settings.names_minutes), (15, 5));
    assert_eq!(settings.show, nets(&["192.168.88.0/24", "fd00::/8"]));
    assert_eq!(settings.deny, vec![], "a variable set to nothing is an empty list, not the default");
}

#[test]
fn a_port_is_a_number_from_one_to_65535() {
    for (text, port) in [("8080", Some(8080)), ("1", Some(1)), ("65535", Some(65535)), ("0080", Some(80))] {
        assert_eq!(Settings::number(text, "PORT").ok(), port, "{text}");
    }
    // A number is ASCII digits (`Letters::is_digits`): Python's `isdigit` and `int` took another script's too, `８０８０` among them.
    for text in ["0", "65536", "99999999999999999999", "", " 8080", "-1", "+80", "８０８０", "80a"] {
        let refused = Settings::number(text, "PORT").unwrap_err();
        assert_eq!(refused, Said::of("settings.want-port").with("name", "LAN_MAP_PORT").with("text", text), "{text}");
    }
}

#[test]
fn minutes_are_digits_and_spaces_around_them_pass() {
    for (text, minutes) in [("0", 0), (" 15 ", 15), ("\u{a0}7\n", 7), ("0060", 60)] {
        assert_eq!(Settings::minutes(text, "REFRESH_MINUTES"), Ok(minutes), "{text:?}");
    }
    for text in ["", " ", "-5", "1.5", "five", "1 5"] {
        let refused = Settings::minutes(text, "NAMES_MINUTES").unwrap_err();
        assert_eq!(
            refused,
            Said::of("settings.want-minutes").with("name", "LAN_MAP_NAMES_MINUTES").with("text", text),
            "{text:?}"
        );
    }
}

#[test]
fn a_list_of_networks_names_the_piece_that_is_none() {
    assert_eq!(Settings::networks("", "SHOW_NETWORKS"), Ok(vec![]));
    assert_eq!(
        Settings::networks("10.0.0.0/255.0.0.0 ,192.168.1.7", "SHOW_NETWORKS"),
        Ok(nets(&["10.0.0.0/8", "192.168.1.7/32"]))
    );
    let refused = Settings::networks("192.168.88.0/24, дом ,nonsense", "MOVE_NETWORKS").unwrap_err();
    assert_eq!(refused, Said::of("settings.not-a-network").with("name", "LAN_MAP_MOVE_NETWORKS").with("text", "дом"));
    assert_eq!(english().tell(&refused), "LAN_MAP_MOVE_NETWORKS: «дом» is not a network");
}

#[test]
fn a_refusal_comes_in_the_order_the_fields_stand() {
    let all_wrong = [("LAN_MAP_PORT", "x"), ("LAN_MAP_REFRESH_MINUTES", "x"), ("LAN_MAP_TRUSTED_PROXIES", "x")];
    assert_eq!(settings(&all_wrong).err().map(|said| said.key().to_string()).as_deref(), Some("settings.no-password"));
    let with_password = [all_wrong.as_slice(), &[("LAN_MAP_ROUTER_PASSWORD", "x")]].concat();
    assert_eq!(settings(&with_password).err().map(|said| said.key().to_string()).as_deref(), Some("settings.want-port"));
    let port_right = [with_password.as_slice(), &[("LAN_MAP_PORT", "80")]].concat();
    assert_eq!(settings(&port_right).err().map(|said| said.key().to_string()).as_deref(), Some("settings.want-minutes"));
}

#[test]
fn the_settings_never_show_the_password() {
    let shown = format!("{:?}", settings(&[("LAN_MAP_ROUTER_PASSWORD", "секрет")]).unwrap());
    assert!(!shown.contains("секрет") && shown.contains("router_password: Some(\"(hidden)\")"), "{shown}");
}
