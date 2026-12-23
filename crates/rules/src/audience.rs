//! Who is shown the map: a list of networks that can be changed by tick boxes on the map itself.
//!
//! By default the list comes from the environment — that is how compose sets it. Once a human has chosen their own, it lies next to the snapshot
//! and takes precedence from then on: the map's settings live where its data lives, and outlive a rebuild of the container. The file is
//! `files::audience_file`'s; here is what a list may be.
//!
//! This is a setting of the map, not of the network: it never touches the router. But you cannot shut yourself out — there would be nobody left to
//! tick the box back.

use crate::addresses::{Address, Network};
use crate::said::Said;
use serde_json::{Value, json};

/// What a chosen list of watchers may be, and how its file holds it.
pub struct Audience;

impl Audience {
    /// The most networks a list may hold.
    pub const MOST: usize = 16;

    /// A new list, as the page sent it: networks as text, a host's bits dropped (`192.168.88.5/24` is `192.168.88.0/24`). Refused when it is no
    /// list or an empty one, too long, holds what is not a network, or shuts out whoever chooses (`keeper`, the address they choose from).
    pub fn choose(texts: &Value, keeper: Option<Address>) -> Result<Vec<Network>, Said> {
        let texts = match texts.as_array() {
            Some(texts) if !texts.is_empty() => texts,
            _ => return Err(Said::of("watchers.empty")),
        };
        if texts.len() > Self::MOST {
            return Err(Said::of("watchers.too-many"));
        }
        let mut chosen = Vec::with_capacity(texts.len());
        for text in texts {
            let text = text.as_str().ok_or_else(|| Said::of("watchers.not-a-string"))?;
            chosen.push(Network::parse(text).map_err(|_| Said::of("watchers.not-a-network").with("text", text))?);
        }
        Self::keep(&chosen, keeper)?;
        Ok(chosen)
    }

    /// Whoever chooses must stay on the list: after that nobody would be left to tick the box back. `None`: it is not known who chooses, and
    /// then nobody can be kept in.
    pub fn keep(chosen: &[Network], keeper: Option<Address>) -> Result<(), Said> {
        let watcher = keeper.ok_or_else(|| Said::of("watchers.who-chooses"))?;
        if chosen.iter().any(|network| network.contains(&watcher)) {
            return Ok(());
        }
        Err(Said::of("watchers.locks-you-out").with("keeper", watcher.to_string()))
    }

    /// The list a file holds, `{"show": [...]}`; `None` when the file does not read as one, and then the default stands. A file without the
    /// list holds an empty one, as the map has always read it: then the map is shown to nobody.
    pub fn from_payload(payload: &Value) -> Option<Vec<Network>> {
        let Some(texts) = payload.as_object()?.get("show") else {
            return Some(Vec::new());
        };
        texts.as_array()?.iter().map(|text| Network::parse(text.as_str()?).ok()).collect()
    }

    /// The list as its file holds it: `{"show": [...]}`.
    pub fn payload(chosen: &[Network]) -> Value {
        json!({"show": chosen.iter().map(Network::to_string).collect::<Vec<String>>()})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tongue::Shelf;

    const HOME: &str = "192.168.88.10";

    fn home() -> Option<Address> {
        Address::parse(HOME)
    }

    fn nets(texts: &[&str]) -> Vec<Network> {
        texts.iter().map(|text| Network::parse(text).unwrap()).collect()
    }

    fn shelf() -> Shelf {
        Shelf::of([("en".to_string(), serde_json::from_str(include_str!("../../../web/lang/en.json")).unwrap())])
    }

    #[test]
    fn home_chooses_who_sees_the_map() {
        assert_eq!(Audience::choose(&json!(["192.168.88.0/24"]), home()), Ok(nets(&["192.168.88.0/24"])));
        assert_eq!(Audience::choose(&json!(["192.168.88.5/24", "fd00::/8"]), home()), Ok(nets(&["192.168.88.0/24", "fd00::/8"])));
    }

    #[test]
    fn nobody_can_lock_himself_out() {
        // You cannot shut yourself out: nobody would be left to tick the box back.
        let refused = Audience::choose(&json!(["192.168.20.0/24"]), home()).unwrap_err();
        assert_eq!(refused, Said::of("watchers.locks-you-out").with("keeper", HOME));
        assert!(shelf().tongue("en").tell(&refused).contains(HOME));
        assert_eq!(
            Audience::choose(&json!(["192.168.88.0/24"]), Address::parse("fd00::1")).unwrap_err().key(),
            "watchers.locks-you-out"
        );
    }

    #[test]
    fn an_empty_list_is_refused_and_so_is_what_is_no_network() {
        assert_eq!(Audience::choose(&json!([]), home()), Err(Said::of("watchers.empty")));
        assert_eq!(Audience::choose(&json!(["дом"]), home()), Err(Said::of("watchers.not-a-network").with("text", "дом")));
    }

    #[test]
    fn what_is_no_list_is_an_empty_one() {
        for texts in [json!("192.168.88.0/24"), json!(null), json!({"show": ["192.168.88.0/24"]}), json!(7)] {
            assert_eq!(Audience::choose(&texts, home()), Err(Said::of("watchers.empty")), "{texts}");
        }
    }

    #[test]
    fn a_list_holds_sixteen_networks_at_most() {
        let seventeen: Vec<String> = (0..16).map(|at| format!("192.168.{at}.0/24")).chain(["192.168.88.0/24".into()]).collect();
        assert_eq!(Audience::choose(&json!(seventeen), home()).unwrap_err().key(), "watchers.too-many");
        assert_eq!(Audience::choose(&json!(seventeen.get(1..).unwrap()), home()).map(|chosen| chosen.len()), Ok(16));
    }

    #[test]
    fn a_network_is_given_as_a_string_and_the_first_wrong_one_is_named() {
        assert_eq!(Audience::choose(&json!(["192.168.88.0/24", 5]), home()), Err(Said::of("watchers.not-a-string")));
        let refused = Audience::choose(&json!(["192.168.88.0/24", "192.168.1.300", "x"]), home()).unwrap_err();
        assert_eq!(refused, Said::of("watchers.not-a-network").with("text", "192.168.1.300"));
    }

    #[test]
    fn who_chooses_must_be_known() {
        assert_eq!(Audience::choose(&json!(["0.0.0.0/0"]), None), Err(Said::of("watchers.who-chooses")));
        assert_eq!(Audience::keep(&nets(&["0.0.0.0/0"]), home()), Ok(()));
    }

    #[test]
    fn a_file_holds_the_list_and_what_does_not_read_is_none() {
        let chosen = nets(&["192.168.88.0/24", "fd00::/8"]);
        assert_eq!(Audience::payload(&chosen), json!({"show": ["192.168.88.0/24", "fd00::/8"]}));
        assert_eq!(Audience::from_payload(&Audience::payload(&chosen)), Some(chosen));
        assert_eq!(Audience::from_payload(&json!({"show": ["192.168.88.5/24"]})), Some(nets(&["192.168.88.0/24"])));
        assert_eq!(Audience::from_payload(&json!({})), Some(vec![]), "no list is an empty one");
        assert_eq!(Audience::from_payload(&json!({"show": []})), Some(vec![]));
        for broken in [json!([]), json!({"show": "192.168.88.0/24"}), json!({"show": ["дом"]}), json!({"show": [5]}), json!(null)]
        {
            assert_eq!(Audience::from_payload(&broken), None, "{broken}");
        }
    }
}
