# Names

New words are added here, each with the version of the interface it came with; those without one came with 0.3. A developer's host stops the plugin at a word it does not know and lists the known ones. A player's host goes on:

| unknown | what happens |
|---|---|
| look | the piece is drawn with the first look of its kind below |
| page form | `show` gives an error |
| fact | is passed on as it is |
| event, or a new value of one | a host sends only those of the version that plugin.toml names |

The JSON of a fact or page form does not change: what is changed is a new form, `position@2`, and who gives it goes on giving `position@1`, or plugins that need that one never start. Only a name that may be missing can be added, with the version it came with; whoever does not know it reads past it.

## Events

| kind | id | value |
|---|---|---|
| `game` | | `front`, `covered` (another window is in front), `size` (the picture's size changed), `gone` |
| `screen` | a screen of the game, `silver:walking` | `open`, `closed` |
| `changed` | the id given to `capture.watch` | |
| `found` | the id given to `atlas.locate` / `align` / `survey` | |
| `fact` | a fact that plugin.toml lists under `needs` or `uses` | `new` (at every publish, and when the publisher of a kept one is loaded), `gone` |
| `file` | a name asked for when it was not there yet, with `store.file`, `store.prepare` or `sheets.open`, the layers of a sheet too | `here`, `failed`. Asked for again at once, it is answered after the next try: 5 seconds later the first time, then 15, then 30, and up to 10 minutes where the servers will not give it. One that came and cannot be read is fetched again after `store.spoilt` (0.3.15), which `sheets.open` calls itself for a picture; `here` tells when to read it anew |
| `key` | a key from plugin.toml, once for each press, only while the plugin is awake | |
| `setting` | a setting from plugin.toml | the new value |
| `page` | what was used on the page | the new value, as JSON |
| `timer` | the id given to `timer.after` | |
| `record` (0.3.15) | | `new`: another account plays, or the player has changed his record in the window; read `keeping.all` again · `sure`: the account that was shown is the one that plays, and what waited for that is in its record |

When a plugin first wakes it hears what is so: `game`, every open screen, every fact that is there. So the order in which plugins start does not matter. A plugin starts after those that give what it needs, or as soon as one of them has published some of that in its `start`: publish first, open maps after. On each later waking it hears what has changed since, and nothing of a fact that is as it was: read that one.
While awake it hears of every screen, also of those not in its `awake-on`.
While a plugin is busy, a `changed`, `found`, `fact` or `timer` replaces a waiting one of the same id. Only a `gone` stays: a fact that was gone in between, also while the plugin slept, is told as `gone` and then `new`.

After a screen of your `awake-on` has closed, answers to searches asked while it was open no longer arrive; after waking, none asked before. Do not wait for them, ask again. Files still come.

All screens are judged by one picture, a few times a second: of one change, `closed` comes before `open`, and both before a `changed` of that picture. For up to 0.3 s a `changed` can already come from the next screen. Only a look at the game closes a screen, not another program's window that covers it. But a box of the game's own over a screen, or a blurred one, hides its looks and closes it: `closed` and soon after `open` can be one visit. When the game ends all are closed.

## Screens

Every game calls these alike, so that a plugin can name them for all games, `*:map`: `walking` (the player moves about in the world), `map` (the large map is open). All others are the game's own.
Which places a game's own interface takes on them, and what its charts are called, is in README.md of the game's plugin.

## Lines under settings

A setting can have one line under its name, where the player sets up the panels (0.3.15): `line` in plugin.toml, and `line-phone` for a phone where it is other there. It says what the name cannot. In braces stand only these:

| in braces | becomes |
|---|---|
| `{key:<id>}` | what the player presses for that key of the same plugin.toml, as the window writes it: `Alt+C`, `Ctrl+侧键 1`. While the key has no press, or the fact it goes `with` is not there, the setting has no line. Not in `line-phone`: nothing has keys on a phone |
| `{says}` | what a part of the same plugin says for this setting: `[lines]` in its plugin.toml, by the setting's id, and `[lines-phone]` for a phone where it is other there. The first part that names the setting counts. While none does, or its words are empty, the setting is not shown |

So a part that works in every game keeps the sentence, and the game's part says what it is there: `line = "能认出{says}，没标上的按 {key:collect}"` in the one, `[lines]` with `taken = "宝箱"` in the other, and the player reads 能认出宝箱，没标上的按 Alt+C. The host knows neither the game nor the sentence.

## Looks

How high each is in units of `area`, in the look a game has at first; a Chinese character is as wide as three quarters of its line, a digit or Latin letter about half as wide as that. A plate adds 0.026 to the width and 0.017 to the height. Between pieces there is 0.009 side by side, 0.001 one below the other, 0.006 more at a photo. A game's own skin may take a fifth more.

| kind | looks |
|---|---|
| text | `text` 0.016, the only one that goes over several lines · `title` 0.019 · `note` 0.015, less important · `number` 0.025, the one number that matters, with its unit: "124 米" · `good` 0.016, `warn` 0.016, in the colour for it |
| row, column | `plain` · `apart`, a row: the last piece stands at the right edge · `line`, with a line above it, 0.008 with the room around it · `free` (0.3.13), only for the first of a panel: the panel has no plate, its letters have a dark edge instead, and all in it is 1.35 times as large. For the one thing the player looks at all the time |
| image | `icon` 0.022 square, shown as it is, 64 pixels are enough · `photo`, as wide as the panel |
| arrow | `arrow` 0.039 |
| key | 0.020 |
| said (0.3.17) | no look of its own: for each thing that a player says a head 0.022 across and beside it the name, as a `note`, above the words, as a `text`; below all of them the key with how much more there is. 0.006 more above and between them |
| outline | `pick`, take this one · `drop`, leave it: darkened |
| mark, its image on a disc, 64 pixels with a clear ground are enough | `stop` 0.019, a place to go to · `next` 0.024, the one to go to now; if it lies outside a view it is held at the edge · `way` 0.017, an entrance to another level · `maybe` 0.014, a place that only others have found |

## Records

What `keeping.mark` says (0.3.15). A place is `got`, `later` when it was put off, `left` when it is not collected after all, and `none` when nothing is known of it any more. By whose word:

| grounds | |
|---|---|
| `player` | he pressed a key for it or marked it in the window |
| `bulk` | he marked the chosen places in one action |
| `notice` | the game said so when he took it |
| `game` | the game's own signs on the map |
| `count` | the game's number for the whole area |
| `file` | a record that he brought |
| `before` | it was there before the host kept records |

An unknown word is an error.

## Visits

What `capture.visit` says of a place (0.3.12). An unknown word counts as `left`.

| how | |
|---|---|
| `near` | he is about it now |
| `taken` | he has it |
| `missed` | he was about it for long and does not have it, or puts it off |
| `left` | he went on, or it is no longer the one he goes to |

## Facts

A plugin may give facts of its own, which need no word here: `<its id>.<name>@<number>`, such as `weather.sky@1`, with a to z, 0 to 9 and - in the name. Any plugin can read them. What stands here as "by the game's plugin" is given only by the plugin that brings the game, and if there is an official one for it, by that.

`position@1`, by the game's plugin, which takes it back while it is not sure. Published only when something changes. Lengths in metres, `turn` in degrees clockwise from north: where the player looks. `sure` is from 0 to 1; what is not sure enough is not published, so there is no need to look at it. `z`* (0.3.10): how high he is, by the same measure as the `z` of the game's places; only while that is known. `ago`* (0.3.15): how many milliseconds old the picture is on which he was seen there. `floor-sure`* (0.3.15): how sure the floor is, from 0 to 1, where that is less sure than the rest; a way on which it is below 0.6 is shown to nobody. `off`* (0.3.15): how many metres it may be off, where the picture alone does not tell the place and it is only carried on from the last certain one, as on plain sand: good enough to lead by, but nothing counts as collected because of it, and no way is recorded there. `on`* (0.4.0): the chart with `under` that he is on, by its id; `chart` is then the one below, and many floors are called alike.
While the player walks it comes up to ten times a second, a little unsteady (in 白银之城 0.1 to 0.3 m), and after a moment of not being sure it can be up to 10 m further on. Found again elsewhere, it is `gone` before it is `new`. It is there only while the picture shows it, mostly on `walking`: after every menu it is `gone` and `new` within half a second, so call the player lost only after a second or more on `walking`, and go on with the last place while the map is open.
A `chart` is one level of the world, named by the game's plugin; `view` and `marks` use the same names and lengths. Charts that lie above each other share x and y. `floor` is the level's name for the player, empty outdoors; several charts can have the same one. `or`: other charts on which the player may be instead, at the same x and y, because they look alike there; mostly empty. So whoever is on another chart, and does not have this one in `or`, is not near a place, however close x and y are.
```json
{"chart":"surface","floor":"","or":[],"x":412.5,"y":-88.0,"turn":31.0,"sure":0.93,"ago":80}
```

`doing@1`, by the game's plugin (0.3.15): what the player does, whenever that becomes something else; taken back while it cannot be seen. `what`: `stand`, `walk`, `run`, `climb`, `fall`, `glide`, `swim`, `ride` or `lift`; read a word that is new as being on the move. `since`: when it began, in Unix milliseconds. `sure` and `ago` as in `position@1`.
```json
{"what":"climb","sure":0.9,"ago":120,"since":1766480000000}
```

`got@1`, by the game's plugin (0.3.15): what the player has got since the plugin began, the newest first, 20 at most. `n`: the how manieth it is, from 1. `id`* only where the plugin itself is sure which of its places that was, not for the one that happens to be nearest; without it there is a `kind`. `count`: how many he got. `stood`*: where he was then, which is not always where it lay. `ago`: how many milliseconds before this was published. Who gives this fact tells of everything that he sees being picked up: the player's track then takes it from here alone, and no longer from `collected@1`.
```json
{"last":[{"n":2,"id":"S7","count":1,"stood":{"chart":"tower-b1","x":1009.8,"y":980.0,"z":12.0},"ago":120,"sure":0.96},{"n":1,"kind":"herb","count":3,"ago":9100,"sure":0.8}]}
```

`places@1`, by the game's plugin. Everything that can be collected is in a file, which `store.file` gives; `version` is another text whenever the file is another one.
```json
{"file":"places.json","version":"5f5c9871d034bbab"}
```
The file is JSON. Lengths in metres, z upwards, as in `position@1`. Whatever is marked * below can be missing.
```json
{"charts":[{"id":"surface"},{"id":"tower-b1","floor":"B1","area":"tower-sewer"},{"id":"tower-b2","floor":"B2","area":"tower-sewer"},{"id":"hall-2","under":"surface","stack":"hall","name":"天文台","floor":"二层","above":true,"within":[1100,900,60,40]}],
 "kinds":[{"id":"chest_safe","name":"保险箱","group":"宝箱","image":"icons/chest_safe.png"},{"id":"herb","name":"草药","group":"采集物","image":"","again":true}],
 "areas":[{"id":"tower","name":"中心环塔","chart":"surface","shape":[[800,900],[1300,850],[1000,1300]]},{"id":"tower-sewer","name":"中心环塔·下水道","in":"tower"}],
 "skills":{"safe":"转到四个数字，门自己打开"},
 "lamps":[{"id":"E1","chart":"surface","x":797.6,"y":1040.9,"sign":"door","words":"井口在喷泉旁","photo":"photos/E1.jpg","tip":"先移开井盖"}],
 "links":[{"from":"E1","to":"tower-sewer","how":"door"},{"from":"E1","to":"S7","how":"door"}],
 "names":[{"chart":"surface","x":930,"y":1010,"text":"断桥"}],
 "places":[{"id":"S7","kind":"chest_safe","area":"tower-sewer","chart":"tower-b1","or":["tower-b2"],"x":1010.5,"y":980.2,"z":12.0,"name":"保险箱","at":"水渠边",
   "way":"从东边的梯子下去","tip":"先打完战斗","skill":"safe","code":["0421"],"photo":"photos/S7.jpg","opens":["C3"]},
  {"id":"C3","kind":"chest_safe","area":"tower-sewer","chart":"tower-b1","x":1012.0,"y":981.5},
  {"id":"C4","kind":"chest_safe","area":"tower","chart":"surface","x":1120.0,"y":921.0,"lies":-6.5},
  {"id":"C5","kind":"chest_safe","area":"tower","chart":"surface","floor":"hall-2","x":1131.0,"y":915.0}]}
```

| of | what |
|---|---|
| all | `rough`* (0.3.1): how many metres a length is was only guessed, so say "about" |
| chart | `world`* (0.3.1): what is on charts of another one is nowhere near, whatever its x and y, and no way leads there · `grid`* (0.3.15), a whole number, 1 where nothing stands: another one from the day when x and y mean something else here, because the plugin measures the map in another way; `was`* (0.3.15) then says for each grid before it how to get from there to now, `{"1":[a,b,c,d]}`: x becomes a·x + b and y becomes c·y + d, neither a nor c is 0. What the player has made is brought along with it, and on a chart with `under` as on the one below · `name`* (0.3.10): what the player calls it, if not by its `area` · `picture`* (0.3.10): the name of a file, as for `store.file`, that says what it looks like: `{"levels":[{"per":0.39,"tiles":[["map/city.webp",0,0,2400,1600]]}]}`, from coarse to fine; `per`: metres in a pixel; `aerial`* (0.3.11): the finest of it shows the ground so well that a part of it stands in where a place has no `photo` · in `picture` each tile is a picture and in metres the place of its top left and, unless it is as many pixels as it has, how wide and high it is; `within`*: where the map ends, if its tiles go on after it, the same way in metres · `over`* (0.3.14): pictures of the player's own that lie on that one, each as a tile is given · `area`*: the area it is all of. Charts of the same area are its floors; stairs join them, nobody says where · `under`* (0.3.15): players and places know this one only as that chart, and lead there by it: this one is for looking at what lies on it. Those with the same `stack`* lie above each other. Its `name` is that of the whole, such as the hall, and `floor` only what tells this one from the others there; one that is alone may have no `floor` · `within`* (0.3.15): where a floor lies, as in `picture` · `above`* (0.4.0): it lies above the ground; a floor without it lies below. Floors stand in the list from the top, and that alone is their order: `above` only says between which of them the ground is · a floor without a `picture` is one of which nobody has any |
| `map`* (0.3.13) | `name`, `by`, `home`: what the map is called, whose it is, and their page |
| `cut`* (0.4.0) | only from the host, on a map that the player has changed: the places of the game's map that he has taken off, as they stood there. Nobody is led to them; the page shows them where he changes his map |
| `progress`* | `head`: what a file with the player's progress for these places has at its top, as the map writes it that they are from; a file without it is of other places (`collect` 0.2.5) · `same`: ids of that map that mean one of these places |
| kind | `again`*: grows again, so it can never be complete. Switched off until the player wants it · `every`* (0.3.15), beside `again`: when what was taken is there again, as a number of hours, or `"day"` or `"week"` for what comes back at an hour of the game's server. Only what has a source: without it nobody can say · `aside`* (`collect` 0.2.3): switched off until the player wants it, and not counted while it is off · `flees`* (`collect` 0.2.6): runs away from whoever comes to it. Once reached it stays the target until it is collected, put off or left far behind, and nothing points back at where it stood |
| area | `shape`*: its edge on the charts that have no `area`, of the world of `chart`* (0.4.0) if that is there · `in`*: the area above it, and that one can lie in another · `was`* (0.4.0): ids it had once, or those of areas that it was a part of: what the player has switched off there stays so, until he switches this one |
| lamp (0.3.14) | a spot to pass on the way to a place, such as an entrance: `lamps`* have what those of `ways@1` have, and `or`* as a place has · `tip`*: what is to be done there, how it opens |
| link (0.3.14) | `links`*: how one gets from one spot to the next: `from` the lamp or place, `to` the other, and back again unless it is `one`*; `how`* as in `route@1`, and without it one walks. Ends that are not there make it none. `to` may also be an area: one comes into it there, on which of its floors is not said. Or a chart (0.4.0), of either kind of floors, also in another world: one comes out on it. Where several have that id it is the lamp or place, then the area, then the chart. One from an entrance to a place says that this entrance leads there |
| name (0.4.0) | `names`*: what small pieces of ground are called, each a `text` at a point of a `chart`. They have no edge, nothing lies in them, and nothing is counted by them |
| entrance | `entrances`*, what stood for a lamp and a link into an area before 0.3.14: whoever gives those goes on giving this too, and who has read those leaves it. `to`: the area · `way`*: where it is hidden · `tip`*: how it opens |
| place | `maybe`* (0.3.15), `stand`* (0.3.15), only from the host: it is known from others alone and not certain yet, so it counts nowhere and comes last; `gone`* (0.4.0), only from the host and always with `maybe`: enough players say that it is not there any more, so nobody is led to it; `[x, y, z]` where one stands to take it, z only if known · `or`*: other charts that look the same there, so that `position@1` may name one of them · `name`*: if not that of the kind · `at`*: where, in a word or two · `way`*: how to get there · `tip`*: what is special here · `told`* (0.3.11): the name of a file, fetched when he goes there, in which one more of these stands: for words that are their author's and not to be passed on; where in it says a JSON pointer, `told` beside `places` · `skill`*: how all of its like are done · `code`*: what it asks for · `by`*: the only entrance known to lead there, as `entrances` for whoever knows no links · `opens`*: places that are shut until this one is done · `z`*, `photo`* · `photos`* (0.3.15): what there is besides that one, each a `file`* or a `text`* or both, and `by`*, whose it is; whoever shows only one picture reads `photo` · `count`* (0.3.10): how many things it is, if they lie together or nobody knows where in it each of them is · `of`* (0.3.10): ids that single ones of them had in an earlier version; all of them collected means that it is · `floor`* (0.3.15): the chart with `under` that it lies on, if its map says so; `chart` is the one below · `lies`* (0.4.0): how far above the ground it is in metres, less than 0 if it is below, or `"above"` or `"below"` where only that is known; for one that is not said to be on a floor · `within`* (`collect` 0.2.3): only the area is known, and it may be so many metres from there |

`taken@1`, by the game's plugin, if the game itself shows which places are still to be collected. Ids of `places@1`: `left`, the game shows them, each from when it is seen until the player is so far away that it no longer could be; `taken`, all since the plugin started that it does not show though it shows others like them. What is in neither was not seen well enough. `above`*, `below`* (0.3.11): those whose sign says that they are higher or lower than the player is. `found`* (0.3.15): what he took where the places have nothing, since the plugin started: `kind` as in `places@1`, `chart`, `x`, `y`, `z`* where he was, `within`* how many metres from there it may have lain. It becomes a place on his map, and others see it as one that may be there, so only what the game itself has shown to be taken, of a kind it has named, with no place of the like known anywhere near; otherwise nothing. A plugin that can tell any of this gives it as soon as it runs, empty if nothing was seen yet: settings and keys `with` it are there for the player from then on.
```json
{"left":["S7"],"taken":["C3"]}
```

`taken@1`, `known@1` and `count@1` are about the account that plays (0.4.0). When a `record` event tells that another one does, their giver takes `taken@1` and `count@1` back and only then says what holds for him, so whoever marks by them waits until they are gone; `known@1` it says anew. What the game shows while `sure` of `keeping.all` is false belongs to nobody yet: it is said together with what is known of the one before, and if another one turns out to play, it is his alone. Until then only what was not said before may be marked.

`known@1`, by the game's plugin (0.3.10), if the game itself shows which places are still to be collected: the ground it has shown well enough to say so, in all the time the player has had the plugin. Cells of `cell` metres, row by row from the north and each row `wide` long, the first with its corner at (`x`, `y`): `bits` has one for each, 1 if it is known, the first of a byte in its highest bit, as base64. `kinds`: those of `places@1` of which the game is known to show what is left. A place of these on known ground that is not collected is really left, or could not be told from another.
```json
{"chart":"surface","x":0.0,"y":0.0,"cell":8.0,"wide":4,"bits":"gAE=","kinds":["chest_safe"]}
```

`count@1`, by the game's plugin (0.3.10), if the game itself says how many are collected: `got` of `all` of these kinds in this area and those within it, as it was last seen, also in an earlier session.
```json
{"counts":[{"area":"valley","kinds":["chest"],"got":12,"all":18}]}
```

`map@1`, by the game's plugin, while the large map is open and it is known what it shows: the chart, the point in its middle, and how many metres of it are seen. The view on which to draw is the plugin's own; this is for a `[[screen]]` with `fact`, and for whoever wants to know where the player looks.
```json
{"chart":"surface","x":412.5,"y":-88.0,"wide":2150.0,"high":1200.0}
```

`walking@1`, by the game's plugin, while the player moves about in the world, whether or not it is known where: for a `[[screen]]` with `fact`, where no fixed sign on the screen tells it. It has nothing to say but that.
```json
{}
```

`photos@1`, by the game's plugin, while some of its places have a photo: for a key, a setting or a panel `with` it, which a game without photos does not show. It has nothing to say but that.
```json
{}
```

`collected@1` (0.3.14), by the plugin that keeps the record of what is collected: the places of `places@1` that were marked last, the newest first, 20 at most. Those marked before the plugin began are not in it, and one that is taken back leaves it. `at` in Unix milliseconds.
```json
{"last":[{"id":"S7","at":1766480000000}]}
```

`route@1` (0.3.15), by the host, while the player follows a route that he has laid himself: `stops` in the order in which he wants to pass them. One with an `id`* is a place of `places@1`, and its own spot counts, if that place is there; if it is not, as in a route by somebody with another map, it lies where the stop stands, and `collect` leads there. The others are only to be passed. Where it was when he put it in stands in every one, and its `kind`*. `how`*: how one comes there from the one before: `up`, `down`, `jump`, `hook`, `door`, `teleport`. `loop`: after the last the first comes again.
```json
{"id":"0a1b2c3d4e5f6071","name":"屋顶一圈","loop":false,"stops":[{"id":"S7","kind":"chest","chart":"tower-b1","grid":1,"x":1010.5,"y":980.2,"z":12.0},{"chart":"surface","grid":1,"x":990.0,"y":1002.0,"how":"up"}]}
```

`loading@1` (0.3.16), by the host, while files are still on their way that the giver of `position@1` fetches as a whole, its map: the player may stand on the part that is not here yet. Whoever would say that he is being looked for says that the map is being fetched. `percent`*: so many hundredths of it are here, by its bytes, 0 to 99; only for a map whose size somebody has measured.
```json
{ "percent": 42 }
```

`ways@1` (0.3.15), by the host, while the player has any: the marks to read that lie on the map in use, called lamps here, and to a place no more than one way, which the host has chosen. The ways belong to the game, whatever map is in use. A file, as in `places@1`.
```json
{"file":"my/given.json","version":"17"}
```
The file has more than what stands here; read past it. A lamp has its `chart`, `x`, `y`, `z`*, or none of these where nobody knows them; `sign`, a word such as `up`, `door` or `eye`; `words`, what one reads there; `photo`*, the name of a file. A way stands under the id of the place to which it leads: its `id`, and its `spots`, which are passed one after the other, and after the last comes the place. `how`* as in `route@1`, and without it one walks; that of the way itself is how one comes from the last spot to the place; `lamp`*: which one stands there. Ways that lead to different places have nothing in common, also where they lie beside each other.
```json
{"lamps":{"1b2c3d4e5f60718a":{"chart":"surface","grid":1,"x":990.0,"y":1002.0,"sign":"door","words":"从东门进"}},
 "ways":{"S7":{"id":"2c3d4e5f60718a9b","spots":[{"chart":"surface","grid":1,"x":990.0,"y":1002.0,"lamp":"1b2c3d4e5f60718a"},{"chart":"tower-b1","grid":1,"x":1002.0,"y":985.0,"how":"door"}]}}}
```

`led@1` (0.3.14), by the plugin that leads: `to`, the place of `places@1` or the lamp that the player is led to now; `locked`: the order of the places is fixed and only he changes it, as on a `route@1`, or he has locked the one that is made for him; `lamps`: those that he still has to pass on the way there, the next one first; `way`*, the id of the way in `ways@1` that these steps come from. Without `way`, with `to`, the way is straight. While he is led nowhere, or has paused it, it is not there.
```json
{"to":"S7","locked":true,"lamps":["1b2c3d4e5f60718a"],"way":"2c3d4e5f60718a9b"}
```

`items@1`, by an inventory plugin, kept. `whole` is false until the whole bag was seen: a missing item then means "not seen", not "none".
```json
{"whole":false,"items":[{"name":"突破材料","count":12,"seen-ms":1766480000000}]}
```

## Maps of the player's own

The player can have maps of his own (0.3.14). The host keeps them, and `places@1` always is the map in use: the one by the game's plugin, or that one with what the player has changed, in the same form and under another `file` and `version`. So a plugin that reads `places@1` works with all of them and need not know of it. The ids of places stay the same on every map; what the player has added himself is called `<16 hexadecimal digits>/<number>`. What he puts on a chart with `under` comes to plugins as everything there does (0.4.0): on the chart below, with that one as its `floor`. Where the player is, `taken@1` and `known@1` speak of the ground and the places of the game's plugin, whatever map is in use. Names of files that begin with `my/` are the host's.

A list of places by others becomes such a map. It is JSON with at most 20000 places, as in `places@1` but shorter. `kind`, `chart` and `area` are ids or names of the game's map; without a `chart` it is the first one, without an `area` the one it lies in. `kinds`* is only for what the game's map does not have. X on the game's chart is `x` times `scale` plus `from`, and so is y: 1 and 0 without them. A place that the game's map has too, of the same kind and at most 8 m away, is that one: what is collected stays collected, and it has the same photo. Any table with coordinates can be brought too, as CSV or JSON; this form is for who wants to say more.
```json
{"map":{"name":"屋顶宝箱","by":"阿离","home":"https://example.org","scale":[1,1],"from":[0,0]},
 "kinds":[{"id":"view","name":"好风景","group":"风景"}],
 "places":[{"kind":"保险箱","x":1010.5,"y":980.2,"way":"从东边的梯子上去"},{"id":"v1","kind":"view","x":1200,"y":1015.5}]}
```

## Page forms

`home@1` stands on the game's home, every other form is the plugin's page.

`map@1` (0.3.10): a page of its own beside the plugin's, with all the places of `places@1` on the charts of the game. `file` and `version` as in that fact. `got`: a bit for each of its places, in their order, 1 if it is collected; coded as in `known@1`. `until`* (0.3.15): of those whose kind says `every`, when they are there again, by id and in Unix milliseconds; the page takes them for not collected from then on, without being told. `ground`: that fact, or null; the page covers what is not known, while `veil` is true. Events: `mark`, value `{"id":"…","got":true}`; `veil`, value `{"on":true}`.
```json
{"file":"places.json","version":"5f5c9871d034bbab","got":"gA==","until":{"H2":1767225600000},"ground":null,"veil":true}
```

`maps@1` (0.3.13): the maps to choose from, by a plugin that keeps them itself. Since 0.3.14 the host does that for all, see "Maps of the player's own", and does not show this form.
```json
{"now":"","maps":[{"id":"","name":"Gucia Library","by":"Mercynuonuo","home":"","number":1588,"same":1588}]}
```

`way@1` (0.3.13), beside `map@1`: `aim`, the id of the place that the player wants to go to, or nothing; `order`: the ids of the next places in the order in which he is led there, empty while it is not known where he is. `round`* (0.3.15): he goes once more to all places of a `kind` in an `area` that are marked as collected, because the game counts fewer; `left`: to how many. These are not in `got` of `map@1` until he has been there, and the record stays as it is. Event: `round`, value `{"kind":"…","area":"…"}`, or `{"kind":""}` to leave it; it ends by itself. Event: `go`, value `{"id":"…"}`, to go there next, or `{"id":""}`, not any more. `spot`* (0.3.15): free ground that he is led to, `{"chart":"…","x":12,"y":7.5}`, or null once he is there; event `go` with that as its value. `leading`* (0.4.0): he is led, or else has not started it yet or has paused it; event `lead`, value `{"on":true}` or `{"on":false}`. `locked`* (0.4.0): the order is fixed, over all areas, until he unlocks it. On a `route@1`: he goes to all its stops, also to what is collected or not chosen; unlocked, only to what is left of what he has chosen. That is kept for each route, and locked is how it begins. Event `lock`, value `{"on":true,"order":["…"]}` with the ids in the order that he sees, or without `order` for the one that is made from where he is, and `{"on":false}` to unlock. Of the order that is made for him that holds, also while he follows a `route@1`, for after it.
The page puts nothing in order itself (0.3.15): it asks with the event `order` and gets `sorted`*, with the same `ask` and the `order` for it. Of a route the value is `{"ask":"7","loop":false,"stops":[…]}`, stops as in `route@1`, and the answer their numbers, from 0; the first place stays the first, and points that are only passed stay before the place after them. Without `stops` it is about what is left in the world of `chart`, of the kinds that grow `again` or of the others, and the answer are ids, a few hundred at most: `{"ask":"8","chart":"surface","again":false,"high":false,"from":{"chart":"surface","x":990.0,"y":1002.0}}`. `from`*: where the player was last. `high`: from the highest down. `costs`* are the metres that one up or down and another floor count for, so that the page puts a new stop in where the way to it is short here too.
```json
{"aim":"S7","order":["S7","C3"],"leading":true,"locked":false,"costs":{"climb":0.5,"floor":23.0},"sorted":{"ask":"7","order":[0,2,1]}}
```

`choice@1`: collected and total, areas and kinds to choose from. `got` and `all` count what is switched off too, but not kinds that grow `again`. `left` of a kind counts what is not collected in the areas that are on. An area does not count those in it. `differs`* of an area (0.3.10): where the game itself, by `count@1`, counts other than this record: `[{"name":"宝箱","here":10,"game":12}]`. `left`* of an area (0.3.4): what is not collected of the kinds that are on, also those that grow `again`. Any list may be empty, and so may `image`. In a panel say which it is: nothing there at all, nothing switched on, nothing left on this chart, nothing left anywhere. `picks`* (0.3.15): the areas that he collects in, each with what lies within it and with kinds of its own, in the order in which he chose them: `[{"area":"tower","kinds":["chest_safe"]}]`; with none it is all of the map. `on` of a kind is true if it is wanted in any of them. Event `collect` (0.3.15, before that `area` and `kind`), value `{"in":"tower","kinds":["chest_safe"]}`: these kinds and no others there, or with an empty `in` on all of the map; without `kinds` that area is none of them any more. Events `bulk` and `clear`: all places of these kinds in an area, `{"area":"tower","kinds":["chest_safe"]}`, in several, `{"areas":["tower","harbour"],…}`, or on all floors of a chart, `{"chart":"tower-b1",…}`, are collected, or are not any more; what lies within an area goes with it, and `bulk-undo` takes back the last of both. The page shows a change after the next `show`. `recent`* are those collected, the newest first and at most 5000 (1000 before 0.3.15), `at` in Unix milliseconds or 0 if that is not known; `name`, `area` and `image` may be missing since 0.3.15, as `places@1` has them. Event `import`: the value is the text of a file with the player's progress, by another program or `export`, which he has picked; add what is new in it, and answer with `said@1`. `export`* (0.3.5): the name of such a file with all that is collected, as for `store.file`; the player may save it, so leave it out while there is nothing in it.
```json
{"number":[19,1056],"areas":[{"id":"tower","name":"中心环塔","in":"","got":0,"all":98,"left":108,"on":true}],
 "groups":[{"name":"宝箱","kinds":[{"id":"chest_safe","name":"保险箱","image":"icons/chest_safe.png","left":66,"on":true}]}],
 "picks":[{"area":"tower","kinds":["chest_safe"]}], "recent":[{"id":"T017","at":1766480000000}],
 "export":"progress.json"}
```

`said@1` (0.3.5): the answer to what the player has just done on the page, in a few words. It is shown once. `{"text":"已导入 128 处"}`

`home@1`: what the game's home shows for this plugin: the one number the player wants to know, without what is switched off, and what it counts. `{"number":812,"note":"待收集"}`
