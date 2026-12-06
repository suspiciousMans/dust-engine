#version 330 core
// Composite: bloom, a faint chromatic split, warm night-shift grade,
// posterize + dither, grain, vignette.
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

float bayer(vec2 p) {
    ivec2 i = ivec2(mod(p, 4.0));
    int idx = i.x + i.y * 4;
    int m[16] = int[16](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);
    return float(m[idx]) / 16.0 - 0.5;
}
float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

void main() {
    vec2 c = vUV - 0.5;
    float r2 = dot(c, c);
    vec2 off = c * (0.0018 + r2 * 0.01);
    vec3 col;
    col.r = texture(uSourceTex, vUV + off).r;
    col.g = texture(uSourceTex, vUV).g;
    col.b = texture(uSourceTex, vUV - off).b;
    col += texture(uBloomTex, vUV).rgb * uBloomStrength;
    col = mix(col, uTintColor, uTintStrength);
    // Sodium-lamp grade: warm mids, teal shadows.
    float l = dot(col, vec3(0.3, 0.55, 0.15));
    col = mix(vec3(l), col, 1.08);
    col *= vec3(1.04, 1.0, 0.95);
    col += vec3(-0.004, 0.006, 0.012) * (1.0 - clamp(l * 2.0, 0.0, 1.0));
    float d = bayer(gl_FragCoord.xy) * uDitherStrength;
    col = floor(col * uColorLevels + 0.5 + d) / uColorLevels;
    vec2 gp = floor(gl_FragCoord.xy / 2.0);
    float g = hash(gp + floor(uTime * 12.0)) - 0.5;
    col += g * 0.045;
    col *= 1.0 - smoothstep(0.16, 0.6, r2) * 0.7;
    FragColor = vec4(max(col, 0.0), 1.0);
}
