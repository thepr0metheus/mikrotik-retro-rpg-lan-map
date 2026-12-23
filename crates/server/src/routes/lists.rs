//! The lists beside the map: who the house goes to out there, and the names the router answers itself.
//!
//! Empty lists come with the reason when there was nothing to read: "the router holds no names" and "nothing was read" are never the same
//! answer.

use crate::answer::{Answer, Handled};
use crate::exchange::Exchange;
use crate::merge::Merge;
use crate::pictures::Pictures;
use crate::route::{Body, Gate, Route};
use rules::names::Names;
use serde_json::json;

/// The routes of the lists.
pub struct ListRoutes;

impl ListRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/api/houses",
                handler: Self::houses,
                summary: "Who is out there: both lists, and what each of them is naming right now.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "GET",
                path: "/api/names",
                handler: Self::names,
                summary: "The router's own names, and who holds the address each of them leads to.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Json,
            },
        ]
    }

    /// Both lists, from the snapshot the map itself is drawn from, so a reader looks at their own network rather than at an example.
    fn houses(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::json(200, &Pictures::of(asked.app).houses(&asked.tongue())?))
    }

    /// From the snapshot the map itself is drawn from, so a reader looks at their own network rather than at an example.
    fn names(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let tongue = asked.tongue();
        let answer = match Pictures::of(asked.app).network()? {
            Ok((snapshot, network)) => {
                Merge::of(Names::of(&snapshot, &network)?.payload(), json!({"taken": snapshot.taken(), "missing": ""}))
            }
            Err(refusal) => Merge::of(Names::default().payload(), json!({"taken": "", "missing": tongue.tell(&refusal.said)})),
        };
        Ok(Answer::json(200, &answer))
    }
}
