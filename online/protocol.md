# What goes to the service and what comes from it

One online map for each game, ours, which all fill together (docs/interface-notes.md, "What players put down for each other", says why it is so). Nothing waits for a look: what is taken here others see at once. `commons.py` is the service, `numbers.json` has every number named here.

## Writing

`POST /commons/write` with `{"me": <256 bits in hex>, "key": …, "do": [<order>, …]}`, up to 50 orders. What others see, likes, and his records on all his devices are only for who has registered (`join` if not); then `key` has to be one that he got for his password (`key` if not: he signs in again). Each gets its own answer in `did`: `{"ok":1, "state": …}` or `{"ok":0, "why": …}`. `state` is `lit` (others see it), `hidden` (reported, called useless by most, or so much of his was reported that the rest waits for us: only its maker sees it) or `gone` (we took it away, or put back what he had changed). Of `keep`, `kept` and `mine` a request has one; a second is `again`, sent again in the next. The same order twice changes nothing. What is `gone` stays so whatever is sent with its `id`, until its maker takes it back with `out`; only then may it be put there again.

`id` is 16 to 32 hex digits, made by the program. `at` stands for `"chart", "grid", "x", "y"` and `"z"` where it is known, side by side in the order. `on` stands for what an order is about: `"of": <id of a mark>`, or for a place of the map `"game", "place": <its id>` and `at`.

| `do` | with | |
|---|---|---|
| `mark` | `id game` at `kind`, `words`? `photo`? `spoils`? | Puts down a mark or changes his own. `kind` is `sign.<name>` for what is only read, else a kind of the game's map: something to collect. `words` up to `words`. `photo`: a JPEG in base64, or `true` for the one it has |
| `say` | `id` on, `words`? `photo`? `asks`? | Words or a picture on any mark. One of the two there must be. `asks`: it belongs to his 「找不到」 and goes with it |
| `lost` | on, `lost`: true or false | 「找不到」, once for each player; again makes it new. `false` when he collected it, took it back or found it. After 14 days it ends by itself |
| `change` | `id game place` at `to` | What he proposes for a place or for a mark of somebody else (then `place` is its id). `at`: where it is now. `to` has one of `{"at": {at}}`, `{"kind": …}`, `{"gone": true}`, `{"was": "at" or "kind" or "gone"}`; the last says that it was right before. One for each player, place and matter: a later one takes the place of the earlier. Where we have put a matter back, all that those who had said so send about it for 30 days is `gone`, and what others send from their nets does not count; the one that was put back stays `gone` until he takes it back. For a mark that we have taken away none is taken (`id`) |
| `route` | `id game stops name`? `loop`? | as before |
| `map` | `id game map` | as before: a whole map of his own. A place in it may have `spoils`, and `photo`, the name `<letters and digits>.jpg` of a picture in `pictures`: his marks go along with their pictures |
| `judge` | `id`, `up`: true, false or null | 有用, 没用, neither |
| `led` | `id` | A mark or a route brought him to something |
| `like` | `game map`, `up`: true or false | He likes a map, or no more. `map`: `ours` for the one that all share, `game` for the game's own, or the `id` of one by another player; of that one it is the same voice as `judge`. The answer has `day`, the `counted` of the last numbers: in those of a later day he is |
| `took` | `game map` | He has fetched this map. Once for each player |
| `report` | `id` | |
| `name` | `user`?, `name`? | `user` is what he signs in with: 4 to 16 of `a-z0-9` (`user` if not), his alone (`taken`), in no file that is public; only `name_days` after he took it he may take another (`early`). `name` is what others see, any words or none; some are ours (`names_kept`: `kept`). The answer, as that of `mine`, has `until`: from when he may take another `user`, in Unix seconds, or 0. His `who` stays the same |
| `join` | `user`, `name`?, and the locks: `salt proof box spare spare_box` | He registers, and what he has put down under `me` stays his. The program makes 256 bits of password and `salt` (PBKDF2), of these `proof`, which the service keeps as a hash, and what closes `box`: his number and the key of his records. The same again by the words for who has forgotten his password: `spare`, `spare_box`. Answers `key` |
| `enter` | `user`, then also `proof` or `spare` | Signs in, with any `me`: first `salt`, then `box key name until`. `word` if it is the wrong one, or nobody is called so: neither the salt nor how often one may try (`tries_hour` for a name, whether it is there or not) tells which. `spare` is not counted so, and always works |
| `lock` | the locks | Another password. All other devices have to sign in again. Answers `key` |
| `leave` | `key` | This device is signed out. So is one that was not used for `key_days` |
| `keep` | `game was body` | His record of a game (`shut` for whom we have shut out, and what he has there is emptied when all of his is taken away), closed by a key that the service does not have, up to `record_kb` in base64. `was`: the number of the one that this device has read; `old` if another has written since. Answers `number` |
| `kept` | `have: {<game>: <number>}`, `first`? | `kept`: one record that is newer than what he has, `{<game>: {number, body}}`; `more`: so many others are; `now`: the time there |
| `out` | `id` | Takes back a mark, a comment, a change, a route or a map |
| `mine` | | `mine`: all that is his, each with `id what game state` and what it was; `lost`: his 「找不到」, each with `game` and `place` or `of` |
| `forget` | | All that is his goes, his votes and searches too. What is kept against harm (below), and that a change of his was put back, stays for the rest of its 30 days |

