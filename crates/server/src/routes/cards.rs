//! The cards of characteristics: what each of the owner's machines is made of, read by people and agents, written by the owner and by an
//! agent about the machine it runs on.

use crate::answer::{Answer, Handled};
use crate::cards::Cards;
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::route::{Body, Gate, Route};
use rules::Said;
use serde_json::{Map, Value};

/// The routes of the cards.
pub struct CardRoutes;

impl CardRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/specs.md",
                handler: Self::text,
                summary: "What each of the owner's machines is made of, in words: board, system, processor, cores, memory, disks, \
                          network — as the owner or an agent wrote it down — and how to write more.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Markdown,
            },
            Route {
                method: "GET",
                path: "/api/specs",
                handler: Self::listing,
                summary: "Every device on the map with its card of characteristics, as JSON: what /specs.md tells in words.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "PUT",
                path: "/api/specs",
                handler: Self::write,
                summary: "Writes a device's card of characteristics: the lines sent are set, empty ones wiped, the rest kept.",
                more: "From the networks that may move things on the map, any device's card, and its name; from any other network the \
                       map is shown to, only the asking device's own card.",
                gate: Gate::Write,
                asks: &["lang"],
                reads_json: true,
                body: Body::Json,
            },
        ]
    }

    fn text(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::markdown(&Cards::of(asked.app).text(&asked.tongue())?))
    }

    fn listing(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::json(200, &Cards::of(asked.app).listing(&asked.tongue())?))
    }

    /// From a network that may move things, as a change from the map's own page is; from any other the map is shown to, the asker's own.
    fn write(asked: &mut Exchange<'_>) -> Handled {
        let moving = asked.moving();
        let verdict = if moving.allowed() { moving.clone() } else { asked.watch()? };
        asked.allow_write(&verdict)?;
        let body = asked.read_json()?;
        let device =
            body.as_object().and_then(|body| body.get("device")).and_then(Value::as_str).filter(|device| !device.is_empty());
        let (Some(body), Some(device)) = (body.as_object(), device) else {
            return Err(Refusal::new(400, Said::of("refuse.want-device")).into());
        };
        // A name sent as null is no name sent.
        let name = match body.get("name") {
            None | Some(Value::Null) => None,
            Some(Value::String(name)) => Some(name.as_str()),
            Some(_) => return Err(Refusal::new(400, Said::of("refuse.name-kind-strings")).into()),
        };
        let fields: Map<String, Value> = body
            .iter()
            .filter(|(key, _)| !["device", "name", "by"].contains(&key.as_str()))
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        if fields.is_empty() && name.is_none() {
            return Err(Refusal::new(400, Said::of("refuse.nothing-to-change")).into());
        }
        let by = body.get("by").cloned().unwrap_or(Value::Null);
        let tongue = asked.tongue();
        Ok(Answer::json(200, &Cards::of(asked.app).write(device, &fields, name, &by, &moving, &tongue)?))
    }
}
