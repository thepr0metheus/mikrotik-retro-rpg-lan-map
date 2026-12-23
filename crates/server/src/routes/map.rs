//! The map itself: the picture the page draws, the same in words, the signpost for agents, and the snapshots kept on the shelf.

use crate::answer::{Answer, Handled};
use crate::desk::Desk;
use crate::exchange::Exchange;
use crate::merge::Merge;
use crate::pictures::Pictures;
use crate::route::{Body, Gate, Route};
use rules::scribe::Guide;
use serde_json::json;

/// The routes of the map.
pub struct MapRoutes;

impl MapRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/api/map",
                handler: Self::map,
                summary: "The snapshot as the map draws it: subnets, devices, roads, findings and notes, with the layout.",
                more: "",
                gate: Gate::Watch,
                asks: &["at", "lang"],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "GET",
                path: "/network.md",
                handler: Self::story,
                summary: "The network in words: this is where those who read rather than look arrive.",
                more: "",
                gate: Gate::Watch,
                asks: &["at", "lang"],
                reads_json: false,
                body: Body::Markdown,
            },
            Route {
                method: "GET",
                path: "/llms.txt",
                handler: Self::guide,
                summary: "A signpost for a reading agent: what lies where, so the page need not be clicked.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Markdown,
            },
            Route {
                method: "GET",
                path: "/api/history",
                handler: Self::history,
                summary: "The snapshots kept on the shelf, freshest first: any of them opens with ?at=<name>.",
                more: "",
                gate: Gate::Watch,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
        ]
    }

    /// The picture, with the layout, whether this address may move things, where the map itself lives, and what its container watcher last
    /// saw there: the stack of containers stands by that house's yard.
    fn map(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let tongue = asked.tongue();
        let pictures = Pictures::of(asked.app);
        let lump = pictures.lump(&asked.asked("at"), &tongue)?;
        let moving = asked.moving().payload(&tongue);
        let layout = Desk::of(asked.app).layout()?.payload();
        let here = asked.app.hands.here.address();
        let docker = pictures.containers().summary();
        Ok(Answer::json(200, &Merge::of(lump, json!({"move": moving, "layout": layout, "here": here, "docker": docker}))))
    }

    fn story(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::markdown(&Pictures::of(asked.app).story(&asked.asked("at"), &asked.tongue())?))
    }

    fn guide(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::markdown(&Guide::text(&asked.tongue(), &asked.app.shelf.known())))
    }

    fn history(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        Ok(Answer::json(200, &Pictures::of(asked.app).history()))
    }
}
