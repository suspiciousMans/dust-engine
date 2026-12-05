// PHOSPHOR game logic written in Oxidized.
// Rebuild the Rust with `bash games/phosphor/scripts/build-ox.sh` (needs `oxidized` on PATH).
// A unit test fails if src/ox_gen.rs is out of date with this file.

fn native sin(x: Float) -> Float;
fn native exp(x: Float) -> Float;

// How strongly the survey dish hears a target. `f`/`g` are the tuning knobs,
// `tf`/`tg` the target's frequency and gain, all 0..1. The band is deliberately
// narrower on frequency than gain: finding the pitch is the real work.
fn lock_signal(f: Float, g: Float, tf: Float, tg: Float) -> Float {
    let a = f - tf
    let b = g - tg
    return exp(0.0 - (a * a / 0.0016 + b * b / 0.012))
}

// The shape of the scope trace at position x (0..1): a peak whose height is the
// signal, riding on a slow ripple that makes the trace feel alive.
fn scope_trace(x: Float, f: Float, sig: Float, t: Float) -> Float {
    let d = x - f
    let peak = sig * exp(0.0 - d * d / 0.0009)
    let ripple = 0.06 * sin(x * 31.0 + t * 2.3) + 0.04 * sin(x * 83.0 - t * 3.7)
    return peak + ripple * (1.0 - sig * 0.8)
}

// One heartbeat: a sharp thump then a softer one. `phase` is 0..1.
fn heartbeat(phase: Float) -> Float {
    let a = exp(0.0 - (phase - 0.08) * (phase - 0.08) / 0.0009)
    let b = 0.6 * exp(0.0 - (phase - 0.30) * (phase - 0.30) / 0.0016)
    return a + b
}

// Geiger-style tick rate (per second) from signal strength.
fn tick_rate(sig: Float) -> Float {
    return 1.5 + 14.0 * sig * sig
}
