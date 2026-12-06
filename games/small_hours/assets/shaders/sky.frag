#version 330 core
// A night sky over a quarry town: gradient, stars, a low moon, thin cloud
// that the dawn lights from underneath on the last morning.
in vec2 vClipPos;
out vec4 FragColor;
uniform mat4 uInvViewProj;
uniform vec3 uMoonDir;
uniform vec3 uHorizon;
uniform vec3 uZenith;
uniform float uTime;
uniform float uDawn;     // 0 night .. 1 sunrise
uniform float uStorm;    // 0 clear .. 1 overcast

float hash(vec3 p) {
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float h2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float n2(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    vec4 nearP = uInvViewProj * vec4(vClipPos, -1.0, 1.0);
    vec4 farP = uInvViewProj * vec4(vClipPos, 1.0, 1.0);
    vec3 dir = normalize(farP.xyz / farP.w - nearP.xyz / nearP.w);
    float t = clamp(dir.y, 0.0, 1.0);
    vec3 horizon = mix(uHorizon, vec3(0.95, 0.58, 0.42), uDawn);
    vec3 zenith = mix(uZenith, vec3(0.22, 0.30, 0.52), uDawn);
    vec3 col = mix(horizon, zenith, pow(t, 0.5));
    col = mix(col, horizon * 0.5, smoothstep(0.0, -0.2, dir.y));
    float clear = 1.0 - uStorm;
    vec3 sp = floor(dir * 170.0);
    float s = hash(sp);
    float star = step(0.9965, s) * (0.5 + 0.5 * sin(uTime * 1.1 + s * 60.0));
    col += vec3(0.8, 0.85, 1.0) * star * smoothstep(0.03, 0.3, dir.y) * clear * (1.0 - uDawn);
    // The moon: a pale disc, always lowish and a little too large.
    vec3 md = normalize(uMoonDir);
    float ang = acos(clamp(dot(dir, md), -1.0, 1.0));
    float r = 0.075;
    float disc = 1.0 - smoothstep(r * 0.98, r, ang);
    float halo = exp(-max(ang - r, 0.0) / (r * 2.2));
    col += vec3(0.16, 0.22, 0.34) * halo * (0.4 + 0.6 * clear) * (1.0 - uDawn);
    col = mix(col, vec3(0.80, 0.85, 0.92) * (0.85 + 0.15 * n2(dir.xz * 60.0 / max(dir.y + 0.4, 0.2))), disc * clear * (1.0 - uDawn));
    // Cloud deck.
    if (dir.y > 0.01) {
        vec2 cp = dir.xz / (dir.y + 0.18) * 1.6 + vec2(uTime * 0.01, 0.0);
        float c = n2(cp * 1.3) * 0.6 + n2(cp * 3.1) * 0.3 + n2(cp * 7.0) * 0.1;
        float cover = smoothstep(0.55 - 0.4 * uStorm, 0.95, c) * (0.25 + 0.75 * uStorm + 0.2 * uDawn);
        vec3 cc = mix(vec3(0.05, 0.07, 0.12), vec3(0.95, 0.65, 0.5), uDawn * (1.0 - t));
        col = mix(col, cc, cover * smoothstep(0.01, 0.2, dir.y));
    }
    FragColor = vec4(col, 1.0);
}
