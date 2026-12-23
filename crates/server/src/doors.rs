//! A device's doors: which of them stand open, knocked at on the asker's word.
//!
//! The map knocks only at addresses it already knows: otherwise it would become a handy way of knocking from somewhere else, and that is
//! none of its business. Knocking is an act in the network, not a reading of a snapshot.

use crate::app::App;
use crate::clock::Stopwatch;
use crate::failure::{Failure, Refusal};
use crate::pictures::Pictures;
use rules::ports::{Door, Round};
use rules::{Address, Said};
use serde_json::Value;

/// The doors of one app's devices.
pub struct Doors<'a> {
    app: &'a App,
}

impl<'a> Doors<'a> {
    /// The doors of `app`'s devices.
    pub fn of(app: &'a App) -> Self {
        Self { app }
    }

    /// A round of every door at `ip`: the answer the page draws. A device the map does not know is refused before anything is knocked
    /// at; so is an address outside the house.
    pub fn knock(&self, ip: &str) -> Result<Value, Failure> {
        let (_, network) = Pictures::of(self.app).network()??;
        if !network.devices.iter().flat_map(|device| &device.seats).any(|seat| seat.ip == ip) {
            return Err(Refusal::new(404, Said::of("refuse.no-such-device")).into());
        }
        let house = Round::house(ip).map_err(|locked| Refusal::new(400, locked.said))?;
        let Some(address) = Address::parse(&house) else {
            return Err(Refusal::new(400, Said::of("knock.not-an-address")).into());
        };
        let watch = Stopwatch::start();
        let ports: Vec<u16> = Door::DOORS.iter().map(|door| door.port).collect();
        let opened = self.app.hands.knocker.knock(address.ip(), &ports);
        let open: Vec<Door> = Door::DOORS.iter().zip(opened).filter(|(_, open)| *open).map(|(door, _)| *door).collect();
        let round = Round {
            ip: house,
            from: self.app.hands.knocker.watchpost(address.ip()),
            knocked: Door::DOORS.len(),
            open,
            took: watch.elapsed().as_secs_f64(),
        };
        Ok(round.payload())
    }
}
