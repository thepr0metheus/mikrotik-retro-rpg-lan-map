//! What runs on the map's own host: its containers and compose projects, told to agents — "is it there already?" — and the next free port
//! for a new app. The container watcher writes it; the map only reads.

use crate::answer::{Answer, Handled};
use crate::exchange::Exchange;
use crate::pictures::Pictures;
use crate::route::{Body, Gate, Route};
use files::ProcNet;

/// The routes of the containers.
pub struct ContainerRoutes;

impl ContainerRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/containers.md",
                handler: Self::text,
                summary: "What runs on the map's host, in words: the answer to \"is it there already?\", and the next free port for a new \
                          app.",
                more: "",
                gate: Gate::Watch,
                asks: &["lang"],
                reads_json: false,
                body: Body::Markdown,
            },
            Route {
                method: "GET",
                path: "/api/containers",
                handler: Self::listing,
                summary: "The containers and projects on the map's host as JSON: what /containers.md tells in words.",
                more: "",
                gate: Gate::Watch,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
        ]
    }

    fn text(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let listening = ProcNet::listening(asked.app.hands.proc_net.as_deref());
        Ok(Answer::markdown(&Pictures::of(asked.app).containers().markdown(&asked.tongue(), &listening)))
    }

    fn listing(asked: &mut Exchange<'_>) -> Handled {
        asked.watch()?;
        let listening = ProcNet::listening(asked.app.hands.proc_net.as_deref());
        Ok(Answer::json(200, &Pictures::of(asked.app).containers().api(&listening)))
    }
}
