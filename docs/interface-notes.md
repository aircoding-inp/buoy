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

Three pages: the games one has, one game, the plaza. 反馈 stands in the title bar of each of them and opens a dialog over it. With one game there is nothing to choose, so its page is the first and is opened by itself; without any it is the plaza. What is seldom needed, such as the program's version and the group for questions, is in the settings at the right of the title bar. A place has one name wherever it is spoken of. A game's page has a tab for each plugin with a choice and 游戏内显示, where the panels stand at their real places on a picture of the game: the host paints a panel with `Painter::alone` and says where it lies, the plugin names it in `[[panel]]`, and a setting with the same `id` stands beside its panel. The foot with 开始 is on every tab.

- Closing the window ends WebView2 with all its processes. While the player is guided the program stays in the tray, else it ends. A second start opens the window of the first.
- The debug build reads `host/ui` from the disk, the release build carries it.
- `buoy-dev window <recording> <folder>` opens the window with a recording in place of the game. `BUOY_ASIDE=1` opens it beside the screen without taking the focus; with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<port>` a script can then click and take pictures.
- `buoy-dev window … --feedback http://127.0.0.1:<port>/` sends what the player writes to a receiver on this PC, and only there; plain HTTP goes nowhere else.
- The text size set in Windows also enlarges the page, so the window grows with it.

## The live host must still

- choose the clock for captures, see below;
- show that its keys work in the real game: they are registered with `RegisterHotKey`, only while the game is in front and the plugin awake. The launcher of Silver Palace asks for administrator rights, so the game most likely runs with them, and then `GetAsyncKeyState` and keyboard hooks tell an ordinary program nothing;
- refuse links and junctions in a plugin's folder when installing it;
- take back a plugin's kept facts and its store when it is removed for good, not when it is only stopped;
- tell a publisher that was refused because another one had the fact when that one stops;
- compile a new plugin off the driver's thread: today captures wait 0.2 to 0.6 s for it, once for each version of a plugin;
- decide on the priority of the threads for plugins and searches with the live game.

## On a phone

`android/` is the program for Android 10 and later: the same `host/` as a library, a little Java around it, and the page of the window with `ui/phone.css` over it. Made with `android/build.sh`, without Gradle. What differs from Windows lies beside it under the same names (`machine/`, `net/`, `seal/`, `draw/canvas/`), and `host/src/java.rs` is the only way to Java. `live/phone/show.rs` paints into pictures; Android puts them on the screen, turns the arrows and slides the maps.

