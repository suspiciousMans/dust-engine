use std::sync::Arc;

use sdl2::video::{GLContext, GLProfile, Window as SdlWindow};
use sdl2::{EventPump, GameControllerSubsystem, Sdl, VideoSubsystem};

pub struct Platform {
    pub sdl: Sdl,
    pub video: VideoSubsystem,
    pub window: SdlWindow,
    // Held only to keep the GL context alive for the window's lifetime; dropping it
    // blacks the screen even though the window itself survives.
    _gl_context: GLContext,
    // Arc so consumers that need ownership (e.g. egui_glow::Painter) can share
    // it without cloning the underlying GL context, which glow doesn't support.
    pub gl: Arc<glow::Context>,
    pub event_pump: EventPump,
    // Held so opened `GameController`s stay valid; must outlive them.
    pub game_controller: GameControllerSubsystem,
}

impl Platform {
    pub fn new(title: &str, width: u32, height: u32) -> anyhow::Result<Self> {
        let sdl = sdl2::init().map_err(anyhow::Error::msg)?;
        let video = sdl.video().map_err(anyhow::Error::msg)?;

        // GL attributes must be set before window/context creation.
        let gl_attr = video.gl_attr();
        // The browser build runs on WebGL2, and Android on OpenGL ES; SDL
        // exposes both as GLES 3.0.
        #[cfg(any(target_os = "emscripten", target_os = "android"))]
        {
            gl_attr.set_context_profile(GLProfile::GLES);
            gl_attr.set_context_version(3, 0);
        }
        // ENGINE_FORCE_GLES=1 runs the Android/web code path on a desktop (EGL
        // + Mesa), to debug GLES-only problems without a device.
        #[cfg(not(any(target_os = "emscripten", target_os = "android")))]
        {
            if crate::shader::force_gles() {
                gl_attr.set_context_profile(GLProfile::GLES);
                gl_attr.set_context_version(3, 0);
            } else {
                gl_attr.set_context_profile(GLProfile::Core);
                gl_attr.set_context_version(3, 3);
            }
        }
        gl_attr.set_double_buffer(true);
        gl_attr.set_depth_size(24);

        let mut builder = video.window(title, width, height);
        builder.opengl().resizable().position_centered();
        // Handhelds and phones: always the whole screen (landscape is set in the
        // APK manifest).
        #[cfg(target_os = "android")]
        {
            sdl2::hint::set("SDL_ANDROID_TRAP_BACK_BUTTON", "0");
            // Built-in handheld pads arrive through Android's own input stack;
            // keep SDL from also opening them via HIDAPI (double controllers)
            // and from presenting the accelerometer as a joystick.
            sdl2::hint::set("SDL_JOYSTICK_HIDAPI", "0");
            sdl2::hint::set("SDL_ACCELEROMETER_AS_JOYSTICK", "0");
            builder.fullscreen();
        }
        let window = builder.build()?;

        let gl_context = window.gl_create_context().map_err(anyhow::Error::msg)?;
        window
            .gl_make_current(&gl_context)
            .map_err(anyhow::Error::msg)?;

        // Must load after the context is current.
        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function(|s| video.gl_get_proc_address(s) as *const _)
        });

        #[cfg(target_os = "android")]
        {
            use glow::HasContext;
            unsafe {
                log::info!(
                    "GL: {} | {} | {}",
                    gl.get_parameter_string(glow::VERSION),
                    gl.get_parameter_string(glow::RENDERER),
                    gl.get_parameter_string(glow::SHADING_LANGUAGE_VERSION)
                );
            }
        }

        // Profiling aid: ENGINE_NOVSYNC=1 swaps immediately, so frame time shows
        // the real work instead of the monitor's refresh.
        let interval = if std::env::var_os("ENGINE_NOVSYNC").is_some() {
            sdl2::video::SwapInterval::Immediate
        } else {
            sdl2::video::SwapInterval::VSync
        };
        if let Err(e) = video.gl_set_swap_interval(interval) {
            log::warn!("vsync not available, falling back to immediate swap: {e}");
            video
                .gl_set_swap_interval(sdl2::video::SwapInterval::Immediate)
                .ok();
        }

        let event_pump = sdl.event_pump().map_err(anyhow::Error::msg)?;
        let game_controller = sdl.game_controller().map_err(anyhow::Error::msg)?;

        Ok(Self {
            sdl,
            video,
            window,
            _gl_context: gl_context,
            gl,
            event_pump,
            game_controller,
        })
    }

    pub fn drawable_size(&self) -> (u32, u32) {
        self.window.drawable_size()
    }

    pub fn swap_window(&self) {
        self.window.gl_swap_window();
    }
}
