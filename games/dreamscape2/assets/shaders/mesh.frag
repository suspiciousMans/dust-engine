#version 330 core
in vec3 vLit;
in vec3 vNormal;
noperspective in vec2 vUV;
in float vFog;
in vec3 vWorld;
noperspective in vec3 vWorldA;
out vec4 FragColor;

uniform vec4 uColor;
uniform vec3 uAccent;
uniform vec3 uFogColor;
uniform float uEmissive;
uniform float uTime;
uniform int uPattern;      // 0 = none; the texture of this dream's surfaces
uniform float uPatternAmt; // 0 = flat colour (props, foes), 1 = full pattern
uniform float uGlow;       // theme glow 0..1
uniform vec3 uPal[5];       // this dream's colours
uniform int uPalN;
uniform float uBands;      // how many times the gradient wraps across the field
uniform vec2 uNK;          // integer tile count, ring tightness
uniform vec3 uWv[4];       // four random waves: fx, fy, phase
uniform vec4 uSpot;        // sight pool: x, z, radius, strength
uniform int uStyle;        // mood look: 0 dream, 1 psx, 2 toon, 3 noir, 4 lightmapped, 5 pixel
uniform float uStyleK;     // strength 0..1
uniform float uClay;       // 0..1: modelling clay
uniform vec3 uSun;         // direction toward the light
uniform vec3 uSunColor;
uniform vec3 uAmbient;
uniform mat4 uView;
uniform mat4 uModel;
in vec3 vLocal;
in vec3 vPts;
uniform vec3 uWarp;        // per-dream texture warp: amount, frequency, phase

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