- **The picture** comes from MediaProjection. Android asks the player each time. A picture of the whole screen has our marks in it too, so then nothing is drawn where plugins or the host look (`hub.reads()`): no path on the minimap, no marks on the opened map. What a plugin has looked at counts for 20 s, but no longer than the screen it was on, and the overlay is told whenever this changes. Newer Android (14 since its second quarterly release) can record one app alone, without what lies over it: then everything is drawn as on a PC, as long as the picture is as large as the screen. Which of the two it is Android does not tell, so `Guide` looks for our own button in the picture: it is always there while the game is in front, and nothing of ours lies over it. A picture without it for 1.5 s is of the game alone, one with it is of the whole screen until the recording ends; until either is known it counts as the whole screen. When another app was shared than the one in front, and nothing was ever drawn, the player is told once.
- **The overlay** is one window over everything that lets touches through; Android demands that it is at most 80 % opaque, or it takes the touches from the game. Several windows add up, so there is one; `android/try.sh` tries on a phone or an emulator, without a game, that none ever stays behind. Beside it are small windows that take touches: the button, its menu, and one over each key in a panel. `[[key]]` shows its name there, not a press.
- **The game in front** is not told by Android. It counts as in front when the screen lies on its side and our own page is not seen; of an app recorded alone Android tells whether it is seen.
- A game is known on phones when its plugin names `apps` in `window`; the shop's list says so (`phone`), and only those are offered. Its looks and areas have to be those of the phone's screen, which are others than on a PC: a screen is described a second time with them, and `touch()` tells the plugin which layout it reads. 白银之城 draws the same minimap there, 1.25 times as large.
- A game keeps its interface away from the camera in the screen, on both sides alike, by a distance that differs with the phone. With `inset` in `[game]` the host looks for it whenever no screen is recognised, once a second: all looks of a screen have to match at the same distance. From then on every area at a left or right corner lies so much further in. `buoy-dev run --phone` does the same with a recording.
- Movable panels begin at 150 %: at 100 % their small letters are one millimetre high on a phone.
- Android begins its question with one app alone, where it can do that, and shows no word of ours beside it: that only the game has to be shared for lines on its maps is said after the whole screen was chosen, three times at most. The question about notifications comes first and is answered before the next: Android gives no answer while a second question is open.
- The program renews itself from `phone` in the shop's list: `buoy.apk`, laid by `stock` when the packed folder has `phone/buoy.apk`. Android asks before it installs.
- Android ends programs in the background whenever it likes: 上次意外退出 is said only when Android itself calls it a crash.
- The page is drawn by a process of its own, which Android may end when a game needs the memory. In front the page is then made anew, in the background it is closed; the guide goes on (`Main.onRenderProcessGone`).
- The keyboard takes its place from the page (`adjustResize`), so a dialog has to work in 180 pixels of height: its middle scrolls, its foot stays. Android 10 does not do that in a window without the status bar, so there the bar stays.
- 反馈 takes pictures from the chooser of Android, so the program needs no right to the photos. 存成文件 puts the zip into the downloads and offers to share it.
- The page is drawn by the WebView that the phone has, and some keep the one they came with: with `toSorted` in it (Chrome 110) the page of 0.3.1 and 0.3.2 stayed empty on them. Now every page was looked at in Chromium 84, upright and on its side. `NEEDS` in `host/ui/fault.js` is that version; a test in `page.rs` refuses later words. If the page cannot run, `fault.js` says so in its place, and what went wrong stands in the log, with the browser's version at the head of every page.
- Tried in an emulator (Android 12, x86_64) with a recording of the PC in place of the game: 11 places found, each within 0.6 px of the map from those the PC finds; 17.7 % of a core and 366 MB with the page open, debug build. The release for arm64 (11.3 MB) ran there too, translated, with places as near to the PC's; the search has its own NEON sums beside those for SSE2. In the real 白银之城 (Android 15 in the emulator, 2400 x 1080 with an emulated camera hole, 2026-12-29) the interface was found 77 pixels further in, and at three places the minimap's position was within 0.6 m of the arrow on the opened map. Nothing is known yet about a real phone: heat, battery, makers that end services.

## Fetching

`net.rs` uses WinHTTP: HTTPS only, the proxy set in Windows, no redirects (the player agreed to the servers he was shown), no cookies, no name of the program. A plugin's list may give a file a body to be sent with a POST, always the same one. Only status 200 counts; a web page, an empty file, one that breaks off, more than 64 MB or two minutes are errors, and what failed is tried again after 30 s while somebody waits for it. Eight files at a time; what is on the screen comes before what is fetched for later. If a source names several addresses, the next is tried when one fails. A plugin with a `whole` source starts when all of it is there, and so do those that need its facts: a plugin asleep would not hear of facts that come later.

Three things renew themselves, each on its own: the program (asked for in the settings), the plugins (in the plaza, whose number counts only them), the data of a map. Data is not bound to a plugin's version: a source that its author changes in place is `live`, asked for again once a day or when the player wants it; one at a fixed address changes with the plugin. If a game has several sources, the plugin offers them as a setting and each `[[data]]` says `when` it counts.

## The plaza

