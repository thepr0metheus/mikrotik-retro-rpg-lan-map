//! What the service says of itself, to everyone: whether it runs and which commit it is, what it is made of, its routes, its languages;
//! and the page's own files.

use crate::answer::{Answer, Handled};
use crate::api_spec::ApiSpec;
use crate::exchange::Exchange;
use crate::merge::Merge;
use crate::route::{Body, Gate, Route, Routes};
use crate::web_files::WebFiles;
use serde_json::{Value, json};

/// The routes of the service itself.
pub struct ServiceRoutes;

impl ServiceRoutes {
    /// Their rows of the table.
    pub fn table() -> Vec<Route> {
        vec![
            Route {
                method: "GET",
                path: "/api/langs",
                handler: Self::langs,
                summary: "Which languages the map can speak. The page fills its picker from this.",
                more: "",
                gate: Gate::Open,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "GET",
                path: "/healthz",
                handler: Self::health,
                summary: "The commit this copy was built from, as `version`; a working copy has none, and says null.",
                more: "",
                gate: Gate::Open,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "GET",
                path: "/api/packages",
                handler: Self::packages,
                summary: "What this copy of the map is made of — the crates it was built from and the system's packages, each named as \
                          osv.dev names it — with the commit, as in /healthz, as `version`.",
                more: "Open to everyone, like /healthz: names and versions, nothing about the network.",
                gate: Gate::Open,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
            Route {
                method: "GET",
                path: "/openapi.json",
                handler: Self::openapi,
                summary: "This description: every route the map answers, read off its own route table.",
                more: "Open to everyone, like /healthz: it holds paths and words, nothing about the network.",
                gate: Gate::Open,
                asks: &[],
                reads_json: false,
                body: Body::Json,
            },
        ]
    }

    /// Which languages are on the shelf. A new one is a new file in web/lang.
    fn langs(asked: &mut Exchange<'_>) -> Handled {
        let shelf = &asked.app.shelf;
        let langs: Vec<Value> = shelf.known().into_iter().map(|one| json!({"code": one.code, "name": one.name})).collect();
        Ok(Answer::json(200, &json!({"langs": langs, "default": shelf.tongue(rules::Shelf::PLAIN).code()})))
    }

    fn health(asked: &mut Exchange<'_>) -> Handled {
        Ok(Answer::json(200, &json!({"status": "ok", "version": asked.app.version()})))
    }

    fn packages(asked: &mut Exchange<'_>) -> Handled {
        Ok(Answer::json(200, &Merge::of(json!({"version": asked.app.version()}), asked.app.packages.listing())))
    }

    fn openapi(asked: &mut Exchange<'_>) -> Handled {
        Ok(Answer::json(200, &ApiSpec::new(asked.app.web.dir(), asked.app.version()).document(&Routes::all())))
    }

    /// A file of the page, or the words for none.
    pub fn page_file(asked: &mut Exchange<'_>) -> Handled {
        match asked.app.web.file(&asked.path()) {
            Some(file) => Ok(WebFiles::answer(&file)?),
            None => Ok(Answer::body(404, Answer::PLAIN, format!("{}\n", asked.tongue().say("refuse.no-such-page", &[])))),
        }
    }
}
