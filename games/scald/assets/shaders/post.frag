#version 330 core
// SCALD composite: crunchy low-res frame, chromatic split, heat shimmer,
// red/black/light-gray remap with neon passthrough, heavy animated grain.
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSourceTex;
uniform sampler2D uBloomTex;
uniform float uBloomStrength;
uniform vec3 uTintColor;
uniform float uTintStrength;
uniform float uTime;
uniform int uOvOn;
uniform vec2 uOvCentre;   // x = heat 0..1, y = dread 0..1
uniform vec3 uOvRadii;    // y = pain flash, z = unused

float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }
float bayer(vec2 p) {
    ivec2 i = ivec2(mod(p, 4.0));
    int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return float(m[i.x + i.y * 4]) / 16.0 - 0.5;
}

void main() {
    float heat = uOvOn == 1 ? uOvCentre.x : 0.0;
    float dread = uOvOn == 1 ? uOvCentre.y : 0.0;
    float pain = uOvOn == 1 ? uOvRadii.y : 0.0;
    vec2 res = vec2(textureSize(uSourceTex, 0));
    vec2 uv = vUV;
    vec2 c = uv - 0.5;
    float r2 = dot(c, c);
    // Heat shimmer: rows wobble sideways, stronger toward the bottom.
    uv.x += sin(uv.y * 60.0 + uTime * 5.0) * 0.0025 * heat * (1.0 + (0.5 - uv.y));
    uv.y += sin(uv.x * 40.0 - uTime * 3.0) * 0.0015 * heat;
    // Slow wrong-feeling breathing zoom.
    uv = 0.5 + (uv - 0.5) * (1.0 - 0.012 * sin(uTime * 0.7) * (0.4 + dread));
    vec2 off = c * (0.004 + r2 * 0.03 + pain * 0.03);
    vec3 col;
    col.r = texture(uSourceTex, uv + off).r;
    col.g = texture(uSourceTex, uv).g;
    col.b = texture(uSourceTex, uv - off).b;
    col += texture(uBloomTex, uv).rgb * uBloomStrength;

    // Palette: black -> blood red -> light gray; saturated cool hues are neon.
    float L = clamp(dot(col, vec3(0.30, 0.56, 0.14)) * 1.9, 0.0, 1.0);
    float red = clamp((col.r - max(col.g, col.b)) * 1.3 - 0.07, 0.0, 1.0);
    float mx = max(col.r, max(col.g, col.b)), mn = min(col.r, min(col.g, col.b));
    float sat = (mx - mn) / max(mx, 0.001);
    float neon = smoothstep(0.45, 0.75, sat) * smoothstep(0.35, 0.6, mx) * step(col.r, max(col.g, col.b) * 1.15 + 0.0);
    neon = max(neon, smoothstep(0.55, 0.8, sat) * smoothstep(0.5, 0.8, mx) * step(0.5, col.r - col.g + 0.5) * step(col.g, 0.35) * step(0.45, col.b));
    float b = bayer(floor(vUV * res)) * 0.10;
    float Ld = clamp(L + b, 0.0, 1.0);
    vec3 gray = mix(vec3(0.015, 0.012, 0.014), vec3(0.80, 0.80, 0.78), pow(Ld, 0.9));
    vec3 blood = mix(vec3(0.03, 0.0, 0.0), vec3(0.88, 0.06, 0.07), clamp(pow(Ld, 0.8) * 1.6, 0.0, 1.0));
    vec3 pal = mix(gray, blood, red);
    // Deep shadows lean red-black, never blue.
    pal = mix(pal, pal * vec3(1.15, 0.8, 0.8), 0.4);
    vec3 outc = mix(pal, col * 1.15, neon);
    // Grain: per-frame, coarse and fine, darker in the shadows.
    vec2 gp = floor(vUV * res * vec2(1.0, 1.0));
    float g1 = hash(gp + floor(uTime * 24.0) * 17.0) - 0.5;
    float g2 = hash(floor(vUV * res * 0.5) + floor(uTime * 12.0) * 7.0) - 0.5;
    outc += (g1 * 0.11 + g2 * 0.07) * (0.6 + 0.8 * (1.0 - Ld));
    // Scanlines, vignette (heavier with dread), pain flash.
    outc *= 0.9 + 0.1 * step(0.5, fract(vUV.y * res.y * 0.5));
    outc *= 1.0 - smoothstep(0.12, 0.62, r2) * (0.65 + 0.3 * dread);
    outc = mix(outc, vec3(0.9, 0.02, 0.04), pain * 0.55 * smoothstep(0.0, 0.5, r2 + 0.1));
    outc = mix(outc, uTintColor, uTintStrength);
    FragColor = vec4(max(outc, 0.0), 1.0);
}
