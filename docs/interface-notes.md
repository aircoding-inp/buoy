# Notes for whoever goes on with the host and the plugin library

The files in `interface/` are the contract. `host/` runs plugins by it, on recordings or over a window of the screen, and draws what they show; `buoy` is the program with its window. What it does is held by its tests:

| tests in `host/tests` | what they hold |
|---|---|
| `contract` | every function, event and limit of the contract, one by one |
| `growth` | a plugin built with 0.3.0, kept as a file, runs in every later 0.3.x and says so when it cannot |
| `limits`, `hurt` | loops, crashes, too much memory, too much of anything, panics in the host, damaged files: only the plugin at fault stops |
| `collect`, `reader` | whole plugins, the real one for collecting on a made-up city and an example that reads the minimap, on drawn pictures |
| `program` | what is behind the window, driven as the page drives it: choosing a game, keys, panels, downloads, functions on and off, what is kept, the log and what is sent of it; no picture before the player begins |
| `silver` | the real plugin on the real recording, against a reference made another way, and again on what a log kept of it; passes without testing where these are missing |
| `live` | real windows over a stand-in for the game: they look as painted, are never in our own pictures, take no click, slide, can be moved. Only with `BUOY_SCREEN=1`; the one for sliding needs a monitor that is awake |

How the overlay is made: `draw/` lays a scene out and paints it, in one picture for the developer or piece by piece for the windows; `live/` has one DirectComposition window for each panel and each view, on a thread of its own. The painter uses the processor (WARP), Windows moves arrows and maps between updates. A map is painted somewhat larger than its view, so that it can slide; marks held at the rim lie on a layer of their own that does not. A window that lies over something a plugin looks at is excluded from captures before it is moved there.

## The program's window

`program.rs` holds what the window shows and does, without any window; `window.rs` has the icon in the tray and the WebView2 window; `host/ui` is the page. The page gets the whole state as one JSON each time something changed and answers with orders such as `{"do":"enter","game":"silver"}`. It can reach nothing but its own files and the pictures the program has put on the shelf. A game's colours and fonts come from `[window]` in its skin.

Three pages: the games one has, one game, the plaza. With one game there is nothing to choose, so its page is the first and is opened by itself; without any it is the plaza. What is seldom needed, such as the program's version and the group for questions, is in the settings at the right of the title bar. A place has one name wherever it is spoken of. A game's page has a tab for each plugin with a choice and 游戏内显示, where the panels stand at their real places on a picture of the game: the host paints a panel with `Painter::alone` and says where it lies, the plugin names it in `[[panel]]`, and a setting with the same `id` stands beside its panel. The foot with 开始 is on every tab.

