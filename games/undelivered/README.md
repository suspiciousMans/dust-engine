# UNDELIVERED

A mail carrier on foot through a haunted winter forest. Five legs of the Kettle Wood, eight letters thirty winters late, and one more you must not open.

Rendered at 320x180 with a five-step ink-to-snow palette and one reserved warm accent (PHOSPHOR's bit look).

## Controls
| | Keyboard / mouse | Controller |
|---|---|---|
| Move / look | WASD, mouse | sticks |
| Run | Shift | RT |
| Interact | E | A |
| Lantern | L | X |
| Build fire | G | LB |
| Lantern flare | F | RB |
| Drink flask | R | B |
| Hunker (shortens whiteouts) | C | LT |
| Satchel | Tab | Y |
| Skip tutorial | Backspace | Back |
| Pause | Esc | Start |

## Dev
- `cargo test -p undelivered` plays the whole game with a scripted carrier (every ending).
- `UNDELIVERED_SHOTS=/tmp/shots [UNDELIVERED_ONLY=01,05] xvfb-run -a target/debug/undelivered` writes review screenshots.
- Story and endings live in `story/story.ron` (reloaded at start).
- `UNDELIVERED_HOME` moves settings and the three save slots.
