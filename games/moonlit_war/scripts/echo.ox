# Envelope of an echo: ghosts fade in over 2.5 s and out over the last 2.5 s.
# Input:  tunables "t" (seconds into the echo) and "len" (its length)
# Output: var "alpha" 0..1

fn on_update(dt: Float) {
    let t = tunable("t", 0.0)
    let len = tunable("len", 24.0)
    let fin = clamp(t / 2.5, 0.0, 1.0)
    let fout = clamp((len - t) / 2.5, 0.0, 1.0)
    let a = fin
    if fout < fin {
        a = fout
    }
    set_var("alpha", a)
}
