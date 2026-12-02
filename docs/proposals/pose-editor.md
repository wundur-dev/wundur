# Model & Pose editor

Status: proposal, 2026-12-02. Branch `pose-editor`.

## The goal

The aim is an editor where someone with no 3D experience takes a jointed model, hangs props on
it, poses it, animates it, and exports a standard GLB that any engine plays with its own
animation player. Mixamo is the comparison: it works everywhere because it writes standard
files, but it can't handle props as separate pieces. This editor can.

The prototype is the Fort Ruckus pose editor (`tools/poses.js`, `src/soldier-anim.js`,
`src/hold-fit.js`). Its interaction rules are kept as they are:

- Click a box to select a piece, and only that piece's handles show.
- Each piece gets a small card in plain words.
- Handles are three arrows plus one ring.
- Undo and redo work everywhere.
- A grip never breaks by accident.
- A hand out of reach gets a warning; the pose is never blocked.
- Words, not jargon.

## What the prototype tells us

The prototype is specific to the trooper in four ways, and each one has to become general:

| In the prototype | In the editor |
|---|---|
| Fixed joints (`arm-l`, `forearm-l`, ...) and fixed measurements (`TROOPER`: shoulder, upper, fore) | Read from the model's hierarchy: a limb is a chain of two bones ending in a hand or foot, and its lengths come from the pivots. Names are hints, never required. Voxel names (`arm-l > forearm-l`) and parts-kit names (`upper_arm_L > forearm_L > hand_L`) both work, and so does a model that uses neither. |
| One prop (the rifle) and four fixed stances | Any number of props, each attached to a point. Stances and moves are named by the person. |
| Legs, walking, crouching and recoil are code | Legs are posed like arms (one ring per joint, or the foot dragged with the knee following). A walk is a move with keys. |
| Plays its moves at runtime (`animateSoldier`) | Bakes them into clips. No runtime library ships. |

The two pieces of maths carry over unchanged: two-bone reach with a pole (`reach`), and the
two-point fit with a "magazine down" hint (`fitTwo`, `bestGuess`).

## How it's built

**Decided 2026-12-02: native first.** The owner chose a native editor over a web-view page.
That needs a GPU renderer in gpui first; the model view gains from it too.

### Getting GPU frames into gpui

- gpui's `surface()` element only takes YUV 4:2:0 video buffers (its Metal renderer asserts
  that format). Converting to 4:2:0 would smear colour across voxel edges and the thin lines of
  the handles, so zero-copy into a gpui element is out.
- A Metal layer laid over the window, the way the web view is, would bring back the web view's
  limit: gpui menus and tooltips can't draw over it.
- **Chosen: render offscreen with wgpu (Metal on macOS, DX12 or Vulkan on Windows), read the
  frame back, and show it as an image** the way the model view shows CPU frames now. On Apple
  silicon the read-back is a copy within shared memory, about 4 MB a frame at 1200×900.
  wgpu 30 is already in the lock file (gpui's other backend uses it), so no new large
  dependency.
- It goes in behind the model view's existing `FrameRenderer` trait as `GpuRenderer`, so the
  model view switches to it too (full-size frames while turning, not the smaller stretched
  ones). The CPU renderer stays for `look_at_model` and as the fallback when there is no GPU.

### The parts

1. **`wundur-render` GpuRenderer**: the same `Scene` and `Look` as the CPU renderer (so the
   editor matches what the agent sees), and node transforms per frame for posing. Also overlay
   drawing: outline boxes, arrows, rings and balls, depth-tested or drawn on top.
2. **`wundur-pose`** (a new crate, no UI):
   - rigs found from a node hierarchy;
   - stances and moves;
   - two-bone reach;
   - fit to hands and best guess;
   - easing between keys;
   - the clip baker;
   - the `.pose.json` reader and writer;
   - writing the final GLB with animation channels. GLB writing stays next to the voxel
     export, so atlas, materials and points come through exactly as `voxel_export` writes them.

   It's Rust, so the editor and the agent's tools share it directly.
3. **The editor tab** (`wundur-app`):
   - the 3D view from GpuRenderer;
   - picking by casting rays against the part boxes and handles on the CPU (cheap at these
     sizes);
   - handles that drag along an axis or round a ring;
   - gpui cards, the step bar and the timeline. These are ordinary gpui, so menus and tooltips
     work over everything.
4. **Agent tools** (phase 2): `pose_open`, `pose_stance`, `pose_move`, `pose_export`, in the
   same style as the voxel tools. This follows the agreed asset-tools direction: agent tools
   first, and the person refines.

### Order

- **Phase 0 (new): the GPU renderer.** GpuRenderer behind `FrameRenderer`, the model view on it,
  a frame-time check, and the CPU fallback.

  Done on this branch. One GPU device is shared by every tab, with 4× multisampling. Measured
  at 1200×900, including the read-back:

  | Model | GPU | CPU |
  |---|---|---|
  | The trooper (712 triangles) | 1.2 ms | 11 ms |
  | A textured PBR raptor (18,814 triangles) | 2.1 ms | 15 ms |

  The two renderers' pictures match (`examples/gpu_compare.rs`, and a test that compares them
  pixel by pixel). The overlay handles come with phase 1, where they're used.
- **Phase 1:** wundur-pose and the editor tab on top of it.

## The files

**The pose source**, `<name>.pose.json`, saved next to the GLB:

