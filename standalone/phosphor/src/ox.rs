//! Game logic written in Oxidized (`ox/phosphor.ox`), transpiled to Rust and
//! checked in as `ox_gen.rs`. This file is the typed doorway the rest of the
//! game uses, plus the natives the script calls back into.

#[rustfmt::skip]
#[path = "ox_gen.rs"]
mod gen;

/// Host functions the script declares with `fn native`.
#[allow(non_snake_case)]
pub mod natives {
    pub fn sin(x: f64) -> f64 {
        x.sin()
    }
    pub fn exp(x: f64) -> f64 {
        x.exp()
    }
}

/// How strongly the dish hears a target: 0..1.
pub fn lock_signal(f: f32, g: f32, tf: f32, tg: f32) -> f32 {
    gen::lock_signal(f as f64, g as f64, tf as f64, tg as f64) as f32
}

/// Scope trace height at `x` (0..1).
pub fn scope_trace(x: f32, f: f32, sig: f32, t: f32) -> f32 {
    gen::scope_trace(x as f64, f as f64, sig as f64, t as f64) as f32
}

/// Double-thump heartbeat envelope for `phase` in 0..1.
pub fn heartbeat(phase: f32) -> f32 {
    gen::heartbeat(phase as f64) as f32
}

/// Geiger tick rate (Hz) for a signal strength.
pub fn tick_rate(sig: f32) -> f32 {
    gen::tick_rate(sig as f64) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signal_peaks_on_target_and_falls_off() {
        assert!(lock_signal(0.4, 0.6, 0.4, 0.6) > 0.999);
        assert!(
            lock_signal(0.5, 0.6, 0.4, 0.6) < 0.01,
            "0.1 off in frequency is a miss"
        );
        assert!(lock_signal(0.4, 0.3, 0.4, 0.6) < lock_signal(0.4, 0.5, 0.4, 0.6));
        let near = lock_signal(0.41, 0.6, 0.4, 0.6);
        assert!(near > 0.5 && near < 1.0);
    }

    #[test]
    fn scope_trace_peaks_at_the_tuned_frequency() {
        let on = scope_trace(0.4, 0.4, 1.0, 0.0);
        let off = scope_trace(0.8, 0.4, 1.0, 0.0);
        assert!(on > 0.9 && off.abs() < 0.2);
    }

    #[test]
    fn heartbeat_is_two_thumps() {
        let a = heartbeat(0.08);
        let b = heartbeat(0.30);
        let gap = heartbeat(0.19);
        assert!(a > 0.9 && b > 0.5 && gap < 0.2);
    }

    #[test]
    fn tick_rate_speeds_up_with_signal() {
        assert!(tick_rate(0.0) < tick_rate(0.5) && tick_rate(0.5) < tick_rate(1.0));
    }

    /// The checked-in Rust must match the script. Skipped where the
    /// compiler is not installed.
    #[test]
    fn generated_rust_is_in_sync_with_the_script() {
        let Ok(path) = std::env::var("PATH") else {
            return;
        };
        let home = std::env::var("HOME").unwrap_or_default();
        let have = path
            .split(':')
            .any(|d| std::path::Path::new(d).join("oxidized").exists())
            || std::path::Path::new(&format!("{home}/.local/bin/oxidized")).exists();
        if !have {
            eprintln!("oxidized not installed; skipping sync check");
            return;
        }
        let root = env!("CARGO_MANIFEST_DIR");
        let dir = std::env::temp_dir().join("phosphor_ox_sync");
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("ox_gen.rs");
        // Run the build script against a scratch copy of the tree layout.
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        std::fs::create_dir_all(dir.join("ox")).unwrap();
        std::fs::create_dir_all(dir.join("src")).unwrap();
        std::fs::copy(
            format!("{root}/scripts/build-ox.sh"),
            dir.join("scripts/build-ox.sh"),
        )
        .unwrap();
        std::fs::copy(format!("{root}/ox/phosphor.ox"), dir.join("ox/phosphor.ox")).unwrap();
        let bin = format!("{home}/.local/bin");
        let status = std::process::Command::new("bash")
            .arg(dir.join("scripts/build-ox.sh"))
            .env("PATH", format!("{bin}:{path}"))
            .output()
            .unwrap();
        assert!(
            status.status.success(),
            "{}",
            String::from_utf8_lossy(&status.stderr)
        );
        let fresh = std::fs::read_to_string(dir.join("src/ox_gen.rs")).unwrap();
        let _ = out;
        let checked_in = std::fs::read_to_string(format!("{root}/src/ox_gen.rs")).unwrap();
        assert!(
            fresh == checked_in,
            "src/ox_gen.rs is stale: run games/phosphor/scripts/build-ox.sh"
        );
    }
}
