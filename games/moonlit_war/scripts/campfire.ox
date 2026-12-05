# The campfire's flicker: three sines at unrelated rates read as a living flame.
# Output: var "flicker" (about 0.6 .. 1.1), read by the renderer every frame.

fn on_update(dt: Float) {
    let t = time()
    let f = 0.82 + 0.12 * sin(t * 11.0) + 0.08 * sin(t * 23.0 + 1.3) + 0.05 * sin(t * 41.0)
    set_var("flicker", f)
}
