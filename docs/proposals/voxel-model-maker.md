# Proposal: a voxel model maker

Status: proposal for the owner to read. Written 2026-11-30. Nothing here is built yet.

## The idea in one paragraph

The agent builds a game asset out of small voxels (down to 1/16 m) with a set of shape tools,
looks at it from fixed angles, and fixes what's wrong. The person opens the same model in an
editor tab and tweaks it by hand, layer by layer like an old icon editor, or by clicking faces in
a 3D view. Export turns it into a GLB built from **block sheets**: each flat surface becomes one
large quad with the voxel colours baked into a texture, so the file is a handful of triangles and
a small atlas, not thousands of tiny cubes. Image generation feeds it: a palette from concept art,
a first shape carved from front, side and top views, and later surface detail finer than the
voxels.

## Why

- **Voxels suit a whole class of game assets.** Props, crates, barrels, weapons, building kits,
  towers, trees, stylised scenery. They're quick for an agent to build and to change, they
  read clearly, and a kit stays in one style when every piece shares a palette and a voxel size.
  That's the pitch for city builders and tower defence.
- **Agents can build them reliably.** A voxel model is a grid. The agent places shapes by
  coordinates and checks the result from fixed views, which it does well. The hosted
  image-to-3D flow gives organic shapes. This gives exact, editable, low-poly ones.
- **The person can finish the job.** A generated mesh is hard to touch up. A voxel model is
  easy to fix: recolour a face, thicken a handle, remove a stray block. The agent proposes and
  the person tweaks, and both work on the same file.
- **It's all local.** Building and exporting cost nothing. Only the image steps spend.

Where voxels don't do well, and where this isn't the tool: organic characters, smooth curves at
small sizes, and anything thinner than about two voxels. An earlier test with another voxel
engine showed that: curves at 1/4 m read well, but a 1/8 m cannon barrel came out as a blob.

## What exists today

- **`wundur-render`**: the CPU renderer behind `look_at_model` and the 3D view tab, with its own
  glTF loader (`crates/wundur-render/src/gltf.rs`). The view keeps drawing behind
  `FrameRenderer` (`crates/wundur-render/src/view.rs:23`) so a GPU renderer can replace it.
- **`look_at_model`**: the agent checks any GLB from fixed angles (`crates/wundur-core/src/model_look.rs`).
- **`ask_to_choose` and `present_card`**: the agent shows the person variants and asks.
- **`make_image` and `edit_image`**: concept art and views.
- **No GLB writer.** `wundur-render/src/export.rs` writes OBJ zips only.

Nothing comes from another engine. The crate is written fresh for Wundur, under Wundur's
Apache-2.0 licence.

## The model

A new crate, `wundur-voxel`, with no UI:

- **A bounded grid per part.** Each voxel is a palette index (one byte, 0 is empty). The voxel
  size is set per model, 1/16 m by default (1/4 and 1/8 m too), so a kit can agree on one. A
  part is at most 256 voxels on a side (16 m at 1/16 m), stored dense or in 16³ bricks when
  mostly empty. A 4 m prop at 1/16 m is 64³, about 262 KB.
- **A palette** of up to 255 entries: colour, plus a material kind (solid, emissive with a
  strength, see-through with an alpha) and roughness. Kits share palettes.
- **Parts** with names, parents and pivots, so a door swings, a turret turns and a rig has
  something to hold. **Points** are named positions (`muzzle`, `grip`, `door_hinge`) that export
  as empty nodes.
- **Undo** as a list of changes per step. A batch of agent edits is one step.
- **The file:** `<name>.vox.json` beside the GLB, a JSON header (palette, parts, points, voxel
  size) with each part's voxels run-length encoded. It's the source; the GLB is built from it.
  MagicaVoxel `.vox` import and export can come later, since many people already have art in it.

## The agent's tools

Few tools with batches, so a build is a handful of calls:

- `voxel_new { name, voxel_size, bounds, palette? }`
- `voxel_edit { model, ops: [...] }`: one undo step. Each op is `add`, `subtract` or `paint`
  with a shape: `box`, `sphere`, `ellipsoid`, `cylinder`, `cone`, `torus`, `lathe` (spin a 2D
  profile around an axis), `extrude` (a 2D polygon pushed along an axis), `line` (with a
  thickness), or `voxels` (a list). Each op can be `hollow` and can be mirrored in X, Y or Z.
  Plus `copy` (a box to another place, rotated in 90° steps), `part` and `point`.
- `voxel_palette { model, set?, from_image? }`: edit the palette, or take 8 to 16 colours from a
  picture.
- `voxel_view { model, views?, overlay? }`: pictures from fixed angles (front, side, top, three
  quarter) with an optional voxel grid and coordinates, drawn from the edit mesh without exporting.