const float TAU = 6.2831853;
float wv(int k, vec2 q) { return sin(uWv[k].x * q.x + uWv[k].y * q.y + uWv[k].z); }
float plasma(vec2 q) { return (wv(0, q) + wv(1, q) + wv(2, q) + wv(3, q)) / 8.0 + 0.5; }
float tri(float x) { return 1.0 - abs(2.0 * fract(x) - 1.0); }
vec3 grad(float t) {
    float x = fract(t) * float(uPalN);
    int i = int(floor(x)) % uPalN;
    int j = (i + 1) % uPalN;
    float f = x - floor(x);
    f = f * f * (3.0 - 2.0 * f);
    return mix(uPal[i], uPal[j], f);
}
// One scalar per surface point; the gradient turns it into colour.
float field(vec2 q, int id) {
    float n = uNK.x, k = uNK.y;
    if (id == 1) { float c = sin(TAU * n * q.x) * sin(TAU * n * q.y); return sign(c) * sqrt(abs(c)) * 0.5 + 0.5; }
    if (id == 2) { return sin(TAU * (n * q.x + 0.2 * wv(0, q))) * 0.5 + 0.5; }
    if (id == 3) { float l = cos(TAU * n * q.x) + cos(TAU * n * q.y) + cos(TAU * n * (q.x + q.y)); return floor((l / 3.0 + 0.5) * 4.0) / 4.0 + 0.1; }
    if (id == 4) { return abs(sin(TAU * n * (q.x + q.y) * 0.5)) * 0.5 + abs(sin(TAU * n * (q.x - q.y) * 0.5)) * 0.5; }
    if (id == 5) { return plasma(q); }
    if (id == 6) { return sin(TAU * (n * q.y + 0.2 * wv(1, q))) * 0.5 + 0.5; }
    if (id == 7) { float a = sin(TAU * q.x), b = sin(TAU * q.y); return fract(atan(b, a) / TAU * 2.0 + length(vec2(a, b)) * 0.7); }
    if (id == 8) { float a = wv(0, q) + wv(1, q), b = wv(2, q) + wv(3, q); return 0.05 + 0.9 * max(pow(1.0 - min(abs(a), 1.0), 6.0), pow(1.0 - min(abs(b), 1.0), 8.0)); }
    if (id == 9) { float r = cos(TAU * q.x) + cos(TAU * q.y) + wv(0, q) * 0.3; return sin(k * r) * 0.5 + 0.5; }
    if (id == 10) {
        vec2 l = fract(q * min(n, 3.0)) * 2.0 - 1.0; float r = length(l); float a = atan(l.y, l.x) / TAU + 0.5;
        float w = sin(r * 7.0 - tri(a * 8.0) * 2.0 + uWv[0].z); return (w * 0.5 + 0.5) * max(1.0 - r * 0.4, 0.0) + 0.1;
    }
    if (id == 11) { return floor(plasma(q) * 5.0) / 5.0; }
    if (id == 12) { float p = plasma(q); return p * p; }
    if (id == 13) { float a = sin(TAU * q.x), b = sin(TAU * q.y); return fract(atan(b, a) / TAU * 3.0 + length(vec2(a, b)) + 0.2 * wv(0, q)); }
    if (id == 14) {
        vec2 c = floor(q * n); vec2 l = fract(q * n) * 2.0 - 1.0;
        float lid = max(1.0 - l.x * l.x, 0.0) * 0.45;
        if (l.y * l.y >= lid) return 0.0;
        vec2 look = vec2(0.3, 0.2) * sin(c * 2.7 + uWv[1].z);
        float d = length(vec2(l.x - look.x, (l.y - look.y) * 1.2));
        return d < 0.16 ? 0.75 : (d < 0.38 ? 0.5 : 0.25);
    }
    if (id == 15) { float a = tri(2.0 * q.x), b = tri(2.0 * q.y); vec2 p = a > b ? vec2(a, b) : vec2(b, a); return plasma(p * 0.5 * TAU / TAU); }
    if (id == 16) {
        vec2 l = fract(q * n) * 2.0 - 1.0; float r = length(l); float a = atan(l.y, l.x);
        float thread = pow(abs(cos(a * 4.0)), 40.0); float ring = pow(abs(sin(r * 9.0)), 12.0);
        return 0.2 + 0.7 * max(thread, ring) * max(1.0 - r * 0.3, 0.0);
    }
    if (id == 17) {
        float d = sqrt(pow(sin(0.5 * TAU * q.x * 0.5), 2.0) + pow(sin(0.5 * TAU * q.y * 0.5), 2.0));
        float depth = 0.35 / (1.45 - d + 0.1); return fract(depth * k);
    }
    if (id == 18) {
        vec2 l = fract(q * n) * 2.0 - 1.0;
        float e1 = length(l - vec2(-0.35, -0.25)) < 0.14 ? 1.0 : 0.0, e2 = length(l - vec2(0.35, -0.25)) < 0.14 ? 1.0 : 0.0;
        float mouth = (abs(l.y - 0.35 - 0.25 * l.x * l.x) < 0.07 && abs(l.x) < 0.45) ? 1.0 : 0.0;
        float head = (l.x * l.x + l.y * l.y * 0.8 < 0.75) ? 1.0 : 0.0;
        return (e1 + e2 + mouth > 0.0) ? 0.8 : (head > 0.0 ? 0.45 : 0.1);
    }
    if (id == 19) {
        vec2 g = q * n * 1.5; vec2 i = floor(g); vec2 fp = fract(g); float d1 = 9.0;
        for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
            vec2 o = vec2(x, y); vec2 pt = vec2(hash(i + o), hash(i + o + 7.3)); d1 = min(d1, length(o + pt - fp));
        }
        return d1;
    }
    float v = sin(TAU * (q.x + 0.5 * sin(TAU * q.y + uWv[0].z))) + sin(TAU * (q.y + 0.5 * sin(TAU * q.x + uWv[1].z)));
    return v * 0.25 + 0.5;
}

float lum3(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }

