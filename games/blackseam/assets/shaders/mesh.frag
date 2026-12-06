#version 330 core
in vec3 vWorld;
in vec3 vNormal;
in vec3 vBase;
in vec2 vUV;
in float vDist;
out vec4 FragColor;

uniform sampler2D uLightMap;   // r light, g explored, b lumen tint
uniform vec4 uMapRect;         // x0, z0, 1/sizeX, 1/sizeZ (world)
uniform vec4 uColor;
uniform float uEmissive;       // self-lit amount (flames, glass), only where explored
uniform float uUnlit;          // 1: drawn even in the unknown (eyes), 2: ignore the map entirely (ui meshes)
uniform float uTime;
uniform float uDim;            // how hard the Dim presses right now
uniform float uWater;          // 1: water shimmer
uniform vec3 uSky;             // moon-ish ambient

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    vec3 N = normalize(vNormal);
    vec2 uv = (vWorld.xz - uMapRect.xy) * uMapRect.zw;
    vec4 lm = texture(uLightMap, uv);
    float light = lm.r;
    float explored = lm.g;
    float tint = lm.b;
    if (uUnlit > 1.5) { light = 1.0; explored = 1.0; tint = 0.0; }

    // Flicker: each place breathes a little differently.
    float flick = 0.94 + 0.06 * sin(uTime * 7.0 + vWorld.x * 1.7 + vWorld.z * 2.3) * (0.6 + 0.4 * sin(uTime * 2.1 + vWorld.x));
    vec3 warm = mix(vec3(1.0, 0.70, 0.40), vec3(0.72, 0.90, 1.10), tint);
    float ndl = clamp(dot(N, normalize(vec3(0.22, 0.88, 0.34))) * 0.55 + 0.55, 0.25, 1.1);
    // Faces facing away from the middle of a light read darker: cheap rim shading.
    vec3 base = vBase;
    if (uWater > 0.5) {
        float w = vnoise(vWorld.xz * 0.9 + vec2(uTime * 0.25, -uTime * 0.18));
        base *= 0.8 + 0.5 * w;
    } else {
        base *= 0.93 + 0.14 * hash(floor(vWorld.xz * 2.5));
    }
    vec3 lit = base * warm * (light * 1.32 * flick) * ndl;
    // What was seen and has gone dark: a cold, remembered shape.
    vec3 memory = base * vec3(0.045, 0.062, 0.105) * explored * (0.75 + 0.25 * ndl) + uSky * base * explored * 0.5;
    vec3 col = lit + memory;
    // Self-lit things glow where they are known: whole meshes (uEmissive) or bright vertex colours.
    float em = smoothstep(1.35, 1.9, max(vBase.r, max(vBase.g, vBase.b)));
    col += vBase * (uEmissive + 0.6 * em) * mix(0.0, 1.0, max(explored, step(1.5, uUnlit)));
    // The Dim: ink crawls over the poorly lit ground.
    float ink = uDim * (1.0 - smoothstep(0.08, 0.72, light)) * (0.45 + 0.55 * vnoise(vWorld.xz * 0.55 + vec2(uTime * 0.12, uTime * 0.08)));
    col *= 1.0 - 0.75 * clamp(ink, 0.0, 1.0);
    col += vec3(0.03, 0.0, 0.06) * ink * explored;
    // The unknown is black. Eyes (unlit = 1) show through it.
    if (uUnlit > 0.5 && uUnlit < 1.5) {
        col = base * 1.4;
    } else if (explored < 0.02 && uEmissive <= 0.0) {
        col *= 0.0;
    }
    // Distance haze: cool, thin.
    col = mix(col, vec3(0.012, 0.016, 0.03), clamp((vDist - 90.0) / 220.0, 0.0, 0.6));
    FragColor = vec4(col, uColor.a);
}
