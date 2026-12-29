//! The program: `buoy [--home <folder>] [--after]`. The folder holds `plugins`, and `data` for all that is kept; without it that is the
//! folder of the program itself. `--after`: another one that is about to end has started it, having renewed the program.
#![windows_subsystem = "windows"]

use buoy::live::screen;
use buoy::net::Https;
use buoy::window;
use std::path::PathBuf;

fn main() -> std::process::ExitCode { match run() { Ok(()) => 0.into(), Err(e) => { window::say(&e); 1.into() } } }

fn run() -> Result<(), String> {
    let own: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no folder")?.into();
    let (mut home, mut after) = (own.clone(), false);
    let mut rest = std::env::args_os().skip(1);
    while let Some(a) = rest.next() {
        match (a.to_str(), a == "--home") { (_, true) => home = rest.next().ok_or("--home <folder>")?.into(), (Some("--after"), _) => after = true, _ => return Err("buoy [--home <folder>]".into()) }
    }
    if after { window::wait_for_the_old(&home); }
    // What cargo has built is not the program that players have.
    let program = (!cfg!(debug_assertions)).then_some(own);
    window::start(home, program, buoy::community::ours(), || Ok(Box::new(Https::new()?)), |w, sight| Box::new(screen::Screen::new(vec![w.clone()], sight)), screen::there, true)
}
