//! Hook discovery and cdylib shim generation.

use super::diag::ScriptDiagnostics;
use super::spec::{self, Profile};

/// A lifecycle hook a script may define, and how the shim calls it.
#[derive(Debug)]
pub struct HookDef {
    /// Script-side function name.
    pub name: &'static str,
    /// Required parameter types (`Int` / `Float` / `String`), in order.
    pub params: &'static [&'static str],
    /// Parameter names used in diagnostics, parallel to `params`.
    pub param_names: &'static [&'static str],
}

/// Hooks mirror `behavior::Behavior`: `on_ready`, `on_update`, `on_interact`,
/// `on_trigger_enter/exit`. `on_start` is accepted as an alias of `on_ready`.
pub const HOOKS: &[HookDef] = &[
    HookDef { name: "on_ready", params: &[], param_names: &[] },
    HookDef { name: "on_start", params: &[], param_names: &[] },
    HookDef { name: "on_update", params: &["Float"], param_names: &["dt"] },
    HookDef { name: "on_interact", params: &[], param_names: &[] },
    HookDef { name: "on_trigger_enter", params: &["String"], param_names: &["other"] },
    HookDef { name: "on_trigger_exit", params: &["String"], param_names: &["other"] },
];

/// The smoke-test driver's one hook: called once per frame with the frame
/// counter and the game clock in seconds.
pub const SMOKE_HOOKS: &[HookDef] = &[HookDef { name: "tick", params: &["Int", "Float"], param_names: &["frame", "t"] }];

pub fn hooks_for(profile: Profile) -> &'static [HookDef] {
    match profile {
        Profile::Behavior => HOOKS,
        Profile::Smoke => SMOKE_HOOKS,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundFn {
    pub name: String,
    /// `(param, annotation)`
    pub params: Vec<(String, Option<String>)>,
    pub line: u32,
}

/// Finds top-level (column-0) `fn name(params)` declarations, ignoring comments.
pub fn scan_fns(src: &str) -> Vec<FoundFn> {
    let mut out = Vec::new();
    for (i, raw) in src.lines().enumerate() {
        let line = raw.split('#').next().unwrap_or("");
        let line = line.split("//").next().unwrap_or("");
        let Some(rest) = line.strip_prefix("fn ") else { continue };
        let rest = rest.trim_start();
        if rest.starts_with("native ") {
            continue;
        }
        let Some(open) = rest.find('(') else { continue };
        let name = rest[..open].trim().to_string();
        let Some(close) = rest[open..].find(')') else { continue };
        let inner = &rest[open + 1..open + close];
        let params = inner
            .split(',')
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(|p| match p.split_once(':') {
                Some((n, t)) => (n.trim().to_string(), Some(t.trim().to_string())),
                None => (p.to_string(), None),
            })
            .collect();
        out.push(FoundFn { name, params, line: i as u32 + 1 });
    }
    out
}

fn norm_ty(t: &str) -> &str {
    match t {
        "f64" | "f32" | "Float" => "Float",
        "i64" | "Int" => "Int",
        "String" | "string" => "String",
        o => o,
    }
}

/// Which hooks the script defines, validating their signatures.
pub fn find_hooks(src: &str, file: &str) -> Result<Vec<&'static HookDef>, ScriptDiagnostics> {
    find_hooks_for(Profile::Behavior, src, file)
}

pub fn find_hooks_for(profile: Profile, src: &str, file: &str) -> Result<Vec<&'static HookDef>, ScriptDiagnostics> {
    let fns = scan_fns(src);
    let mut hooks = Vec::new();
    let mut diags = ScriptDiagnostics::default();
    if profile == Profile::Smoke && !fns.iter().any(|f| f.name == "tick") {
        return Err(ScriptDiagnostics::single(file, 0, 0, "a smoke-test script must define `fn tick(frame: Int, t: Float)`"));
    }
    for def in hooks_for(profile) {
        let Some(f) = fns.iter().find(|f| f.name == def.name) else { continue };
        let ok = f.params.len() == def.params.len()
            && f.params.iter().zip(def.params).all(|((_, t), want)| t.as_deref().map(norm_ty) == Some(*want));
        if ok {
            hooks.push(def);
        } else {
            let want: Vec<String> = def.params.iter().zip(def.param_names).map(|(t, n)| format!("{n}: {t}")).collect();
            diags.items.push(super::diag::ScriptDiagnostic {
                file: file.to_string(),
                line: f.line,
                col: 1,
                message: format!("hook `{}` must be declared `fn {}({})`", def.name, def.name, want.join(", ")),
            });
        }
    }
    if diags.is_empty() {
        Ok(hooks)
    } else {
        Err(diags)
    }
}

