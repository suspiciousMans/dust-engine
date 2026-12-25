#version 330 core
// Dreamscape mesh shader: PS2-style per-vertex light, vertex snapping,
// affine UVs, linear fog, breathing walls and the rise-out-of-the-puddle
// entrance of every dream.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec4 uColor;
uniform vec3 uSun;             // direction toward the light
uniform vec3 uSunColor;
uniform vec3 uAmbient;
uniform vec4 uLightPos[12];    // xyz, radius
uniform vec3 uLightCol[12];
uniform int uLightCount;
uniform vec2 uSnap;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uFogCap;
uniform float uBreathe;        // wall breathing amount
uniform float uRise;           // 0..1: how much of the dream has risen
uniform float uTime;
uniform float uPulse;          // beat pulse 0..1
uniform float uEmissive;
uniform int uStyle;            // mood look: 0 dream, 1 psx, 2 toon, 3 noir, 4 lightmapped, 5 pixel
uniform float uStyleK;         // how strongly it shows (the lore act clears it)
uniform float uClay;           // 0..1: this is modelling clay (shaded in the fragment shader)
uniform float uClayMove;       // 0..1: and it moves like it: lumps, boil, squash and stretch

out vec3 vLit;
out vec3 vNormal;
noperspective out vec2 vUV;
out float vFog;
out vec3 vWorld;
noperspective out vec3 vWorldA; // psx: texture coordinates that swim
out vec3 vLocal;
out vec3 vPts;                 // the point lights alone, for the clay shading               // model-space position, so clay dents stick to the thing

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float hash3v(vec3 p) { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
float vnoise(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = mix(mix(hash3v(i), hash3v(i + vec3(1, 0, 0)), f.x), mix(hash3v(i + vec3(0, 1, 0)), hash3v(i + vec3(1, 1, 0)), f.x), f.y);
    float b = mix(mix(hash3v(i + vec3(0, 0, 1)), hash3v(i + vec3(1, 0, 1)), f.x), mix(hash3v(i + vec3(0, 1, 1)), hash3v(i + vec3(1, 1, 1)), f.x), f.y);
    return mix(a, b, f.z);
}

void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    vec3 n = normalize(mat3(uModel) * aNormal);
    if (uBreathe > 0.0) {
        world.xyz += n * sin(world.x * 0.55 + world.z * 0.4 + uTime * 1.4) * uBreathe * 0.22;
    }
    if (uClayMove > 0.0) {
        // Claymation. Time moves on twos (eight poses a second), each pose the hand has
        // nudged the clay a little (the "boil"), the surface is lumpy where it was pressed,
        // and the whole thing squashes and stretches about its own origin.
        float tq = floor(uTime * 12.0) / 12.0;
        float lump = vnoise(aPos * 2.3) - 0.5;
        float boil = hash3v(floor(aPos * 9.0) + tq * 13.0) - 0.5;
        // Pushed out from the part's centre, not along the normal, so hard edges never split.
        vec3 rad = mat3(uModel) * (aPos / max(length(aPos), 1e-4));
        world.xyz += rad * uClayMove * (lump * 0.07 + boil * 0.012);
        // Hand-rolled, not machined: shading bends toward the part's centre so every edge
        // reads as a soft rounded shoulder rather than a crease.
        n = normalize(mix(n, normalize(rad), 0.5 * uClayMove));
        vec3 o = uModel[3].xyz;
        vec3 d = world.xyz - o;
        float s = 0.05 * uClayMove * sin(tq * 5.0 + o.x * 1.7 + o.z * 1.3);
        d.y *= 1.0 + s;
        d.xz *= 1.0 - s * 0.5;
        world.xyz = o + d;
    }
    if (uRise < 1.0) {
        world.y -= (1.0 - uRise) * (2.0 + hash(floor(world.xz * 0.5)) * 7.0);
    }
    vec4 view = uView * world;
    vec4 clip = uProj * view;
    // Clay is photographed, not rasterised on a PS2: it keeps its shape.
    if (uSnap.x > 0.0 && uClay <= 0.0) {
        vec2 ndc = clip.xy / clip.w;
        ndc = floor(ndc * uSnap * 0.5 + 0.5) / (uSnap * 0.5);
        clip.xy = ndc * clip.w;
    }
    gl_Position = clip;

    vec3 L = normalize(uSun);
    float sun = max(dot(n, L), 0.0);
    if (uStyle == 4) {
        // Half-Lambert: shadows never go black, like baked light.
        float h = dot(n, L) * 0.5 + 0.5;
        sun = mix(sun, h * h, uStyleK);
    }
    vec3 lit = uAmbient + uSunColor * sun;
    vec3 pts = vec3(0.0);
    for (int i = 0; i < uLightCount; i++) {
        vec3 d = uLightPos[i].xyz - world.xyz;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.7 + 0.3;
        lit += uLightCol[i] * att * ndl;
        pts += uLightCol[i] * att * ndl;
    }
    if (uStyle == 4) {
        // A Gouraud Blinn highlight from the sun, plus a lifted ambient.
        vec3 cam = -transpose(mat3(uView)) * uView[3].xyz;
        vec3 hv = normalize(L + normalize(cam - world.xyz));
        float spec = pow(max(dot(n, hv), 0.0), 24.0);
        // Kept faint: on a big flat floor a Gouraud highlight smears into a white band.
        lit = mix(lit, lit * 1.1 + 0.04 + uSunColor * spec * 0.16, uStyleK);
    }
    vLit = lit * (1.0 + uPulse * 0.25);
    vNormal = n;
    vUV = aUV;
    vWorld = world.xyz;
    vWorldA = world.xyz;
    vLocal = aPos;
    vPts = pts;
    float dist = length(view.xyz);
    vFog = min(clamp((dist - uFogStart) / max(uFogEnd - uFogStart, 0.01), 0.0, 1.0), uFogCap);
}
