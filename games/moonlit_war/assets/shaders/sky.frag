#version 330 core
// Night sky: blue-black gradient, stars, and one enormous low moon.
in vec2 vClipPos;
out vec4 FragColor;
uniform mat4 uInvViewProj;
uniform vec3 uMoonDir;
uniform float uMoonRadius;   // angular radius in radians
uniform vec3 uHorizon;
uniform vec3 uZenith;
uniform float uTime;
uniform float uPhase;   // how far a shadow has crept across the moon (0 = full)
uniform float uTint;    // 0 = pale, 1 = rust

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
    vec3 col = mix(uHorizon, uZenith, pow(t, 0.55));
    col = mix(col, uHorizon * 0.55, smoothstep(0.0, -0.25, dir.y)); // below horizon

    // Stars: sparse hashed cells on a coarse direction grid.
    vec3 sp = floor(dir * 190.0);
    float s = hash(sp);
    float star = step(0.9965, s) * (0.55 + 0.45 * sin(uTime * 1.3 + s * 60.0));
    col += vec3(0.75, 0.82, 1.0) * star * smoothstep(0.02, 0.3, dir.y);

    // The moon.
    vec3 md = normalize(uMoonDir);
    float ang = acos(clamp(dot(dir, md), -1.0, 1.0));
    float disc = 1.0 - smoothstep(uMoonRadius * 0.985, uMoonRadius, ang);
    // Surface mottling: big dark maria plus fine craters from hashed cells.
    vec3 up = normalize(cross(md, vec3(0.0, 1.0, 0.001)));
    vec3 vv = cross(up, md);
    vec2 mp = vec2(dot(dir, up), dot(dir, vv)) / uMoonRadius;
    float maria = 0.5 + 0.5 * sin(mp.x * 3.1 + sin(mp.y * 2.3) * 1.7) * sin(mp.y * 2.7 + 1.0);
    float crater = hash(floor(vec3(mp * 14.0, 3.0)));
    vec3 moonCol = vec3(0.66, 0.74, 0.90) * (0.74 + 0.26 * maria) * (0.92 + 0.08 * crater);
    // The moon wanes and reddens as the nights pass.
    moonCol = mix(moonCol, vec3(0.86, 0.5, 0.38) * (0.8 + 0.2 * maria), uTint);
    float shadow = 1.0 - smoothstep(0.92, 1.0, length(mp - vec2(2.4 - uPhase * 3.6, 0.35 - uPhase * 0.4)));
    moonCol *= 1.0 - 0.86 * shadow;
    // Slight limb darkening.
    moonCol *= 1.0 - 0.25 * pow(ang / uMoonRadius, 3.0);
    col = mix(col, moonCol, disc);
    // Halo that bleeds into the sky (bloom adds the rest).
    float halo = exp(-pow(max(ang - uMoonRadius, 0.0) / (uMoonRadius * 1.6), 1.2) * 2.2);
    col += vec3(0.20, 0.30, 0.46) * halo * (1.0 - disc) * 0.65;

    FragColor = vec4(col, 1.0);
}
