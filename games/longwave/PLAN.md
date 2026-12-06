# LONGWAVE — plan

*James's seed (idea #37): "First-person climbing: repairing a giant radio mast in a storm, one handhold at a time."*

## Elevated prompt

A first-person, fully 3D climbing game. You are **Wick**, apprentice keeper at Skerrow Head longwave station. At 21:40 the station's carrier — the 198 kHz "Light" the fishing fleet steers home by — went dead in Storm Ellen. The keeper, **Teague**, climbed Mast Nine at eight and hasn't answered since. The only voice on your handset is **Orla Vance**, "Station Control", eleven miles away. You climb 300 m of wet steel in the dark, one handhold at a time, fixing what is broken, to bring the Light back before the fleet reaches the reef at 04:00.

Not a console game: real 3D, a body that hangs from two hands, weather that wants you off the steel. Mood is PHOSPHOR's: cold, lonely, a voice in the static that knows too much.

## Mood and look

PS2-shaded 3D (engine post: posterize + dither + grain), cold storm teal, warm amber helmet lamp, red aviation lamp, one green radio LED. Rain, cloud whiteout, lightning that shows the whole headland for a frame, and above 260 m an unnatural, silent, starry eye.

## Core loop

- **Two hands.** Aim at a hold, press LEFT or RIGHT hand to reach. The body hangs from whatever you hold. One hand off = drain.
- **Strength** drains by load (hands vs footing), wet steel, gusts. **Brace** (hold) rests you where there are footholds. Cold lowers your maximum until you warm at a landing heater.
- **Gusts** are telegraphed (roar, rain angle). Brace through them or lose a hand.
- **Lanyard.** Clip to anchor rings; it saves a fall and it is the only safe place when the mast is struck. Taut lanyard = move the clip.
- **Static.** St Elmo's fire builds on your hands as you climb. At full charge a strike is coming in 3 s: let go and hang from the lanyard, or hold only yellow insulated rungs. Otherwise the strike throws you.
- **Falls.** Clipped: you swing, jolt, climb back. Unclipped: you wake on the last landing (and the mast remembers how many times).
- **Landings** every ~43 m: heater, logbook, tape, the repair fixture, a radio call, a save point.

## Pitches and repairs

| # | Height | Zone | Repair |
|---|--------|------|--------|
| 0 | 0 | Moor, hut, cage ladder | Throw the breaker (tutorial) |
| 1 | 40 | First Landing | Aviation lamp (steady hand) → red beacon blinks |
| 2 | 84 | The Stays, open ladder with missing rungs | Turnbuckle ratchet against a gust |
| 3 | 128 | Rotten lattice, ladder gone | Fuse (read the log) |
| 4 | 172 | Feeder Gallery, overhang traverse | Coax splice (tone memory) |
| 5 | 216 | Cloud whiteout, ladder swaps faces | Tuning coil (match the tone) |
| 6 | 258 | Static zone, insulated chain | Ride out three strikes clipped |
| 7 | 300 | The Crown, in the eye | The Key (final choice) |

## Story (spoilers)

1. **No repeater.** On the Stays you find the line box: the repeater that would carry Orla's voice was pulled in 1974. She cannot be where she says.
2. **The chain of voices.** Tapes left on landings: Pell 1947, Okafor 1958, Dunmore 1966, Vance 1974, Teague. Each climber's "Control" was the climber before. Whoever reaches the Crown and takes the key stays on as the voice — that is what keeps the Light on.
3. **Orla called you for a reason.** Teague cut the carrier himself at 21:40 so that he would have to climb: he means to take Orla's place and free her, and Orla, who wants out more than anything, called you to stop him.
4. **What the Light is.** Ellen is not weather; the sea is listening, and the voices are a lullaby. Silence lets it come in.

Endings (flags from choices, tapes, tasks, falls): **THE NEXT VOICE** (you stay), **THE KEEPER'S WATCH** (Teague stays), **SILENCE** (cut the carrier; the fleet lives only if you warned it and lit the lamp), **CHORUS** (all nine tapes + perfect tuning + trust: free every voice), **AGAIN** (let go; you wake at the foot, on the radio, in your own voice), **TURNED BACK** (go down at the Gallery; the fleet is lost).

## Features

Dialogue + flags (`dust_engine::dialogue`), 3 save slots, bloom surges on lightning/static, controller (XInput: LB/LT left hand, RB/RT right hand, A brace, X use, Y clip, B release/back, d-pad lamp/journal/radio), action-gated tutorial woven into the first 40 m (skippable), journal of tapes and logs, settings (sensitivity, FOV, pixel size, bloom, volume), procedural audio, scripted-player test bot that reaches every ending.

## Milestones

1. Sim + world + render: walk the moor, climb the cage ladder.
2. Weather, strength, lanyard, static, falls, landings.
3. Repairs, radio dialogue, tapes, journal.
4. All 7 pitches, endings, saves, controller, tutorial.
5. Bot playthrough tests, screenshots, balance, audio polish, install + friend zip.
