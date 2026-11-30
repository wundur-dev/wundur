# Voxel models: the `.vox.json` format and the GLB export

Wundur's voxel tools (`voxel_new`, `voxel_edit`, `voxel_palette`, `voxel_view`,
`voxel_export`) keep a model in a `.vox.json` file in the project. This is its format, for
anyone reading or writing one outside the tools, and how the GLB export places things. The
reader and writer are `crates/wundur-voxel/src/model.rs`; the export is `sheets.rs` and
`glb.rs` beside it.

## Coordinates

- A model is a box of `size = [x, y, z]` voxels, each `voxel_size` metres on a side.
- Coordinates are whole voxels from the box's lowest corner: **x right, y up, z towards the
  front**. The front is +Z, glTF's convention, so a model's front faces the camera in a "front"
  view.
- Voxel `(x, y, z)` fills `[x, x+1) × [y, y+1) × [z, z+1)`. Shape ops test voxel centres
  (`x + 0.5`, ...).

## The file

```json
{
  "format": "wundur-voxel",
  "version": 1,
  "name": "crate",
  "voxel_size": 0.0625,
  "size": [16, 16, 16],
  "palette": [
    { "name": "plank", "color": "#a8743f", "kind": "solid", "roughness": 0.8 },
    { "name": "lamp", "color": "#ffc35a", "kind": "emissive", "strength": 1.0, "roughness": 0.8 },
    { "name": "glass", "color": "#bfe3ff60", "kind": "glass", "roughness": 0.8 }
  ],
  "parts": [
    { "name": "body", "parent": null, "pivot": [8, 0, 8], "voxels": "<base64>" },
    { "name": "lid", "parent": "body", "pivot": [8, 15, 0], "voxels": "<base64>" }
  ],
  "points": {
    "handle": { "at": [8, 16, 15], "part": "lid" }
  }
}
```

- **`format`, `version`:** a reader refuses a file without `"format": "wundur-voxel"`, and
  refuses versions above the one it knows. Version 1 stays readable when the format grows.
- **`size`:** each side 1 to 256 voxels, at most 256³ voxels in all.
- **`palette`:** up to 255 entries. Entry `i` (from 0) is **palette index `i + 1`**; index 0 is
  empty. `color` is `#rrggbb`, or `#rrggbbaa` for glass. `kind` is `solid`, `emissive` (with
  `strength`, 0 to 10) or `glass` (see-through by its alpha). `roughness` runs from 0 (shiny) to
  1 (matte). Names are 1 to 48 of `a-z 0-9 _ -`.
- **`parts`:** 1 to 32. Names follow the same rule and are unique. A `parent` must be listed
  before its child. `pivot` is in voxels (fractions allowed), **absolute in the box**, not
  relative to the parent.
- **`voxels`:** every part covers the **whole box**. The data is base64 of run-length pairs:
  - a run length, as an unsigned LEB128 varint (7 bits a byte, low bits first, top bit set
    when more bytes follow);
  - then one byte, the palette index (0 = empty).

  Voxels run **x fastest, then z, then y**: index `(y * size_z + z) * size_x + x`. A run may
  cross row and layer ends. The runs must add up to exactly `size_x * size_y * size_z`. A
  palette index above the palette's length is an error.
- **`points`:** up to 64 named positions, in voxels, absolute in the box. A point with a `part`
  moves with that part.
- **`source`** (optional): `{ "script": "voxel/hq.js", "params": { "levels": 3 } }` when
  `voxel_script` built the model from a script file. The script plus its params are the
  model's real source and the voxels are their output: `voxel_script` with `rebuild: true`
  (and other params) builds it again from empty. A model edited by hand after that still
  carries its `source`; rebuilding replaces those edits.

## The GLB export

- 1 unit = 1 metre, Y up, front +Z.
- The model's origin is the **middle of the box's floor**: voxel point `(size_x / 2, 0,
  size_z / 2)`. The model stands on y = 0.
- **Each part is a node.** Its translation is `(pivot − parent's pivot) × voxel_size`. A root
  part's "parent's pivot" is the floor middle. Its mesh's vertices are relative to its own pivot,
  so turning the node turns the part about its pivot.
- **Each point is an empty node** with `extras: { "point": true }`. It's a child of its part's
  node, placed relative to that pivot, or a root node relative to the floor middle when it has
  no part.
- **Surfaces:** one material for solid and glowing voxels. Glass gets a second material, with
  `alphaMode: BLEND` and double-sided, only when the model has glass.
  - The **sheets** mode (default) covers each flat surface with as few quads as it can,
    whatever their colours, and bakes the voxel colours into an atlas: one pixel per voxel
    (`texel` makes it more), with a pixel of padding round each patch. The sampler asks for
    nearest filtering and clamping.
  - The **palette** mode merges only faces of one colour, onto a one-row palette texture.
  - Glowing voxels add an emissive texture. Where a quad's edge meets the corners of smaller
    quads, those corners are added to the edge, so no cracks open.

## Scripts

`voxel_script` runs JavaScript (QuickJS, sandboxed: no files or network, 20 seconds, 64 MB)
against a model. The shapes are functions that apply at once, so `get(x, y, z)` sees what the
script has built so far. Params become globals, and `W`, `H`, `D` and `VOXEL` give the box. See
the tool's description for the full list. An error names the script line and leaves the model
as it was. `rand()` is seeded (`params.seed`), so a script and its params always give the same
model.

## Building cheap models

In sheets mode, **colour is free and shape costs faces**. A painted crate is 12 triangles; the
same crate with its planks carved in is hundreds. So: **sculpt the silhouette, paint the
detail.**

- Diagonals built as voxel staircases cost the most, because every step is two more faces.
- Open lattices cost the most after diagonals, because every hole adds four inner faces.
- Paint those details onto solid shapes where the silhouette doesn't need them.
- Round shapes at 1/16 m are dense too. Use a coarser `voxel_size` for big round things.
