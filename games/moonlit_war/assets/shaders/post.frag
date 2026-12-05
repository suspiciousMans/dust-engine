#version 330 core
// Composite: bloom + chromatic split + posterize/dither + vignette + grain.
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
    // Slight chromatic split toward the edges.
    vec2 off = c * (0.0025 + r2 * 0.012);
    vec3 col;
    col.r = texture(uSourceTex, vUV + off).r;
    col.g = texture(uSourceTex, vUV).g;
    col.b = texture(uSourceTex, vUV - off).b;
    col += texture(uBloomTex, vUV).rgb * uBloomStrength;
    col = mix(col, uTintColor, uTintStrength);

    // Cool, filmic grade: lift shadows toward blue, crush mids.
    col = pow(col, vec3(1.08, 1.05, 0.98));
    col *= vec3(0.96, 1.0, 1.06);

    // Posterize with ordered dither.
    float d = bayer(gl_FragCoord.xy) * uDitherStrength;
    col = floor(col * uColorLevels + 0.5 + d) / uColorLevels;

    // Film grain (coarse, animated at ~12 fps) and vignette.
    vec2 gp = floor(gl_FragCoord.xy / 2.0);
    float g = hash(gp + floor(uTime * 12.0)) - 0.5;
    col += g * 0.055;
    col *= 1.0 - smoothstep(0.18, 0.62, r2) * 0.75;
    FragColor = vec4(max(col, 0.0), 1.0);
}
