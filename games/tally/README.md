# TALLY

A 2D card-counting trainer for the Dust engine. Eleven rooms of drills and blackjack/baccarat tables teach Hi-Lo, true count, bet ramps, Illustrious 18, KO/Hi-Opt/Omega/Zen and baccarat side counts, framed by the story of a back-room counting school in Port Lanier.

- Run: `cargo run --release -p tally`
- Tests: `cargo test --release -p tally`
- Screenshots: `ENGINE_NOVSYNC=1 xvfb-run -a tally --shot f.png --phase title|hub|room|lesson|practice|task|result|dialogue|journal|pause|ending --frames 20 --nosound`
- Layout gallery: `TALLY_GALLERY=<dir> cargo test --release -p tally every_screen`
