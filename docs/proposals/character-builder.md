# Character builder

Status: first slice approved 2026-12-19; the other sliders, then hair, brows and lashes, added 2026-12-20. Branch `character-builder`.

## Why

Humanoid characters are a common need and take a long chain of outside tools. Generated
(image to 3D) characters are one fused mesh that deforms badly. A parametric human has clean
joints by construction. The prototype (Blender and MPFB behind a web page) worked but took
about 3 seconds per change; the goal is to see every change at once.

## Approaches

| | Trade-off |
|---|---|
| **Native, blended on the CPU (chosen)** | No Blender. The renderer already sends the whole mesh each frame, so nothing new on the GPU; the agent's tools and the tab share one crate. |
| Native, blended in a GPU shader | Faster with many targets at once, but a second path to keep in step with the CPU one that export and the agent need. Revisit only if blending is measured to be slow. |
| Keep Blender, talk to it live | Least new code, but needs Blender installed and is never instant. |

## Design

- `wundur-human` (no UI): the packed body, shape blending, joints, retargeting, and the
  `.character.json` file. Written from MakeHuman's data formats; none of MPFB's GPL code.
- The tab (`character_view` in `wundur-app`) draws on its own thread with the GPU renderer.
- Joints are defined by body vertices, so the skeleton follows the shape. Clips are retargeted
  as they play, so a slider moved mid-animation shows at once.
- Always clothed: a suit is painted on the body's texture (so it can't clip), and the body is
  smoothed under it. No genital targets. No bust sliders for ages under 18 (the first slice starts at 18).
- Sliders are limited together where several at once distort the body.

## Licences

- Base mesh: CC0, stated in `base.obj`. Targets, rigs and weights: CC0 (MPFB `LICENSE.md`,
  section C; the Mixamo weights file says CC0 itself). System skins: CC0, stated in each file.
- Community garments are mixed: CC-BY needs credit, AGPL ones are left out.
- Mixamo clips are not bundled: the person picks their own GLB.

## First slice

1. Pack the data (`examples/pack.rs`), checked against Blender and MPFB's own result.
2. Shape, joints, retargeting, file; tests for each.
3. The tab: age, weight, muscle, waist, head size; play and scrub clips from a GLB.
4. Frame times and close-ups of elbows, wrists and hips.

Not in it: clothes, hair, export, agent tools, children.

## The sliders

44, in four groups, all in one table (`SLIDERS` in `doc.rs`) that the packer, the body, the tab
and the file read. A new detail slider is a line there and a run of `examples/pack.rs`.

- Alone, every slider has its whole range. What others are set to can stop one (a waist on a
  thin body, legs on a tall one), and a group is eased off when many of its sliders are far
  out. The tab says which, and the file keeps what was asked for.
- Adults: age starts at 18, and near it neither the face nor the height can be made younger.
- Three CC0 skins are mixed by heritage; the skin tone leaves the suit alone.
- The body is a woman's. A man's needs its targets and skins packed and a slider.

## Hair, brows and lashes

Added 2026-12-20: 10 hair styles, 12 brows and 4 lashes, in `data/wear.bin`
(`examples/pack_wear.rs`, which refuses a file that doesn't say it is CC0; `src/wear.rs`).

- They are refitted to the shape with MakeHuman's own maths and move with the bones under them.
  Long hair follows the head stiffly: nothing swings.
- The pictures are kept as light and dark only, evened out, and the colour chosen is laid on
  them. The braid's was painted for black hair and stays a little streaky when blond.
- Brows take a darker shade of the hair's colour until they are given their own.
- In the file: `"wear": { "hair": { "id": "braid01", "color": "#211c1d" }, "lashes": null }`.

## Skin details

Added 2026-12-20: wrinkles, freckles and how dark they are, moles, blush and tired eyes
(`examples/pack_skin.rs`, `src/skin.rs`), laid on the mixed skin and never on the suit.

- Wrinkles are what MakeHuman's CC0 old skins have that the young ones haven't, kept as light
  and dark so they suit any skin. They come with age from 35; the slider adds or takes away.
- Freckles and moles are made by us: a fixed list with a rank each, so a slider adds to the
  ones already there.
- They are painted, with no shape under them: light doesn't catch in a wrinkle.

## Later, in order

Clothes with credits; a man's body; GLB export; FBX export (tested in Unity); agent tools.
