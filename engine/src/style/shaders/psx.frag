// "PSX" style: early-console 3D. Lighting is computed per vertex
// (STYLE_GOURAUD) and only interpolated here; UVs are affine (AFFINE_UV) and
// vertices snap to a low-res grid (uSnapResolution). The composite pass
// quantises to 15-bit colour with an ordered dither.
//   uStyleA: x = light levels per channel (0 = smooth), y = texture tint
//            boost (the 2x "bright" texture mode), z/w unused
void main() {
    vec4 base = dustBase();
    vec3 albedo = base.rgb * max(uStyleA.y, 0.0);
    if (uUnlit == 1) {
        FragColor = dustFinish(base.rgb + uEmissive, base.a);
        return;
    }
    vec3 light = vGouraud;
    if (uStyleA.x > 0.5) {
        light = floor(light * uStyleA.x + 0.5) / uStyleA.x;
    }
    FragColor = dustFinish(albedo * light + uEmissive, base.a);
}
