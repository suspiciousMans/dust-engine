#version 330 core
// Winter sky: overcast by day, stars, a moon and aurora by night.
in vec2 vClipPos;
out vec4 FragColor;
uniform mat4 uInvViewProj;
uniform vec3 uBodyDir;
uniform float uBodyRadius;
uniform vec3 uBodyColor;
uniform vec3 uHorizon;
uniform vec3 uZenith;
uniform float uTime;
uniform float uNight;     // 0 day .. 1 deep night
uniform float uAurora;    // 0..1
uniform float uCloud;     // 0..1 overcast

float hash(vec3 p) {
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float h2(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vn(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(h2(i), h2(i + vec2(1, 0)), f.x), mix(h2(i + vec2(0, 1)), h2(i + vec2(1, 1)), f.x), f.y);
}
float fbm(vec2 p) {
    float a = 0.5, s = 0.0;
    for (int i = 0; i < 4; i++) { s += a * vn(p); p *= 2.03; a *= 0.5; }
    return s;
}

void main() {
    vec4 nearP = uInvViewProj * vec4(vClipPos, -1.0, 1.0);
    vec4 farP = uInvViewProj * vec4(vClipPos, 1.0, 1.0);
    vec3 dir = normalize(farP.xyz / farP.w - nearP.xyz / nearP.w);

    float t = clamp(dir.y, 0.0, 1.0);
    vec3 col = mix(uHorizon, uZenith, pow(t, 0.5));
    col = mix(col, uHorizon * 0.7, smoothstep(0.0, -0.2, dir.y));

    // Overcast: slow cloud banks that thin toward the zenith.
    vec2 cp = dir.xz / (dir.y + 0.35) * 1.4 + vec2(uTime * 0.01, 0.0);
    float cl = fbm(cp * 1.6);
    float cover = smoothstep(0.35, 0.8, cl) * uCloud * smoothstep(-0.05, 0.25, dir.y);
    vec3 cloudCol = mix(uHorizon * 1.1, uZenith * 1.3, 0.4) + uBodyColor * 0.12;
    col = mix(col, cloudCol, cover * 0.75);

    // Stars.
    vec3 sp = floor(dir * 190.0);
    float s = hash(sp);
    float star = step(0.9965, s) * (0.55 + 0.45 * sin(uTime * 1.3 + s * 60.0));
    col += vec3(0.75, 0.82, 1.0) * star * smoothstep(0.02, 0.3, dir.y) * uNight * (1.0 - cover);

    // Sun or moon: a disc and a halo that clouds soften.
    vec3 md = normalize(uBodyDir);
    float ang = acos(clamp(dot(dir, md), -1.0, 1.0));
    float disc = 1.0 - smoothstep(uBodyRadius * 0.97, uBodyRadius, ang);
    float halo = exp(-pow(max(ang - uBodyRadius, 0.0) / (uBodyRadius * 2.2), 1.1) * 2.0);
    col += uBodyColor * halo * 0.35 * (1.0 - disc);
    col = mix(col, uBodyColor * (1.0 - 0.5 * cover), disc * (1.0 - cover * 0.6));

    // Aurora: a few slow ribbons over the north.
    if (uAurora > 0.0 && dir.y > 0.05) {
        vec2 ap = dir.xz / (dir.y + 0.2);
        float band = 0.0;
        for (int i = 0; i < 3; i++) {
            float fi = float(i);
            float y = ap.y * 0.9 + fi * 1.7 + sin(ap.x * 0.8 + uTime * 0.08 + fi) * 0.9;
            band += exp(-abs(sin(y * 1.2 + uTime * 0.05)) * 5.0) * (0.5 + 0.5 * vn(vec2(ap.x * 1.5 + uTime * 0.07, fi * 3.0)));
        }
        vec3 ac = mix(vec3(0.12, 0.85, 0.5), vec3(0.45, 0.25, 0.85), clamp(dir.y * 1.2, 0.0, 1.0));
        col += ac * band * 0.22 * uAurora * smoothstep(0.05, 0.4, dir.y) * (1.0 - cover * 0.8);
    }
    FragColor = vec4(col, 1.0);
}
