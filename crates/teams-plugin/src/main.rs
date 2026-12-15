//! AHW plugin executable. The first argument picks the mode.

use std::process::ExitCode;

const MODES: [&str; 5] = ["block", "tool", "tab", "listen", "login"];

fn main() -> ExitCode {
    match std::env::args().nth(1) {
        Some(mode) if MODES.contains(&mode.as_str()) => {
            eprintln!("teams-plugin: mode `{mode}` is not implemented yet");
            ExitCode::from(1)
        }
        _ => {
            eprintln!("usage: teams-plugin <{}>", MODES.join("|"));
            ExitCode::from(2)
        }
    }
}
