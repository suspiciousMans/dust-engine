# Moonlit War (working title)

Third-person dark-fantasy walk through a valley where the night never ended.
Plan: see the project's "Moonlit War" plan doc. Built on the Dust engine.

```
cargo run -p moonlit_war --release        # the game: title screen, then Begin
cargo test -p moonlit_war                 # 50 tests: sim rules, story file, save/settings, audio loops, .ox parity
MOONLIT_SHOTS=out/ xvfb-run -a ./target/debug/moonlit_war   # screenshot tour of every screen -> PNGs
```

Controls: WASD move, mouse look, Shift run, E rest at the fire / read found objects, Q light the lantern path (on the ledge),
F flare the lantern (drives watchers back), J journal, M map, Esc pause.
Controller (auto-detected, hints switch to button names): left stick move, right stick look, RT or L3 run, A interact /
confirm, X light the path, RB special move, Y swap character, d-pad up journal, Back map, Start pause, B back, d-pad menus.
Tab swaps character on the keyboard, F is the special move.

## Vaults
Each region hides a sealed vault: two rune plates stand apart, and both must be lit together. A plate stays lit for 12 seconds after you step off, so a lone Walker can sprint between them, but a party does it easily. Inside: letters, ledgers and the heir's name.

## The Long Night
From the second night, resting at the fire (A / E) lets the dark come for it. Shades walk in from every side for about 45 seconds. Keep someone beside the fire, burn them away with Walker's flare or Wizard's beacon, stall them with Brannoc's brace, slip through with Wren's scamper. A shade's touch puts you down; a friend (or a companion, more slowly) standing beside you pulls you up. If the fire fails you may try again, and after two failures the night lets you sleep. Turn it off under Settings, The Long Night.

## The Stone Song
Four plates ring the camp fire. Stand by the fire and press X / Q to wake the stones; they sing a phrase (longer in each region), then you walk it back, plate by plate, in any split among players. A wrong plate sends it back to the start. Each region's song, once whole, brings a memory out of Brannoc.

## Party votes
In party play every conversation choice is a vote: each player moves their marker (D-pad up/down or W/S) and locks it in with A; when everyone has, the most votes wins and ties go to the leader. Moving your marker unlocks you.

## Save slots
Three slots (title: Saves; pause: Save to slot). Continue loads the newest. A new game uses the first empty slot, else the oldest. Delete / X erases the highlighted save after a second press. An old single-file save is imported into slot 1 on first launch.

## Party play (couch co-op, 1 to 4 players)
Title screen, "Party play". Each controller joins with A and picks a character (Walker, Wizard, Brannoc, Wren); the
keyboard can be a player too. Everyone shares one camera (player one's right stick or mouse) and is tethered to the group.
Each character matters: the Wizard's light opens the Riverblade path and the Crown field's lights, Brannoc raises the
Spearhold shield wall, Wren throws the Bolt Market line, the Walker follows the Hollow across the lake (if someone plays
that character, only they can do it). Special moves: Walker flare, Wizard beacon, Brannoc brace (shield that keeps watchers
off everyone behind it), Wren scamper. The party only moves through a gate together. Y swaps characters with the next
player, and every morning "the dream deals the party again" so everyone plays everyone (toggle in the lobby). More
controllers can join mid-game with A; unplugging hands that character back to the followers.
Settings (sensitivity, FOV, pixel size, bloom, volume) and the save live in `$MOONLIT_HOME`
(default `./moonlit_saves`).

## The game
Five regions (Riverblade, Spearhold, Bolt Market, Shield Lake, Crown Field), fifteen echoes of the war, a branching
final scene with four endings, 19 found objects collected in the journal, and watchers that creep closer whenever
you look away. Every visual is a procedurally sculpted mesh (`modeling.rs`, `models.rs`, `landmarks.rs`, `props.rs`);
the world is lit by the moon, lamps and braziers, with ground fog and drifting ash. There is no violence: the only
weapon is your lantern.

## Layout
`sim.rs` is the whole game with no window (`SimInput` in, state out; what the tests drive). `scene.rs` draws it,
`ui.rs` is the interface (painter-only, Inter, hairlines), `main.rs` is the glue, `audio.rs` synthesizes the sound.
`scripts/*.ox` are Oxidized scripts (campfire flicker, fog mood) built in the background; without a compiler the
same formulas run in Rust (`scripting.rs`, with a test that the two agree).

## Where the story goes
Everything narrative lives in `story/story.ron` (schema at the top of the file); found-object text is in `src/notes.rs`.
Edit the RON file; no recompiling needed.

## Not done yet
- Skinned character animation and real shadow maps.
