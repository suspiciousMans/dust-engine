//! Android glue. The APK carries every game asset in one `assets.pak` file
//! (built by `android/make-pak.py`); on first launch (and after an update)
//! it is unpacked into the app's private storage and the working directory
//! is moved there, so the games' repo-relative asset paths keep working.
//!
//! Pak format: repeated `[u16 path_len][path utf8][u32 size][bytes]`, all
//! little-endian.

use std::io::Read;
use std::path::{Path, PathBuf};

extern "C" {
    // In libSDL2.so; the pregenerated sdl2-sys bindings leave them out.
    fn SDL_AndroidGetJNIEnv() -> *mut std::ffi::c_void;
    fn SDL_AndroidGetActivity() -> *mut std::ffi::c_void;
}

/// Gives `ndk_context` (which the `cpal`/`oboe` audio backend reads to reach
/// Java) the JavaVM and the activity. SDL owns both here, so nothing else
/// would ever set them and opening the audio device would panic with
/// "android context was not initialized".
fn init_jni_context() -> anyhow::Result<()> {
    unsafe {
        let env_ptr = SDL_AndroidGetJNIEnv() as *mut jni::sys::JNIEnv;
        let activity = SDL_AndroidGetActivity() as jni::sys::jobject;
        anyhow::ensure!(!env_ptr.is_null() && !activity.is_null(), "SDL has no JNI environment or activity");
        let mut env = jni::JNIEnv::from_raw(env_ptr)?;
        let vm = env.get_java_vm()?;
        let activity = jni::objects::JObject::from_raw(activity);
        let global = env.new_global_ref(&activity)?;
        ndk_context::initialize_android_context(
            vm.get_java_vm_pointer().cast(),
            global.as_obj().as_raw().cast(),
        );
        // The context must outlive the process; never drop the global ref.
        std::mem::forget(global);
    }
    Ok(())
}

/// Shows an error dialog (the app has no console on a handheld).
pub fn show_error(title: &str, message: &str) {
    let msg: String = message.chars().take(1500).collect();
    let _ = sdl2::messagebox::show_simple_message_box(
        sdl2::messagebox::MessageBoxFlag::ERROR,
        title,
        &msg,
        None::<&sdl2::video::Window>,
    );
}

/// From now on a panic is written to `last_crash.txt` in the app's storage
/// and shown in a dialog before the app closes, so it can be photographed.
pub fn install_crash_report(dir: PathBuf) {
    std::panic::set_hook(Box::new(move |info| {
        let text = format!(
            "{info}\n\n{}",
            std::backtrace::Backtrace::force_capture()
        );
        log::error!("PANIC: {text}");
        let _ = std::fs::write(dir.join("last_crash.txt"), &text);
        show_error("The game crashed", &text);
    }));
}

/// Unpacks `assets.pak` from the APK (if not already current) and makes the
/// unpacked folder the working directory. Returns `(asset_root, save_dir)`.
pub fn init(app_name: &str) -> anyhow::Result<(PathBuf, PathBuf)> {
    init_jni_context()?;
    let pref = sdl2::filesystem::pref_path("dust", app_name).map_err(anyhow::Error::msg)?;
    let pref = PathBuf::from(pref);
    let root = pref.join("assets");
    let save = pref.join("saves");
    std::fs::create_dir_all(&save)?;
    install_crash_report(pref.clone());

    // Games that compile everything in (include_str!) ship no pak at all.
    if let Ok(mut rw) = sdl2::rwops::RWops::from_file("assets.pak", "rb") {
        let mut data = Vec::new();
        rw.read_to_end(&mut data)?;
        let stamp = format!("{}", data.len());
        let stamp_file = pref.join("assets.stamp");
        if std::fs::read_to_string(&stamp_file).ok().as_deref() != Some(stamp.as_str()) {
            log::info!("unpacking {} bytes of assets to {root:?}", data.len());
            let _ = std::fs::remove_dir_all(&root);
            unpack(&data, &root)?;
            std::fs::write(&stamp_file, stamp)?;
        }
    } else {
        std::fs::create_dir_all(&root)?;
    }
    std::env::set_current_dir(&root)?;
    Ok((root, save))
}

fn unpack(data: &[u8], root: &Path) -> anyhow::Result<()> {
    let mut i = 0usize;
    let take = |i: &mut usize, n: usize| -> anyhow::Result<&[u8]> {
        let s = data
            .get(*i..*i + n)
            .ok_or_else(|| anyhow::anyhow!("assets.pak is truncated"))?;
        *i += n;
        Ok(s)
    };
    while i < data.len() {
        let plen = u16::from_le_bytes(take(&mut i, 2)?.try_into()?) as usize;
        let path = std::str::from_utf8(take(&mut i, plen)?)?.to_string();
        let size = u32::from_le_bytes(take(&mut i, 4)?.try_into()?) as usize;
        let bytes = take(&mut i, size)?;
        anyhow::ensure!(
            !path.starts_with('/') && !path.split('/').any(|c| c == ".."),
            "bad path in assets.pak: {path}"
        );
        let dest = root.join(path);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(dest, bytes)?;
    }
    Ok(())
}
