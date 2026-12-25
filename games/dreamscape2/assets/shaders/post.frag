#version 330 core
// Composite: bloom, kaleidoscope (uExposure), the print (ink lines, paper and ink tone, a
// plate-mark vignette), posterize + dither, tint (flashes and fades).
//
// The print rides in uOvRing[9] (0..1). It is what makes every dream look like one book:
// whatever the dream's palette, its blacks are the same blue-black ink and its whites the
// same warm paper, outlines are inked, and the paper has a tooth.
in vec2 vUV;
out vec4 FragColor;
uniform sampler2D uSourceTex;
uniform sampler2D uBloomTex;
uniform float uBloomStrength;
uniform float uColorLevels;
uniform float uDitherStrength;
uniform vec3 uTintColor;
uniform float uTintStrength;
uniform float uTime;
uniform float uExposure;      // reused: kaleidoscope amount 0..1

// The picture's grade (src/look.rs). The engine's ColorGrade uniforms carry most of it:
//   uGradeSatCon (saturation, contrast), uGradeTint, uGradeFx (keep_red, vignette, grain, edge),
//   uGradeTexel (1 / source size). Blur and colour drift are ours: they ride in the screen
//   overlay's table (uOvRing[7], [8]) and only when they are in use.
uniform vec2 uGradeSatCon;
uniform vec3 uGradeTint;
uniform vec4 uGradeFx;
uniform vec2 uGradeTexel;
uniform int uGradeTonemap;    // unused: the dream shaders are already display-referred
uniform vec2 uGradeQuant;     // unused: the game quantises with uColorLevels
uniform int uOvOn;
uniform float uOvRing[11];

float bayer(vec2 p) {
    ivec2 i = ivec2(mod(p, 4.0));
    int idx = i.x + i.y * 4;
    int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return float(m[idx]) / 16.0 - 0.5;
}

float hash(vec2 p) {
    p = fract(p * vec2(443.897, 441.423));
    p += dot(p, p.yx + 19.19);
    return fract((p.x + p.y) * p.x);
}

float lum(vec3 c) { return dot(c, vec3(0.299, 0.587, 0.114)); }

float vnoise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}

const vec3 INK = vec3(0.055, 0.05, 0.085);
const vec3 PAPER = vec3(0.96, 0.92, 0.83);

// Turn the hue about the grey axis.
vec3 hueTurn(vec3 c, float a) {
    float s = sin(a), k = cos(a);
    vec3 ax = vec3(0.57735);
    return c * k + cross(ax, c) * s + ax * dot(ax, c) * (1.0 - k);
}

// A soft blur: a spiral of taps `r` pixels wide.
vec3 blurred(vec2 uv, float r) {
    vec2 texel = 1.0 / vec2(textureSize(uSourceTex, 0));
    vec3 sum = texture(uSourceTex, uv).rgb;
    float n = 1.0;
    for (int i = 1; i < 14; i++) {
        float a = float(i) * 2.39996;
        float d = sqrt(float(i) / 14.0) * r;
        sum += texture(uSourceTex, uv + vec2(cos(a), sin(a)) * d * texel).rgb;
        n += 1.0;
    }
    return sum / n;
}