float hash3(vec3 p) { return fract(sin(dot(p, vec3(127.1, 311.7, 74.7))) * 43758.5453); }
// Thumbprints: the nearest of a few random dimples in each cell, soft and round.
float dents(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    float d = 1.0;
    for (int z = -1; z <= 1; z++) for (int y = -1; y <= 1; y++) for (int x = -1; x <= 1; x++) {
        vec3 c = vec3(x, y, z);
        vec3 r = c + vec3(hash3(i + c), hash3(i + c + 7.1), hash3(i + c + 3.7)) - f;
        d = min(d, dot(r, r));
    }
    return smoothstep(0.0, 0.55, d);
}
// Fine smudges and the odd tool line on top.
float smudge(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    float a = mix(mix(hash3(i), hash3(i + vec3(1, 0, 0)), f.x), mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x), f.y);
    float b = mix(mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x), mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x), f.y);
    return mix(a, b, f.z);
}

// ---- The engraving. Shadows are not darkened but cut: parallel lines that thicken as the
// light falls away, a second set across them in the deepest shade, the way a burin shades a
// plate. Lines are laid in screen space (so they stay crisp at any distance) and bent a little
// by the world so they wander like a hand cut them.
float hatch(vec2 p, float ang, float spacing, float k) {
    float c = cos(ang), s = sin(ang);
    float y = (p.x * s + p.y * c) / spacing;
    float d = abs(fract(y) - 0.5) * 2.0;       // 0 on a line, 1 between
    float w = k * 0.7;                        // line width grows with shade
    float aa = 2.0 / spacing;
    return (1.0 - smoothstep(w - aa, w + aa, d)) * smoothstep(0.02, 0.12, k);
}