`shop.rs` reads the index, `stock.rs` makes it, `seal.rs` checks it. The index lists the games that have a plugin, the plugins, the program, and of every file its size and hash; it is signed with a key that is not in this repository, and nothing is installed that it does not vouch for. `feedback` in it, if it is there, is where reports go instead of the address built in; an older program passes over what it does not know. It lives with our plugins on the branch `shop` of this repository, one tag `s<serial>` for each publication; `shop::BRANCH` and `REPO` say so, and `shop::name` finds the file for an address when a shop in a folder is tried out; a serial below the last one seen is refused. Programs up to 0.3.1 look into `buoy-shop`, which gets the same list with the same number for as long as they are in use, and nothing else. jsDelivr keeps a branch for up to 12 hours, but not that a tag is missing: the program takes the list of the branch and asks the same server for `s<serial + 1>` until there is none, so a new list is seen as soon as its tag is pushed. Plugins come from jsDelivr; it refuses programs, so the program comes from Cloudflare Pages, where a release sends it, then from GitHub Pages, which `.github/workflows/pages.yml` fills from the last two releases on GitHub. (Not from the release itself: GitHub sends whoever asks on to other servers, and `net.rs` follows nobody.) Of 15 probes in China (globalping.io, 2026-12-29) 14 and 15 reached a page of the first, 13 of the second, 4 and 7 the third. The program is replaced by renaming, so that a failure leaves the old one. A plugin and what it needs of a game are fetched together; deleting one leaves the player's progress.

A game's picture is by its makers. The index names addresses on their own server or on the page of a shop they gave it to (`art` in `shop/games.toml`, the next is taken when one fails) and what has to stay in sight when only a band of it is shown. Every player's PC fetches it from there into `data/pictures`, at the start unless 自动检查 is off, and when the plaza is opened; it is kept until the index names others. It is never in this repository, in the shop or in a release. Without it the last picture of the game stands in, or a colour.

更新与公告 is a dialog over the first page when the program opens, and in the settings. What it says stands in `shop/notes.toml` and travels in the index (`notes`), so a word to all needs no new program. It shows what is known when the page begins; a list that comes later waits for the next time, or it would step between the player and what he does. An entry with `program` is seen from that version on, one with `on` only on a PC (`pc`) or only on a phone (`phone`): a phone has neither the keys nor most of the games. 下次更新前不再显示 keeps the entries there are in `program.json`: it opens again once there is another, not when a line was mended. `stock` refuses a list with a new version of anything and no new entry, for a PC and, where the list brings the program for phones, for a phone.

## Plugins by others

`origins.rs` writes down where each plugin has come from, in `data/origins.json`, with a print of its `plugin.toml` and `plugin.wasm`. Only what the program itself has installed counts as ours or as the community's; what lies in the folder with another print was put there by somebody and is `import`, whatever it is called. A plugin all of whose files are as our sealed list has them is ours, whoever put it there: so a player who throws `data` away has ours again as soon as there is a list. The first start of 0.3.1 has no `origins.json`: then one that is older than on our list counts as ours too. `buoy-dev pack` writes it for what it packs, so a build copied into a player's folder by hand does not count as ours.

`package.rs` has all that is asked of a package, once: `buoy-dev zip` and `check` use it, the program before it installs, the repository buoy-plugins before it takes one. `stranger` holds for every plugin that is not ours, also when it is loaded: its lists have to lie in the package, it says no fact that belongs to a game unless it brings that game, its screens do not count while ours describes the same. Of two that offer the same, ours has the key and is asked for the fact.

What is left open: which of the files on its list a plugin asks for, and when, is seen by the server they are on. With a list of a thousand files that is ten bits for each request.

`program/guests.rs` brings one in. A repository's newest release is found without GitHub's API: the address `releases/latest/download/buoy-plugin.zip` leads to one with the tag in it, and that to GitHub's store (`github.rs`). Nowhere else is a redirect followed. Everything is fetched and looked through first, then shown, then installed; a later version is shown again only if it has a key, an address, a fact, a game or a screen more. What a plugin has kept belongs to its line, the repository it is from: another one of the same id finds an empty folder, and the first finds its own again (`data/aside`). A deleted one lies in `data/deleted` until the next is deleted under that name.

