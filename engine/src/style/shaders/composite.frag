#version 330 core
// Dust render-style composite: bloom, exposure, tonemap, then a colour
// grade (saturation, contrast, tint, selective red, vignette, grain), an
// optional luminance edge "ink" pass, colour-depth quantisation with an
// ordered dither, and the classic posterize stage. Every grade control is a
// uniform (renderer::ColorGrade), so switching styles never recompiles it.
in vec2 vUV;
out vec4 FragColor;

uniform sampler2D uSourceTex;
uniform sampler2D uBloomTex;
uniform float uBloomStrength;
uniform float uExposure;
uniform float uTime;
uniform vec3 uTintColor;
uniform float uTintStrength;
uniform float uColorLevels;
uniform float uDitherStrength;

uniform int uGradeTonemap;   // 0 clamp, 1 ACES
uniform vec2 uGradeSatCon;   // saturation, contrast
uniform vec3 uGradeTint;
uniform vec4 uGradeFx;       // keep_red, vignette, grain, edge
uniform vec2 uGradeQuant;    // bits per channel (0 = off), dither
uniform vec2 uGradeTexel;    // 1 / source size

const mat4 kBayer = mat4(
     0.0,  8.0,  2.0, 10.0,
    12.0,  4.0, 14.0,  6.0,
     3.0, 11.0,  1.0,  9.0,
    15.0,  7.0, 13.0,  5.0
) / 16.0;

vec3 aces(vec3 x) {
    const float a = 2.51, b = 0.03, c = 2.43, d = 0.59, e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

float luma(vec3 c) { return dot(c, vec3(0.2126, 0.7152, 0.0722)); }

vec3 toDisplay(vec3 hdr) {
    vec3 m = uGradeTonemap == 1 ? aces(hdr * uExposure) : clamp(hdr * uExposure, 0.0, 1.0);
    return pow(m, vec3(1.0 / 2.2));
}

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453);
}

void main() {
    vec3 hdr = texture(uSourceTex, vUV).rgb + texture(uBloomTex, vUV).rgb * uBloomStrength;
    vec3 c = toDisplay(hdr);

    // ink: Sobel on display luminance of the source (pre-grade)
    if (uGradeFx.w > 0.0) {
        vec2 t = uGradeTexel;
        float tl = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(-1.0, 1.0)).rgb));
        float tc = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(0.0, 1.0)).rgb));
        float tr = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(1.0, 1.0)).rgb));
        float ml = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(-1.0, 0.0)).rgb));
        float mr = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(1.0, 0.0)).rgb));
        float bl = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(-1.0, -1.0)).rgb));
        float bc = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(0.0, -1.0)).rgb));
        float br = luma(toDisplay(texture(uSourceTex, vUV + t * vec2(1.0, -1.0)).rgb));
        float gx = (tr + 2.0 * mr + br) - (tl + 2.0 * ml + bl);
        float gy = (tl + 2.0 * tc + tr) - (bl + 2.0 * bc + br);
        float edge = smoothstep(0.15, 0.4, length(vec2(gx, gy)));
        c *= 1.0 - edge * uGradeFx.w;
    }

    float y = luma(c);
    vec3 grey = vec3(y);
    float sat = uGradeSatCon.x;
    // selective colour: strongly red pixels resist desaturation
    float redness = clamp((c.r - max(c.g, c.b)) * 3.0, 0.0, 1.0);
    sat = mix(sat, max(sat, 1.1), redness * uGradeFx.x);
    c = mix(grey, c, sat);
    c = clamp((c - 0.5) * uGradeSatCon.y + 0.5, 0.0, 1.0);
    c *= uGradeTint;

    if (uGradeFx.y > 0.0) {
        vec2 d = vUV - 0.5;
        c *= 1.0 - uGradeFx.y * smoothstep(0.2, 0.75, dot(d, d) * 2.0);
    }
    // dither and grain on the scene's own pixel grid, so low-res styles get
    // chunky source pixels rather than a window-resolution pattern
    vec2 px = floor(vUV / max(uGradeTexel, vec2(1e-6)));
    if (uGradeFx.z > 0.0) {
        float n = hash(px + fract(uTime * 7.31) * 113.0) - 0.5;
        c += n * uGradeFx.z * (1.0 - 0.5 * y);
    }

    c = mix(c, uTintColor, uTintStrength);

    ivec2 cell = ivec2(mod(px, 4.0));
    float threshold = kBayer[cell.x][cell.y] - 0.5;
    if (uGradeQuant.x > 0.5) {
        float lv = exp2(uGradeQuant.x) - 1.0;
        c = floor((c + threshold * uGradeQuant.y / lv) * lv + 0.5) / lv;
    }
    float levels = max(uColorLevels, 1.0);
    if (levels < 255.5 || uDitherStrength > 0.0) {
        c = floor((c + threshold * uDitherStrength / levels) * levels + 0.5) / levels;
    }
    FragColor = vec4(clamp(c, 0.0, 1.0), 1.0);
}
