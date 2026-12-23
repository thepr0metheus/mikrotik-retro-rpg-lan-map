//! Where things stand on the map and how big the island is: read by whoever may look, moved from the map's own page.

use crate::answer::{Answer, Handled};
use crate::desk::Desk;
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::merge::Merge;
use crate::route::{Body, Gate, Route};
use rules::Said;
use serde_json::json;

/// The routes of the layout.
pub struct LayoutRoutes;

impl LayoutRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/api/layout",
                handler: Self::layout,
                summary: "Where things stand and how big the island is, and whether this address may move them.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "PUT",
                path: "/api/layout",
                handler: Self::move_things,
                summary: "Keeps where things stand and how big the island is: the page sends it after every drag.",
                more: "",
                gate: Gate::Write,
                asks: &[],
                reads_json: true,
                body: Body::Json,
            },
        ]
    }

    fn layout(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let layout = Desk::of(asked.app).layout()?;
        let moving = asked.moving().payload(&asked.tongue());
        Ok(Answer::json(200, &Merge::of(layout.payload(), json!({"move": moving}))))
    }

    fn move_things(asked: &mut Exchange<'_>) -> Handled {
        asked.allow_write(&asked.moving())?;
        let body = asked.read_json()?;
        let Some(places) = body.as_object().and_then(|body| body.get("places")) else {
            return Err(Refusal::new(400, Said::of("refuse.want-places")).into());
        };
        let layout = Desk::of(asked.app).move_things(places, body.get("looks"), body.get("field"))?;
        Ok(Answer::json(200, &layout.payload()))
    }
}