`community.rs` reads and makes the community's list. Its key is `host/src/community.key`; while that is empty nobody is asked and nothing of it is seen. A renewal that changes nothing the player was shown is taken by the bot itself; a new name, author, sentence, tag or picture waits for a person, as does a new key, address, fact or game. `stopped` in it stops what came through it, `stopped` in the shop's index any plugin that is not ours, by its id and, if named, the prints.

A plugin says with `tags` what it is for, out of the fixed list in `words.rs`; the plaza has a tab for each game and a button for each tag that something there has. For our own plugins the tags stand in `shop/games.toml`, because programs before 0.3.1 refuse a plugin.toml with a word they do not know. Its picture is `cover.jpg`, `.png` or `.webp` in the package, 21 to 9. For a plugin that is not there yet it lies beside the package on the community's list, with its SHA-256, and is fetched into `data/covers` when the player opens the plaza; without one the game's own picture stands there.

To see all of this without the network: `buoy-dev window <recording> <folder> --shop <shop> --community <list> --key <public half> --github <folder>`, where the last has `<owner>/<name>/<tag>/buoy-plugin.zip` and stands for GitHub.

A plugin's names are read by players: what cannot be seen or turns letters around is refused. The page puts every text of theirs through `esc`.

## The log

`journal.rs` writes, on a thread of its own, into `data/logs/<when the program began>/`; `machine.rs` says what PC it is, `moments.rs` when something seems wrong. Nothing leaves the PC by itself; see 反馈 below.

- `log.txt`: versions, Windows, graphics card, screens and window; then only what changes: screens, places found and lost, keys, settings, downloads, what plugins log, why one stopped. Once a minute a line with the processor, memory, captures, painting and searches. The last line of a run that ended well is `end`; if it is missing, the next start says 上次意外退出 once. A panic and a fault in any module (`CRASH … in <module>+<offset>`) are written down while the program falls; the offset is read with the symbols of that release, so keep its `buoy.pdb`.
- A moment is a folder beside it with the pictures of the last minute, `kept.csv` and `play.txt`. It is written when the player presses 记下这一刻, when he walks and is not found for 30 s, is suddenly far away, or the opened map and the minimap disagree, and when the game showed that something was taken. Each reason counts four times a run at most, two minutes apart; of what was taken the newest ten are kept.
- Where a game prints the place (`plugins/minimap/src/printed.rs`), the plugin logs each place it read and did not take, with the reason and where it held him to be, the same reason every 10 s at most (the first place of all, with nothing to compare it with, is only counted); and once a minute how many it took, could not read and did not take, and how far they were from the minimap. Only the coordinates: what else stands in that line is not read, and its picture is not kept.
- `buoy-dev run <moment> <plugin> --play <moment>/play.txt` plays one again. On the recording it finds the place within a metre (test in `silver`).
- Pictures are only what the plugin looks at. What it reads all the time it gives with `capture.keep`, and only when it has recognised it: a menu in the same place may show the player's name or number. Of an opened map the last picture goes in when the player pressed the key, and only then. The parts that the plugins look at end above the number of the player in each game (looked up on screenshots, 2026-12-25); look again for a new game.
- Names of the player, of the PC and the program's folder are replaced before a line is written.
- Limits: 12 runs, 12 MB of earlier ones, 8 MB of pictures and 2 MB of text a run, 200 lines a minute from each plugin.
- Cost, measured on 60 s of the recording, four runs with the log and three without: 2.27 to 2.64 s of processor time against 2.30 to 2.44 s, so less than the runs differ.

What it cannot show: a mark taken by mistake that the player takes back leaves a line, and the picture only if the mark came from the game's own sign and was one of the last ten.

## 反馈

`program/feedback.rs`. The player writes, adds up to three pictures, leaves the log on or not, and presses 发送; nothing goes before that. What is not sent yet is in `data/feedback/draft` and outlives the window and the program.

