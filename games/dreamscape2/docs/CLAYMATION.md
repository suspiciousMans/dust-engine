# Claymation look (Garden trial level)

The Garden dream is rendered as a claymation miniature set. This is our own look,
built from general stop-motion and clay-rendering guides, not copied from any film.

## References

- School of Motion, "Claymation in Cinema 4D": https://www.schoolofmotion.com/blog/claymation-cinema-4d
- Z. Arnold, "Clay Rendering" report: https://zar67.github.io/Portfolio/assets/ClayRendering/ClayRendering-Report.pdf
- Storm the Castle, stop-motion lighting: https://stormthecastle.com/stop-motion-animation/advanced-topics-in-stop-motion-animation-part-4-lighting.htm
- No Film School, how to shoot miniatures: https://nofilmschool.com/how-to-shoot-miniatures
- NFB stop-motion studio, creative set design: https://eclass.aegean.gr/modules/document/file.php/511154/NFBstopmotion_studio/06_CreativeSetDesign.pdf
- 80.lv, procedural clay-doh shader: https://80.lv/articles/procedural-clay-doh-shader-made-in-blender
- Greyscalegorilla, stop-motion claymation effects: https://greyscalegorilla.com/how-to-create-stop-motion-claymation-effects-in-cinema-4d/

## What we took, and where it lives

| Guide says | In the game |
| --- | --- |
| Animate on twos (12 fps), uneven hand-keyed timing | `scene.rs`: time stepped at 12 fps, ~18% of steps hold the last pose; hands `update_on_twos` |
| Surface = big squeeze lumps + tool/finger marks + fine grit | `mesh.frag` clay block: layered height (lumps, dents, faint whorls, grit), screen-space bump |
| Crevices duller and dirtier | cavity term darkens and desaturates dents |
| Matte, wide very low specular, no reflections | sheen `pow 6 x 0.06` |
| Fake subsurface: lift shadows 10-20% | `clay * 0.12` self-lift plus warm terminator band |
| Each frame re-poked: boil, re-lit flicker | `mesh.vert` boil/squash per 12 fps step; 4% per-object flicker |
| Three-point light; set lit brighter than expected | key wrap, fill, cool back light; ambient x1.3 |
| Soft contact shadows under puppets | `draw_clay_shadows` stacked discs |
| Handmade set colours, not neon | chalked palette, warmed practical lights, mist as cotton wool |
| Miniature camera: shallow focus | tilt-shift in `post.frag` (`Grade::tilt`) |
| Film: grain, gate weave, exposure flicker | `Grade::reel`, grain cap 0.18 |

Try it: `DREAMSCAPE_SCREEN=play DREAMSCAPE_THEME=Garden`. Other dreams via `DREAMSCAPE_CLAYLEVEL=Theme`.

## Second pass: the set, not just the surface

Shading alone didn't read as claymation, so the Garden is now shot like a tabletop set:

- Daylight studio set: painted blue backdrop, warm cream air, warm key lamp; no night tint or dark pool of sight.
- Photographed, not rasterised: full resolution, no colour banding or dither, no vertex snap.
- Rounder shapes: clay parts' normals bend toward their centre, so edges read as soft rolled shoulders.
- Stronger miniature focus (tilt-shift band twice as strong and narrower).
- The camera moves on twos too, a pose at a time (off with reduced motion).

Target image: `tools/blender/clay_reference.py` renders a small clay set physically (Cycles, plasticine
material, area lights, shallow depth of field) to compare the game against.
