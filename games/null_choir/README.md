# NULL CHOIR

A relay-logic puzzle game on the Dust engine. A drowned cathedral's organ plays whatever your circuit computes, one tick at a time, and you can hear it.

Wire relay parts on a board so the organ's output ranks (8, 4, 2, 1) play an exact waveform. 23 commissions in five stops (Diapason, Principal, Reed, Mixture, Vox Humana), a story told through Voss's notebooks, a thirteen-voice choir and four endings. Every commission is scored in **cycles**, **cost** and **area** against a ledger of past organists (histograms), and a free **sandbox** opens after the first stop.

```
cd games/null_choir
cargo run --release                # play
cargo test --release               # sim, 23 reference solutions, story, a full campaign
NULL_CHOIR_HOME=/path cargo run    # where saves and settings go (default ./null_choir_saves)
```

Screenshots (headless): `xvfb-run null_choir --shot out.png --phase title|hub|bench|run|result|journal|pause|dialogue|ending|sandbox [--level N] [--solve] [--solved N]`.

See `PLAN.md` for the design.
