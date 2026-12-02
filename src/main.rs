mod animation;
mod cli;
mod config;
mod desktop;
mod dock;
mod gui;
mod icons;
mod ipc;
mod niri;
mod renderer;
mod wayland;

use std::process;

fn main() {
    if let Err(err) = cli::run() {
        eprintln!("drizzle: {err}");
        process::exit(1);
    }
}
