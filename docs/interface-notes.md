# Notes for whoever goes on with the host and the plugin library

The files in `interface/` are the contract. `host/` runs plugins by it, on recordings or over a window of the screen, and draws what they show; `buoy` is the program with its window. What it does is held by its tests:

| tests in `host/tests` | what they hold |
|---|---|
| `contract` | every function, event and limit of the contract, one by one |
| `growth` | a plugin built with 0.3.0, kept as a file, runs in every later 0.3.x and says so when it cannot |
| `limits`, `hurt` | loops, crashes, too much memory, too much of anything, panics in the host, damaged files: only the plugin at fault stops |
| `collect`, `reader` | whole plugins, the real one for collecting on a made-up city and an example that reads the minimap, on drawn pictures |
| `program` | what is behind the window, driven as the page drives it: choosing a game, keys, panels, downloads, functions on and off, what is kept; no picture before the player begins |
| `silver` | the real plugin on the real recording, against a reference made another way; passes without testing where these are missing |
| `live` | real windows over a stand-in for the game: they look as painted, are never in our own pictures, take no click, slide, can be moved. Only with `BUOY_SCREEN=1`; the one for sliding needs a monitor that is awake |

How the overlay is made: `draw/` lays a scene out and paints it, in one picture for the developer or piece by piece for the windows; `live/` has one DirectComposition window for each panel and each view, on a thread of its own. The painter uses the processor (WARP), Windows moves arrows and maps between updates. A map is painted somewhat larger than its view, so that it can slide; marks held at the rim lie on a layer of their own that does not. A window that lies over something a plugin looks at is excluded from captures before it is moved there.

## The program's window

`program.rs` holds what the window shows and does, without any window; `window.rs` has the icon in the tray and the WebView2 window; `host/ui` is the page. The page gets the whole state as one JSON each time something changed and answers with orders such as `{"do":"enter","game":"silver"}`. It can reach nothing but its own files and the pictures the program has put on the shelf. A game's colours and fonts come from `[window]` in its skin.

