# The Wizard's lantern breathes: a slow pulse plus a nervous shimmer.
# Output: var "pulse" (about 0.8 .. 1.2), multiplies the lantern's light.

fn on_update(dt: Float) {
    let t = time()
    set_var("pulse", 1.0 + 0.12 * sin(t * 3.0) + 0.06 * sin(t * 7.1 + 0.5))
}
