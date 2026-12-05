# The valley's mood. Each night the fog drifts a little greener and a little
# less blue, as if the dream were seeping into the waking world.
# Input:  tunable "night" (nights passed, set by the game each frame)
# Output: vars "fog_r", "fog_g", "fog_b"

fn on_update(dt: Float) {
    let n = clamp(tunable("night", 0.0), 0.0, 6.0)
    set_var("fog_r", 0.032 + n * 0.006)
    set_var("fog_g", 0.048)
    set_var("fog_b", 0.092 - n * 0.006)
}
