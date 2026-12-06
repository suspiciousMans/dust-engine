# HALFWAY

Keep a remote mountain inn through a week of storms. Every night a guest arrives from a different decade (1926 to 2064). Keep them warm, fed and rested, and keep Hettie's lamp in the window lit.

First-person 3D in the Dust engine, rendered tiny and snapped to a fixed palette in the PHOSPHOR style, with a CRT pass on top.

## Play
`cargo run -p halfway --release`

Keyboard + mouse or a controller (A use, X put back, Y keeper's book, Start pause, left stick click run). Three save slots; the game saves at the start of each day.

## Shape of the game
- 8 days, 420 s each (16:00 to 08:00). Heat is simulated per room; stoves burn logs; doors leak heat.
- Day 1 is a guided tutorial (skip with G / LB).
- Story lives in `story/story.ron` (reloaded from beside the exe if present). 5 endings.
- Tests include a scripted keeper that plays the whole week to every ending: `cargo test -p halfway`.

## Screenshots
`HALFWAY_SHOT=out.png HALFWAY_PHASE=play|title|register|notebook|dayend|ending|pause HALFWAY_DAY=3 HALFWAY_FF=150 HALFWAY_COZY=1 HALFWAY_AT=x,y,z HALFWAY_YAW=deg xvfb-run ./halfway`
