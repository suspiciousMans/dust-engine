// "Toon" style: cel shading. Diffuse light is cut into a few flat bands with
// a slightly soft edge, the shadow side is tinted cool rather than black, a
// hard specular spot and a rim light pick out the silhouette. Pair with the
// inverted-hull outline pass (StyleOutline).
//   uStyleA: x = bands (1..8), y = band edge softness (0..0.5),
//            z = specular spot size (0 = none), w = rim strength
//   uStyleB: x = shadow tint (0 = grey, 1 = cool blue),
//            y = shadow brightness (fraction of lit colour)
float band(float t) {
    float bands = max(uStyleA.x, 1.0);
    float x = clamp(t, 0.0, 1.0) * bands;
    float soft = clamp(uStyleA.y, 0.001, 0.5);
    return min((floor(x) + smoothstep(0.5 - soft, 0.5 + soft, fract(x))) / bands, 1.0);
}

void main() {
    vec4 base = dustBase();
    vec3 albedo = base.rgb;
    if (uUnlit == 1) {
        FragColor = dustFinish(albedo + uEmissive, base.a);
        return;
    }
    vec3 N = dustNormal();
    vec3 V = normalize(uCameraPos - vWorldPos);
    vec3 shadowTint = mix(vec3(1.0), vec3(0.55, 0.62, 0.95), clamp(uStyleB.x, 0.0, 1.0));
    vec3 shadowCol = albedo * shadowTint * uStyleB.y * (uSkyColor + uGroundColor + 0.5);

    vec3 color = shadowCol;
    vec3 L = normalize(uLightDir);
    for (int i = -1; i < DUST_MAX_POINT_LIGHTS; i++) {
        vec3 radiance;
        if (i < 0) {
            radiance = uLightColor;
        } else {
            if (i >= uPointLightCount) break;
            radiance = dustPointLight(i, L);
        }
        float lum = max(max(radiance.r, radiance.g), radiance.b);
        vec3 hue = radiance / max(lum, 1e-4);
        float b = band(max(dot(N, L), 0.0) * min(lum, 1.5));
        color += albedo * hue * b * min(lum, 1.5);
        if (uStyleA.z > 0.0) {
            vec3 H = normalize(L + V);
            float spot = smoothstep(1.0 - uStyleA.z, 1.0 - uStyleA.z * 0.8, dot(N, H));
            color += hue * spot * (1.0 - clamp(uRoughness, 0.0, 1.0)) * step(0.0, dot(N, L));
        }
    }
    float rim = smoothstep(0.62, 0.72, 1.0 - max(dot(N, V), 0.0));
    color += albedo * rim * uStyleA.w * (0.3 + 0.7 * max(dot(N, normalize(uLightDir)), 0.0));
    color += albedo * vBakedLight + uEmissive;
    FragColor = dustFinish(color, base.a);
}
