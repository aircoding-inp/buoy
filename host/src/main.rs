//! The program: `buoy [--home <folder>]`. The folder holds `plugins`, and `data` for all that is kept; without it that is the
//! folder of the program itself.
#![windows_subsystem = "windows"]

use buoy::live::screen;
use buoy::window;
use std::path::PathBuf;

fn main() -> std::process::ExitCode { match run() { Ok(()) => 0.into(), Err(e) => { window::say(&e); 1.into() } } }

fn run() -> Result<(), String> {
    let mut rest = std::env::args_os().skip(1);
    let home = match (rest.next(), rest.next()) {
        (Some(a), Some(home)) if a == "--home" => PathBuf::from(home),
        (None, _) => std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no folder")?.into(),
        _ => return Err("buoy [--home <folder>]".into()),
    };
    window::start(home, |w, sight| Box::new(screen::Screen::new(vec![w.clone()], sight)), screen::there, true)
}
