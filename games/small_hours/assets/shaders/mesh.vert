#version 330 core
// SMALL HOURS mesh shader. Vertex snapping for the PS2 wobble; everything
// else (lights, materials, fog) is per-pixel in mesh.frag.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;      // x = emissive (0..1), y = material id
layout(location = 3) in vec3 aColor;   // baked albedo

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec2 uSnap;

out vec3 vWorld;
out vec3 vN;
out vec3 vCol;
out vec2 vMeta;
out float vDist;

void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    vec4 view = uView * world;
    vec4 clip = uProj * view;
    if (uSnap.x > 0.0) {
        vec2 ndc = clip.xy / clip.w;
        ndc = floor(ndc * uSnap * 0.5 + 0.5) / (uSnap * 0.5);
        clip.xy = ndc * clip.w;
    }
    gl_Position = clip;
    vWorld = world.xyz;
    vN = normalize(mat3(uModel) * aNormal);
    vCol = aColor;
    vMeta = aUV;
    vDist = length(view.xyz);
}
