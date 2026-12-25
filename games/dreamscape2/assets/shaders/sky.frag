#version 330 core
// Dream sky: a two-colour gradient, drifting cloud banks and stars.
in vec2 vClipPos;
out vec4 FragColor;
uniform mat4 uInvViewProj;
uniform vec3 uHorizon;
uniform vec3 uZenith;
uniform float uTime;
uniform float uStars;

float hash(vec3 p) {
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float hash2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash2(i), hash2(i + vec2(1, 0)), f.x), mix(hash2(i + vec2(0, 1)), hash2(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    vec4 nearP = uInvViewProj * vec4(vClipPos, -1.0, 1.0);
    vec4 farP = uInvViewProj * vec4(vClipPos, 1.0, 1.0);
    vec3 dir = normalize(farP.xyz / farP.w - nearP.xyz / nearP.w);
    float t = clamp(dir.y * 0.5 + 0.5, 0.0, 1.0);
    vec3 col = mix(uHorizon, uZenith, pow(t, 0.7));
    vec3 sp = floor(dir * 160.0);
    float s = hash(sp);
    float star = step(0.995, s) * (0.5 + 0.5 * sin(uTime * 1.2 + s * 60.0));
    col += vec3(0.93, 0.88, 0.78) * star * uStars;
    // Slow clouds.
    vec2 cp = dir.xz / max(abs(dir.y) + 0.35, 0.2);
    float c = noise(cp * 2.2 + vec2(uTime * 0.02, 0.0)) * 0.6 + noise(cp * 5.0 - vec2(0.0, uTime * 0.03)) * 0.4;
    float bank = smoothstep(0.52, 0.85, c);
    col = mix(col, uHorizon * 1.25 + 0.05, bank * 0.35);
    // Engraved sky: ruled lines of latitude, close and heavy overhead and in the dark,
    // thinning to bare paper toward a lit horizon; clouds are drawn with a contour line.
    vec3 inkc = mix(vec3(0.05, 0.045, 0.08), uZenith * 0.3, 0.3);
    float L = dot(col, vec3(0.299, 0.587, 0.114));
    float elev = asin(clamp(dir.y, -1.0, 1.0));
    float rows = elev * 46.0 + noise(dir.xz * 5.0) * 0.25;
    float aa = clamp(fwidth(rows) * 1.5, 0.02, 0.5);
    float row = abs(fract(rows) - 0.5) * 2.0;
    float dens = (1.0 - smoothstep(0.05, 0.6, L)) * 0.4 + 0.06 * smoothstep(0.3, 1.0, t) - bank * 0.3;
    float line = (1.0 - smoothstep(dens - aa, dens + aa, row)) * (1.0 - smoothstep(0.25, 0.5, aa));
    col = mix(col, inkc, clamp(line, 0.0, 1.0) * 0.26);
    float rim = 1.0 - smoothstep(0.0, 0.035, abs(c - 0.55));
    col = mix(col, inkc, rim * 0.35 * smoothstep(-0.05, 0.15, dir.y));
    col += vec3(0.95, 0.9, 0.8) * star * uStars * 0.3;
    FragColor = vec4(col, 1.0);
}
