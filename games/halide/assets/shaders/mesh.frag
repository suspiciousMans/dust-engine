#version 330 core
in vec3 vLit;
in vec3 vBase;
in float vFog;
in vec3 vWorld;
in float vGround;
uniform float uTime;
uniform vec4 uColor;
uniform float uEmissive;
uniform vec3 uFogColor;
out vec4 FragColor;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }

void main() {
    vec3 base = vBase;
    float n = hash(floor(vWorld.xz * 1.3) + floor(vWorld.y * 1.7));
    base *= 0.92 + 0.16 * n;
    vec3 col = base * vLit + vBase * uEmissive;
    // Drifting ground fog banks.
    vec2 q = vWorld.xz * 0.05;
    float bank = hash(floor(q * 3.0 + vec2(uTime * 0.04, 0.0))) * 0.5 + hash(floor(q * 7.0 - vec2(0.0, uTime * 0.06))) * 0.5;
    float ground = vGround * (0.5 + 0.8 * bank);
    col = mix(col, uFogColor, clamp(ground, 0.0, 0.7));
    col = mix(col, uFogColor, vFog);
    FragColor = vec4(col, uColor.a);
}
