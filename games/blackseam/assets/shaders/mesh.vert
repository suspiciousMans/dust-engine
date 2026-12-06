#version 330 core
// BLACKSEAM mesh shader: PS2-style vertex snap; the light comes from a light-map in the fragment stage.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec4 uColor;
uniform float uVc;
uniform vec2 uSnap;

out vec3 vWorld;
out vec3 vNormal;
out vec3 vBase;
out vec2 vUV;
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
    vBase = uColor.rgb * mix(vec3(1.0), aColor, uVc);
    vUV = aUV;
    vDist = length(view.xyz);
}