/// Generates the cdylib root for one script. `rs_file` is the absolute path of
/// the transpiled Rust. Exports `ox_<hook>` for each defined hook.
pub fn gen_shim(rs_file: &str, hooks: &[&HookDef]) -> String {
    gen_shim_for(Profile::Behavior, rs_file, hooks)
}

pub fn gen_shim_for(profile: Profile, rs_file: &str, hooks: &[&HookDef]) -> String {
    let mut s = String::new();
    s.push_str("#![allow(warnings)]\n");
    s.push_str(&format!("const OX_API_HASH: u64 = {};\n", spec::api_hash_for(profile)));
    s.push_str(spec::SHIM_PRELUDE);
    s.push_str(&spec::shim_natives_rs_for(profile));
    s.push_str(&format!("mod ox {{ include!({rs_file:?}); }}\n"));
    for h in hooks {
        match (h.name, h.params) {
            (name, []) => s.push_str(&format!(
                "#[no_mangle] pub extern \"C\" fn ox_{name}() -> i32 {{ guarded(|| {{ ox::{name}(); }}) }}\n"
            )),
            (name, ["Int", "Float"]) => s.push_str(&format!(
                "#[no_mangle] pub extern \"C\" fn ox_{name}(a: i64, b: f64) -> i32 {{ guarded(move || {{ ox::{name}(a, b); }}) }}\n"
            )),
            (name, ["Float"]) => s.push_str(&format!(
                "#[no_mangle] pub extern \"C\" fn ox_{name}(a: f64) -> i32 {{ guarded(move || {{ ox::{name}(a); }}) }}\n"
            )),
            (name, ["String"]) => s.push_str(&format!(
                "#[no_mangle] pub extern \"C\" fn ox_{name}(p: *const u8, n: usize) -> i32 {{ let a = String::from_utf8_lossy(unsafe {{ std::slice::from_raw_parts(p, n) }}).into_owned(); guarded(move || {{ ox::{name}(a); }}) }}\n"
            )),
            _ => unreachable!(),
        }
    }
    s
}

/// One script for [`gen_static_file`]: its name, transpiled Rust (the
/// `<name>.pub.rs` text) and hooks.
pub struct StaticEntry<'a> {
    pub name: &'a str,
    pub rs_source: &'a str,
    pub hooks: &'a [&'static HookDef],
}

/// C signature of a hook, as the `StaticScript` field type.
fn hook_type(name: &str) -> &'static str {
    match name {
        "on_update" => "unsafe extern \"C\" fn(f64) -> i32",
        "on_trigger_enter" | "on_trigger_exit" => "unsafe extern \"C\" fn(*const u8, usize) -> i32",
        _ => "unsafe extern \"C\" fn() -> i32",
    }
}