void main() {
    vec2 uv = vUV;
    // Stop-motion film: each of twelve frames a second sits a hair off in the gate.
    float reel = uOvOn != 0 ? uOvRing[10] : 0.0;
    float frame = floor(uTime * 12.0);
    if (reel > 0.0) {
        uv += (vec2(hash(vec2(frame, 3.1)), hash(vec2(frame, 7.7))) - 0.5) * 0.0022 * reel;
    }
    if (uExposure > 0.5) {
        // Fold the frame into four mirrored quadrants.
        uv = 0.5 + abs(vUV - 0.5);
    }
    vec2 c = uv - 0.5;
    float r2 = dot(c, c);
    // Colours that wander pull the channels apart a little more.
    float sat = uGradeSatCon.x, con = uGradeSatCon.y, vig = uGradeFx.y, grain = uGradeFx.z;
    float blur = uOvOn != 0 ? uOvRing[7] : 0.0, drift = uOvOn != 0 ? uOvRing[8] : 0.0;
    float print = uOvOn != 0 ? uOvRing[9] : 0.0;
    vec3 tint = uGradeTint;
    // No colour fringe by default: the channels part only when colours wander.
    vec2 off = c * (0.0015 + r2 * 0.01) * drift * 5.0;
    vec3 col;
    // Tilt-shift: a band of sharp focus across the middle, the near floor and the sky soft,
    // so the dream reads as a photograph of a little clay set.
    float tilt = uOvOn != 0 ? uOvRing[9] : 0.0;
    blur = max(blur, tilt * 9.0 * smoothstep(0.05, 0.36, abs(uv.y - 0.5)));
    if (blur > 0.05) {
        col = blurred(uv, blur);
    } else if (drift < 0.001) {
        col = texture(uSourceTex, uv).rgb;
    } else {
        col.r = texture(uSourceTex, uv + off).r;
        col.g = texture(uSourceTex, uv).g;
        col.b = texture(uSourceTex, uv - off).b;
    }
    col += texture(uBloomTex, uv).rgb * uBloomStrength;
    if (drift > 0.001) {
        col = hueTurn(col, drift * 0.55 * sin(uTime * 0.7 + r2 * 6.0));
    }
    float inkEdge = max(uGradeFx.w, print * 0.55);
    if (inkEdge > 0.0) {
        // Ink: dark lines where the light changes sharply (toon).
        vec2 t = uGradeTexel;
        float tl = lum(texture(uSourceTex, uv + t * vec2(-1.0, 1.0)).rgb), tc = lum(texture(uSourceTex, uv + t * vec2(0.0, 1.0)).rgb);
        float tr = lum(texture(uSourceTex, uv + t * vec2(1.0, 1.0)).rgb), ml = lum(texture(uSourceTex, uv + t * vec2(-1.0, 0.0)).rgb);
        float mr = lum(texture(uSourceTex, uv + t * vec2(1.0, 0.0)).rgb), bl = lum(texture(uSourceTex, uv + t * vec2(-1.0, -1.0)).rgb);
        float bc = lum(texture(uSourceTex, uv + t * vec2(0.0, -1.0)).rgb), br = lum(texture(uSourceTex, uv + t * vec2(1.0, -1.0)).rgb);
        float gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl), gy = (tl + 2.0 * tc + tr) - (bl + 2.0 * bc + br);
        float g = length(vec2(gx, gy));
        // Toon wants bold lines on big steps; the print wants fine ones on small steps too.
        float e = max(smoothstep(0.2, 0.5, g) * uGradeFx.w, smoothstep(0.16, 0.45, g) * print * 0.5);
        col = mix(col, INK, e);
    }
    float luma = lum(col);
    // Selective colour (noir): strongly red pixels resist the desaturation.
    float redness = clamp((col.r - max(col.g, col.b)) * 3.0, 0.0, 1.0);
    sat = mix(sat, max(sat, 1.1), redness * uGradeFx.x);
    col = mix(vec3(luma), col, sat);
    col = (col - 0.5) * con + 0.5;
    col *= tint;
    if (print > 0.0) {
        // Ink and paper: lay the picture between one ink and one paper, with a soft shoulder so
        // highlights print as paper rather than clip, and pull colour back a touch so the dreams
        // share a palette.
        vec3 x = clamp(col, 0.0, 1.6);
        x = x / (1.0 + 0.28 * x);
        x = mix(vec3(lum(x)), x, 0.9);
        col = mix(col, INK + x * (PAPER - INK) * 1.2, print);
        // The paper's tooth: long fibres and fine grit, fixed to the page (paper does not move),
        // showing most where little ink is laid.
        vec2 fp = gl_FragCoord.xy;
        float fibre = vnoise(fp * vec2(0.06, 0.9)) * 0.6 + vnoise(fp * 0.35) * 0.4;
        float tooth = (fibre - 0.5) * 0.09 * (0.35 + lum(col));
        col += tooth * print;
        // A plate mark: the corners take more ink, unevenly.
        float edge = smoothstep(0.16, 0.62, r2 + (vnoise(uv * 7.0) - 0.5) * 0.06);
        col = mix(col, INK, edge * 0.42 * print);
    }
    col = mix(col, mix(col * 0.0, INK, print), vig * smoothstep(0.08, 0.5, r2) * 1.6);
    if (grain > 0.001) {
        col += (hash(gl_FragCoord.xy + fract(uTime * 7.31) * 311.0) - 0.5) * grain * 0.42;
    }
    // ...and the set lights breathe a little from frame to frame.
    col *= 1.0 + (hash(vec2(frame, 1.3)) - 0.5) * 0.05 * reel;
    col = mix(col, uTintColor, uTintStrength);
    float d = bayer(gl_FragCoord.xy) * uDitherStrength;
    col = floor(col * uColorLevels + 0.5 + d) / uColorLevels;
    FragColor = vec4(max(col, 0.0), 1.0);
}
