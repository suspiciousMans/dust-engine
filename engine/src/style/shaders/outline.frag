// Outline pass (inverted hull): a flat colour, fogged like the mesh it
// outlines. Linked with mesh.vert built with STYLE_OUTLINE.
in float vFogFactor;
out vec4 FragColor;
uniform vec4 uOutlineColor;   // linear rgb, alpha
uniform vec3 uFogColor;
uniform float uFadeOut;
void main() {
    FragColor = vec4(mix(uOutlineColor.rgb, uFogColor, vFogFactor),
                     uOutlineColor.a * (1.0 - uFadeOut));
}
