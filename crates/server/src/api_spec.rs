//! The map's own routes, described for whoever calls them: OpenAPI 3.1 at /openapi.json.
//!
//! The description is read off the very table the server answers by, `Routes::all`: each row says what its route does, which questions it
//! reads, whom it turns away and what it answers with. The pages are the HTML files beside the scripts, named by their own titles. Nothing
//! here is a list kept by hand: a list kept by hand falls behind the table it copies.
//!
//! What is not described yet says so in words. An empty schema reads as "no body", and that would be a lie.

use crate::route::{Body, Gate, Route};
use regex::Regex;
use serde_json::{Map, Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

/// A page's title, as its file gives it.
static TITLE: LazyLock<Regex> = LazyLock::new(|| {
    #[allow(clippy::unwrap_used, reason = "a literal pattern, checked by the tests")]
    Regex::new(r"<title[^>]*>([^<]*)</title>").unwrap()
});

/// One description of the map's routes, made from the route table and the page files.
pub struct ApiSpec {
    web: PathBuf,
    version: String,
}

impl ApiSpec {
    const OPENAPI: &'static str = "3.1.0";
    const ABOUT: &'static str = "The home network map: a snapshot of the router's tables, read-only. Nobody logs in: who may read and who \
                                 may change the map is decided by the address a request comes from. A reading from outside the networks \
                                 the map is shown to gets 403, and a change must also come from the map's own page, as JSON. A refusal is \
                                 JSON, {\"error\": \"…\"}, said in the language of ?lang=. The pages' own files — scripts, styles, pictures \
                                 and the dictionaries at /lang/<code>.json — are served beside the pages and are not listed.";
    const NOT_DESCRIBED: &'static str = "not described yet";

    /// The description of the routes beside the pages in `web`. A working copy holds no commit, and /healthz says null; here the field
    /// must be a string, so it says that it does not know.
    pub fn new(web: &Path, version: Option<&str>) -> Self {
        Self { web: web.to_path_buf(), version: version.unwrap_or("unknown").to_string() }
    }

    /// The whole document.
    pub fn document(&self, routes: &[Route]) -> Value {
        let mut paths: Vec<(String, Map<String, Value>)> = Vec::new();
        let mut add = |path: &str, method: &str, operation: Value| match paths.iter_mut().find(|(have, _)| have == path) {
            Some((_, methods)) => drop(methods.insert(method.to_string(), operation)),
            None => paths.push((path.to_string(), Map::from_iter([(method.to_string(), operation)]))),
        };
        for route in routes {
            add(route.path, &route.method.to_lowercase(), Self::operation(route));
        }
        for (path, title) in self.pages() {
            add(&path, "get", Self::page(&title));
        }
        paths.sort_by(|one, other| one.0.cmp(&other.0));
        let paths: Map<String, Value> = paths.into_iter().map(|(path, methods)| (path, Value::Object(methods))).collect();
        // Nobody logs in, so there is no scheme to name, and every route is open: security [].
        json!({"openapi": Self::OPENAPI,
               "info": {"title": "lan-map", "version": self.version, "description": Self::ABOUT},
               "paths": paths,
               "components": {"securitySchemes": {}}})
    }

    /// One route, as its row of the table tells it.
    fn operation(route: &Route) -> Value {
        let mut responses = Map::new();
        responses.insert(
            "200".into(),
            match route.body {
                Body::Json => {
                    json!({"description": "JSON; its fields are not described here yet.", "content": {"application/json": {}}})
                }
                Body::Markdown => json!({"description": "Markdown text.", "content": {"text/markdown": {}}}),
            },
        );
        if route.reads_json {
            responses.insert("400".into(), json!({"description": "The body lacks what this route needs."}));
        }
        match route.gate {
            Gate::Open => {}
            Gate::Watch => drop(
                responses.insert("403".into(), json!({"description": "Asked from outside the networks the map is shown to."})),
            ),
            Gate::Write => {
                responses.insert(
                    "403".into(),
                    json!({"description": "Not from the map's own page, or from an address that may not change the map."}),
                );
                responses
                    .insert("415".into(), json!({"description": "Not sent as JSON: Content-Type must be application/json."}));
            }
        }
        let mut operation = Map::new();
        operation.insert("summary".into(), Value::from(route.summary));
        operation.insert("security".into(), json!([]));
        operation.insert("responses".into(), Value::Object(responses));
        if !route.more.is_empty() {
            operation.insert("description".into(), Value::from(route.more));
        }
        if !route.asks.is_empty() {
            let parameters: Vec<Value> = route
                .asks
                .iter()
                .map(|name| json!({"name": name, "in": "query", "required": false, "schema": {"type": "string"}, "description": Self::question(name)}))
                .collect();
            operation.insert("parameters".into(), Value::from(parameters));
        }
        if route.reads_json {
            operation.insert(
                "requestBody".into(),
                json!({"required": true, "description": "JSON; its fields are not described here yet.", "content": {"application/json": {}}}),
            );
        }
        Value::Object(operation)
    }

    /// What a question a route reads means.
    fn question(name: &str) -> &'static str {
        match name {
            "lang" => {
                "the language of the answer, by its dictionary's code (en, ru); without it the browser's Accept-Language decides, and failing \
                 that it is English"
            }
            "at" => "a kept snapshot, by its name from /api/history; without it, the latest one",
            _ => Self::NOT_DESCRIBED,
        }
    }

    /// Every HTML file beside the scripts: its address, and the title it gives itself.
    fn pages(&self) -> Vec<(String, String)> {
        let Ok(entries) = fs::read_dir(&self.web) else {
            return Vec::new();
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ending| ending == "html") && path.is_file())
            .collect();
        files.sort();
        files
            .iter()
            .filter_map(|file| {
                let name = file.file_name()?.to_str()?;
                // absent-ok: a page that cannot be read has no title to give, and its summary then says nothing — the tests notice.
                let text = fs::read_to_string(file).unwrap_or_default();
                let title = TITLE.captures(&text).and_then(|found| found.get(1)).map_or("", |title| title.as_str().trim());
                let path = if name == "index.html" { "/".to_string() } else { format!("/{name}") };
                Some((path, title.to_string()))
            })
            .collect()
    }

    /// A page for people. One with no title says nothing, and the tests notice.
    fn page(title: &str) -> Value {
        let summary = if title.is_empty() { String::new() } else { format!("A page for people: {title}.") };
        json!({"summary": summary, "security": [],
               "responses": {"200": {"description": "HTML.", "content": {"text/html": {}}}}})
    }
}
