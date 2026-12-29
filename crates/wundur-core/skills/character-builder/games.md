# Into a game

## Before you export

- **Budget.** Ask what the game can carry, or choose: a few people seen close up 30,000 triangles and more, most games 15,000 to 20,000, a crowd 9,000. As they are made people have 35,000 to 60,000. 9,000 is whole from every side at normal size; the nose, the mouth and the edges of a jacket turn angular close up. Less than about 6,000 is hardly possible, 8,500 with speech, and `base_undercut` in separate locks (`lock_separation`) stays near 20,000. The answer says when it can go no lower.
- **Take out what nobody will see**, so the body and clothes get those triangles. What a hat hides, how far the ears and mouth go in, and most of the detail of a shirt under a jacket go by themselves; the rest is yours:

| Setting | Saves | When |
|---|---|---|
| `eye_wet` 0 (character_edit) | 200 to 400, and a see-through mesh for each | anyone not seen in close-up; every drawn style |
| `speech` false (character_export) | 1,000 to 2,000 and some MB | anyone who never talks up close |
| `cut_toned` 0 | up to about 3,000 of hair | hair that is fine without it |

- **`texture`** 1024 for most, 2048 for a hero, 512 for a crowd. The skin's pictures are twice as wide as the number.
- **Animations** by name with commas between them, "Idle, Walk, Sitting, talking"; names with a comma of their own are understood. `character_options` with `what` animations lists them with their speed over the ground. Move the character at that speed or the feet skate; name the character there for its own speeds.

## After you export: look at the file

The live view shows every triangle, extra light and an outline. The file is what they will see.

1. Read the answer: total, triangles for each mesh, size, credits.
2. `look_at_model` on the .glb: `front, left, back`, then `focus` head. Then in Walk and Sitting.
3. Look for a shirt through the jacket at shoulders and back, skin through trousers, jagged hair ends, gaps at the nape.

When cloth comes through: first the savings above, then a closer top (`fit` about -0.6; tighter was no better) with a short sleeve and the jacket a little looser (0.2 to 0.3), then the two in nearly one colour, then 3,000 more triangles. Export again after each.

`look_at_model` draws brows, lashes and lenses that are see-through as cut out, and warns of it. That is no fault of the file.

## What the file doesn't have

The outline, light going into skin (`skin_deep`), the wet shine of eyes as Wundur draws it, and the light along strands of hair. They are the viewer's or belong to a shader. The file has plain colour, normal and roughness pictures, so it looks right in any engine and plainer than in the tab. A drawn look needs a toon shader with an outline in the game.

## Bones

One skeleton with Mixamo's names, in a T-pose, and 26 more bones (`Helper_...`) that keep shoulders, elbows, wrists, hips, knees and ankles full as they bend.

- **Playing the animations in the file:** nothing to do.
- **Playing others (Mixamo, bought, your own) in Unity:** export with `unity_script` true and put the component WundurJoints on the object with the Animator, and on the prefab. It is one script, the same for every character. Without it joints bend worse than with no helpers at all.
- **Playing others elsewhere:** `helpers` false.
- Hair with bones (Waves, long cuts) swings in the file's own animations. With others it needs a spring-bone component.
- Changed the body, the shoes or what is worn? Export again: the animations are fitted to it.

## Unity

- The GLB needs the glTFast package and comes in as Generic. For Humanoid, convert to FBX (Blender), and the animations at 60 frames a second.
- Import the normals; don't let Unity calculate them, or seams show.
- Hair is cut out by its see-through picture: alpha clipping on, about 0.4, and drawn from both sides.
- Blink is a blend shape on Body and Lashes; speech shapes are on Body and Mouth. Set the same weight on both.

## A crowd

Export each once at 9,000 to 12,000, texture 512, `speech` false. Ten people from three outfits, recoloured, with other hair and heights, pass for a crowd. The person in front gets the triangles.