Refused with `why`: `contact` (a link or a number to reach somebody by in the words; in the `code` of a place, which may be long, digits alone are none), `rude` (an insult in the words, the name, or anywhere in a map), `words` (too long, or none where some are needed), `picture`, `full` (he has as many as he may, or all that was said there is of more use than not), `often` (also for more than one network may send in a day: `says_net_day` about one place, `things_net_day` new things, `changes_net_day` new changes, `joins_net_day` new accounts), `large` (also a request of more than 250 000 values), `room` (also for more than `net_mb_day` of one network in a day, and where all records have `records_mb`), `off` (the game is closed there), `shut` (we have shut him out), `net` (somebody in his network did harm again and again; it opens by itself after 7 days at the most), `own` (his own cannot be judged), `id`, `game`, `grid`, `kind`. After `often` and `room` it is sent again later, after the others not.

`shut` and `net` come only for `mark say change route map name`, `shut` also for `keep`. Everything else goes on: `lost judge like took led report mine out forget`, the ways walked, and all reading.

A mark whose picture is refused is refused as a whole: the program sends it again without.

`/commons/walk` and `/commons/lost` are as before. A way is refused with `near` when one network has in a day brought more places that were not known there than it may: `places_net_day` in all, `places_net_near` within one square of 64 m, `finds_net_day` that no map has. That holds until the day is over, so the program does not send it again and goes on with the next; after `often` and `room` it waits and sends it again.

## The text of a run

`POST /commons/log` with `{"log": [{"of": <32 hex>, "run": "20270102-120000", "text": <base64 of gzip of {"log.txt": …, "log-before.txt": …, "log-kept.txt": …, "route.txt": …}>}]}`, one at a time; the answer is `{"did": [{"ok": 1}]}`, or `{"ok": 0, "why": …}` with `run`, `text`, `large`, `often` or `room`. Only these files, `log.txt` always, each beginning as the program begins it; 384 KB as it comes and 3 MB unpacked. The same run again is taken as known. Bounds are `logs_*` in `numbers.json`: of one installation a day, of one address and one network an hour, of all an hour, all together, and days.

## Against harm

Here, and in `down`, a vote, a report or a change counts once for each net, and only from numbers a day old (`settled_hours`) that are not shut out; `up` and `lost` in the lists take up to 4 players of one net (`net_each`), also new ones. A thing is thanked by `up` and by `led`; where things are weighed against each other (which signs of a spot are shown, which comment stands first, which makes room when a place has `says_most`) thanks from the net of its maker do not count.

- **Insults** stand in `words.txt` in the service's data folder, which is read again as soon as it changes; the first one is made from `words.txt` here. It says itself how it is written and compared.
- **Reports** hide a thing when they come from 3 nets (`hide_reports`) and from more than thanked it; 没用 hides it when that and the thanks are of 5 nets together (`hide_votes`), and more say it than thanked it. When the owner has said that a thing stays, neither hides it until its words, picture, kind or place change.
- **Three things of one player hidden by reports** within 30 days (`wait_hidden`): what he puts down from then on is `hidden` until the owner has looked, and so is the rest of his, but for what the owner has seen and what another net than his own has thanked. Three, because one or two can be one quarrel, and three take three nets each.
- **Changes** hold by the word of 3 nets, which one person may have. So the owner sees on `/look/` who they are of each change that holds.
- **Shut out** is only ever done by the owner on `/look/`, where he also sees who reported a thing or said 没用: a number, and a network for 7 days (`net_shut_days`) once somebody else from it has been shut out. A number alone stops nobody who makes a new one: `forget` and a new number are a new start, and against that there is only the network.

## What is kept

Never an address, but keyed hashes of networks (IPv4 /24, IPv6 /48). Who has both the database and the key finds the network again by trying all of them.

