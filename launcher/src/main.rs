// Mortalha Launcher — Rust + Lua
// Interface gráfica em egui/eframe, lógica em Lua (embutida no binário).

mod app;
mod cli;
mod game;
mod github;
mod icons;
mod lua_engine;
mod model;
mod paths;
mod service;
mod settings;
mod theme;
mod updater;
mod util;
mod views;

fn main() {
    let code = cli::run();
    std::process::exit(code);
}
