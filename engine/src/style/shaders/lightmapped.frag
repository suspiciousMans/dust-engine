// "Lightmapped" style: the mid-2000s PC look. Baked light (vertex colour,
// standing in for a lightmap), wrapped "half-Lambert" diffuse so nothing
// goes pitch black, Blinn-Phong highlights, a sky/ground ambient term and a
// Fresnel-weighted fake environment reflection. Pair with bloom.
//   uStyleA: x = spec power (rough), y = spec power (smooth),
//            z = spec strength, w = 1 for half-Lambert diffuse
//   uStyleB: x = rim / env reflection strength, y = ambient scale
void main() {
    vec4 base = dustBase();
    vec3 albedo = base.rgb;
    if (uUnlit == 1) {
        FragColor = dustFinish(albedo + uEmissive, base.a);
        return;
    }
    vec3 N = dustNormal();
    vec3 V = normalize(uCameraPos - vWorldPos);
    float rough = clamp(uRoughness, 0.0, 1.0);
    float metal = clamp(uMetallic, 0.0, 1.0);
    float power = mix(uStyleA.y, uStyleA.x, rough);
    vec3 specTint = mix(vec3(1.0), albedo, metal);
    float specK = uStyleA.z * (1.0 - 0.8 * rough);
    vec3 diffuse = albedo * (1.0 - 0.7 * metal);

    vec3 color = vec3(0.0);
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
        float wrap = 0.5 * ndl + 0.5;
        float d = uStyleA.w > 0.5 ? wrap * wrap : max(ndl, 0.0);
        vec3 H = normalize(L + V);
        float s = pow(max(dot(N, H), 0.0), power) * step(0.0, ndl);
        color += radiance * INV_PI * (diffuse * d + specTint * s * specK * 2.0);
    }

    vec3 ambient = mix(uGroundColor, uSkyColor, N.y * 0.5 + 0.5) * uStyleB.y;
    color += albedo * (ambient + vBakedLight);

    float fres = pow(1.0 - max(dot(N, V), 0.0), 5.0);
    vec3 R = reflect(-V, N);
    vec3 env = mix(uGroundColor, uSkyColor, smoothstep(-0.2, 0.6, R.y)) * 1.5;
    color += env * specTint * mix(fres * uStyleB.x, 0.8, metal) * (1.0 - rough);
    color += uEmissive;
    FragColor = dustFinish(color, base.a);
}
