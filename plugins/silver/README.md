# 《白银之城》 for authors of plugins

This plugin gives `position@1` while the minimap can be seen, `taken@1` from its start, as far as its signs tell, `photos@1` as soon as it has read that places have them, and shows two views that `overlay.marks` draws on: the minimap on `silver:walking`, turned as the game turns it, the large map on `silver:map`. Other screens are not described yet; a plugin that needs one describes it in its own plugin.toml.

## Charts

One frame of metres for all, from the top left of the city's map: x and y stay the same when the player climbs down. Inside a building, of which there is no map, it is `surface` too, for as long as he can be followed from its door.

| chart | floor | |
|---|---|---|
| `surface` | | the whole city |
| `tower-b1` to `tower-b4` | B1 to B4 | below 中心环塔 |
| `church-south-b1` | B1 | below 教堂南区 |
| `church-north-b1` | B1 | below 教堂北区 |
| `meadow-b1` | B1 | below 丰草区 |

## What the game itself shows, and where

As `corner x y w h`, read off a recording of 2560 x 1440: walking, riding, jumping from roofs, one sewer, the open map. Not seen yet: a fight, a dialogue, a task without a distance.

On `silver:walking`:

| area | what |
|---|---|
| `top-left 0.04 0 0.29 0.22` | minimap, its keys and signs |
| `top-left 0.04 0.22 0.36 0.14` | the task: its name, one or two lines, the distance |
| `top-right -0.11 0.02 0.08 0.10` | the sign for Alt |
| `top-right -0.81 0.02 0.77 0.10` | while Alt is held: a row of signs |
| `top-right -0.27 0.36 0.24 0.08` | what was just picked up |
| `bottom-left 0.04 -0.31 0.28 0.31` | the team, chat, UID |
| `bottom-right -0.29 -0.30 0.27 0.28` | the keys that can be pressed now, up to seven lines, and the skill of the mount |

The signs of tasks and places float in the world and can be anywhere. Free all the time: the middle of the top edge while Alt is not held (`top -0.35 0.02 0.7 0.12`), the middle of the bottom edge (`bottom -0.4 -0.2 0.8 0.18`), the left and the right edge from 0.45 to 0.65 of the height.

On `silver:map`: the bar at the top, 0.10 high; the zoom and the filter at the right, 0.09 wide; the UID in the lower left corner. The view leaves out the first two.
