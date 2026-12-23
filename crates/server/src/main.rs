//! The map's server: the process.

mod answer;
mod api_spec;
mod app;
mod cards;
mod clock;
mod desk;
mod doors;
#[cfg(feature = "test-doubles")]
mod doubles;
mod exchange;
mod failure;
mod merge;
mod packages;
mod pictures;
mod process;
mod refresh;
mod remembering;
mod rounds;
mod route;
mod routes;
mod serve;
mod walks;
mod watcher;
mod web_files;

use process::Process;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    Process::run(&args)
}
