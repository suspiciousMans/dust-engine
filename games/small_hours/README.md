# SMALL HOURS

An all-night diner life sim in first person. Dot left you her diner at the edge of a quarry lake. Seven nights: serve the regulars, keep the sign lit, listen. The lake rises a little every night.

- Cook (grill, fryer, toaster, oven, soda, shakes, pie), take orders, serve, clear, wash.
- Sit with Gus, Margo, Tobe, Mavis, Brandt and Pell. Each tells you four secrets, written into Dot's ledger.
- Storms, blackouts, a pump that builds pressure, a phone, a radio that reads names after three.
- Five endings plus a quiet morning, decided on the last night.
- Night one has a built-in tutorial (Benny coaches; Tab / Y skips).

Controls: WASD + mouse, E use (hold for pours), Q toss, Shift run, L ledger, Esc pause, Tab skip tutorial.
Controller: left stick move, right stick look, A use, X toss, RT run, Back ledger, Start pause, Y skip tutorial.
Three save slots; the game saves at dawn.

Run: `cargo run -p small_hours --release`. Screenshots: `--shot out.png --phase play|title|card|report|ledger|ending|talk --night N --ff SECONDS --at x,z,yawdeg --pitch deg --mute`.
Story lives in `story/scenes.ron` and `story/extras.ron` (a `story/` folder next to the exe overrides them).
