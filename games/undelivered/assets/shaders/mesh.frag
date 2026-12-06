#version 330 core
in vec3 vLit;
in vec3 vBase;
noperspective in vec2 vUV;
in float vFog;
in vec3 vWorld;
in float vGround;
uniform float uTime;
out vec4 FragColor;

uniform vec4 uColor;
uniform float uEmissive;
uniform vec3 uFogColor;
uniform float uSparkle;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec3 base = vBase;
    float n = hash(floor(vWorld.xz * 1.3) + floor(vWorld.y * 2.0));
    base *= 0.94 + 0.12 * n;
    vec3 col = base * vLit + vBase * uEmissive * 0.5;
    // Snow glitter: a few cells flash as you move past.
    if (uSparkle > 0.0) {
        float s = hash(floor(vWorld.xz * 5.0) + floor(uTime * 2.0));
        col += vec3(0.5, 0.6, 0.8) * step(0.992, s) * uSparkle;
    }
    vec2 q = vWorld.xz * 0.04;
    float bank = hash(floor(q * 3.0 + vec2(uTime * 0.04, 0.0))) * 0.5 + hash(floor(q * 7.0 - vec2(0.0, uTime * 0.06))) * 0.5;
    float ground = vGround * (0.5 + 0.8 * bank);
    col = mix(col, uFogColor * 1.1, clamp(ground, 0.0, 0.55));
    col = mix(col, uFogColor, vFog);
    FragColor = vec4(col, uColor.a);
}
