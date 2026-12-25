//! Android build: the same game, as a shared library that SDL's activity loads
//! (it calls `SDL_main`). Empty on every other platform.
#![cfg(target_os = "android")]
include!("main.rs");