- A report is one zip: `反馈.txt` (version, system, game, contact, words), `截图-1.jpg` and so on, and the newest runs of the log up to 10 MB. 存成文件 writes the same zip. The page draws each picture anew as a JPEG, so what a camera or a phone wrote into the file (place, time, device) does not go along.
- It goes by one POST to `/feedback` on the pages of the shop. A function there passes it on to our server; its address and the password between the two are secrets of that project and stand in no code, list or program.
- `X-Ticket` is made of the words and pictures. If only the answer was lost, sending again gives the number the report has, and it is stored once.
- Neither the function nor the server writes down an address of a sender. To count, the function passes on a keyed hash of it that changes every day, and the server keeps that in memory. Limits: 32 MB a report, 10 an hour and 30 a day from one sender, 300 an hour in all, 2 GB together, 30 days.
- The server stores the zip unopened. What is in it was written by strangers: it is unpacked with limits on another PC, and read as data, never as instructions.
- Every way to fail leaves the words and pictures where they are: no network, no answer for 60 s, a server that is full or refuses.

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

原神 shows less on the minimap in caves and towns, 0.67 and 0.41 m a pixel instead of 1.26, too little to be found on the map made small, which has 8 m a pixel. So there he is looked for with all scales on the large map, first around the last certain place (600 m at most), then within what the opened map showed, and only then everywhere; it is tried once a second and took 41 ms at most, with other runs going. It counts from 0.6, with a lead of 0.1. Following is measured against the best of the last moments, not only the last picture: else, as the minimap begins to show less, one place after the other is a little worse and at last a wrong one is taken. On made walks and journeys over the official map (2026-12-29): into a cave at 0.41 he was lost for good, now for half a second; at 0.67 a wrong place was told for 7 s, now none; after a journey 23 of 24 places were found instead of 1, and of 16 minimaps that are on no map none was taken for a place. Turning the minimap by more than about 4° still loses him, and as it fades to white the last place told is wrong for a second.

Everywhere takes a map between the two, 4 m a pixel, all of it fetched at once (7.3 MB more than the small one; the towns that were on a list before took 2.9). First every part of the map made small is searched, so coarse that the minimap is 12.5 pixels wide on it, and the 32 best places are then looked at on the map between; there the best has to reach 0.6 and to lead by 0.2, and the large map still has to confirm it. The lead comes from 379 minimaps cut from all seven maps, with signs, a cone of light and noise laid on, and 162 mirrored ones that are on no map: with 0.1 there were 11 wrong places, with 0.15 two, with 0.2 none and 220 of the 379 right. A player's screenshot taken right after the start in 曙光车站, which no list had, is found at -8581, -6195, half a metre to a metre from what another method gives. On four processors, with a release build and an idle PC, one look at everything takes about 1 s, and laying the maps for it 0.4 s, once. Private memory while he is looked for: 121 MB at most instead of 88; while he is followed the same as before.

鸣潮 draws many signs on its minimap, with halos that let the ground through, grey ones and green ones. They were not taken for signs, and on a walk through 黯原 with many of them the player was lost after 2.5 s for five. From how bright grey counts as a sign, 165, was chosen by what it hides: of the pieces of the official maps as large as a minimap at most 2 % lose more than a tenth to it, with 135 up to 9 %, and on real minimaps under the player's cone of light 135 hides up to half of the ground and more. With 165 at least two thirds are left on every real minimap at hand, the walk is followed throughout, and of 13 single minimaps, from a video, all are found instead of 9, all in the right place beside the official map. But the video shows one region only.

What signs hide has a price: `atlas.locate` begins where what is compared is 16 cells wide, and with less than 73 % of the ground of 鸣潮's minimap that is on a map twice as fine; a search everywhere then took 7 s instead of 0.6. So less is left out around the signs if that keeps enough (`left` in `Look`), and if too little is left all the same he is not looked for in that picture. With white discs laid on ten of those minimaps all were found while signs and their edges hid 55 %, and nothing was told with less left; of ten mirrored ones nothing was told at all. Following goes on with whatever is left: with 15 % the place was 2 m off at most.

`walking@1` is there with the arrow alone, so that the bar can say that he is being looked for, and its keys work. Something else in its place must not pass for it. On 99 opened maps that happened three times, all in 终末地: a white bar with writing. So there the yellow rings around the arrow have to be seen too. Of menus hardly a picture is at hand; as they stand still, without a place it also takes three changes of the minimap with the arrow on it.

