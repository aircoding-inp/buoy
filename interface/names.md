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
| `file` | a name asked for when it was not there yet, with `store.file`, `store.prepare` or `sheets.open`, the layers of a sheet too | `here`, `failed`. Asked for again at once, it is answered after the next try, half a minute later |
| `key` | a key from plugin.toml, once for each press, only while the plugin is awake | |
| `setting` | a setting from plugin.toml | the new value |
| `page` | what was used on the page | the new value, as JSON |
| `timer` | the id given to `timer.after` | |

When a plugin first wakes it hears what is so: `game`, every open screen, every fact that is there. So the order in which plugins start does not matter. A plugin starts after those that give what it needs, or as soon as one of them has published some of that in its `start`: publish first, open maps after. On each later waking it hears what has changed since, and nothing of a fact that is as it was: read that one.
While awake it hears of every screen, also of those not in its `awake-on`.
While a plugin is busy, a `changed`, `found`, `fact` or `timer` replaces a waiting one of the same id. Only a `gone` stays: a fact that was gone in between, also while the plugin slept, is told as `gone` and then `new`.

After a screen of your `awake-on` has closed, answers to searches asked while it was open no longer arrive; after waking, none asked before. Do not wait for them, ask again. Files still come.

All screens are judged by one picture, a few times a second: of one change, `closed` comes before `open`, and both before a `changed` of that picture. For up to 0.3 s a `changed` can already come from the next screen. Only a look at the game closes a screen, not another program's window that covers it. But a box of the game's own over a screen, or a blurred one, hides its looks and closes it: `closed` and soon after `open` can be one visit. When the game ends all are closed.

## Screens

Every game calls these alike, so that a plugin can name them for all games, `*:map`: `walking` (the player moves about in the world), `map` (the large map is open). All others are the game's own.
Which places a game's own interface takes on them, and what its charts are called, is in README.md of the game's plugin.

## Looks

How high each is in units of `area`, in the look a game has at first; a Chinese character is as wide as three quarters of its line, a digit or Latin letter about half as wide as that. A plate adds 0.026 to the width and 0.017 to the height. Between pieces there is 0.009 side by side, 0.001 one below the other, 0.006 more at a photo. A game's own skin may take a fifth more.

| kind | looks |
|---|---|
| text | `text` 0.016, the only one that goes over several lines · `title` 0.019 · `note` 0.015, less important · `number` 0.025, the one number that matters, with its unit: "124 米" · `good` 0.016, `warn` 0.016, in the colour for it |
| row, column | `plain` · `apart`, a row: the last piece stands at the right edge · `line`, with a line above it, 0.008 with the room around it |
| image | `icon` 0.022 square, shown as it is, 64 pixels are enough · `photo`, as wide as the panel |
| arrow | `arrow` 0.039 |
| key | 0.020 |
| outline | `pick`, take this one · `drop`, leave it: darkened |
| mark, its image on a disc, 64 pixels with a clear ground are enough | `stop` 0.019, a place to go to · `next` 0.024, the one to go to now; if it lies outside a view it is held at the edge · `way` 0.017, an entrance to another level |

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

`position@1`, by the game's plugin, which takes it back while it is not sure. Published only when something changes. Lengths in metres, `turn` in degrees clockwise from north: where the player looks. `sure` is from 0 to 1; what is not sure enough is not published, so there is no need to look at it. `z`* (0.3.10): how high he is, by the same measure as the `z` of the game's places; only while that is known.
While the player walks it comes up to ten times a second, a little unsteady (in 白银之城 0.1 to 0.3 m), and after a moment of not being sure it can be up to 10 m further on. Found again elsewhere, it is `gone` before it is `new`. It is there only while the picture shows it, mostly on `walking`: after every menu it is `gone` and `new` within half a second, so call the player lost only after a second or more on `walking`, and go on with the last place while the map is open.
A `chart` is one level of the world, named by the game's plugin; `view` and `marks` use the same names and lengths. Charts that lie above each other share x and y. `floor` is the level's name for the player, empty outdoors; several charts can have the same one. `or`: other charts on which the player may be instead, at the same x and y, because they look alike there; mostly empty. So whoever is on another chart, and does not have this one in `or`, is not near a place, however close x and y are.
```json
{"chart":"surface","floor":"","or":[],"x":412.5,"y":-88.0,"turn":31.0,"sure":0.93}
```