void main() {
    vec3 base = uColor.rgb;
    vec3 wp = vWorld;
    // psx: the texture swims (affine) and is made of fat texels.
    if (uStyle == 1) { wp = mix(vWorld, vWorldA, uStyleK); }
    float texels = (uStyle == 1 || uStyle == 5) ? mix(64.0, uStyle == 5 ? 6.0 : 15.0, uStyleK) : 0.0;
    vec3 emis = vec3(0.0);
    if (uPattern > 0 && uPatternAmt > 0.0) {
        // Floors read from above, walls from the side. One tile is four metres.
        vec2 q = abs(vNormal.y) > 0.5 ? wp.xz * 0.25 : (abs(vNormal.x) > 0.5 ? wp.zy * 0.25 : wp.xy * 0.25);
        if (texels > 0.0) { q = floor(q * texels) / texels; }
        if (uWarp.x > 0.0) {
            q += uWarp.x * 0.5 * vec2(sin(q.y * uWarp.y * 3.0 + uWarp.z + uTime * 0.2), cos(q.x * uWarp.y * 2.7 + uWarp.z * 1.3 + uTime * 0.17));
        }
        float v = field(q, uPattern);
        if (uStyle == 2 || uStyle == 5) { v = mix(v, floor(v * 3.0 + 0.5) / 3.0, uStyleK); }
        vec3 pc = grad(v * uBands + uTime * 0.02);
        // Clay ground is plasticine first: the dream's pattern only tints it.
        base = mix(base, pc, 0.85 * uPatternAmt * (1.0 - 0.7 * uClay));
    }
    float n = hash(floor(vUV * 5.0) + floor(vWorld.xy + vWorld.zz));
    base *= 0.93 + 0.14 * n;
    vec3 lit = vLit;
    vec3 glow = base * uEmissive;
    if (uClay > 0.0) {
        // Plasticine as it is shot on a stop-motion set (see docs/CLAYMATION.md):
        //  - the surface is layered: broad lumps where a hand squeezed it, thumbprints, wavy
        //    fingerprint ridges inside them, and fine grit; all in the normal, faintly in colour;
        //  - it is matte, with a wide, very low sheen and no reflection;
        //  - light soaks in, so shadows are lifted and warm (faked subsurface);
        //  - crevices are dull and a little dirty;
        //  - it is lit like a set: a soft key, a fill from the camera side, a cool back light.
        // Twelve poses a second, and between each the animator has touched it: the marks
        // creep a little (the boil) and the light shifts a hair.
        float step = floor(uTime * 12.0);
        vec3 jog = (vec3(hash3(vec3(step, 1.0, 2.0)), hash3(vec3(step, 5.0, 3.0)), hash3(vec3(step, 9.0, 7.0))) - 0.5) * 0.06;
        vec3 lp = vLocal + jog;
        float lumps = smudge(lp * 0.9);
        float dent = dents(lp * 1.2);
        // Fingerprint ridges: fine waves curling round each thumbprint, strongest in its hollow.
        float whorl = sin(length(fract(lp * 1.2) - 0.5) * 70.0 + smudge(lp * 5.0) * 5.0) * 0.5 + 0.5;
        float print = whorl * (1.0 - dent) * 0.5;
        float grit = hash3(floor(vLocal * 90.0)) * 0.5 + smudge(vLocal * 40.0) * 0.5;
        float h = lumps * 0.9 + dent * 0.7 + print * 0.05 + grit * 0.025;
        vec3 n0 = normalize(vNormal);
        vec3 dpx = dFdx(vWorld), dpy = dFdy(vWorld);
        float hx = dFdx(h), hy = dFdy(h);
        vec3 r1 = cross(dpy, n0), r2 = cross(n0, dpx);
        float det = dot(dpx, r1);
        vec3 g = sign(det) * (hx * r1 + hy * r2);
        vec3 n = normalize(abs(det) * n0 - 0.05 * uClay * g);
        vec3 L = normalize(uSun);
        vec3 cam = -transpose(mat3(uView)) * uView[3].xyz;
        vec3 V = normalize(cam - vWorld);
        float ndl = dot(n, L);
        float ndv = max(dot(n, V), 0.0);
        // Key: a big soft source, so the falloff is long and the shadow side never goes black.
        float wrap = clamp((ndl + 0.5) / 1.5, 0.0, 1.0);
        float key = wrap * wrap;
        // Fill from beside the camera, and a cool back light that outlines the form.
        float fill = ndv * 0.32;
        vec3 back = vec3(0.8, 0.88, 1.08) * pow(1.0 - ndv, 2.5) * 0.4 * smoothstep(-0.3, 0.4, n.y);
        float up = n.y * 0.5 + 0.5;
        vec3 amb = mix(uAmbient * 0.6 * vec3(1.08, 0.96, 0.86), uAmbient * 1.15 * vec3(0.96, 1.0, 1.06), up);
        // Crevices: hollows of thumbprints and tucked-under faces are dull and dirty.
        float cavity = smoothstep(0.15, 0.75, dent) * mix(0.75, 1.0, smoothstep(0.0, 0.55, up));
        float ao = mix(0.6, 1.0, cavity);
        // Wide, very low sheen: the clay is matte.
        vec3 H = normalize(L + V);
        float sheen = pow(max(dot(n, H), 0.0), 6.0) * 0.06 * smoothstep(0.0, 0.25, ndl);
        // The clay's own colour, a little richer than paint, lighter on the bumps.
        vec3 grey = vec3(lum3(base));
        vec3 clay = clamp(grey + (base - grey) * 1.18, 0.0, 1.0) * (0.92 + 0.12 * lumps);
        vec3 dirty = mix(clay, grey * vec3(0.95, 0.9, 0.86), 0.25) * 0.82;
        clay = mix(dirty, clay, cavity);
        // Faked subsurface: shadows lifted with the clay's own colour, warmest at the terminator.
        float term = smoothstep(0.0, 0.45, wrap) * (1.0 - smoothstep(0.45, 0.95, wrap));
        vec3 deep = clamp(clay * clay * vec3(1.3, 0.85, 0.72) * 1.6, 0.0, 1.0);
        vec3 lightc = amb * ao + uSunColor * (key + fill) * mix(0.85, 1.0, ao) + vPts + back * uAmbient * 2.0;
        vec3 photo = clay * lightc + clay * 0.12 * (uAmbient + uSunColor) + deep * uSunColor * term * 0.32 + uSunColor * sheen;
        photo *= 1.0 + 0.04 * (hash3(uModel[3].xyz * 0.37 + step) - 0.5);
        base = mix(base, clay, uClay);
        lit = mix(lit, photo / max(clay, vec3(0.02)), uClay);
    }
    if (uStyle == 2 || uStyle == 5) {
        // Cel bands: the light steps instead of sliding; colours flatten to a few shades.
        float lum = max(lum3(vLit), 0.001);
        float steps = uStyle == 5 ? 2.0 : 3.0;
        float b = ceil(clamp(lum, 0.0, 1.0) * steps - 0.15) / steps;
        lit = mix(vLit, vLit * (max(b, 0.34) / lum), uStyleK);
        base = mix(base, floor(base * 5.0 + 0.5) / 5.0, uStyleK * 0.6);
    } else if (uStyle == 3) {
        // Noir: no colour but red, shadows that are shadows.
        float lum = max(lum3(vLit), 0.001);
        // Lit side tops out under white: pale nightmare floors and walls burned out at 1.25.
        float hard = mix(0.12, 0.92, smoothstep(0.30, 0.46, lum));
        lit = mix(vLit, vLit * (hard / lum), uStyleK);
        base = mix(base, vec3(lum3(base)), uStyleK);
        glow = mix(glow, vec3(1.0, 0.06, 0.08) * (lum3(glow) * 1.6 + uEmissive * 0.3), uStyleK);
    }
    vec3 col = base * lit + glow + emis;
    // The print: every look but the hard pixel ones is cut like an engraving.
    float own = (uStyle == 0 || uStyle == 4) ? 1.0 : (uStyle == 3 ? 0.8 : (uStyle == 2 ? 0.45 : 0.0));
    float cut = mix(1.0, own, uStyleK) * (1.0 - 0.8 * uClay); // clay is shot, not engraved
    if (cut > 0.0) {
        // The ink is the night of this dream: a deep blue-black, leaning toward its fog.
        vec3 inkc = mix(vec3(0.05, 0.045, 0.08), uFogColor * 0.32, 0.3);
        float L = lum3(lit);
        float shade = (1.0 - smoothstep(0.06, 0.55, L)) * (1.0 - clamp(uEmissive * 1.5, 0.0, 1.0));
        vec2 sp = gl_FragCoord.xy + vec2(noise(vWorld.xz * 0.6 + vWorld.y * 0.3), noise(vWorld.zy * 0.6)) * 3.0;
        float h = hatch(sp, 0.785, 5.0, shade);
        h = max(h, hatch(sp, -0.52, 5.5, clamp((shade - 0.55) * 2.2, 0.0, 1.0)));
        float far = 1.0 - smoothstep(0.15, 0.85, vFog);
        col = mix(col, inkc, h * 0.5 * cut * far);
        // Ink contour: things (not the dream's own surfaces) darken toward their outline.
        vec3 cam = -transpose(mat3(uView)) * uView[3].xyz;
        vec3 V = normalize(cam - vWorld);
        float fres = 1.0 - abs(dot(normalize(vNormal), V));
        float edge = smoothstep(0.68, 0.94, fres) * (1.0 - uPatternAmt) * (1.0 - clamp(uEmissive, 0.0, 1.0));
        col = mix(col, inkc, edge * 0.75 * cut * far);
    }
    col = mix(col, uFogColor, vFog);
    if (uSpot.w > 0.0) {
        float pool = 1.0 - smoothstep(uSpot.z * 0.45, uSpot.z, distance(vWorld.xz, uSpot.xy));
        col *= mix(1.0 - uSpot.w, 1.0, pool);
    }
    FragColor = vec4(col, uColor.a);
}