To try every map, minimaps were cut from the official large maps and laid into a real screenshot. That is easier than the game, which draws its own signs on them. Standing still, right were 19 of 21 for 原神 (7 maps), 20 of 20 for 终末地 (2), 18 of 18 for 鸣潮 (9), 11 of 24 for 星穹铁道 (24) and 18 of 24 for 无限暖暖 (11, floors counted); for the others nothing was told, and never a wrong place or map.

With the release build a search everywhere takes 0.1 s for 原神 and 终末地, 0.5 s for 鸣潮, 0.8 s for 星穹铁道 and 无限暖暖, and following 1 to 4 ms. The small map is let go after ten seconds of following and laid again when the player is lost: 0.1 to 1.8 s. Private memory of `buoy-dev run` with the collecting plugin while following, the picture of the game included: 47 MB 星穹铁道, 61 MB 原神, 99 MB 鸣潮, 170 MB 无限暖暖 with its 69,846 places. Its download took 32 s from Australia, 21 of them for one file of 3 MB.

### The opened map

`plugins/minimap/src/big.rs` watches the middle of the screen, looks for it on all maps of the game with `atlas.survey`, and gives `map@1`; the collecting plugin draws on it. It counts with a score of 0.65 and a lead of 0.1 over every other map, or 0.55 and 0.25. For a minute after closing, the minimap is also tried near what was shown, when the search everywhere is unsure, again and again until he is found: a loading screen comes between. It is a hint only: the player may have looked at another place, so the minimap has to fit there.

On 99 public screenshots of opened maps (2026-12-25) it knew 62: 19 of 24 for 终末地, 14 of 25 for 原神, 6 of 13 for 无限暖暖, 15 of 20 for 星穹铁道, 8 of 17 for 鸣潮. Laid beside the official map none was wrong. Since the smallest zoom of 鸣潮 is tried and a panel on its right is left out, 25 of 29 other pictures of its map are known instead of 13, and none of 85 pictures of other games and menus was taken for one. The others mostly have a panel over them, are not yet explored, or show what the data lacks. 翁法罗斯 has the same city in two times, drawn alike with other things to collect; no picture of the map tells them apart, and nothing is said.

With 24 cut maps of 星穹铁道 shown before their cut minimaps, 14 minimaps were placed instead of 11, none wrong. With the release build a search over all maps takes 0.04 to 0.14 s in a run by itself, at most 0.36 s with three runs at once. Laying the maps for it takes 0.1 to 1.8 s, the first time it is opened; they are let go a minute after closing.

## Growing

- A new event or a new value of one must be held back from plugins that name an older version. There is none yet, so neither is the gate.
- `plugins/library/Cargo.toml` has a version of its own. It has to follow the interface's or go.

## Goes into the plugin library, not into the contract

- The tracking loop: one search at a time, near or wide, confirm, give up. Most mistakes of the author who read the minimap were here.
- Names with one misread letter; numbered ids, so that old answers are ignored.
- Screenshot pixels to `area`, a bearing to an arrow, sending only what changed, reading the file of `places@1`, the counts of `choice@1`.

## Collecting

`plugins/collect` leads as the route program did: the same costs, limits and rules, in metres and with floors and entrances instead of sewers. Left out is its log of how long each leg took. A target stays until he is there: another takes its place only when he has gone away from it, 30 m and a quarter more than he had come near (`TURNED`), or chooses anew what he collects. The old program weighed the order again every few metres, and over kilometres that search errs by more than the 15.6 m it asked for, so the target went to and fro. The setting `lock`, on at first, locks each new target. What lies within 40 m, with the target at least three times as far, comes first all the same (`BEFORE_HIM`), unless he has locked the target himself: until 0.2.9 whoever stood before a chest could be led away from it. The player saves his progress as a file, and brings one in, under 收集记录 on the page of the function (`export`, `import`).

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