`places@1`, by the game's plugin. Everything that can be collected is in a file, which `store.file` gives; `version` is another text whenever the file is another one.
```json
{"file":"places.json","version":"5f5c9871d034bbab"}
```
The file is JSON. Lengths in metres, z upwards, as in `position@1`. Whatever is marked * below can be missing.
```json
{"charts":[{"id":"surface"},{"id":"tower-b1","floor":"B1","area":"tower-sewer"},{"id":"tower-b2","floor":"B2","area":"tower-sewer"}],
 "kinds":[{"id":"chest_safe","name":"保险箱","group":"宝箱","image":"icons/chest_safe.png"},{"id":"herb","name":"草药","group":"采集物","image":"","again":true}],
 "areas":[{"id":"tower","name":"中心环塔","shape":[[800,900],[1300,850],[1000,1300]]},{"id":"tower-sewer","name":"中心环塔·下水道","in":"tower"}],
 "skills":{"safe":"转到四个数字，门自己打开"},
 "entrances":[{"id":"E1","chart":"surface","x":797.6,"y":1040.9,"to":"tower-sewer","photo":"photos/E1.jpg","way":"井口在喷泉旁","tip":"先移开井盖"}],
 "places":[{"id":"S7","kind":"chest_safe","area":"tower-sewer","chart":"tower-b1","or":["tower-b2"],"x":1010.5,"y":980.2,"z":12.0,"name":"保险箱","at":"水渠边",
   "way":"从东边的梯子下去","tip":"先打完战斗","skill":"safe","code":["0421"],"photo":"photos/S7.jpg","by":"E1","opens":["C3"]},
  {"id":"C3","kind":"chest_safe","area":"tower-sewer","chart":"tower-b1","x":1012.0,"y":981.5}]}
```

| of | what |
|---|---|
| all | `rough`* (0.3.1): how many metres a length is was only guessed, so say "about" |
| chart | `world`* (0.3.1): what is on charts of another one is nowhere near, whatever its x and y, and no way leads there · `name`* (0.3.10): what the player calls it, if not by its `area` · `picture`* (0.3.10): the name of a file, as for `store.file`, that says what it looks like: `{"levels":[{"per":0.39,"tiles":[["map/city.webp",0,0,2400,1600]]}]}`, from coarse to fine; `per`: metres in a pixel; `aerial`* (0.3.11): the finest of it shows the ground so well that a part of it stands in where a place has no `photo` · in `picture` each tile is a picture and in metres the place of its top left and, unless it is as many pixels as it has, how wide and high it is; `within`*: where the map ends, if its tiles go on after it, the same way in metres · `area`*: the area it is all of. Charts of the same area are its floors, from the top; stairs join them, nobody says where |
| `progress`* | `head`: what a file with the player's progress for these places has at its top, as the map writes it that they are from; a file without it is of other places (`collect` 0.2.5) · `same`: ids of that map that mean one of these places |
| kind | `again`*: grows again, so it can never be complete. Switched off until the player wants it · `aside`* (`collect` 0.2.3): switched off until the player wants it, and not counted while it is off · `flees`* (`collect` 0.2.6): runs away from whoever comes to it. Once reached it stays the target until it is collected, put off or left far behind, and nothing points back at where it stood |
| area | `shape`*: its edge on the charts that have no `area` · `in`*: the area above it |
| entrance | from a spot on a chart into the area `to`; on which of its floors is not said. `way`*: where it is hidden · `tip`*: how it opens |
| place | `or`*: other charts that look the same there, so that `position@1` may name one of them · `name`*: if not that of the kind · `at`*: where, in a word or two · `way`*: how to get there · `tip`*: what is special here · `told`* (0.3.11): the name of a file, fetched when he goes there, in which one more of these stands: for words that are their author's and not to be passed on; where in it says a JSON pointer, `told` beside `places` · `skill`*: how all of its like are done · `code`*: what it asks for · `by`*: the only entrance known to lead there · `opens`*: places that are shut until this one is done · `z`*, `photo`* · `count`* (0.3.10): how many things it is, if they lie together or nobody knows where in it each of them is · `of`* (0.3.10): ids that single ones of them had in an earlier version; all of them collected means that it is · `within`* (`collect` 0.2.3): only the area is known, and it may be so many metres from there |

