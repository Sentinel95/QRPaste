#![cfg_attr(windows, windows_subsystem = "windows")]
#![allow(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
include!("windows.rs");

#[cfg(target_os = "macos")]
#[path = "../macos/app.rs"]
mod app;

#[cfg(target_os = "macos")]
fn main() {
    app::run();
}