- `voxel_export { model, mode?: "sheets" | "palette", texel? }`: writes the GLB and reports
  triangles, atlas size and warnings. The agent then checks it with `look_at_model`.

The tools go through the app when the model is open in the editor, so the person sees each edit
land and the agent's edits sit in the same undo list as theirs. When it isn't open, they work on
the file.

## Images

1. **Palette from concept art.** `make_image` the asset, then `voxel_palette from_image`. The
   whole kit draws from the same few colours.
2. **Carving from views.** Front, side and top images (the hosted flow already makes views cut
   from one sheet) carve a first shape: keep the voxels inside all three silhouettes, then
   colour the surface from the nearest view. The image model does the design, the voxels make
   it clean, and the agent and the person tidy it up. This is the strongest fit for image
   generation here.
3. **Sheet detail (later).** Because export bakes surfaces into a texture anyway, a sheet's
   texture can hold detail finer than the voxels: the shape modelled at 1/8 m, the surface
   painted at 1/32 m or projected from the views. That gets around small details turning into
   blobs.

Tiling textures per voxel are not part of this. They looked busy at small sizes in the earlier
test. Flat colours are what voxel art does well.

## The editor

A dock tab, `VoxelEditor`, with two views of the same model side by side:

- **Layers**: one slice of the grid at a time, along X, Y or Z, drawn as a flat grid like an icon
  editor. Pencil, eraser, fill, line, rectangle, eyedropper and the palette, with the layer below
  faintly shown underneath. This is plain GPUI drawing, no 3D.
- **Orbit**: the model in 3D. Click a face to add a voxel on it, Option-click to remove,
  paint mode to recolour, drag to select a box. A mirror toggle applies every edit on both sides.
- A parts list, the palette, undo and redo, and Export.

**Drawing on the GPU.** The orbit view needs to stay smooth while voxels change under the mouse.
Two routes:

1. **Offscreen GPU rendering read back into an image** that GPUI shows, behind
   `FrameRenderer`. It reuses the view, and menus, tooltips and overlays still draw on top.
   Reading the pixels back costs a few milliseconds a frame at full Retina size, which is fine
   for an editor.
2. **A native Metal view in the window**, like the web view panel. No copying, but GPUI can't
   draw over it (the same limit the web view has with menus).

Start with 1 and move to 2 only if it's too slow. The hover highlight, grid and selection box
are drawn in the GPU pass. Finding the voxel under the mouse is a ray walk through the grid on
the CPU, so it never waits for the GPU.

**The edit mesh isn't the export mesh.** While editing, only the 16³ bricks an edit touches
are re-meshed, which keeps clicks instant. The block-sheet bake runs once, at export.

## Export: block sheets

For each part:

1. Find every voxel face that faces empty space (or a see-through voxel).
2. For each direction and each plane, cover the visible faces with as few rectangles as
   possible, **ignoring colour**. The rectangles follow the shape, not the paint.
3. Give each rectangle a patch in a texture atlas: one pixel per voxel (or `texel` pixels, for
   sheet detail), with a padding of repeated edge pixels so patches don't bleed into each other
   at a distance. Pack the atlas into a power-of-two square.
4. Fix cracks: where a large rectangle's edge meets smaller ones, split its edge at those points,
   so no thin gaps sparkle through.
5. Write one mesh per material kind (solid, emissive with an emissive texture, see-through with
   `alphaMode: BLEND`), one node per part at its pivot, points as empty nodes, a sampler with
   nearest filtering and Y up, 1 unit = 1 m.

A crate is about 12 triangles however detailed its paint. A wall face with bricks and moss is 2
triangles and a patch of the atlas.

Some engines override the sampler and filter the atlas smoothly, which blurs the pixels. The
export report says so, and the patch padding keeps it from bleeding even then.

The other mode, `palette`, merges faces of the same colour only and points them at a one-row
palette texture. It has more triangles and a tiny texture, for flat-colour styles where texture
memory matters more than triangle count.

## Order of work

1. **The crate, the file, the tools and block-sheet export.** No editor yet, and already useful:
   the agent builds, looks, exports, and the person sees the result in the 3D view tab.
2. **The editor tab** with the layer view, then the orbit view on the GPU.
3. **Images**: palette from art, then carving from views.
4. **Later**: sheet detail, MagicaVoxel import and export, a lower-detail export for distance.

## Questions for the owner

1. **Voxel size per model** (1/4, 1/8, 1/16 m), or always 1/16 m?
2. **Largest part**: is 16 m on a side enough, or do whole buildings need more?
3. **The file**: `<name>.vox.json` beside the GLB, or kept under `.wundur/` out of the person's
   way?
4. **GPU route**: start with the offscreen readback (menus keep working), or go straight to a
   Metal view?
5. **MagicaVoxel import** early, so people can bring art in, or later?
