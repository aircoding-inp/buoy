//! Does an overlay, and reading the screen, cost a real game anything? See README.md.
mod dupl;
mod etw;
mod grab;
mod mock;
mod overlay;
mod record;
mod report;
mod run;
mod win;

fn main() {
    win::dpi_aware();
    let args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
    let done = match args.first().map(|s| s.as_str()) {
        None => run::main(),
        Some("report") if args.len() == 2 => report::write(std::path::Path::new(&args[1])).map(|t| println!("{t}")),
        Some("mock") => mock::main(),
        _ => Err("framecheck [--rounds=30] [--secs=3] [--record=0] [--states=off,overlay,...] | framecheck report <folder> | framecheck mock [--secs=60]".into()),
    };
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
