#version 330 core
in vec2 vClipPos;
out vec4 FragColor;
uniform mat4 uInvViewProj;
uniform vec3 uSunDir;
uniform vec3 uSunColor;
uniform vec3 uHorizon;
uniform vec3 uZenith;
uniform float uStars;
uniform float uTime;

float hash(vec3 p) {
    p = fract(p * 0.3183099 + 0.1);
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}

void main() {
    vec4 nearP = uInvViewProj * vec4(vClipPos, -1.0, 1.0);
    vec4 farP = uInvViewProj * vec4(vClipPos, 1.0, 1.0);
    vec3 dir = normalize(farP.xyz / farP.w - nearP.xyz / nearP.w);
    float t = clamp(dir.y, 0.0, 1.0);
    vec3 col = mix(uHorizon, uZenith, pow(t, 0.5));
    col = mix(col, uHorizon * 0.8, smoothstep(0.0, -0.2, dir.y));
    vec3 sp = floor(dir * 170.0);
    float s = hash(sp);
    float star = step(0.9972, s) * (0.5 + 0.5 * sin(uTime * 1.1 + s * 50.0));
    col += vec3(0.8, 0.85, 1.0) * star * uStars * smoothstep(0.05, 0.4, dir.y);
    // The sun: a pale blur through the fog, never a disc.
    float d = max(dot(dir, normalize(uSunDir)), 0.0);
    col += uSunColor * (pow(d, 24.0) * 0.55 + pow(d, 6.0) * 0.18);
    FragColor = vec4(col, 1.0);
}
