//! The cards of characteristics: what each device is made of, as somebody wrote it — the owner from the page, or an agent writing down the
//! machine it runs on.

use crate::app::App;
use crate::desk::Desk;
use crate::failure::{Failure, Refusal};
use crate::pictures::Pictures;
use rules::access::Verdict;
use rules::specs::{Holder, Specs, SpecsText};
use rules::{Iso, Said, Tongue};
use serde_json::{Map, Value, json};

/// The cards of one app.
pub struct Cards<'a> {
    app: &'a App,
}

impl<'a> Cards<'a> {
    /// The cards of `app`.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// The cards on disk. A file that does not read is refused, never shown as no cards.
    pub fn read(&self) -> Result<Specs, Refusal> {
        self.app
            .stores
            .specs
            .read()
            .map_err(|error| Refusal::new(500, Said::of("refuse.specs-unreadable").with("why", error.words())))
    }

    /// Every device on the map with its card. With no snapshot the cards still stand, and the reason the map's own devices are missing is
    /// said.
    pub fn listing(&self, tongue: &Tongue) -> Result<Value, Failure> {
        let specs = self.read()?;
        let atlas = self.app.stores.atlas.read()?;
        let (devices, taken, missing) = match Pictures::of(self.app).network()? {
            Ok((snapshot, network)) => {
                (network.devices.iter().map(Holder::from).collect(), snapshot.taken().to_string(), String::new())
            }
            Err(refusal) => (Vec::new(), String::new(), tongue.tell(&refusal.said)),
        };
        let entries: Vec<Value> = specs.listed(&devices, &atlas, tongue).iter().map(|entry| entry.payload()).collect();
        Ok(
            json!({"taken": taken, "missing": missing, "fields": Specs::described(), "name_most": Desk::NAME_MOST, "devices": entries}),
        )
    }

    /// The same list in words, for whoever reads rather than looks.
    pub fn text(&self, tongue: &Tongue) -> Result<String, Failure> {
        let specs = self.read()?;
        let atlas = self.app.stores.atlas.read()?;
        let (devices, missing) = match Pictures::of(self.app).network()? {
            Ok((_, network)) => (network.devices.iter().map(Holder::from).collect(), String::new()),
            Err(refusal) => (Vec::new(), tongue.tell(&refusal.said)),
        };
        let entries = specs.listed(&devices, &atlas, tongue);
        Ok(SpecsText::new(&entries, tongue, &missing).markdown())
    }

    /// One device's card written, and its name on the map when one is sent; the device's entry as the list now shows it.
    ///
    /// From the networks that may move things, any device's card and name. From any other network the map is shown to, only the asking
    /// device's own card — an agent writing down the machine it runs on — and never the name: the name on the map is the owner's choice.
    pub fn write(
        &self,
        device: &str,
        fields: &Map<String, Value>,
        name: Option<&str>,
        by: &Value,
        asker: &Verdict,
        tongue: &Tongue,
    ) -> Result<Value, Failure> {
        // Refused before anything is written: a name changed for a card refused is half a write.
        Specs::clean(fields).map_err(|refused| Refusal::new(400, refused.said))?;
        Specs::signed(by).map_err(|refused| Refusal::new(400, refused.said))?;
        let keys = self.keys_of(device)?;
        if !asker.allowed() {
            let address = asker.address().map(|address| address.to_string());
            if !address.as_ref().is_some_and(|address| keys.iter().skip(1).any(|key| key == address)) {
                // absent-ok: an asker whose address could not be told is named "?" in the refusal, as it always was.
                let named = address.unwrap_or_else(|| "?".to_string());
                return Err(Refusal::new(403, Said::of("refuse.specs-own-only").with("address", named)).into());
            }
            if name.is_some() {
                return Err(Refusal::new(403, Said::of("refuse.specs-name-owner")).into());
            }
        }
        // `keys_of` never answers with no key: the device's own comes first.
        let main = keys.first().cloned().unwrap_or_else(|| device.to_string());
        if let Some(name) = name {
            let mut named = Map::new();
            named.insert("name".to_string(), Value::from(name));
            Desk::of(self.app).name_device(&main, &named)?;
        }
        if !fields.is_empty() {
            self.app.carding.with(|()| self.keep(&keys, fields, by))?;
        }
        let listing = self.listing(tongue)?;
        let entry = listing.get("devices").and_then(Value::as_array).and_then(|devices| {
            devices.iter().find(|one| one.get("device").and_then(Value::as_str) == Some(main.as_str())).cloned()
        });
        entry.ok_or_else(|| Failure::Internal(format!("the card of {main} was written and is not in the list")))
    }

    /// The keys a card of `device` is kept under: the device's key and every address it holds, when the map knows it; else the key it was
    /// asked by, if a card is already kept under it. A device nobody knows is refused.
    fn keys_of(&self, device: &str) -> Result<Vec<String>, Failure> {
        let devices = match Pictures::of(self.app).network()? {
            Ok((_, network)) => network.devices,
            Err(_) => Vec::new(),
        };
        let known = devices.iter().find(|one| one.key == device || one.seats.iter().any(|seat| seat.ip == device));
        if let Some(known) = known {
            return Ok(std::iter::once(known.key.clone()).chain(known.seats.iter().map(|seat| seat.ip.clone())).collect());
        }
        if self.read()?.found(&[device]).is_none() {
            return Err(Refusal::new(404, Said::of("refuse.specs-no-such-device").with("device", device)).into());
        }
        Ok(vec![device.to_string()])
    }

    /// The card with the lines sent, written: under the carding lock, so that two writers do not lose each other's line.
    fn keep(&self, keys: &[String], fields: &Map<String, Value>, by: &Value) -> Result<(), Failure> {
        let keys: Vec<&str> = keys.iter().map(String::as_str).collect();
        let changed = self
            .read()?
            .with_card(&keys, fields, by, &Iso::utc(self.app.now()))
            .map_err(|refused| Refusal::new(400, refused.said))?;
        self.app
            .stores
            .specs
            .write(&changed)
            .map_err(|error| Refusal::new(500, Said::of("refuse.specs-not-saved").with("why", error.words())).into())
    }
}
