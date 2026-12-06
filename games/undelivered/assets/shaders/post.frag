#version 330 core
// Composite: bloom, chromatic split, posterize/dither, falling snow, frost, whiteout, vignette, grain.
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSourceTex;
uniform sampler2D uBloomTex;
uniform float uBloomStrength;
uniform float uColorLevels;
uniform float uDitherStrength;
uniform vec3 uTintColor;
uniform float uTintStrength;
uniform float uTime;
// The overlay uniforms carry the weather: centre = (snow, wind), radii = (unused, frost, whiteout).
uniform int uOvOn;
uniform vec2 uOvCentre;
uniform vec3 uOvRadii;

float bayer(vec2 p) {
    ivec2 i = ivec2(mod(p, 4.0));
    int idx = i.x + i.y * 4;
    int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return float(m[idx]) / 16.0 - 0.5;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

// One layer of falling flakes: a grid of cells, each with one flake that drifts.
float flakes(vec2 uv, float scale, float speed, float wind, float t, float size) {
    vec2 p = uv * vec2(scale * 1.7, scale);
    p.x += t * wind * speed * 0.6;
    p.y += t * speed;
    vec2 id = floor(p);
    vec2 f = fract(p) - 0.5;
    float h = hash(id);
    f.x += (h - 0.5) * 0.6 + sin(t * 1.3 + h * 20.0) * 0.12;
    f.y += (hash(id + 7.0) - 0.5) * 0.5;
    float d = length(f * vec2(1.0, 1.0));
    float keep = step(0.78, hash(id + 3.0));
    return smoothstep(size, size * 0.4, d) * keep;
}

void main() {
    vec2 c = vUV - 0.5;
    float r2 = dot(c, c);
    vec2 off = c * (0.002 + r2 * 0.01);
    vec3 col;
    col.r = texture(uSourceTex, vUV + off).r;
    col.g = texture(uSourceTex, vUV).g;
    col.b = texture(uSourceTex, vUV - off).b;
    col += texture(uBloomTex, vUV).rgb * uBloomStrength;
    float snow = 0.0, wind = 0.0, frost = 0.0, white = 0.0;
    if (uOvOn == 1) { snow = uOvCentre.x; wind = uOvCentre.y; frost = uOvRadii.y; white = uOvRadii.z; }

    if (snow > 0.0) {
        float t = uTime;
        vec2 uv = (floor(vUV * vec2(320.0, 180.0)) + 0.5) / vec2(320.0, 180.0);
        float f = flakes(uv, 40.0, 0.35, wind, t, 0.16) * 0.7
                + flakes(uv + 0.31, 24.0, 0.55, wind, t, 0.2) * 0.85
                + flakes(uv + 0.7, 12.0, 0.9, wind, t, 0.26);
        col = mix(col, vec3(0.92, 0.95, 1.0), clamp(f * snow, 0.0, 1.0) * 0.85);
    }
    // Whiteout: the world fades toward a bright grey, streaked sideways.
    if (white > 0.0) {
        float streak = hash(vec2(floor(vUV.y * 90.0), floor(uTime * 8.0)));
        vec3 w = vec3(0.86, 0.9, 0.96) + 0.05 * streak;
        col = mix(col, w, white * 0.7);
    }
    // Cold: the frame's corners frost over, bluish and soft.
    if (frost > 0.0) {
        float fr = smoothstep(0.1, 0.5, r2) * frost;
        float crystal = hash(floor(vUV * vec2(90.0, 50.0)));
        col = mix(col, vec3(0.7, 0.82, 0.95) * (0.8 + 0.4 * crystal), fr * 0.8);
        col = mix(col, vec3(dot(col, vec3(0.33))), frost * 0.45);
    }

    // PHOSPHOR-style bit look: the frame is rendered at 320x180 (nearest upscaled)
    // and every pixel snaps to a five-step cold ramp; fire, lantern and the red
    // ribbon are the one reserved warm accent ramp.
    vec2 pix = floor(vUV * vec2(320.0, 180.0));
    float L = dot(col, vec3(0.30, 0.56, 0.14));
    L = clamp(pow(max(L, 0.0), 1.15) * 1.0, 0.0, 1.0);
    float warm = smoothstep(0.14, 0.3, col.r - col.b) * smoothstep(0.35, 0.65, col.r);
    float b = bayer(pix) * 0.22;
    float q = clamp(floor(L * 4.0 + 0.5 + b), 0.0, 4.0);
    vec3 cold[5] = vec3[5](vec3(0.016, 0.024, 0.05), vec3(0.075, 0.13, 0.23), vec3(0.29, 0.43, 0.62), vec3(0.73, 0.83, 0.92), vec3(0.96, 0.985, 1.0));
    vec3 hot[5] = vec3[5](vec3(0.06, 0.02, 0.015), vec3(0.42, 0.11, 0.07), vec3(0.85, 0.33, 0.12), vec3(1.0, 0.7, 0.28), vec3(1.0, 0.94, 0.78));
    int qi = int(q);
    vec3 pc = cold[qi];
    vec3 ph = hot[qi];
    col = mix(pc, ph, step(0.5, warm + b * 0.2));
    // Tint to black for fades, applied after the palette so fades stay clean.
    col = mix(col, uTintColor, uTintStrength);
    // Faint scanlines on the internal grid, vignette.
    col *= 0.93 + 0.07 * step(0.5, fract(vUV.y * 180.0));
    col *= 1.0 - smoothstep(0.2, 0.7, r2) * 0.55;
    FragColor = vec4(max(col, 0.0), 1.0);
}
