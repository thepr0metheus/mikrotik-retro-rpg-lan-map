//! The page's own files: what lies under `web/` and may be served.

use crate::answer::Answer;
use rules::Percent;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The folder of the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebFiles {
    dir: PathBuf,
}

impl WebFiles {
    /// The kinds of file the page is made of; anything else under `web/` is not served.
    const TYPES: [(&'static str, &'static str); 7] = [
        ("html", "text/html; charset=utf-8"),
        ("css", "text/css; charset=utf-8"),
        ("js", "text/javascript; charset=utf-8"),
        ("json", "application/json; charset=utf-8"),
        ("svg", "image/svg+xml"),
        ("png", "image/png"),
        ("ico", "image/x-icon"),
    ];
    /// Scripts: our own files only. Styles are allowed inside the page too: the hint is placed under the cursor by coordinates, and that
    /// is an inline style. The page loads nothing else.
    pub const CSP: &'static str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'none'";

    /// The files under this folder.
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// The folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn kind_of(file: &Path) -> Option<&'static str> {
        let ending = file.extension()?.to_str()?.to_lowercase();
        Self::TYPES.iter().find(|(known, _)| *known == ending).map(|(_, kind)| *kind)
    }

    /// The file a request path names, or `None`: no dot segments, no hidden files, nothing outside `web/`, only the known kinds.
    pub fn file(&self, path: &str) -> Option<PathBuf> {
        let mut path = Percent::decode(path);
        if path.ends_with('/') {
            path.push_str("index.html");
        }
        let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        if parts.is_empty() || parts.iter().any(|part| part.starts_with('.') || part.contains('\\')) {
            return None;
        }
        let root = self.dir.canonicalize().ok()?;
        let candidate = parts.iter().fold(root.clone(), |folder, part| folder.join(part)).canonicalize().ok()?;
        if !candidate.starts_with(&root) || !candidate.is_file() {
            return None;
        }
        Self::kind_of(&candidate).map(|_| candidate)
    }

    /// A file as the page gets it: asked about again each time, an HTML page with its policy.
    pub fn answer(file: &Path) -> io::Result<Answer> {
        // absent-ok: `file` lets through only the kinds it knows, so a kind is always found.
        let kind = Self::kind_of(file).unwrap_or("application/octet-stream");
        let answer = Answer::body(200, kind, fs::read(file)?).cached(Answer::NO_CACHE);
        Ok(if kind.starts_with("text/html") { answer.field("Content-Security-Policy", Self::CSP) } else { answer })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn web() -> WebFiles {
        WebFiles::new(PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../web")))
    }

    #[test]
    fn the_pages_files_are_served_and_nothing_beside_them() {
        let web = web();
        assert!(web.file("/").is_some_and(|file| file.ends_with("index.html")));
        assert!(web.file("/lang/en.json").is_some());
        assert!(web.file("/specs%2Ehtml").is_some());
        for refused in ["/../Cargo.toml", "/.hidden", "/lang/..%2F..%2FCargo.toml", "/no-such.js", "/a\\b.js", ""] {
            assert!(web.file(refused).is_none(), "{refused}");
        }
    }

    #[test]
    fn a_page_goes_with_its_policy_and_a_script_without() {
        let web = web();
        let page = WebFiles::answer(&web.file("/index.html").unwrap()).unwrap();
        assert_eq!((page.kind.as_str(), page.cache), ("text/html; charset=utf-8", "no-cache"));
        assert!(page.fields.iter().any(|(name, value)| name == "Content-Security-Policy" && value == WebFiles::CSP));
        let script = WebFiles::answer(&web.file("/map.js").unwrap()).unwrap();
        assert!(script.fields.is_empty());
    }
}
