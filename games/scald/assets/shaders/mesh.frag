#version 330 core
// Surfaces: tile grid + grime from world position, per-fragment point lights,
// dark red fog. Neon props are emissive and keep their hue through the post.
in vec3 vWorld;
in vec3 vNormal;
in vec3 vObj;
in vec3 vCol;
in float vDist;
out vec4 FragColor;
uniform vec4 uColor;
uniform float uEmissive;
uniform float uSurface;      // 0 flat, 1 tiled, 2 flesh, 3 wet metal
uniform float uTime;
uniform vec3 uAmbient;
uniform vec4 uLightPos[12];
uniform vec3 uLightCol[12];
uniform float uLightRoom[12];
uniform int uLightCount;
uniform vec3 uFogColor;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uVc;           // 1 = multiply by the model's vertex colour
uniform float uGore;         // 0..1 stain amount on tiles

float roomId(vec3 p) {
    if (p.z < -6.0 && abs(p.x) <= 6.0) return 3.0;
    if (p.x < -6.0) return 1.0;
    if (p.x > 6.0) return 2.0;
    return 0.0;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    vec3 n = normalize(vNormal);
    vec3 base = uColor.rgb * mix(vec3(1.0), vCol, uVc);
    if (uSurface > 0.5 && uSurface < 1.5) {
        // Two axis planes picked by the normal; 0.5m tiles with dark grout.
        vec2 p = abs(n.y) > 0.5 ? vWorld.xz : (abs(n.x) > 0.5 ? vWorld.zy : vWorld.xy);
        vec2 t = p / 0.5;
        vec2 f = fract(t);
        float grout = step(f.x, 0.06) + step(f.y, 0.06);
        float tileId = hash(floor(t));
        base *= 0.78 + 0.28 * tileId;
        float grime = noise(p * 2.2) * 0.6 + noise(p * 7.0) * 0.4;
        base *= 1.0 - 0.45 * smoothstep(0.35, 0.9, grime);
        float stain = smoothstep(0.55 - 0.3 * uGore, 0.85, noise(p * 0.9 + 3.0)) * (0.35 + 0.65 * uGore);
        base = mix(base, vec3(0.32, 0.02, 0.03), stain);
        base = mix(base, base * 0.12, clamp(grout, 0.0, 1.0));
    } else if (uSurface > 1.5 && uSurface < 2.5) {
        // Flesh: waxy, veined, slightly translucent.
        float v = noise(vObj.xy * 9.0 + vObj.z * 5.0);
        base *= 0.85 + 0.3 * v;
        base = mix(base, vec3(0.5, 0.02, 0.04), smoothstep(0.62, 0.8, v) * 0.7);
    } else if (uSurface > 2.5) {
        float s = noise(vec2(vWorld.y * 14.0, atan(vWorld.z, vWorld.x) * 3.0));
        base *= 0.6 + 0.5 * s;
    }
    vec3 lit = uAmbient;
    float rid = roomId(vWorld);
    for (int i = 0; i < uLightCount; i++) {
        if (uLightRoom[i] >= 0.0 && uLightRoom[i] != rid) continue;
        vec3 d = uLightPos[i].xyz - vWorld;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.8 + 0.2;
        lit += uLightCol[i] * att * ndl;
    }
    vec3 col = base * lit + uColor.rgb * uEmissive;
    if (uSurface > 2.5) {
        vec3 v = normalize(vWorld - vec3(0.0));
        col += vec3(0.5, 0.05, 0.05) * pow(1.0 - abs(n.y), 3.0) * 0.25;
    }
    float fog = clamp((vDist - uFogStart) / (uFogEnd - uFogStart), 0.0, 1.0);
    col = mix(col, uFogColor, fog * (1.0 - clamp(uEmissive, 0.0, 1.0) * 0.6));
    FragColor = vec4(col, uColor.a);
}