`taken@1`, by the game's plugin, if the game itself shows which places are still to be collected. Ids of `places@1`: `left`, the game shows them, each from when it is seen until the player is so far away that it no longer could be; `taken`, all since the plugin started that it does not show though it shows others like them. What is in neither was not seen well enough. `above`*, `below`* (0.3.11): those whose sign says that they are higher or lower than the player is.
```json
{"left":["S7"],"taken":["C3"]}
```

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

`items@1`, by an inventory plugin, kept. `whole` is false until the whole bag was seen: a missing item then means "not seen", not "none".
```json
{"whole":false,"items":[{"name":"突破材料","count":12,"seen-ms":1766480000000}]}
```

## Page forms

`home@1` stands on the game's home, every other form is the plugin's page.

`map@1` (0.3.10): a page of its own beside the plugin's, with all the places of `places@1` on the charts of the game. `file` and `version` as in that fact. `got`: a bit for each of its places, in their order, 1 if it is collected; coded as in `known@1`. `ground`: that fact, or null; the page covers what is not known, while `veil` is true. Events: `mark`, value `{"id":"…","got":true}`; `veil`, value `{"on":true}`.
```json
{"file":"places.json","version":"5f5c9871d034bbab","got":"gA==","ground":null,"veil":true}
```

`choice@1`: collected and total, areas and kinds to choose from. `got` and `all` count what is switched off too, but not kinds that grow `again`. `left` of a kind counts what is not collected in the areas that are on. An area does not count those in it. `differs`* of an area (0.3.10): where the game itself, by `count@1`, counts other than this record: `[{"name":"宝箱","here":10,"game":12}]`. `left`* of an area (0.3.4): what is not collected of the kinds that are on, also those that grow `again`. Any list may be empty, and so may `image`. In a panel say which it is: nothing there at all, nothing switched on, nothing left on this chart, nothing left anywhere. Events, each for one area or kind; the page shows a change after the next `show`: `area` and `kind`, value `{"id":"…","on":true}`. `recent`* are the last ones collected, the newest first and at most 1000 (100 before 0.3.5), `at` in Unix milliseconds or 0 if that is not known; event `back`, value `{"ids":["…"]}`, or `{"id":"…"}` for a plugin that names an interface before 0.3.5: these are not collected after all; answer with `said@1`. Event `restore` (0.3.5): what the last `back` took is collected all the same. Event `import`: the value is the text of a file with the player's progress, by another program or `export`, which he has picked; add what is new in it, and answer with `said@1`. `export`* (0.3.5): the name of such a file with all that is collected, as for `store.file`; the player may save it, so leave it out while there is nothing in it.
```json
{"number":[19,1056],"areas":[{"id":"tower","name":"中心环塔","in":"","got":0,"all":98,"left":108,"on":true}],
 "groups":[{"name":"宝箱","kinds":[{"id":"chest_safe","name":"保险箱","image":"icons/chest_safe.png","left":66,"on":true}]}],
 "recent":[{"id":"T017","name":"邮筒","area":"临河区","image":"icons/mail.png","at":1766480000000}],
 "export":"progress.json"}
```

`said@1` (0.3.5): the answer to what the player has just done on the page, in a few words. It is shown once. `{"text":"加入了 128 处"}`

`home@1`: what the game's home shows for this plugin: the one number the player wants to know, without what is switched off, and what it counts. `{"number":812,"note":"未收集"}`
