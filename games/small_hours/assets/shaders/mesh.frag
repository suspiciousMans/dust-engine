#version 330 core
// Per-pixel point lights, procedural materials, a touch of gloss, fog.
in vec3 vWorld;
in vec3 vN;
in vec3 vCol;
in vec2 vMeta;
in float vDist;
out vec4 FragColor;

uniform vec4 uColor;
uniform float uEmissive;
uniform float uVc;
uniform vec3 uEye;
uniform vec3 uAmbient;
uniform vec3 uMoonDir;
uniform vec3 uMoonColor;
uniform vec4 uLightPos[12];
uniform vec3 uLightCol[12];
uniform int uLightCount;
uniform vec3 uFogColor;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uTime;
uniform float uWaterY;     // lake level (world y), water material only
uniform vec4 uBuilding;    // x0, x1, z0, z1 of the diner footprint (moonlight stays out of it)
uniform float uDim;        // 1 = normal, <1 = lights sag (brownout)

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

void main() {
    int mat = int(vMeta.y + 0.5);
    float emis = vMeta.x;
    vec3 base = uColor.rgb * mix(vec3(1.0), vCol, uVc);
    vec3 n = normalize(vN);
    float gloss = 0.0;     // specular strength
    float shin = 24.0;
    vec2 xz = vWorld.xz;

    if (mat == 1) {            // checker linoleum
        vec2 c = floor(xz / 0.6);
        float chk = mod(c.x + c.y, 2.0);
        base *= mix(0.22, 1.0, chk);
        float seam = step(0.97, max(fract(xz.x / 0.6), fract(xz.y / 0.6))) + step(fract(xz.x / 0.6), 0.025) + step(fract(xz.y / 0.6), 0.025);
        base *= 1.0 - 0.45 * clamp(seam, 0.0, 1.0);
        base *= 0.92 + 0.12 * noise(xz * 7.0);
        gloss = 0.55; shin = 40.0;
    } else if (mat == 2) {     // subway tile
        vec2 t = vec2(vWorld.x + vWorld.z, vWorld.y) / vec2(0.3, 0.15);
        t.x += step(1.0, mod(floor(t.y), 2.0)) * 0.5;
        vec2 f = fract(t);
        float grout = step(f.x, 0.06) + step(f.y, 0.1);
        base *= 1.0 - 0.35 * clamp(grout, 0.0, 1.0);
        gloss = 0.3; shin = 30.0;
    } else if (mat == 3) {     // wood grain
        float g = noise(vec2(vWorld.x * 3.0 + vWorld.z * 3.0, vWorld.y * 40.0 + floor(vWorld.x * 2.0) * 7.0));
        base *= 0.78 + 0.3 * g;
        gloss = 0.12; shin = 12.0;
    } else if (mat == 4) {     // chrome / steel
        base *= 0.9 + 0.2 * noise(xz * 20.0 + vWorld.y * 11.0);
        gloss = 1.1; shin = 60.0;
    } else if (mat == 5) {     // vinyl upholstery
        base *= 0.9 + 0.1 * noise(xz * 9.0 + vWorld.y * 9.0);
        gloss = 0.5; shin = 18.0;
    } else if (mat == 6) {     // asphalt
        base *= 0.65 + 0.5 * noise(xz * 4.0) * noise(xz * 13.0 + 3.0);
        gloss = 0.18; shin = 8.0;
    } else if (mat == 7) {     // water
        float w = noise(xz * 0.8 + vec2(uTime * 0.15, 0.0)) * 0.5 + noise(xz * 2.3 - vec2(0.0, uTime * 0.25)) * 0.5;
        base = mix(vec3(0.02, 0.05, 0.08), vec3(0.08, 0.15, 0.2), w);
        n = normalize(n + vec3((w - 0.5) * 0.35, 0.0, (noise(xz * 1.7 + 9.0) - 0.5) * 0.3));
        gloss = 1.4; shin = 90.0;
    } else if (mat == 8) {     // concrete / plaster
        base *= 0.85 + 0.25 * noise(xz * 2.0 + vWorld.y * 3.0) + 0.1 * noise(xz * 11.0 + vWorld.y * 7.0);
    } else if (mat == 9) {     // grass / gravel
        base *= 0.7 + 0.5 * noise(xz * 3.0);
    } else if (mat == 10) {    // linoleum tile in the back rooms
        vec2 c = floor(xz / 0.45);
        base *= 0.78 + 0.25 * hash(c);
        gloss = 0.2; shin = 14.0;
    } else if (mat == 11) {    // cloth / rug
        base *= 0.85 + 0.2 * noise(xz * 14.0 + vWorld.y * 14.0);
    } else if (mat == 12) {    // painted, faintly dirty
        base *= 0.88 + 0.16 * noise(vec2(vWorld.x + vWorld.z, vWorld.y) * 1.7) + 0.05 * hash(floor(vWorld.xz * 40.0) + floor(vWorld.y * 40.0));
    }

    // Light: ambient (a little brighter facing up), moon outside, points everywhere.
    vec3 lit = uAmbient * (0.75 + 0.25 * n.y);
    bool inside = vWorld.x > uBuilding.x && vWorld.x < uBuilding.y && vWorld.z > uBuilding.z && vWorld.z < uBuilding.w && vWorld.y < 3.3;
    float moon = max(dot(n, normalize(uMoonDir)), 0.0) * (inside ? 0.12 : 1.0);
    lit += uMoonColor * moon;
    vec3 V = normalize(uEye - vWorld);
    vec3 spec = vec3(0.0);
    for (int i = 0; i < uLightCount; i++) {
        vec3 d = uLightPos[i].xyz - vWorld;
        float dist = length(d);
        vec3 L = d / max(dist, 0.001);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, L), 0.0) * 0.8 + 0.2;
        vec3 c = uLightCol[i] * uDim;
        lit += c * att * ndl;
        if (gloss > 0.0) {
            vec3 H = normalize(L + V);
            spec += c * att * pow(max(dot(n, H), 0.0), shin) * gloss;
        }
    }
    vec3 col = base * lit + spec + base * emis * 1.15;
    if (mat == 7) {
        // Fresnel-ish sheen toward the horizon.
        float fr = pow(1.0 - max(dot(n, V), 0.0), 3.0);
        col += vec3(0.05, 0.1, 0.16) * fr;
    }
    float fog = clamp((vDist - uFogStart) / max(uFogEnd - uFogStart, 0.01), 0.0, 1.0);
    col = mix(col, uFogColor, fog);
    FragColor = vec4(col, uColor.a);
}
