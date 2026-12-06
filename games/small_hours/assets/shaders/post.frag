#version 330 core
// SMALL HOURS composite, in PHOSPHOR's spirit: the 3D scene is rendered tiny,
// every pixel is snapped to a short ramp of one phosphor (warm amber), with
// two reserved accents (hot pink for the sign and Dot, cold cyan for the lake
// and the quiet ones), ordered-dithered, then viewed through a CRT: barrel
// curvature, scanlines, aperture mask, bloom, flicker, vignette.
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSourceTex;
uniform sampler2D uBloomTex;
uniform float uBloomStrength;
uniform float uColorLevels;      // palette index * 100 (0 = night, 1 = dawn)
uniform float uDitherStrength;
uniform vec3 uTintColor;
uniform float uTintStrength;
uniform float uTime;

float bayer(vec2 p) {
    ivec2 i = ivec2(mod(p, 4.0));
    int idx = i.x + i.y * 4;
    int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return (float(m[idx]) + 0.5) / 16.0;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

vec3 amber(int i) {
    vec3 r[6] = vec3[6](vec3(0.0), vec3(0.10, 0.055, 0.02), vec3(0.30, 0.16, 0.045), vec3(0.62, 0.35, 0.08), vec3(0.93, 0.60, 0.17), vec3(1.0, 0.90, 0.60));
    return r[clamp(i, 0, 5)];
}
vec3 pink(int i) {
    vec3 r[6] = vec3[6](vec3(0.0), vec3(0.16, 0.03, 0.08), vec3(0.42, 0.06, 0.2), vec3(0.78, 0.14, 0.36), vec3(1.0, 0.36, 0.60), vec3(1.0, 0.78, 0.88));
    return r[clamp(i, 0, 5)];
}
vec3 cyan(int i) {
    vec3 r[6] = vec3[6](vec3(0.0), vec3(0.01, 0.07, 0.09), vec3(0.03, 0.2, 0.26), vec3(0.08, 0.42, 0.52), vec3(0.25, 0.78, 0.88), vec3(0.78, 1.0, 1.0));
    return r[clamp(i, 0, 5)];
}
vec3 dawn(int i) {
    vec3 r[6] = vec3[6](vec3(0.02, 0.0, 0.03), vec3(0.14, 0.05, 0.12), vec3(0.42, 0.18, 0.22), vec3(0.8, 0.4, 0.3), vec3(1.0, 0.7, 0.45), vec3(1.0, 0.95, 0.8));
    return r[clamp(i, 0, 5)];
}

int quant(float v, float d) {
    float yy = clamp(v, 0.0, 1.0) * 5.0;
    return int(floor(yy)) + int(fract(yy) > d);
}

void main() {
    vec2 c = vUV * 2.0 - 1.0;
    float r2 = dot(c, c);
    vec2 w = c * (1.0 + 0.045 * r2);
    vec2 uv = w * 0.5 + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        FragColor = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    vec2 tsz = vec2(textureSize(uSourceTex, 0));
    vec2 texel = floor(uv * tsz);
    vec2 suv = (texel + 0.5) / tsz;
    vec3 col = texture(uSourceTex, suv).rgb;
    col += texture(uBloomTex, suv).rgb * uBloomStrength;
    col = mix(col, uTintColor, uTintStrength);

    float mx = max(col.r, max(col.g, col.b));
    float mn = min(col.r, min(col.g, col.b));
    float sat = (mx - mn) / max(mx, 0.0001);
    float lum = dot(col, vec3(0.30, 0.55, 0.15));
    float coolness = (col.b - col.r) / max(mx, 0.0001);
    float cyanW = smoothstep(0.18, 0.5, coolness) * smoothstep(0.015, 0.06, mx);
    float pinkW = smoothstep(0.5, 0.7, sat) * smoothstep(0.85, 1.0, mx) * (1.0 - cyanW) * step(col.g, col.r * 0.55) * step(col.g, col.b + 0.12);
    float y = pow(clamp(lum * 1.35, 0.0, 1.0), 0.78);
    float d = bayer(texel) * uDitherStrength + (1.0 - uDitherStrength) * 0.5;
    int pal = int(uColorLevels / 100.0 + 0.5);
    vec3 o = pal == 1 ? dawn(quant(y, d)) : amber(quant(y, d));
    if (cyanW > 0.5) o = cyan(quant(y * 1.25, d));
    else if (pinkW > 0.5) o = pink(quant(mx * 1.1, d));

    vec2 fp = fract(uv * tsz);
    float scan = 1.0 - 0.28 * smoothstep(0.55, 1.0, abs(fp.y - 0.5) * 2.0);
    float mask = 0.93 + 0.07 * sin(gl_FragCoord.x * 3.14159);
    float flick = 1.0 + 0.012 * sin(uTime * 55.0) + 0.01 * sin(uTime * 7.3);
    o *= scan * mask * flick;
    o *= 1.0 - smoothstep(0.25, 1.15, r2) * 0.75;
    float g = hash(floor(gl_FragCoord.xy / 2.0) + floor(uTime * 24.0)) - 0.5;
    o += g * 0.025;
    FragColor = vec4(max(o, 0.0), 1.0);
}
