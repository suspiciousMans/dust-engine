# The valley's mood. Each night the fog drifts a little greener and a little
# less blue, as if the dream were seeping into the waking world.
# Input:  tunables "night" (nights passed) and "base_r/g/b" (the region's fog), set each frame
# Output: vars "fog_r", "fog_g", "fog_b"

fn on_update(dt: Float) {
    let n = clamp(tunable("night", 0.0), 0.0, 6.0)
    set_var("fog_r", tunable("base_r", 0.032) + n * 0.006)
    set_var("fog_g", tunable("base_g", 0.048))
    set_var("fog_b", tunable("base_b", 0.092) - n * 0.006)
}
