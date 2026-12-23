//! What the map does in the network on a reader's word: a walk to the router, and to the container watcher, for fresh snapshots; and a
//! knock at a device's doors. Both are acts, not readings of a snapshot.

use crate::answer::{Answer, Handled};
use crate::doors::Doors;
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::refresh::Refresh;
use crate::route::{Body, Gate, Route};
use rules::Said;
use serde_json::Value;

/// The routes of the acts.
pub struct ActRoutes;

impl ActRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "POST",
                path: "/api/refresh",
                handler: Self::refresh,
                summary: "Takes the router's snapshot and the NAS's containers anew, and answers once both are written.",
                more: "Anyone who may see the map may ask, from a script as well as from the page: it changes nothing but the snapshots' \
                       age. A snapshot younger than half a minute counts as fresh and is not taken again, and there is one walk to the \
                       router at a time — whoever asks during a walk waits for that walk. 503 when a snapshot could not be taken: the body \
                       says which and why.",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "POST",
                path: "/api/ports",
                handler: Self::doors,
                summary: "Knocks at a device's doors and answers which of them are open.",
                more: "Knocking is an act in the network, not a reading of a snapshot: asked as strictly.",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
        ]
    }

    /// 200 when both snapshots are fresh, 503 when one could not be taken: the body says which and why.
    fn refresh(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let done = Refresh::of(asked.app).run(&asked.tongue())?;
        let fresh = done.get("fresh").and_then(Value::as_bool).is_some_and(|fresh| fresh);
        Ok(Answer::json(if fresh { 200 } else { 503 }, &done))
    }

    fn doors(asked: &mut Exchange<'_>) -> Handled {
        asked.allow_write(&asked.moving())?;
        let body = asked.read_json()?;
        let Some(ip) = body.as_object().and_then(|body| body.get("ip")).and_then(Value::as_str) else {
            return Err(Refusal::new(400, Said::of("refuse.want-ip")).into());
        };
        Ok(Answer::json(200, &Doors::of(asked.app).knock(ip)?))
    }
}
