//! The atlas: the names, pictures, colours and notes people give the network's things. Each is a change, asked as strictly as a change is.

use crate::answer::{Answer, Handled};
use crate::desk::Desk;
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::route::{Body, Gate, Route};
use rules::Said;
use serde_json::{Map, Value};

/// The routes of the atlas.
pub struct AtlasRoutes;

impl AtlasRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "PUT",
                path: "/api/device",
                handler: Self::device,
                summary: "Names a device, picks its picture, hides it or pins it: the atlas next to the snapshot.",
                more: "",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
            Route {
                method: "PUT",
                path: "/api/segment",
                handler: Self::segment,
                summary: "Names a subnet or gives it a colour.",
                more: "",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
            Route {
                method: "PUT",
                path: "/api/port",
                handler: Self::port,
                summary: "Writes down what sits on a port and why it is open: {key, note}, the key as a line of access names the place and \
                          the port (\"router udp 53\", \"192.168.20.10 tcp 443\"). An empty note removes it.",
                more: "",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
        ]
    }

    fn device(asked: &mut Exchange<'_>) -> Handled {
        asked.allow_write(&asked.moving())?;
        let body = asked.read_json()?;
        let Some((device, body)) = Self::named(&body, "device") else {
            return Err(Refusal::new(400, Said::of("refuse.want-device")).into());
        };
        let fields = Self::fields(body, &["name", "kind", "hidden", "pinned"]);
        if fields.is_empty() {
            return Err(Refusal::new(400, Said::of("refuse.nothing-to-change")).into());
        }
        if ["name", "kind"].iter().any(|key| fields.get(*key).is_some_and(|value| !value.is_string())) {
            return Err(Refusal::new(400, Said::of("refuse.name-kind-strings")).into());
        }
        if ["hidden", "pinned"].iter().any(|key| fields.get(*key).is_some_and(|value| !value.is_boolean())) {
            return Err(Refusal::new(400, Said::of("refuse.hidden-pinned-bool")).into());
        }
        Ok(Answer::json(200, &Desk::of(asked.app).name_device(device, &fields)?))
    }

    fn segment(asked: &mut Exchange<'_>) -> Handled {
        asked.allow_write(&asked.moving())?;
        let body = asked.read_json()?;
        let Some((segment, body)) = Self::named(&body, "segment") else {
            return Err(Refusal::new(400, Said::of("refuse.want-segment")).into());
        };
        let fields = Self::fields(body, &["title", "colour"]);
        if fields.is_empty() || !fields.values().all(Value::is_string) {
            return Err(Refusal::new(400, Said::of("refuse.title-colour-strings")).into());
        }
        Ok(Answer::json(200, &Desk::of(asked.app).name_segment(segment, &fields)?))
    }

    fn port(asked: &mut Exchange<'_>) -> Handled {
        asked.allow_write(&asked.moving())?;
        let body = asked.read_json()?;
        let text = |name: &str| body.as_object().and_then(|body| body.get(name)).and_then(Value::as_str);
        let (Some(key), Some(note)) = (text("key"), text("note")) else {
            return Err(Refusal::new(400, Said::of("refuse.want-port")).into());
        };
        Ok(Answer::json(200, &Desk::of(asked.app).note_port(key, note)?))
    }

    /// The body's object and the text it names under `field`, when that is a text with something in it.
    fn named<'b>(body: &'b Value, field: &str) -> Option<(&'b str, &'b Map<String, Value>)> {
        let body = body.as_object()?;
        let named = body.get(field)?.as_str().filter(|named| !named.is_empty())?;
        Some((named, body))
    }

    /// The fields of `body` among `names`, in the order of `names`, those that were sent.
    fn fields(body: &Map<String, Value>, names: &[&str]) -> Map<String, Value> {
        names.iter().filter_map(|name| Some(((*name).to_string(), body.get(*name)?.clone()))).collect()
    }
}
