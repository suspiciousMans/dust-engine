#version 330 core
in vec3 vWorld;
in vec3 vNormal;
in vec2 vUV;
in vec3 vColor;
in float vDist;
out vec4 FragColor;

uniform vec4 uColor;
uniform float uEmissive;
uniform int uPattern;
uniform float uBase;        // floor height of the room this wall belongs to
uniform float uRoom;        // room index of this draw, -1 = lit by everything
uniform int uOutdoor;
uniform vec3 uAmbient;
uniform vec3 uMoonDir;
uniform vec3 uMoonColor;
uniform vec4 uLightPos[12];  // xyz, radius
uniform vec3 uLightCol[12];
uniform vec2 uLightRoom[12];
uniform int uLightCount;
uniform float uFogStart;
uniform float uFogEnd;
uniform vec3 uFogColor;
uniform float uTime;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

// Returns a brightness multiplier (rgb) from procedural "texture".
vec3 pattern(int pat, vec2 uv, vec3 w, vec3 n) {
    if (pat == 1) {                       // floor planks along x
        float row = floor(uv.y / 0.17);
        float off = hash(vec2(row, 3.0)) * 1.7;
        float cell = floor((uv.x + off) / 1.7);
        float tone = 0.82 + 0.28 * hash(vec2(row, cell));
        float grain = 0.93 + 0.12 * noise(vec2(uv.x * 2.5, uv.y * 40.0 + row));
        float gap = smoothstep(0.0, 0.07, fract(uv.y / 0.17)) * smoothstep(0.0, 0.012, fract((uv.x + off) / 1.7));
        return vec3(tone * grain * (0.45 + 0.55 * gap));
    }
    if (pat == 2) {                       // flagstones
        vec2 g = uv / 0.62;
        float row = floor(g.y);
        g.x += hash(vec2(row, 7.0)) * 3.0;
        vec2 id = floor(g);
        vec2 f = fract(g);
        float m = smoothstep(0.0, 0.06, f.x) * smoothstep(0.0, 0.06, f.y);
        float tone = 0.7 + 0.45 * hash(id);
        return vec3(tone * (0.55 + 0.45 * m) * (0.92 + 0.15 * noise(uv * 9.0)));
    }
    if (pat == 3) {                       // wall: wainscot below, striped paper above
        float y = w.y - uBase;
        float along = uv.x;
        if (y < 1.0) {
            float board = fract(along / 0.13);
            float tone = 0.8 + 0.3 * hash(vec2(floor(along / 0.13), 1.0));
            float gap = smoothstep(0.0, 0.1, board);
            return vec3(tone * (0.5 + 0.5 * gap));
        }
        if (y < 1.1) return vec3(1.25);
        float st = fract(along / 0.26);
        float stripe = 0.9 + 0.12 * smoothstep(0.35, 0.5, st) * (1.0 - smoothstep(0.62, 0.75, st));
        float mott = 0.9 + 0.2 * noise(vec2(along * 3.0, y * 3.0));
        return vec3(stripe * mott);
    }
    if (pat == 4) {                       // rough plaster
        return vec3(0.88 + 0.22 * noise(uv * 6.0) + 0.06 * hash(floor(uv * 40.0)));
    }
    if (pat == 5) {                       // snow
        float s = 0.9 + 0.1 * noise(uv * 0.7) + 0.05 * noise(uv * 3.0);
        float sp = step(0.985, hash(floor(uv * 14.0) + floor(uTime * 0.7))) * 0.35;
        return vec3(s + sp);
    }
    if (pat == 6) {                       // ceiling boards across z
        float row = floor(uv.y / 0.22);
        float gap = smoothstep(0.0, 0.05, fract(uv.y / 0.22));
        return vec3((0.8 + 0.2 * hash(vec2(row, 5.0))) * (0.55 + 0.45 * gap));
    }
    if (pat == 7) {                       // kitchen tile
        vec2 g = uv / 0.22;
        float chk = mod(floor(g.x) + floor(g.y), 2.0);
        float m = smoothstep(0.0, 0.07, fract(g.x)) * smoothstep(0.0, 0.07, fract(g.y));
        return vec3((0.78 + 0.28 * chk) * (0.5 + 0.5 * m));
    }
    if (pat == 8) {                       // wood grain (furniture)
        return vec3(0.86 + 0.2 * noise(vec2(uv.x * 3.0, uv.y * 22.0)));
    }
    if (pat == 9) {                       // facade: stone plinth, plaster and timber above
        float y = w.y;
        float along = uv.x;
        if (y < 1.25) {
            vec2 g = vec2(along / 0.55, y / 0.3);
            float row = floor(g.y);
            g.x += hash(vec2(row, 2.0)) * 5.0;
            vec2 f = fract(g);
            float m = smoothstep(0.0, 0.08, f.x) * smoothstep(0.0, 0.1, f.y);
            return vec3((0.55 + 0.5 * hash(floor(g))) * (0.55 + 0.45 * m));
        }
        float beam = 0.0;
        if (fract(along / 2.2 + 0.5) < 0.06) beam = 1.0;
        if (abs(y - 3.2) < 0.12) beam = 1.0;
        float plaster = 0.9 + 0.15 * noise(uv * 5.0);
        return mix(vec3(plaster), vec3(0.28, 0.2, 0.15), beam);
    }
    if (pat == 10) {                      // snow roof with shingles showing
        float row = floor(w.y * 2.0);
        return vec3(0.9 + 0.12 * noise(uv * 2.0 + row) + 0.04 * hash(floor(uv * 8.0)));
    }
    return vec3(1.0);
}

void main() {
    vec3 n = normalize(vNormal);
    if (!gl_FrontFacing) n = -n;
    vec3 base = vColor * uColor.rgb * pattern(uPattern, vUV, vWorld, n);
    vec3 lit = uAmbient;
    if (uOutdoor == 1) {
        lit += uMoonColor * (max(dot(n, normalize(uMoonDir)), 0.0) * 0.8 + 0.2);
    }
    for (int i = 0; i < 12; i++) {
        if (i >= uLightCount) break;
        vec2 lr = uLightRoom[i];
        if (lr.x >= 0.0 && uRoom >= 0.0 && abs(lr.x - uRoom) > 0.1 && abs(lr.y - uRoom) > 0.1) continue;
        vec3 d = uLightPos[i].xyz - vWorld;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.8 + 0.2;
        lit += uLightCol[i] * att * ndl;
    }
    vec3 col = base * lit + base * uEmissive;
    if (uEmissive > 5.0) col = vColor * uColor.rgb * (uEmissive - 5.0);   // pure glow (glass, flames)
    float fog = clamp((vDist - uFogStart) / (uFogEnd - uFogStart), 0.0, 1.0);
    col = mix(col, uFogColor, fog * fog);
    col = pow(max(col, 0.0), vec3(0.85)) * 1.12;
    FragColor = vec4(col, uColor.a);
}
