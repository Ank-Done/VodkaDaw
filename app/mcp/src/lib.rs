//! VodkaDaw's tools for Claude, as an MCP server over stdio.
//!
//! One set of tools, two places to work: a project file (no window, nothing to hear until it is rendered), or the
//! open program through its link, where the person sees every change and takes it back with Ctrl+Z, one step for
//! each order. Every tool is a change of a `Project` of the real model; the engine that renders and the files that
//! are written are the program's own.
mod doc;
mod edit;
mod listen;
mod look;
mod notation;
mod out;
pub mod rpc;
mod theory;
mod tools;

/// Every failure is a sentence that says what to do instead: it goes to Claude as the tool's answer.
pub type Res<T> = Result<T, String>;

/// Where the tools look for packs of recordings: beside the program, and in the data folder of the window
/// (`VODKADAW_HOME/data` when that is set, as in the tests; else where the installed program keeps its data).
pub fn pack_places(home: Option<std::path::PathBuf>) -> Vec<std::path::PathBuf> {
    let data = home.map(|home| home.join("data")).or_else(vodkadaw_desk::packs::window_data);
    let demos = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|p| p.join("demos")));
    vodkadaw_desk::packs::places(data.as_deref(), demos.as_deref())
}

/// Serves until the input ends. The exit code of the process.
pub fn run() -> i32 {
    // The sentences of the program's own parts (files, export) come in English here: Claude reads them.
    vodkadaw_desk::say::set_language("en");
    // The recorded instruments beside the program are sounds for Claude too. The program's own data folder may
    // hold more; a broken pack is named on the error stream and left out.
    for line in vodkadaw_desk::packs::offer_all(&pack_places(std::env::var_os("VODKADAW_HOME").map(std::path::PathBuf::from))) {
        eprintln!("vodkadaw-mcp: a pack of recordings was left out: {line}");
    }
    let stdin = std::io::stdin();
    match rpc::serve(stdin.lock(), std::io::stdout()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("vodkadaw-mcp: {e}");
            1
        }
    }
}