/// Generates one self-contained Rust source file that links the given
/// behavior scripts into a game executable: a `pub mod oxs_<name>` per script
/// (the same shim as the cdylib, minus `#[no_mangle]` so several can coexist
/// and with the transpiled Rust inlined) and
/// `pub static SCRIPTS: &[StaticScript]` for
/// `OxScripts::from_static(SCRIPTS)`. `engine_path` is how generated code
/// names the engine crate (`dust_engine`, or `crate` inside the engine).
pub fn gen_static_file(engine_path: &str, entries: &[StaticEntry]) -> String {
    let mut out = String::new();
    out.push_str("// @generated by `oxc_scripts static`. Do not edit.\n");
    out.push_str("#![allow(warnings, clippy::all)]\n\n");
    for e in entries {
        let shim = gen_shim_for(Profile::Behavior, "@@RS@@", e.hooks);
        let shim = shim.replacen("#![allow(warnings)]\n", "", 1).replace("#[no_mangle] ", "");
        let rs = e.rs_source.replace("crate::__oxidized_natives", "super::__oxidized_natives");
        let shim = shim.replacen("include!(\"@@RS@@\");", &rs, 1);
        out.push_str(&format!("#[rustfmt::skip]\npub mod oxs_{} {{\n", e.name));
        out.push_str(&shim);
        out.push_str("pub const __API_HASH: u64 = OX_API_HASH;\n");
        out.push_str("pub fn __init_static(p: usize) { ox_init(unsafe { std::mem::transmute::<usize, HostFn>(p) }) }\n");
        out.push_str("}\n\n");
    }
    out.push_str(&format!("pub static SCRIPTS: &[{engine_path}::script::ox::StaticScript] = &[\n"));
    for e in entries {
        let n = e.name;
        out.push_str(&format!(
            "    {engine_path}::script::ox::StaticScript {{\n        name: {n:?},\n        api_hash: oxs_{n}::__API_HASH,\n        init: oxs_{n}::__init_static,\n        last_error: oxs_{n}::ox_last_error as unsafe extern \"C\" fn(*mut u8, usize) -> usize,\n"
        ));
        for field in ["on_ready", "on_start", "on_update", "on_interact", "on_trigger_enter", "on_trigger_exit"] {
            let ty = hook_type(field);
            if e.hooks.iter().any(|h| h.name == field) {
                out.push_str(&format!("        {field}: Some(oxs_{n}::ox_{field} as {ty}),\n"));
            } else {
                out.push_str(&format!("        {field}: None,\n"));
            }
        }
        out.push_str("    },\n");
    }
    out.push_str("];\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_hooks_and_validates() {
        let src = "fn native x();\nfn on_update(dt: Float) { }\n# fn on_ready() {}\nfn on_trigger_enter(other: String) {}\n";
        let h = find_hooks(src, "a.ox").unwrap();
        let names: Vec<_> = h.iter().map(|h| h.name).collect();
        assert_eq!(names, ["on_update", "on_trigger_enter"]);
    }

    #[test]
    fn smoke_profile_requires_typed_tick() {
        let ok = find_hooks_for(Profile::Smoke, "fn tick(frame: Int, t: Float) {}\n", "s.ox").unwrap();
        assert_eq!(ok[0].name, "tick");
        assert!(find_hooks_for(Profile::Smoke, "fn other() {}\n", "s.ox").is_err());
        let e = find_hooks_for(Profile::Smoke, "fn tick(frame, t) {}\n", "s.ox").unwrap_err();
        assert!(e.items[0].message.contains("tick(frame: Int, t: Float)"), "{e}");
        let shim = gen_shim_for(Profile::Smoke, "x.rs", &ok);
        assert!(shim.contains("fn ox_tick(a: i64, b: f64)"));
    }

    #[test]
    fn static_file_has_no_exported_symbols_and_a_table() {
        let hooks = find_hooks("fn on_update(dt: Float) {}\nfn on_interact() {}\n", "a.ox").unwrap();
        let entries = [
            StaticEntry { name: "a", rs_source: "pub fn on_update(_: f64) {}\npub fn on_interact() {}\n", hooks: &hooks },
            StaticEntry { name: "b", rs_source: "pub fn on_update(_: f64) {}\n", hooks: &hooks[..1] },
        ];
        let f = gen_static_file("dust_engine", &entries);
        assert!(!f.contains("#[no_mangle]"), "several scripts must coexist in one binary");
        assert!(!f.contains("include!"), "self-contained");
        assert_eq!(f.matches("pub mod oxs_").count(), 2);
        assert!(f.contains("pub static SCRIPTS: &[dust_engine::script::ox::StaticScript]"));
        assert!(f.contains("on_update: Some(oxs_a::ox_on_update as"));
        assert!(f.contains("on_interact: None"), "{f}");
        assert_eq!(f.matches("#![allow").count(), 1, "inner attribute only at file top");
    }

    #[test]
    fn rejects_untyped_hook() {
        let e = find_hooks("fn on_update(dt) {}\n", "a.ox").unwrap_err();
        assert_eq!(e.items[0].line, 1);
        assert!(e.items[0].message.contains("on_update(dt: Float)"));
    }
}
