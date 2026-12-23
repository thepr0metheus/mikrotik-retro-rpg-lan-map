//! The table every request is found in: a route to each method and path, and what each route reads and answers — the very facts
//! `/openapi.json` tells, kept beside the handler they describe so that the description cannot fall behind it.

use crate::answer::Handled;
use crate::exchange::Exchange;
use crate::failure::Refusal;
use crate::routes::acts::ActRoutes;
use crate::routes::atlas::AtlasRoutes;
use crate::routes::cards::CardRoutes;
use crate::routes::containers::ContainerRoutes;
use crate::routes::layout::LayoutRoutes;
use crate::routes::lists::ListRoutes;
use crate::routes::map::MapRoutes;
use crate::routes::service::ServiceRoutes;
use crate::routes::settings::SettingsRoutes;
use rules::Said;

/// What a route's handler is.
pub type Handler = fn(&mut Exchange<'_>) -> Handled;

/// Who may ask a route, as it decides it: what the description says of its refusals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Everyone: `/healthz`, `/api/packages`, `/openapi.json`, the languages.
    Open,
    /// Whoever the map is shown to: 403 from elsewhere.
    Watch,
    /// A change from the map's own page, as JSON, by an address that may move things: 403 or 415 otherwise.
    Write,
}

/// What a route answers with when all goes well.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Body {
    /// JSON.
    Json,
    /// Markdown text.
    Markdown,
}

/// One route.
#[derive(Debug, Clone, Copy)]
pub struct Route {
    /// `GET`, `PUT`, `POST`.
    pub method: &'static str,
    /// The path, exactly.
    pub path: &'static str,
    /// What answers it.
    pub handler: Handler,
    /// What it does, in one sentence: the first paragraph of the description.
    pub summary: &'static str,
    /// The rest of the description; "" for none.
    pub more: &'static str,
    /// Who may ask.
    pub gate: Gate,
    /// The questions of the query it reads: `lang`, `at`.
    pub asks: &'static [&'static str],
    /// Whether it reads a JSON body.
    pub reads_json: bool,
    /// What it answers with.
    pub body: Body,
}

/// The table.
pub struct Routes;

impl Routes {
    /// Every route. The description sorts them by path; a path's methods it reads in this order.
    pub fn all() -> Vec<Route> {
        [
            MapRoutes::table(),
            LayoutRoutes::table(),
            ActRoutes::table(),
            AtlasRoutes::table(),
            ListRoutes::table(),
            ContainerRoutes::table(),
            CardRoutes::table(),
            SettingsRoutes::table(),
            ServiceRoutes::table(),
        ]
        .concat()
    }

    /// The route of `method` and `path`; a path known for another method only is 405, a GET of no route is a file of the page, and
    /// anything else is 404.
    pub fn run(asked: &mut Exchange<'_>, method: &str, path: &str) -> Handled {
        let all = Self::all();
        if let Some(route) = all.iter().find(|route| route.method == method && route.path == path) {
            return (route.handler)(asked);
        }
        if all.iter().any(|route| route.path == path) {
            return Err(Refusal::new(405, Said::of("refuse.wrong-method")).into());
        }
        if method == "GET" {
            return ServiceRoutes::page_file(asked);
        }
        Err(Refusal::new(404, Said::of("refuse.no-such-address")).into())
    }
}
