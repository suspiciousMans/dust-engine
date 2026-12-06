#version 330 core
// HALIDE mesh shader: PS2-style per-vertex light, vertex snapping, affine UVs,
// distance fog plus low ground fog. Albedo is baked into vertex colour.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec4 uColor;
uniform float uVc;
uniform vec3 uSunDir;
uniform vec3 uSunColor;
uniform vec3 uAmbient;
uniform vec4 uLightPos[8];
uniform vec3 uLightCol[8];
uniform int uLightCount;
uniform vec2 uSnap;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uFogCap;
uniform float uFogFloor;
uniform float uGroundFog;
uniform float uSway;      // 0 = rigid, >0 = foliage sways with wind

out vec3 vLit;
out vec3 vBase;
out float vFog;
out vec3 vWorld;
out float vGround;

void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    if (uSway > 0.0) {
        float h = max(aPos.y, 0.0);
        world.x += sin(world.z * 0.4 + world.x * 0.2 + uSway * 1.7) * 0.02 * h;
        world.z += cos(world.x * 0.3 + uSway * 1.3) * 0.02 * h;
    }
    vec4 view = uView * world;
    vec4 clip = uProj * view;
    if (uSnap.x > 0.0) {
        vec2 ndc = clip.xy / clip.w;
        ndc = floor(ndc * uSnap * 0.5 + 0.5) / (uSnap * 0.5);
        clip.xy = ndc * clip.w;
    }
    gl_Position = clip;

    vec3 n = normalize(mat3(uModel) * aNormal);
    vBase = uColor.rgb * mix(vec3(1.0), aColor, uVc);
    float sun = max(dot(n, normalize(uSunDir)), 0.0);
    float sky = 0.5 + 0.5 * n.y;
    vec3 lit = uAmbient * (0.7 + 0.3 * sky) + uSunColor * sun;
    for (int i = 0; i < uLightCount; i++) {
        vec3 d = uLightPos[i].xyz - world.xyz;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.7 + 0.3;
        lit += uLightCol[i] * att * ndl;
    }
    vLit = lit;
    vWorld = world.xyz;
    float dist = length(view.xyz);
    vFog = min(clamp((dist - uFogStart) / max(uFogEnd - uFogStart, 0.001), 0.0, 1.0), uFogCap);
    vGround = uGroundFog * exp(-max(world.y - uFogFloor, 0.0) * 0.22) * clamp((dist - 4.0) / 40.0, 0.0, 1.0);
}
