# Fixture for the static (no cdylib) script path; see static_tests in tests.rs.
fn on_ready() {
    set_flag("static_ready", 1)
    log("static ready")
}

fn on_update(dt: Float) {
    set_var("t", get_var("t", 0.0) + dt)
    set_pos(get_var("t", 0.0), 0.0, 0.0)
}

fn on_trigger_enter(other: String) {
    log("hello {other}")
}

fn on_interact() {
    log("interact")
}
