// Dust render-style fragment prelude: prepended to every style's fragment
// body. Declares the shared inputs, the material and lighting uniforms of
// the built-in mesh contract (see shader::builtin::PbrUniforms) and a few
// helpers. Style bodies define main() and write FragColor (linear colour).
#ifdef AFFINE_UV
noperspective in vec2 vUV;
#else
in vec2 vUV;
#endif
in vec3 vWorldPos;
in vec3 vWorldNormal;
in vec3 vBakedLight;
in float vFogFactor;
#ifdef STYLE_GOURAUD
in vec3 vGouraud;
#endif

out vec4 FragColor;

uniform sampler2D uTex;           // base colour, sRGB-encoded
uniform float uFadeOut;           // 0 = opaque; see renderer::fade
uniform vec4 uBaseColorFactor;    // linear rgb, alpha
uniform float uRoughness;
uniform float uMetallic;
uniform vec3 uEmissive;           // linear
uniform int uUnlit;

uniform vec3 uCameraPos;
uniform vec3 uLightDir;           // toward the sun
uniform vec3 uLightColor;
uniform vec3 uSkyColor;
uniform vec3 uGroundColor;
uniform vec3 uFogColor;

#define DUST_MAX_POINT_LIGHTS 8
uniform vec3 uPointLightPos[DUST_MAX_POINT_LIGHTS];
uniform vec3 uPointLightColor[DUST_MAX_POINT_LIGHTS];
uniform float uPointLightIntensity[DUST_MAX_POINT_LIGHTS];
uniform float uPointLightRange[DUST_MAX_POINT_LIGHTS];
uniform int uPointLightCount;

// Two vec4s of per-style knobs (StyleKnobs in Rust); each style documents
// what its components mean.
uniform vec4 uStyleA;
uniform vec4 uStyleB;

// Lights are given as radiance (the PBR convention); Lambert divides by pi.
const float INV_PI = 0.31830989;

vec3 srgbToLinear(vec3 c) { return pow(c, vec3(2.2)); }

// Linear albedo (rgb) and alpha (with the fade applied).
vec4 dustBase() {
    vec4 t = texture(uTex, vUV);
    return vec4(srgbToLinear(t.rgb) * uBaseColorFactor.rgb,
                t.a * uBaseColorFactor.a * (1.0 - uFadeOut));
}

// Radiance and direction of point light i at this fragment.
vec3 dustPointLight(int i, out vec3 L) {
    vec3 toL = uPointLightPos[i] - vWorldPos;
    float dist = length(toL);
    float range = max(uPointLightRange[i], 0.001);
    float win = clamp(1.0 - pow(dist / range, 4.0), 0.0, 1.0);
    L = toL / max(dist, 1e-4);
    return uPointLightColor[i] * uPointLightIntensity[i] * win * win / (dist * dist + 1.0);
}

vec3 dustNormal() {
    vec3 N = normalize(vWorldNormal);
    return gl_FrontFacing ? N : -N;
}

vec4 dustFinish(vec3 color, float alpha) {
    return vec4(mix(color, uFogColor, vFogFactor), alpha);
}
