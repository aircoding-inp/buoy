# Rules for work in this repository

- The program only looks at the screen and draws its own windows. Never inject, hook, read the game's memory, open a handle to its process, or send input. Find the game by window title and class.
- `local/` never enters git: maps, points, photos and icons from Gucia Library, official art, the player's recordings, screenshots and progress, downloaded tools, the draft of the program window (it contains such pictures and a font that may not be passed on).
- The host knows no game. Whatever belongs to one game or one feature is a plugin and goes through `interface/overlay.wit`; if a plugin needs something the interface lacks, change the interface, not the host's knowledge of the game.
- Until 1.0 the interface may change together with the plugins in this repository. The rule for growth after 1.0 is at the top of `overlay.wit`.
- Targets are in docs/plan.md, section 四. Measure before saying that something is faster or lighter, and say how it was measured.
- Never write that the program is safe for an account.
- What the user sees is Chinese, short, and says each thing once. Code, comments and interface are English.
- Rust. No dependency without a reason that a few lines of own code would not serve.
- Where the tools are on this PC is in `CLAUDE.local.md`, which stays out of git.
- Test in `host/` with `cargo test`: it builds the example plugins itself. `silver` tests the real plugin on the recording in `local/`, and nothing where that is missing. The plain build is fast enough; `--release` takes minutes.
- `live` shows small windows in the corner of the screen for about twenty seconds and runs only with `BUOY_SCREEN=1`. After a change to `host/src/live` or `host/src/draw` run it, with the monitor awake: Windows moves nothing while it sleeps.
- To try a plugin: `buoy-dev run <recording> plugins/silver <plugin>`, with `--picture <second> <file.png>` to see what it draws; `buoy-dev skin` shows one of everything in a game's look. Without arguments it tells the rest.
- The program: `buoy-dev pack <folder> plugins/silver plugins/collect`, then `<folder>/buoy.exe`; `buoy-dev window <recording> <folder>` runs it on a recording. The page is `host/ui`; docs/interface-notes.md says how a script drives it without disturbing the owner. Look at pictures of it after every change, also at 980x640.
- How things look belongs in `interface/skin.toml` and a game's own skin, never in a plugin or in the painter.
- `host/tests/kept/` holds a plugin built with an older interface. Never build it again to make `growth` pass: the test is there to fail when old plugins would. Before 1.0 a new 0.x needs a new one, made with `KEEP=1`.
- All of `plugins/silver` may be published: maps, points, icons and photos are fetched by each player from their authors' repositories, at one fixed version, and never enter git. `looks/` are drawn, not cut from the game. The plugin itself turns the map's scripts into `places.json`; what it corrects and adds is in `src/tables`, and `alike.json` there holds for that version of the map only. `local/silver/data` is what the player's PC has after fetching: copy it into a state folder's `silver/data` to work without the network.
- `plugins/collect` knows no game either: what it needs of one is in `places@1`. `cargo test -p collect` in `plugins/` tests how it leads, `collect` in `host/` the whole plugin.