- **With each `mark say change route map`**, for 30 days (`sent_days`): the player's number, a hash of his network that is the same for all of it, and whether it was reported or taken away. `forget` does not end it sooner.
- **Of each device on which he is signed in**: a hash of its key and the day on which it was last used, until `key_days` after it.
- **Votes, likes, fetched maps, reports and searches**, as long as they or the thing stand (a search 14 days at the most): the player's number and a hash of his network that is another for each thing or place, or the word that it is one from which the thing's maker sent. By the number they can be joined with the line above, so of who has also shared something in these 30 days the network is known.
- **Changes**: the number, and a hash that is another for each place, as long as they stand. One that we have put back keeps it for 30 days, also when he takes it back or all of his, but what it said only for an hour, or until he does. Other things keep none.
- **What we have taken away or put back**: its `id`, what it was, where, when and the number, until he takes it back or all of his, for otherwise his program would put it there again by itself. Its words, picture and content go after an hour, and what others said of it after 30 days.
- **Ways walked and moments in which somebody was lost** carry no number, and their hashes are others at each entrance: they cannot be joined with any of this.
- **The text of a run**, for 30 days (`logs_days`): the number of the installation, which stands nowhere else here, the time at which the run began, and the day it came. No number of a player and no hash of a network.
- **A network that is shut out**: its hash, without a number, until it opens.
- **A number that is shut out**, until the owner lets it in; one that only waits goes when nothing of his is left, here or above.

What is deleted is also gone from the files of the database within a day.

**`who`** in the lists is the same on everything one player has put down in one game, so that a program can leave out all of his, and another in each game. It is a keyed hash and leads to nobody. But everybody can tell by it which things of a game are by one player, also those without a name, and with a name on one of them, whose all are; so it is too when he changes his name or takes it away. The number of a player who has deleted everything is another, and so is his `who`.

## Reading

`/commons/list.json`: a seal, a line break, and

    {"form": 3, "number": …, "until": …, "ask_every": 60, "games": {"silver": <index>}, "codes": <file>, "editions": {"silver": <file>}}

`<index>` lies at `/commons/silver/<index>` and has

- `numbers`: `marks_each words say name photo_kb photo_wide map_kb stops`.
- `marks`: blocks of marks. A block is `{"chart", "grid", "at": [x, y, half], "number", "file"}`; its file is a list of
  `{"id", "who", "kind", "words", "x", "y", "z"?, "photo"?, "spoils"?, "up", "down"?, "more"?, "by"?, "lost"?, "says"?}`.
  `photo` is the name of a file beside the index. `more`: so many players put down the same.
- `says`: blocks of what was said on places of the map: `{"place", "lost"?, "says"?}`.
- In both, `says` is a list of `{"id", "who", "words", "photo"?, "asks"?, "up", "by"?}`, the one thanked by most nets first, and `lost` how many cannot find it. It is there only while it is open: with an answer (words or a picture by somebody else, without `asks`) newer than the last who asked it is not.
- `changed`: a file, where there is something in it: `[{"place", "at"?: {chart, grid, x, y, z?}, "kind"?, "gone"?: 1}]`, for places of the map and for finds. It holds as soon as players of 3 different nets (`change_nets`) say the same (moved: within 8 m) and more than say `was`; for a mark of a player also more than thanked it. What holds for marks of players is worked into them already.
- `routes`, `maps`: as before, each entry with `who`.
- `liked`, `taken`: `{"ours"?: n, "game"?: n}`, how many like the two maps that are nobody's, and how many have fetched them; a map in `maps` has `liked` and `taken` of its own, where they are not 0. They are reckoned once a day together with the edition, for the day `counted`, with up to 4 players of one net (`net_each`) and none who is shut out. What a map is thanked for (`up`) ends when it is changed; that it is liked and was fetched does not.
- `ground`, `walks`, `lost`, `full`, `led`: as before.

Who asked hears of an answer from this alone: the program notes which `says` there were when he asked, and what is new and not his own is an answer.

## The edition

`editions` names for each game one file at `/commons/silver/<file>`: a seal by the same key, a line break, and

    {"form": 1, "game": "silver", "number": <day>, "marks": […], "says": […], "changed": […], "finds": [{"place", "kind", "chart", "grid", "x", "y", "z"?}]}

It is made once a day, at 20:00 UTC, by the service itself: what 3 different nets have thanked (`edition_nets`), more than it was of no use to, and is at least a day old, unless as many reported it as hide a thing (`hide_reports`) and the owner has not said that it stays; every change that holds; every find that is `sure`. The entries are as above, those of `marks` with `chart` and `grid`, without `up`, `down`, `more` and `lost`. It has a seal of its own because it stays good for as long as he has no newer one, also when the list has long run out. A lower `number` than the one he has is refused. Its pictures lie beside it.

## When the service is renewed

A database of an older service is laid anew by the new one at its first start, by itself and as a whole or not at all: columns that are missing come, and of each map what the owner sees of it is made. By hand: stop the service, copy `commons.db*` from its data folder, put the new files and `numbers.json` there, start it. An older service does not read the accounts of a newer database, so the way back is the copy.

nginx: the lines for `/commons/write`, `walk`, `lost` and `log` take away `X-Who` and `X-Net`; the server block needs `ssl_client_certificate` and `ssl_verify_client on` with a certificate of our own, which is given to Cloudflare first.
