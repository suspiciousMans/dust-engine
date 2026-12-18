#version 330 core
// SCALD mesh shader: vertex snapping (jittery low-poly), "breathing" surfaces
// that swell with the heat, world-space lighting done per fragment.
layout(location = 0) in vec3 aPos;
layout(location = 1) in vec3 aNormal;
layout(location = 2) in vec2 aUV;
layout(location = 3) in vec3 aColor;
uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform vec2 uSnap;
uniform float uTime;
uniform float uBreath;   // 0..1 how much the world is alive
out vec3 vWorld;
out vec3 vNormal;
out vec3 vObj;
out vec3 vCol;
out float vDist;
void main() {
    vec4 world = uModel * vec4(aPos, 1.0);
    vec3 n = normalize(mat3(uModel) * aNormal);
    float w = sin(uTime * 0.8 + world.x * 1.3 + world.z * 0.9) * sin(uTime * 0.53 + world.y * 2.1);
    world.xyz += n * w * 0.035 * uBreath;
    vec4 view = uView * world;
    vec4 clip = uProj * view;
    vec2 ndc = clip.xy / clip.w;
    ndc = floor(ndc * uSnap * 0.5 + 0.5) / (uSnap * 0.5);
    clip.xy = ndc * clip.w;
    gl_Position = clip;
    vWorld = world.xyz;
    vNormal = n;
    vObj = aPos;
    vCol = aColor;
    vDist = length(view.xyz);
}
