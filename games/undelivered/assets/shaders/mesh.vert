#version 330 core
// UNDELIVERED mesh shader: PS2-style per-vertex light, vertex snapping,
// affine UVs, linear fog, drifting ground fog, wind sway for trees.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;   // baked per-vertex albedo

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec4 uColor;
uniform float uVc;             // 1 = multiply the colour by the vertex colour
uniform vec3 uSunDir;          // toward the light
uniform vec3 uSunColor;
uniform vec3 uAmbient;
uniform vec4 uLightPos[12];    // xyz, radius
uniform vec3 uLightCol[12];
uniform int uLightCount;
uniform vec2 uSnap;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uFogCap;
uniform float uSway;           // tree sway amount (0 for everything else)
uniform float uTime;
uniform float uFogFloor;
uniform float uGroundFog;

out vec3 vLit;
out vec3 vBase;
noperspective out vec2 vUV;
out float vFog;
out vec3 vWorld;
out float vGround;

void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    if (uSway > 0.0) {
        float h = max(aPos.y, 0.0);
        float k = uSway * h * h * 0.0016;
        world.x += sin(uTime * 1.1 + uModel[3].x * 0.37 + uModel[3].z * 0.21) * k;
        world.z += cos(uTime * 0.9 + uModel[3].z * 0.31) * k * 0.6;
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
    // Snow bounces light up under things, so shaded faces never go fully dark.
    float up = n.y * 0.5 + 0.5;
    vec3 lit = uAmbient * (0.65 + 0.5 * up) + uSunColor * sun;
    for (int i = 0; i < uLightCount; i++) {
        vec3 d = uLightPos[i].xyz - world.xyz;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.7 + 0.3;
        lit += uLightCol[i] * att * ndl;
    }
    vLit = lit;
    vUV = aUV;
    vWorld = world.xyz;
    float dist = length(view.xyz);
    vFog = min(clamp((dist - uFogStart) / (uFogEnd - uFogStart), 0.0, 1.0), uFogCap);
    vGround = uGroundFog * exp(-max(world.y - uFogFloor, 0.0) * 0.4) * clamp((dist - 4.0) / 60.0, 0.0, 1.0);
}
