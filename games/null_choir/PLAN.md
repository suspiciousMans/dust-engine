# NULL CHOIR: plan

**Pitch.** A Zachtronics-style programming puzzle. You are a telephone-exchange relay technician summoned to a drowned cathedral to repair the Choir Division of its relay organ. Each commission asks for an exact waveform; you wire relay logic until the four output ranks play it. The output is audible: the organ sounds what your circuit computes, tick by tick.

## Machine
- Board 34x17 cells, 8 px each. Inputs on the west edge, output ranks (8,4,2,1; five in the sandbox) on the east edge. Parts occupy one cell and point their output with `R`.
- Signals are single bits. Wires join all four sides, bridges cross, touching pins connect, two outputs on one net is a short, a gate-only loop is chatter.
- Parts: wire, bridge, bus bar, break (NOT), series (AND), parallel (OR), either (XOR), NAND, NOR, slow relay (1-tick delay), latch (S left, R right, set wins), ratchet (flips on a rising input, same tick, so chains ripple-count). Gates take up to three inputs (back, left, right).
- Inputs: phase bits P0..P4 (the tick count), CLK (square wave), GO (first tick only), keys K0/K1 per test segment.
- Scoring: **cycles** = longest contact chain + ticks until the output settles; **cost** = part prices; **area** = cells used. Phase is inaudible, so a circuit passes if its steady output equals the target table at any rotation, for the last two periods of each segment.
- Ledger histograms: a fixed seeded crowd of 160 past organists per metric, centred a little above par (the Choir Master's reference circuit).

## Content
- 23 commissions, 5 stops (5/5/5/5/3). Reference solutions for all 23 are in `levels.rs` and are checked by tests. The last commission is free composition: your own voice, which the choir later sings back.
- Story: `story/story.ron`. Prologue, 23 briefings (they teach the parts), 23 reactions, 4 stop climaxes with choices, the finale, 23 notebook pages, a 13-name roster, four endings (the true one needs voss >= 3 and wren >= 2).
- Twists: the Dean is a pattern Voss built from the drowned Dean's voice; the Sexton sealed the loft on the Dean's order; stall thirteen is the player's own, their mother Alis Kell left before the tide; the choir does not want forever, it wants morning.

## Systems
Title, three save slots (versioned engine slots), settings, controls page, pause, hub with stop knobs and the choir stalls, dialogue with choices, bench (mouse, keyboard, controller), scope, replay with scrubbing, undo/redo, journal (notebook, roster, ledger), sandbox, ending and credits.

## Look and sound
400x225 canvas, CRT pass, violet four-step ladder plus one gold that only ever means "a pipe is speaking" (output ranks and the live waveform). Procedural audio: organ voice rendered from the output ranks, relay clicks, a drone per stop, choir chords that grow with each stop.

## Milestones (done)
1. Sim + levels + references + tests. 2. Bench UI + scope + audio. 3. Hub, story, journal, saves. 4. Screenshots, tests, merge.

## Not done / ideas
Auto-routed reference boards as an in-game hint; Windows zip and install (built on the PC); a per-level "ghost" of the par solution.
