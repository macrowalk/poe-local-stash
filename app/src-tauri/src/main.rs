// A release build runs with no console window on Windows; a debug build keeps one for its output.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    poe_local_stash_lib::run();
}
