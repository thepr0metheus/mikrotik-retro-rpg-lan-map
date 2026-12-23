//! DSM's gate as the container watcher reads it, through read-only mounts of DSM's own folders at the paths they have on the NAS: DSM's
//! links point there. The reverse proxy's nginx configuration and the firewall's settings are opened here; what their text means, and how
//! it lies in data/containers.json under "gate", is `rules::gate::GateReading`. No certificate is ever opened.

use rules::gate::{GateReading, ProxyRules};
use serde_json::Value;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// DSM's folders, as mounted for the watcher.
#[derive(Debug, Clone)]
pub struct GateFiles {
    nginx: PathBuf,
    firewall: PathBuf,
}

impl GateFiles {
    /// DSM's nginx folder, where its compose file mounts it.
    pub const NGINX: &'static str = "/usr/local/etc/nginx";
    /// DSM's firewall folder.
    pub const FIREWALL: &'static str = "/usr/syno/etc/firewall.d";

    /// The gate in these folders.
    pub fn new(nginx: PathBuf, firewall: PathBuf) -> Self {
        Self { nginx, firewall }
    }

    /// The gate's reading: the doors or why there are none, and the firewall.
    pub fn read(&self) -> Value {
        GateReading::payload(self.doors(), self.wall())
    }

    /// Every name the proxy serves, or why none is known.
    fn doors(&self) -> Result<Vec<Value>, &'static str> {
        if !self.nginx.is_dir() {
            return Err(GateReading::NOT_MOUNTED);
        }
        let text = match Self::text(&self.nginx.join(ProxyRules::FILE)) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(GateReading::NO_PROXY),
            Err(_) => return Err(GateReading::UNREADABLE),
        };
        Ok(GateReading::doors(&text, |include| Self::text(&self.nginx.join(include)).ok()))
    }

    /// DSM's firewall: its settings, and every profile beside them that reads.
    fn wall(&self) -> Value {
        if !self.firewall.is_dir() {
            return GateReading::missing(GateReading::FIREWALL_NOT_MOUNTED);
        }
        let Some(settings) = Self::json(&self.firewall.join(GateReading::SETTINGS)) else {
            return GateReading::missing(GateReading::FIREWALL_UNREADABLE);
        };
        let profiles: Vec<Value> = self.json_files().iter().filter_map(|path| Self::json(path)).collect();
        GateReading::wall(&settings, &profiles)
    }

    /// A file's text, or why not: one that is no UTF-8 does not read.
    fn text(path: &Path) -> io::Result<String> {
        String::from_utf8(fs::read(path)?).map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))
    }

    /// What a JSON file holds; `None` when it does not read.
    fn json(path: &Path) -> Option<Value> {
        serde_json::from_str(&Self::text(path).ok()?).ok()
    }

    /// Every `*.json` of the firewall's folder in the order of their names, the hidden ones too, as Python's glob found them. A folder that
    /// will not be listed has none.
    fn json_files(&self) -> Vec<PathBuf> {
        let Ok(entries) = fs::read_dir(&self.firewall) else {
            return Vec::new();
        };
        let mut found: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.file_name().is_some_and(|name| name.as_encoded_bytes().ends_with(b".json")))
            .collect();
        found.sort();
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// The reverse proxy as DSM writes it, as tests/test_gate.py holds it.
    const PROXY: &str = "server {\n    listen 80;\n    listen [::]:80;\n    server_name lan.example ;\n    if ( $host !~ \"(^lan.example$)\" ) { return 404; }\n    location / {\n        proxy_set_header        Host            $http_host;\n        proxy_pass http://127.0.0.1:18090;\n    }\n    error_page 403 404 500 502 503 504 /dsm_error_page;\n    location /dsm_error_page {\n        internal;\n        root /usr/syno/share/nginx;\n        allow all;\n    }\n}\nserver {\n    listen 443 ssl;\n    listen [::]:443 ssl;\n    server_name lan.example ;\n    location / {\n        proxy_pass http://127.0.0.1:18090;\n    }\n}\nserver {\n    listen 443 ssl;\n    listen [::]:443 ssl;\n    server_name vault.lan.example ;\n    include /usr/syno/etc/www/certificate/ReverseProxy_f50e/cert.conf*;\n    include conf.d/.acl.6499f021.conf*;\n    location / {\n        proxy_pass http://127.0.0.1:18100;\n    }\n}\nserver {\n    listen 443 ssl;\n    server_name caravan.lan.example ;\n    location / {\n        proxy_pass http://192.168.30.20:7990;\n    }\n}\nserver {\n    listen 443 ssl;\n    server_name nowhere.lan.example ;\n    return 404;\n}\n";
    const PROFILE: &str = "\nallow 192.168.10.0/24;\n\nallow 192.168.88.0/24;\n\ndeny all;\n";
    const ACL: &str = "conf.d/.acl.6499f021.conf";

    /// DSM's folders as tests/test_gate.py lays them out.
    struct Dsm {
        root: PathBuf,
        nginx: PathBuf,
        firewall: PathBuf,
    }

    impl Dsm {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("lan-map-gate-{name}-{}", std::process::id()));
            drop(fs::remove_dir_all(&root));
            let (nginx, firewall) = (root.join("nginx"), root.join("firewall.d"));
            fs::create_dir_all(nginx.join("sites-enabled")).unwrap();
            fs::create_dir(nginx.join("conf.d")).unwrap();
            fs::create_dir(&firewall).unwrap();
            fs::write(nginx.join(ProxyRules::FILE), PROXY).unwrap();
            fs::write(nginx.join(ACL), PROFILE).unwrap();
            let dsm = Self { root, nginx, firewall };
            dsm.wall(
                &json!({"profile": "default", "status": false}),
                &[
                    json!({"name": "default", "rules": null, "adapterPolicyMap": {"global": 2}}),
                    json!({"name": "custom", "rules": [{"policy": 1}, {"policy": 0}]}),
                ],
            );
            dsm
        }

        fn wall(&self, settings: &Value, profiles: &[Value]) {
            fs::write(self.firewall.join(GateReading::SETTINGS), settings.to_string()).unwrap();
            for (number, profile) in profiles.iter().enumerate() {
                fs::write(self.firewall.join(format!("{}.json", number + 1)), profile.to_string()).unwrap();
            }
        }

        fn read(&self) -> Value {
            GateFiles::new(self.nginx.clone(), self.firewall.clone()).read()
        }
    }

    impl Drop for Dsm {
        fn drop(&mut self) {
            drop(fs::remove_dir_all(&self.root));
        }
    }

    #[test]
    fn every_name_is_one_door_and_one_name_on_two_ports_is_one() {
        let read = Dsm::new("doors").read();
        assert_eq!(read["missing"], json!(""));
        let doors: Vec<(Value, Value)> =
            read["doors"].as_array().unwrap().iter().map(|door| (door["name"].clone(), door["ports"].clone())).collect();
        assert_eq!(
            doors,
            [
                (json!("caravan.lan.example"), json!([443])),
                (json!("lan.example"), json!([80, 443])),
                (json!("vault.lan.example"), json!([443]))
            ]
        );
        assert_eq!(read["doors"][2]["profile"], json!(ProxyRules::rules(PROFILE)));
        assert_eq!(read["doors"][0]["profile"], Value::Null);
    }

    #[test]
    fn the_firewall_says_whether_it_is_on_and_how_many_rules_its_profile_holds() {
        let dsm = Dsm::new("wall");
        assert_eq!(dsm.read()["firewall"], json!({"missing": "", "on": false, "profile": "default", "rules": 0}));
        dsm.wall(&json!({"profile": "custom", "status": true}), &[]);
        assert_eq!(dsm.read()["firewall"], json!({"missing": "", "on": true, "profile": "custom", "rules": 2}));
        fs::write(dsm.firewall.join(GateReading::SETTINGS), "{\"profile\": ").unwrap();
        assert_eq!(dsm.read()["firewall"], json!({"missing": "gate.firewall-unreadable"}));
    }

    #[test]
    fn a_profile_that_will_not_open_is_unread_never_everyone() {
        let dsm = Dsm::new("unread");
        fs::remove_file(dsm.nginx.join(ACL)).unwrap();
        assert_eq!(dsm.read()["doors"][2]["profile"], json!(GateReading::UNREAD));
    }

    #[test]
    fn what_is_not_there_is_named() {
        let dsm = Dsm::new("missing");
        assert_eq!(
            GateFiles::new(dsm.nginx.join("gone"), dsm.firewall.join("gone")).read(),
            json!({"missing": "gate.not-mounted", "doors": [], "firewall": {"missing": "gate.firewall-not-mounted"}})
        );
        fs::write(dsm.nginx.join(ProxyRules::FILE), b"\xff\xfe").unwrap();
        assert_eq!(dsm.read()["missing"], json!("gate.unreadable"));
        fs::remove_file(dsm.nginx.join(ProxyRules::FILE)).unwrap();
        assert_eq!(dsm.read()["missing"], json!("gate.no-proxy"));
    }
}
