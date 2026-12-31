# Into a game

## Before you export

- **Budget.** Ask what the game can carry, or choose: a few people seen close up 30,000 triangles and more, most games 15,000 to 20,000, a crowd 9,000. As they are made people have 60,000 to 70,000. 9,000 is whole from every side at normal size; the nose, the mouth and the edges of a jacket turn angular close up. Less than about 3,500 is hardly possible, 5,500 with speech and faces, and `base_undercut` in separate locks (`lock_separation`) stays near 20,000. The answer says when it can go no lower.
- **Take out what nobody will see**, so the body and clothes get those triangles. What a hat hides, how far the ears and mouth go in, and most of the detail of a shirt under a jacket go by themselves; the rest is yours:

| Setting | Saves | When |
|---|---|---|
| `eye_wet` 0 (character_edit) | 200 to 400, and a see-through mesh for each | anyone not seen in close-up; every drawn style |
| `speech` false (character_export) | 1,000 to 2,000 and up to 4 MB | anyone who never talks up close |
| `faces` "Smile, Angry" or "none" (character_export) | up to 5 MB | keep only those the game uses |
| `cut_toned` 0 | up to about 3,000 of hair | hair that is fine without it |

- **`texture`** 1024 for most, 2048 for a hero, 512 for a crowd. The skin's pictures are twice as wide as the number.
- **Animations** by name with commas between them, "Idle, Walk, Sitting, talking"; names with a comma of their own are understood. `character_options` with `what` animations lists them with their speed over the ground. Move the character at that speed or the feet skate; name the character there for its own speeds.

## After you export: look at the file

The live view shows every triangle, extra light and an outline. The file is what they will see.

1. Read the answer: total, triangles for each mesh, size, credits.
2. `look_at_model` on the .glb: `front, left, back`, then `focus` head. Then in Walk and Sitting. If its face moves: `focus` head with `shapes` "Smile", then "Angry" and "viseme_O", and the ones the game uses.
3. Look for a shirt through the jacket at shoulders and back, skin through trousers, jagged hair ends, gaps at the nape.

When cloth comes through: first the savings above, then a closer top (`fit` about -0.6; tighter was no better) with a short sleeve and the jacket a little looser (0.2 to 0.3), then the two in nearly one colour, then 3,000 more triangles. Export again after each.

`look_at_model` draws brows, lashes and lenses that are see-through as cut out, and warns of it. That is no fault of the file.

## A face that moves

Every file can blink, and unless you leave them out it has the sounds of speech and the whole faces: shapes (blend shapes, morph targets) that go from 0 to 1 and rest at 0.

- **Every mesh of the face has the same shapes** (Body, Brows, Lashes, Mouth, Eye water). Set each one on all of them, or the brows and teeth stay behind.
- **Whole faces:** one at a time, from one into the next over 0.3 to 0.6 s, a shock in 0.15 s. In a conversation 0.5 to 0.8 of one is enough.
- **Blinks:** every 2 to 6 s, 0.1 s down and 0.15 s up. Some faces have the lids part of the way down already, and the answer to the export says how far a blink still goes with each ("Blink at most 0.82 with Sad"): further, and the lids cross. With wide eyes (Shocked, Afraid, Surprised) bring the face down while it blinks, or a slit stays open.
- **Speech:** `jawOpen` alone, following how loud the voice is, or the 14 visemes of a lip-sync tool. PP is `viseme_PP` here, kk `viseme_kk`, aa `viseme_aa`, and so on; only three vowels have other names: ih, oh and ou are `viseme_I`, `viseme_O` and `viseme_U`. One runs into the next over 0.06 to 0.1 s, together they are never more than 1 (in a silence all are 0), and they come a moment (0.04 s) before the sound.
- **Speaking with a face on:** the sounds go on top of it. Laugh, Grin, Shocked, Furious and others hold the lips apart, so nobody can say p, b or m with them on; the answer to the export names them. Before exporting, give anyone who talks with such a face its version to talk with, `faces` `{ "Laugh talking": { "like": "Laugh", "talking": true } }` in `character_edit`, and have the game change to that one while they speak.
- **Eyes** turn on two bones, `mixamorig:LeftEye` and `mixamorig:RightEye`, set after the animation has moved the head: their own rest rotation times the turn, up to 30° aside and down, 25° up. Short looks away and back, and most of the time at whoever speaks.
- **`capture` true** adds ARKit's 52 shapes, for a performance recorded with a phone or a webcam. Not needed for anything above, and not for characters on Google's model.
- **Licences:** a file with speech or faces has a `.credits.txt` beside it with the licences of the face's shapes (they come from Google's GNM). They go with the game, on its licences page or as a file. Tell the person.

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
- Animations converted from an older export, which had no eye bones, can't use the avatar of a newer one: Unity's error names LeftEye. Convert the animations again from the new file, or take its two eye bones out as you convert it.
- Hair is cut out by its see-through picture: alpha clipping on, about 0.4, and drawn from both sides.
- A shape is all the way on at weight 1 when glTFast brought the GLB in, and at 100 from an FBX. Find it by name on each SkinnedMeshRenderer (`GetBlendShapeIndex`), and turn the eyes in LateUpdate: `eye.localRotation = rest * Quaternion.Euler(down, toTheirRight, 0)`.

## A crowd

Export each once at 9,000 to 12,000, texture 512, `speech` false. Ten people from three outfits, recoloured, with other hair and heights, pass for a crowd. The person in front gets the triangles.
