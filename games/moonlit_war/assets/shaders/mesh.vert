#version 330 core
// Moonlit War mesh shader: PS2-style per-vertex light, vertex snapping,
// affine UVs, linear fog. Terrain colour is derived from height and slope.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;   // baked per-vertex albedo (sculpted models)

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec4 uColor;
uniform float uVc;             // 1 = multiply the colour by the vertex colour
uniform int uTerrain;          // 1 = colour from height/slope
uniform vec3 uMoonDir;         // toward the moon
uniform vec3 uMoonColor;
uniform vec3 uAmbient;
uniform vec4 uLightPos[12];    // xyz, radius
uniform vec3 uLightCol[12];
uniform int uLightCount;
uniform vec2 uSnap;            // internal resolution for vertex snapping
uniform float uFogStart;
uniform float uFogEnd;
uniform float uFogCap;

out vec3 vLit;
out vec3 vBase;
noperspective out vec2 vUV;
out float vFog;
out vec3 vWorld;
out float vDist;
out float vGround;
uniform float uFogFloor;       // height below which ground fog pools
uniform float uGroundFog;      // 0..1 strength

void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    vec4 view = uView * world;
    vec4 clip = uProj * view;
    // Vertex snapping: wobble vertices onto the low-res pixel grid.
    if (uSnap.x > 0.0) {
        vec2 ndc = clip.xy / clip.w;
        ndc = floor(ndc * uSnap * 0.5 + 0.5) / (uSnap * 0.5) ;
        clip.xy = ndc * clip.w;
    }
    gl_Position = clip;

    vec3 n = normalize(mat3(uModel) * aNormal);
    vec3 base = uColor.rgb * mix(vec3(1.0), aColor, uVc);
    if (uTerrain == 1) {
        float h = world.y;
        float slope = 1.0 - clamp(n.y, 0.0, 1.0);
        vec3 grass = vec3(0.16, 0.24, 0.20);
        vec3 dust  = vec3(0.34, 0.36, 0.38);   // dried river bed
        vec3 rock  = vec3(0.30, 0.30, 0.34);
        vec3 frost = vec3(0.50, 0.55, 0.62);   // high ground
        base = mix(grass, dust, smoothstep(0.5, -3.0, h));
        base = mix(base, frost, smoothstep(26.0, 70.0, h));
        base = mix(base, rock, smoothstep(0.12, 0.38, slope));
    }
    vBase = base;

    float moon = max(dot(n, normalize(uMoonDir)), 0.0);
    vec3 lit = uAmbient + uMoonColor * moon;
    for (int i = 0; i < uLightCount; i++) {
        vec3 d = uLightPos[i].xyz - world.xyz;
        float dist = length(d);
        float att = clamp(1.0 - dist / uLightPos[i].w, 0.0, 1.0);
        att *= att;
        float ndl = max(dot(n, d / max(dist, 0.001)), 0.0) * 0.75 + 0.25;
        lit += uLightCol[i] * att * ndl;
    }
    vLit = lit;
    vUV = aUV;
    vWorld = world.xyz;
    float dist = length(view.xyz);
    vFog = min(clamp((dist - uFogStart) / (uFogEnd - uFogStart), 0.0, 1.0), uFogCap);
    vDist = dist;
    // Low fog that pools in hollows and thickens with distance.
    vGround = uGroundFog * exp(-max(world.y - uFogFloor, 0.0) * 0.19) * clamp((dist - 5.0) / 70.0, 0.0, 1.0) * min(uFogCap + 0.35, 1.0);
}
