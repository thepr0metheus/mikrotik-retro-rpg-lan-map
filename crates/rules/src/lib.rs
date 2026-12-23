//! The map's rules without input or output: what the router's tables mean, who reaches whom, and how all of it is told in words.
//!
//! This crate touches no file, socket, thread or environment, and reads no clock: time comes as a parameter (`tools/check_rust_contract.py`
//! holds it to that). So every rule here is checked by values alone.

pub mod access;
pub mod addresses;
pub mod atlas;
pub mod audience;
pub mod changes;
pub mod clock;
pub mod containers;
pub mod destinations;
pub mod gate;
pub mod iso;
pub mod json_form;
pub mod layout;
pub mod letters;
pub mod listening;
pub mod memory;
pub mod model;
pub mod names;
pub mod overseas;
pub mod pattern;
pub mod percent;
pub mod ports;
pub mod quoted;
pub mod roads;
pub mod said;
#[cfg(test)]
pub(crate) mod samples;
pub mod scribe;
pub mod settings;
pub mod snapshot;
pub mod spans;
pub mod specs;
pub mod sprites;
pub mod tongue;
pub mod traffic;
pub mod value_text;
pub mod values;
pub mod view;
#[cfg(test)]
#[path = "words_tests.rs"]
mod words_tests;

pub use addresses::{Address, Network, NotANetwork};
pub use clock::Clock;
pub use iso::Iso;
pub use json_form::JsonForm;
pub use letters::Letters;
pub use pattern::Pattern;
pub use percent::Percent;
pub use quoted::Quoted;
pub use said::{Part, Said};
pub use snapshot::{BadSnapshot, Row, Snapshot};
pub use tongue::{Book, Language, Shelf, Tongue};
