// Dust render-style mesh vertex stage, shared by every style preset. No
// version directive: ShaderVariantCache prepends it plus AFFINE_UV /
// INSTANCED, and the style prepends its own STYLE_* defines:
//   STYLE_GOURAUD  light per vertex (sun, hemisphere, point lights) into vGouraud
//   STYLE_OUTLINE  push vertices out along the normal by uOutlineWidth pixels
//                  (the inverted-hull outline pass; draw with front faces culled)
// Vertex snapping (uSnapResolution > 0) works with every style.
layout (location = 0) in vec3 aPos;
layout (location = 1) in vec3 aNormal;
layout (location = 2) in vec2 aUV;
layout (location = 3) in vec3 aColor;
#ifdef INSTANCED
layout (location = 4) in mat4 aModel;
#endif

uniform mat4 uModel;
uniform mat4 uView;
uniform mat4 uProj;
uniform float uFogStart;
uniform float uFogEnd;
uniform float uHeightFogDensity;
uniform float uHeightFogBase;
uniform float uHeightFogFalloff;
// Snap clip-space positions to a virtual screen of this many pixels
// (x, y); 0 = off. The wobbling-vertex look of early 3D consoles.
uniform vec2 uSnapResolution;

#ifdef STYLE_OUTLINE
uniform float uOutlineWidth;   // pixels on the scene target
uniform vec2 uViewportSize;    // scene target size in pixels
#endif

#ifdef STYLE_GOURAUD
uniform vec3 uLightDir;
uniform vec3 uLightColor;
uniform vec3 uSkyColor;
uniform vec3 uGroundColor;
#define DUST_MAX_POINT_LIGHTS 8
uniform vec3 uPointLightPos[DUST_MAX_POINT_LIGHTS];
uniform vec3 uPointLightColor[DUST_MAX_POINT_LIGHTS];
uniform float uPointLightIntensity[DUST_MAX_POINT_LIGHTS];
uniform float uPointLightRange[DUST_MAX_POINT_LIGHTS];
uniform int uPointLightCount;
out vec3 vGouraud;
#endif

#ifdef AFFINE_UV
noperspective out vec2 vUV;
#else
out vec2 vUV;
#endif
out vec3 vWorldPos;
out vec3 vWorldNormal;
out vec3 vBakedLight;
out float vFogFactor;

void main() {
#ifdef INSTANCED
    mat4 model = aModel;
#else
    mat4 model = uModel;
#endif
    vec4 worldPos = model * vec4(aPos, 1.0);
    vec4 viewPos = uView * worldPos;
    vec3 worldNormal = normalize(transpose(inverse(mat3(model))) * aNormal);
    vec4 clip = uProj * viewPos;

#ifdef STYLE_OUTLINE
    vec3 viewNormal = mat3(uView) * worldNormal;
    vec2 dir = (uProj * vec4(viewNormal, 0.0)).xy;
    float len = length(dir);
    if (len > 1e-5) {
        clip.xy += dir / len * uOutlineWidth * 2.0 / max(uViewportSize, vec2(1.0)) * clip.w;
    }
#endif

    if (uSnapResolution.x > 0.0 && clip.w > 0.0) {
        vec2 halfRes = uSnapResolution * 0.5;
        clip.xy = floor(clip.xy / clip.w * halfRes + 0.5) / halfRes * clip.w;
    }
    gl_Position = clip;

    vUV = aUV;
    vWorldPos = worldPos.xyz;
    vWorldNormal = worldNormal;
    vBakedLight = aColor;

#ifdef STYLE_GOURAUD
    vec3 L = normalize(uLightDir);
    vec3 g = mix(uGroundColor, uSkyColor, worldNormal.y * 0.5 + 0.5);
    const float INV_PI = 0.31830989;
    g += uLightColor * INV_PI * max(dot(worldNormal, L), 0.0);
    for (int i = 0; i < DUST_MAX_POINT_LIGHTS; i++) {
        if (i >= uPointLightCount) break;
        vec3 toL = uPointLightPos[i] - worldPos.xyz;
        float dist = length(toL);
        float range = max(uPointLightRange[i], 0.001);
        float win = clamp(1.0 - pow(dist / range, 4.0), 0.0, 1.0);
        float atten = win * win / (dist * dist + 1.0);
        g += uPointLightColor[i] * uPointLightIntensity[i] * atten * INV_PI
            * max(dot(worldNormal, toL / max(dist, 1e-4)), 0.0);
    }
    vGouraud = g + aColor;
#endif

    float d = length(viewPos.xyz);
    float distFog = clamp((d - uFogStart) / max(uFogEnd - uFogStart, 0.001), 0.0, 1.0);
    float heightFog = uHeightFogDensity
        * exp(-max(worldPos.y - uHeightFogBase, 0.0) * uHeightFogFalloff)
        * clamp((d - 5.0) / 70.0, 0.0, 1.0);
    vFogFactor = 1.0 - (1.0 - distFog) * (1.0 - clamp(heightFog, 0.0, 1.0));
}