- Closing the window ends WebView2 with all its processes. While the player is guided the program stays in the tray, else it ends. A second start opens the window of the first.
- The debug build reads `host/ui` from the disk, the release build carries it.
- `buoy-dev window <recording> <folder>` opens the window with a recording in place of the game. `BUOY_ASIDE=1` opens it beside the screen without taking the focus; with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` a script can then click and take pictures.
- The text size set in Windows also enlarges the page, so the window grows with it.

## The live host must still

- choose the clock for captures, see below;
- show that its keys work in the real game: they are registered with `RegisterHotKey`, only while the game is in front and the plugin awake. The launcher of Silver Palace asks for administrator rights, so the game most likely runs with them, and then `GetAsyncKeyState` and keyboard hooks tell an ordinary program nothing;
- refuse links and junctions in a plugin's folder when installing it;
- take back a plugin's kept facts and its store when it is removed for good, not when it is only stopped;
- tell a publisher that was refused because another one had the fact when that one stops;
- compile a new plugin off the driver's thread: today captures wait 0.2 to 0.6 s for it, once for each version of a plugin;
- decide on the priority of the threads for plugins and searches with the live game.

## Fetching

`net.rs` uses WinHTTP: HTTPS only, the proxy set in Windows, no redirects (the player agreed to the servers he was shown), no cookies, no name of the program. A plugin's list may give a file a body to be sent with a POST, always the same one. Only status 200 counts; a web page, an empty file, one that breaks off, more than 64 MB or two minutes are errors, and what failed is tried again after 30 s while somebody waits for it. Eight files at a time; what is on the screen comes before what is fetched for later. If a source names several addresses, the next is tried when one fails. A plugin with a `whole` source starts when all of it is there, and so do those that need its facts: a plugin asleep would not hear of facts that come later.

Three things renew themselves, each on its own: the program (asked for in the settings), the plugins (in the plaza, whose number counts only them), the data of a map. Data is not bound to a plugin's version: a source that its author changes in place is `live`, asked for again once a day or when the player wants it; one at a fixed address changes with the plugin. If a game has several sources, the plugin offers them as a setting and each `[[data]]` says `when` it counts.

## The plaza

`shop.rs` reads the index, `stock.rs` makes it, `seal.rs` checks it. The index lists the games that have a plugin, the plugins, the program, and of every file its size and hash; it is signed with a key that is not in this repository, and nothing is installed that it does not vouch for. It lives in a repository of its own, `buoy-shop`, one tag `s<serial>` for each publication; a serial below the last one seen is refused. jsDelivr keeps the branch for up to 12 hours, but not that a tag is missing: the program takes the list of the branch and asks the same server for `s<serial + 1>` until there is none, so a new list is seen as soon as its tag is pushed. Plugins come from jsDelivr; it refuses programs, so the program comes from Cloudflare Pages, which follows the branch of `buoy-shop`, then from GitHub Pages, then from raw.githubusercontent.com. Of 15 probes in China (globalping.io, 2026-12-29) 14 and 15 reached a page of the first, 13 of the second, 4 and 7 the third. The program is replaced by renaming, so that a failure leaves the old one. A plugin and what it needs of a game are fetched together; deleting one leaves the player's progress.

A game's picture is by its makers. The index names addresses on their own server or on the page of a shop they gave it to (`art` in `shop/games.toml`, the next is taken when one fails) and what has to stay in sight when only a band of it is shown. Every player's PC fetches it from there into `data/pictures`, at the start unless 自动检查 is off, and when the plaza is opened; it is kept until the index names others. It is never in this repository, in the shop or in a release. Without it the last picture of the game stands in, or a colour.

## The log

`journal.rs` writes, on a thread of its own, into `data/logs/<when the program began>/`; `machine.rs` says what PC it is, `moments.rs` when something seems wrong. Nothing leaves the PC by itself: 反馈问题 makes a zip of all runs in `data/feedback` and shows it to the player, who sends it.

- `log.txt`: versions, Windows, graphics card, screens and window; then only what changes: screens, places found and lost, keys, settings, downloads, what plugins log, why one stopped. Once a minute a line with the processor, memory, captures, painting and searches. The last line of a run that ended well is `end`; if it is missing, the next start says 上次意外退出 once. A panic and a fault in any module (`CRASH … in <module>+<offset>`) are written down while the program falls; the offset is read with the symbols of that release, so keep its `buoy.pdb`.
- A moment is a folder beside it with the pictures of the last minute, `kept.csv` and `play.txt`. It is written when the player presses 记下这一刻, when he walks and is not found for 30 s, is suddenly far away, or the opened map and the minimap disagree, and when the game showed that something was taken. Each reason counts four times a run at most, two minutes apart; of what was taken the newest ten are kept.
- `buoy-dev run <moment> <plugin> --play <moment>/play.txt` plays one again. On the recording it finds the place within a metre (test in `silver`).
- Pictures are only what the plugin looks at. What it reads all the time it gives with `capture.keep`, and only when it has recognised it: a menu in the same place may show the player's name or number. Of an opened map the last picture goes in when the player pressed the key, and only then. The parts that the plugins look at end above the number of the player in each game (looked up on screenshots, 2026-12-25); look again for a new game.
- Names of the player, of the PC and the program's folder are replaced before a line is written.
- Limits: 12 runs, 12 MB of earlier ones, 8 MB of pictures and 2 MB of text a run, 200 lines a minute from each plugin.
- Cost, measured on 60 s of the recording, four runs with the log and three without: 2.27 to 2.64 s of processor time against 2.30 to 2.44 s, so less than the runs differ.

What it cannot show: a mark taken by mistake that the player takes back leaves a line, and the picture only if the mark came from the game's own sign and was one of the last ten.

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

In Silver Palace the player chooses whether the minimap stays north up or turns with him, and by one guide turning is what the game begins with. It is not searched at every angle: `plugins/silver/src/rim.rs` reads the angle from the four letters on the rim, of which only the north has wings, and one turn is searched; all four quarters if a sign hides the wings. All of it turns around the point of the player's arrow, two pixels beside the middle of the rim. The recording has a minimap with the north up; turned in the test by 70 degrees a second it gives the same places (99 of 100 within a tenth of a metre) at as many moments. Of the real setting there is one screenshot of a player, found with 0.84. Not seen yet: a sewer with it. The plugins for other games still take the north to be up.

## Minimaps of other games

`plugins/minimap` looks for the minimap on the whole map made small, and what it finds counts only after the large map confirms it near there. It reads no name of a map: all maps of the game are searched at once, the best place has to lead every other by 0.1, and three quarters of the minimap have to lie on what is drawn of that map. When he is lost, all maps are searched again, and a place near the last one counts only if it is about as good as before; otherwise a jump to another map was once taken for a spot 89 m away on the old one. Floors that look the same are told as such (`or`). On public screenshots (2026-12-25) it gave the right place in 3 of 4 for 原神 and 5 of 7 for 终末地, 4 of 5 for 鸣潮 and 6 of 8 for 星穹铁道, and never a wrong one; the others are places the maps do not show, or look too much like another. Of 无限暖暖 it found 7 of 19, all right. Of the other twelve three were taken off the map or on blank water and one was seen at the right spot with too small a lead; why the rest fail is not known. Its interface has two layouts, the minimap 20 pixels lower in one, so both spots are tried. One picture of 星海, which its map lacks, was at first taken for the edge of the open world with 0.86: only 30 % of the minimap lay on the map there, hence the three quarters.

To try every map, minimaps were cut from the official large maps and laid into a real screenshot. That is easier than the game, which draws its own signs on them. Standing still, right were 19 of 21 for 原神 (7 maps), 20 of 20 for 终末地 (2), 18 of 18 for 鸣潮 (9), 11 of 24 for 星穹铁道 (24) and 18 of 24 for 无限暖暖 (11, floors counted); for the others nothing was told, and never a wrong place or map.

With the release build a search everywhere takes 0.1 s for 原神 and 终末地, 0.5 s for 鸣潮, 0.8 s for 星穹铁道 and 无限暖暖, and following 1 to 4 ms. The small map is let go after ten seconds of following and laid again when the player is lost: 0.1 to 1.8 s. Private memory of `buoy-dev run` with the collecting plugin while following, the picture of the game included: 47 MB 星穹铁道, 61 MB 原神, 99 MB 鸣潮, 170 MB 无限暖暖 with its 69,846 places. Its download took 32 s from Australia, 21 of them for one file of 3 MB.

### The opened map

`plugins/minimap/src/big.rs` watches the middle of the screen, looks for it on all maps of the game with `atlas.survey`, and gives `map@1`; the collecting plugin draws on it. It counts with a score of 0.65 and a lead of 0.1 over every other map, or 0.55 and 0.25. For a minute after closing, the minimap is also tried near what was shown, when the search everywhere is unsure. It is a hint only: the player may have looked at another place, so the minimap has to fit there.

On 99 public screenshots of opened maps (2026-12-25) it knew 62: 19 of 24 for 终末地, 14 of 25 for 原神, 6 of 13 for 无限暖暖, 15 of 20 for 星穹铁道, 8 of 17 for 鸣潮. Laid beside the official map none was wrong. The others mostly have a panel over them, are not yet explored, or show what the data lacks. 翁法罗斯 has the same city in two times, drawn alike with other things to collect; no picture of the map tells them apart, and nothing is said.

With 24 cut maps of 星穹铁道 shown before their cut minimaps, 14 minimaps were placed instead of 11, none wrong. With the release build a search over all maps takes 0.04 to 0.14 s in a run by itself, at most 0.36 s with three runs at once. Laying the maps for it takes 0.1 to 1.8 s, the first time it is opened; they are let go a minute after closing.

## Growing

- A new event or a new value of one must be held back from plugins that name an older version. There is none yet, so neither is the gate.
- `plugins/library/Cargo.toml` has a version of its own. It has to follow the interface's or go.

## Goes into the plugin library, not into the contract

- The tracking loop: one search at a time, near or wide, confirm, give up. Most mistakes of the author who read the minimap were here.
- Names with one misread letter; numbered ids, so that old answers are ignored.
- Screenshot pixels to `area`, a bearing to an arrow, sending only what changed, reading the file of `places@1`, the counts of `choice@1`.

## Collecting

`plugins/collect` leads as the route program did: the same costs, limits and rules, in metres and with floors and entrances instead of sewers. Left out is its log of how long each leg took. The player saves his progress as a file, and brings one in, under 收集记录 on the page of the function (`export`, `import`).

That file is as the page of Gucia Library writes it, `{"__idScheme":"region-blocks-v1","SF0208":true,…}`, so each reads the other's; what has to stand at its top, and which of its ids mean one place of ours, silver says in `places@1` (`progress`). Ours holds only what is collected: the page leaves alone what a file does not name, and `collect` only adds, so nothing gets lost either way, and taking back a mark has to be done on both sides. A file without the right top, or with mostly unknown ids, is refused. The files of the route program (`collectedIds`) are still read. Tried on 2026-12-29 with the page's own code of 1.0.2 and 1.0.3, both ways: every id came through; what a version of the page no longer has it skips.

## What the game shows as collected

The minimap of Silver Palace has a sign at every chest, package and puzzle that is still to be done, and none where that is done. `plugins/silver/src/signs.rs` reads this and gives `taken@1`; the collecting plugin marks by it, but never takes a mark away: that is for the player alone. Found on the recording (2026-12-24), where all seven places that could be judged came out right: five with a sign, two that had been marked as collected without one. Not seen yet: any kind of chest but the middle one with a sign, a chest being opened, signs in sewers (left out for now), signs of places inside houses (a kind of their own, so that they prove nothing for those outside).

No sign proves something only if the game would show one. So a kind counts after two of its places were seen with a sign, once one sign was seen since the start, and what a puzzle opens only after that puzzle is done. By one guide it shows nothing at all for a 坊间流言, not on the map either: those the player marks himself, and they are kept `aside` until he wants them. Our own drawings are never in our captures; the marks are left off the minimap for the player's sake (`alone` in the skin).

The game also counts what was found, for each district and kind (map, the district's name, 资源回收). Reading that page would settle whole groups at once and check the rest.

## Open

Wanted by the authors of the trials, or seen while looking at their plugins:

- a function of the host that finds a small masked picture somewhere in a watched area; each author wrote their own;
- names for screens that every game has: menu, dialog, settings;
- a page form for lists;
- a panel's height, for one that is to stand below another; which of two overlapping panels lies on top; a row in the middle of a panel with a photo;
- the mark `next` hides the game's own arrow of the player when it is close.

Recordings are missing at 1920x1080 and 3840x2160, of the sewers other than Church North, and of a distance of 1000 m and more.
