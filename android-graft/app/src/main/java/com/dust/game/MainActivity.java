package com.dust.game;

import org.libsdl.app.SDLActivity;

/** SDL does everything; this only names the native libraries to load. */
public class MainActivity extends SDLActivity {
    @Override
    protected String[] getLibraries() {
        return new String[] { "c++_shared", "SDL2", "main" };
    }
}