```json
{
  "format": "wundur-pose", "version": 1,
  "model": "trooper.vox.json",
  "props": [{ "name": "rifle", "model": "rifle.vox.json", "part": "rifle", "on": "body" }],
  "holds": { "hand-r": { "prop": "rifle", "point": "grip" }, "hand-l": { "prop": "rifle", "point": "support" } },
  "stances": {
    "aiming": {
      "props": { "rifle": { "at": [0, 0.7, 0.3], "turn": [0, 0, 0, 1] } },
      "hands": { "hand-r": "on-prop", "hand-l": "on-prop" },
      "elbows": { "arm-l": [0.2, -0.3, -1] },
      "joints": { "head": [0.15, 0.1, 0] }
    }
  },
  "moves": {
    "draw": { "keys": [{ "t": 0, "stance": "slung" }, { "t": 0.35, "stance": "over-shoulder" }, { "t": 0.8, "stance": "ready" }], "loop": false }
  }
}
```

- Positions are in metres in the model's frame, not in voxels, so a GLB model and a voxel model
  read the same way.
- A key either names a stance or carries its own pose. A move with five keys doesn't need five
  named stances.

**The exported GLB:**

- Clips: one per move, plus a one-frame clip per stance. Baked at 30 frames a second with the
  reach solved on every frame, so hands stay on the prop through the whole move. Rotations and
  translations go on the nodes that move.
- Skinned models: animating joint nodes is the same as animating rigid parts, so a parts-kit
  model (one skin, joints as nodes) poses and exports the same way.
- Props become ordinary nodes, keyframed like the arms.

## Where I'd push back

1. **"Hang a different weapon on the same point and the clips still work" is only half true.**
   (Agreed 2026-12-02: socket at the grip.)
   - A clip moves the prop's node. If a game swaps in a shorter gun, the main hand is still
     right, provided the new gun's grip sits where the old one's did, but the support hand
     lands where the old gun's handguard was.
   - The plan: export each prop under a socket node placed at its grip, with the prop's own
     mesh offset so its grip sits on the socket. A game then hangs any weapon on
     `rifle-socket` with that weapon's grip at the origin. The main hand stays exact; the
     support hand is approximate.
   - The docs will say so plainly. Getting the support hand exact on any weapon needs reach
     solved at runtime, which is outside "no runtime library".
2. **Walking is now authored.** The prototype's walk cycle and crouch are code. Here they become
   moves with keys, which is more work for the person. Phase 2 should ship presets for Walk and
   Crouch built from the rig, and the agent can make them too.
3. **Who checks the acceptance tests.** "A first-time user poses Aiming in under two minutes
   without help" is something I can't measure. I'll make the flow and the presets, and the owner
   (or someone new to it) runs the test. "Plays in Three.js's stock AnimationMixer" and "opens
   in Blender with the clips" I can check myself with a small page and Blender's command line.
4. **Leave out until asked:**
   - clip blending or layering;
   - per-key easing curves (keys ease in and out, the same for all);
   - root motion;
   - retargeting a move from one model to another. That last one is the real Mixamo trick and
     worth a later phase.

## The known issue: attach points

What the files say now:

- In `.vox.json` a point is **absolute in the box**.
- In the GLB it's an empty node, a **child of its part's node, measured from that part's
  pivot**.

The GLB is correct glTF, and I checked: the current rifle GLB nests grip, support and muzzle
under the `rifle` node. The prototype's loader comment ("parented to the root") describes an
older export. What goes wrong is a reader taking a point's `translation` as model-relative.

The fixes:

- `docs/voxel-format.md` gets a "Reading points" section: use the node's world transform, never
  its own translation alone. It will include a three.js and a Godot line.
- The editor and wundur-pose always place props by world transform.
- Each point node gets `extras.part` naming its part, so a reader can see what it's measured
  from.

One gotcha found on the way: a prop model exported from a script that never used the default
part keeps an empty `body` node above its real part, and the rifle GLB has one. It's harmless,
but it confuses readers. The export could leave out an empty root part that has no points.

## The UI

**Each step only shows what it needs.** Three steps along the top of the tab:

- **Model**: open, add a prop, pick its point.
- **Pose**: stances.
- **Move**: moves.

**The pieces.** Each piece has a faint box. Hovering brightens it, and clicking selects it and
shows only its handles. These are the prototype's boxes, now sized from each part's voxels or
mesh bounds, not hand-typed.

**The cards:**

- Hand: On the prop / Placed / Relaxed.
- Prop: Hands come with it; Fit to hands; Best guess.
- Elbow or knee: drag it.
- Head and hips: one ring.

**Moves.** One line with a dot per key. Drag a dot to retime it, add or remove keys, a speed
slider down to 0.1×, and a loop toggle.

**Presets.** Slung, Ready, Aiming and Crouch are rules on the rig (as in `bestGuess`), so they
work on any humanoid that has a prop with grip points.

**Phase 3, a tower with a turret.** There are no hands, so the cards only offer turning the
turret. Nothing in the code is humanoid-only except the presets.

## Phases

0. **GPU renderer.** GpuRenderer behind `FrameRenderer`; the model view uses it; overlay lines and
   handles; frame time measured.
1. **Pose a stance.** The tab, Model and Pose steps, the trooper and rifle, stances, fit, best
   guess, undo and redo, save `.pose.json`. Also the attach-point doc fix.
2. **Moves and export.** Keys, the timeline, the clip baker, the GLB with clips, and the
   agent tools. Checked in a stock three.js page and in Blender.
3. **Any model.** Rig detection from the hierarchy, a zombie with a club, a tower with a turret,
   and a parts-kit skinned figure as the stretch case.
4. **Light voxel touch-ups** (later).

## Coordination

The parts-kit session (branch `parts-tools`) works only in `poc/parts-model` and plans nothing
in the crates this touches. Its figures are one skin with joints as nodes (hips > spine > chest
> head, upper_arm/forearm/hand, thigh/shin/foot, `_L`/`_R`). Names vary by script, so limbs are
found from the hierarchy, not from a list.
