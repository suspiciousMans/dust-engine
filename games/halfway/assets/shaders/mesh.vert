#version 330 core
// HALFWAY mesh shader: vertex snapping for the PS2 wobble, world-space varyings.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec2 uSnap;

out vec3 vWorld;
out vec3 vNormal;
out vec2 vUV;
out vec3 vColor;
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
    vNormal = normalize(mat3(uModel) * aNormal);
    vUV = aUV;
    vColor = aColor;
    vDist = length(view.xyz);
}