- Closing the window ends WebView2 with all its processes. While the player is guided the program stays in the tray, else it ends. A second start opens the window of the first.
- The debug build reads `host/ui` from the disk, the release build carries it.
- `buoy-dev window <recording> <folder>` opens the window with a recording in place of the game. `BUOY_ASIDE=1` opens it beside the screen without taking the focus; with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` a script can then click and take pictures.
- The text size set in Windows also enlarges the page, so the window grows with it.

## The live host must still

- choose the clock for captures, see below;
- show that its keys work in the real game: they are registered with `RegisterHotKey`, only while the game is in front and the plugin awake. The launcher of Silver Palace asks for administrator rights, so the game most likely runs with them, and then `GetAsyncKeyState` and keyboard hooks tell an ordinary program nothing;
- fetch lists and files again now and then: today whatever was fetched once stays for ever;
- refuse links and junctions in a plugin's folder when installing it;
- take back a plugin's kept facts and its store when it is removed for good, not when it is only stopped;
- tell a publisher that was refused because another one had the fact when that one stops;
- compile a new plugin off the driver's thread: today captures wait 0.2 to 0.6 s for it, once for each version of a plugin;
- decide on the priority of the threads for plugins and searches with the live game.

## Fetching

`net.rs` uses WinHTTP: HTTPS only, the proxy set in Windows, no redirects (the player agreed to the servers he was shown), no cookies, no name of the program. Only status 200 counts; a web page, an empty file, one that breaks off, more than 64 MB or two minutes are errors, and what failed is tried again after 30 s while somebody waits for it. One file at a time; what is on the screen comes before what is fetched for later. If a source names several addresses, the next is tried when one fails. A plugin with a `whole` source starts when all of it is there, and so do those that need its facts: a plugin asleep would not hear of facts that come later.

## When to capture

Step 0, first run in the game (2026-12-23, 144 blocks of 3 s): the overlay costs nothing that can be measured, captures do. Reading the screen with GDI makes Windows compose the game's picture for 70 to 100 ms; then it goes back to its own way to the screen, and that change makes one picture about 6 ms late. The change itself was seen on the mock (`GetFrameStatisticsMedia`); in the game the late pictures cluster 90 to 115 ms after a capture. PresentMon's column of composed frames does not show it. While captures are less than about 80 ms old, commits of the overlay seem to make further pictures late.

| captures a second | late pictures a minute, 12 of them without any program |
|---|---|
| 8 | 166, measured |
| 30 | 60, measured |
| 1, 2, 15 | about 31, 50 and 30 to 60, expected from the first run; the second run measures them |

So 4 to 12 a second is the worst choice. What a plugin asks for in `watch` is a wish; the host serves all of them from one clock that runs either rarely, with positions carried on in between, or at gaps of 70 ms and less. Which one, or desktop duplication, which keeps the picture composed all the time, waits for the second run.

Ruled out: AMD's Direct Capture (`AMFDisplayCapture` of `amfrt64.dll`). On 2026-12-24 every start of it was followed by a reset of the graphics card (LiveKernelEvent 141) and it gave black pictures. Whether the driver or our use of it is at fault was not looked into; do not try it on this PC again. Windows.Graphics.Capture and PrintWindow switch the picture just as GDI does (seen on the mock).

## Searching

Near searches take one thread: starting more took 70 to 90 ms on a busy PC, the search itself 1 to 6. A search over a whole map that also has to try 90 turns takes 1 to 2 s on 8 threads, 5 s on a busy PC. A first pass on a coarser copy would cut that and changes nothing in the interface; it is worth doing with the first game whose minimap turns.

A minimap that slides while it fades can score well at a wrong place. Take a new place only when a second look or something else agrees; the plugin for Silver Palace asks for the player's arrow.

## Growing

- A new event or a new value of one must be held back from plugins that name an older version. There is none yet, so neither is the gate.
- `plugins/library/Cargo.toml` has a version of its own. It has to follow the interface's or go.

## Goes into the plugin library, not into the contract

- The tracking loop: one search at a time, near or wide, confirm, give up. Most mistakes of the author who read the minimap were here.
- Names with one misread letter; numbered ids, so that old answers are ignored.
- Screenshot pixels to `area`, a bearing to an arrow, sending only what changed, reading the file of `places@1`, the counts of `choice@1`.

## Collecting

`plugins/collect` leads as the route program did: the same costs, limits and rules, in metres and with floors and entrances instead of sewers. Left out is its log of how long each leg took. The progress of the route program is brought in by the player, on the page of the function (`import`).

## What the game shows as collected

The minimap of Silver Palace has a sign at every chest, package and puzzle that is still to be done, and none where that is done. `plugins/silver/src/signs.rs` reads this and gives `taken@1`; the collecting plugin marks by it, but never takes a mark away: that is for the player alone. Found on the recording (2026-12-24), where all seven places that could be judged came out right: five with a sign, two that had been marked as collected without one. Not seen yet: any kind of chest but the middle one with a sign, a chest being opened, signs in sewers (left out for now), signs of places inside houses (a kind of their own, so that they prove nothing for those outside).

No sign proves something only if the game would show one. So a kind counts after two of its places were seen with a sign, once one sign was seen since the start, and what a puzzle opens only after that puzzle is done. Our own drawings are never in our captures; the marks are left off the minimap for the player's sake (`alone` in the skin).

The game also counts what was found, for each district and kind (map, the district's name, 资源回收). Reading that page would settle whole groups at once and check the rest.

## Open

Wanted by the authors of the trials, or seen while looking at their plugins:

- a function of the host that finds a small masked picture somewhere in a watched area; each author wrote their own;
- names for screens that every game has: menu, dialog, settings;
- a page form for lists;
- a panel's height, for one that is to stand below another; which of two overlapping panels lies on top; a row in the middle of a panel with a photo;
- the mark `next` hides the game's own arrow of the player when it is close.

Recordings are missing at 1920x1080 and 3840x2160, of the sewers other than Church North, and of a distance of 1000 m and more.
