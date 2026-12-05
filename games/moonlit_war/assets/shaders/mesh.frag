#version 330 core
in vec3 vLit;
in vec3 vBase;
noperspective in vec2 vUV;
in float vFog;
in vec3 vWorld;
out vec4 FragColor;

uniform vec4 uColor;
uniform float uEmissive;
uniform int uTerrain;
uniform vec3 uFogColor;

float hash(vec2 p) {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}

void main() {
    vec3 base = vBase;
    if (uTerrain == 1) {
        // Chunky "texture": per-cell value noise on the ground plane.
        float n = hash(floor(vWorld.xz * 0.9));
        base *= 0.93 + 0.14 * n;
    } else {
        float n = hash(floor(vUV * 6.0) + floor(vWorld.xy + vWorld.zz));
        base *= 0.9 + 0.2 * n;
    }
    vec3 col = base * vLit + uColor.rgb * uEmissive * 0.45;
    col = mix(col, uFogColor, vFog);
    FragColor = vec4(col, uColor.a);
}
