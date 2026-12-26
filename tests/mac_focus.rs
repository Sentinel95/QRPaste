#![allow(unsafe_op_in_unsafe_fn)]

#[cfg(target_os = "macos")]
#[path = "../macos/app.rs"]
mod app;

fn main() {
    #[cfg(target_os = "macos")]
    app::run();
    #[cfg(not(target_os = "macos"))]
    println!("Skipping native focus check (requires AppKit).");
}
