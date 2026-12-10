// "Noir" style: hard-boiled black and white. A near-binary light/shadow
// terminator, deep shadows, a hot specular and a strong back rim so
// silhouettes read against darkness. The composite desaturates, crushes
// contrast and adds grain and a vignette (keep_red leaves red accents).
//   uStyleA: x = terminator width (0.01 = razor, 0.3 = soft),
//            y = spec power, z = spec strength, w = rim strength
//   uStyleB: x = unused, y = ambient (shadow fill) scale
void main() {
    vec4 base = dustBase();
    vec3 albedo = base.rgb;
    if (uUnlit == 1) {
        FragColor = dustFinish(albedo + uEmissive, base.a);
        return;
    }
    vec3 N = dustNormal();
    vec3 V = normalize(uCameraPos - vWorldPos);
    float w = max(uStyleA.x, 0.001);
    vec3 color = albedo * mix(uGroundColor, uSkyColor, N.y * 0.5 + 0.5) * uStyleB.y;
    vec3 L = normalize(uLightDir);
    for (int i = -1; i < DUST_MAX_POINT_LIGHTS; i++) {
        vec3 radiance;
        if (i < 0) {
            radiance = uLightColor;
        } else {
            if (i >= uPointLightCount) break;
            radiance = dustPointLight(i, L);
        }
        float ndl = dot(N, L);
        float lit = smoothstep(0.0, w, ndl);
        vec3 H = normalize(L + V);
        float s = pow(max(dot(N, H), 0.0), uStyleA.y) * uStyleA.z * (1.0 - 0.8 * uRoughness);
        color += radiance * INV_PI * lit * (albedo + s);
    }
    float rim = pow(1.0 - max(dot(N, V), 0.0), 3.0);
    color += uLightColor * INV_PI * rim * uStyleA.w * smoothstep(0.0, 0.3, -dot(V, normalize(uLightDir)) + 0.3);
    color += albedo * vBakedLight + uEmissive;
    FragColor = dustFinish(color, base.a);
}
