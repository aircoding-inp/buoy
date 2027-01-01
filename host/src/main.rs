//! The program: `buoy [--home <folder>] [--anew | --after]`. The folder holds `plugins`, and `data` for all that is kept; without it that is
//! the player's, see home.rs. `--anew`: another one that is about to end has started it, having renewed the program. Those up to 0.3.5
//! say `--after` instead, and always name the folder, which is the one that they lie in.
#![windows_subsystem = "windows"]

use buoy::home::{self, Home};
use buoy::live::screen;
use buoy::net::Https;
use buoy::window;
use std::path::PathBuf;

fn main() -> std::process::ExitCode { match run() { Ok(()) => 0.into(), Err(e) => { window::say(&e); 1.into() } } }

fn run() -> Result<(), String> {
    let own: PathBuf = std::env::current_exe().map_err(|e| e.to_string())?.parent().ok_or("no folder")?.into();
    let (mut named, mut anew, mut after) = (None, false, false);
    let mut rest = std::env::args_os().skip(1);
    while let Some(a) = rest.next() {
        match a.to_str() { Some("--home") => named = Some(PathBuf::from(rest.next().ok_or("--home <folder>")?)), Some("--anew") => anew = true, Some("--after") => after = true, _ => return Err("buoy [--home <folder>]".into()) }
    }
    if after { named = named.filter(|n| !home::same(n, &own)); }
    let fixed = home::fixed();
    if anew || after { window::wait_for_the_old(&named.iter().cloned().chain([own.clone()]).chain(fixed.clone()).collect::<Vec<_>>()); }
    // What cargo has built is not the program that players have.
    let players = !cfg!(debug_assertions);
    let home = match named { Some(n) => Home::from(n), None if !players => Home::from(own.clone()), None => match window::while_moving(|moves| home::settle(&own, fixed, window::other, moves))? { Some(h) => h, None => return Ok(()) } };
    window::start(home, players.then_some(own), None, buoy::community::ours(), || Ok(Box::new(Https::new()?)), |w, sight| Box::new(screen::Screen::new(vec![w.clone()], sight)), screen::there, screen::front, true)
}
