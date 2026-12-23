//! Artefact on rust-glass as a desktop program. See `lib.rs` for the flags.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    artefact_app::main_with_args(std::env::args().collect());
}
