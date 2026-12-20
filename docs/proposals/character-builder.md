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
- Community hair and clothes are mixed: CC BY ones are in, with credit (see Clothes and
  credits); AGPL ones are left out.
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

Added 2026-12-20: 46 hair styles, 12 brows and 4 lashes, in `data/wear.bin`
(`examples/pack_wear.rs`, `src/wear.rs`).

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

## Clothes and credits

Added 2026-12-20: 19 tops, 21 bottoms, 32 whole-body pieces and 29 pairs of shoes, from
MakeHuman's own clothes and its site's asset packs.

- Which slot a piece belongs in is measured: the packer sends rays out from the skin and sees
  which parts of the body it covers. The table in `pack_wear.rs` has to agree or packing stops.
  Names and tags are not trusted.
- A whole-body piece takes the place of the top and the bottom, and either of those of it.
- Skin under cloth, well away from its edges, isn't drawn, nor is cloth under other cloth: tops
  go over bottoms, and of trousers and boots the one further from the leg is the outer.
- They come in the colours they were made in. A colour chosen is laid on the picture's light
  and dark, so a patterned piece becomes shades of one colour.
- Where no clothes are, the suit stays; under clothes that leave skin bare there is a plain band
  and shorts.
- Shoes lift the character so their soles are on the floor.
- Credits: each item has its author, licence, page and, where it was made after somebody's
  work, whose. The licence is the stricter of what its own file and the pack say; the packer
  refuses anything but CC0 and CC BY. Items that must be credited are listed apart in the menus,
  the tab lists what this character's game must credit (with a button that copies it), and About
  has a Credits tab with everything.
- Left out: items whose own file says AGPL though the pack says otherwise, fan art, what carries
  or looks like a brand, what has over 28,000 triangles, and an open cardigan (a coat).
- Skirts and long gowns follow the legs: a floor-length hem tears into points in a long stride.
  Cloth needs its own bones or simulation for that, which is the game's to do.

## Making one, and the agent's tools

- New Character… in the Files menus asks for a name and opens it in the builder.
- `character_new`, `character_edit`, `character_view`, `character_options` and `show_character`
  (`character_tools.rs` in `wundur-app`) give an agent all the tab can do, and eyes.
- The tab is where the work happens. A change by the agent goes into the open tab (opened if
  need be, never taking the keyboard), shows there at once, is one step the person can undo,
  and is saved together with what the person had moved. The agent's pictures are drawn from
  what the tab holds; `panel` is the person's own view.
- Every answer tells what the person changed since the agent last looked. The agent can undo
  its own changes only.
- A change is made whole or not at all; errors name what there is to choose from.
- A character file written by something else is taken in when the tab is shown, when the agent
  edits it, and at the next tool call, as a step to undo.

## Later, in order

An outer layer (coats, hats); a man's body; GLB export with the credits beside it; FBX export (tested in Unity).
