//! The server as a program of its own, for work on the source: `cargo run -p vodkadaw-mcp`. An installed VodkaDaw
//! carries the same server: `VodkaDaw.exe --mcp`.
fn main() {
    std::process::exit(vodkadaw_mcp::run());
}
