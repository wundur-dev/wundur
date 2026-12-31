---
name: character-builder
description: Use when making, changing, fixing or exporting any human (or elf, orc, demon, zombie) with Wundur's character tools (character_new, character_edit, character_look, character_export) - a hero, a crowd or a whole cast for a game, a new haircut, outfit, hat, beard or tattoo, an expression, teeth, talking or blinking, a triangle budget, or a character that looks wrong. For "build me some street people", "give her shorter hair", "make her smile", "make them match", "get this into Unity", "his shirt pokes through his jacket", "her smile is creepy".
---

# The character builder

A character is a small file of settings: sliders, what is worn, and marks on the skin. The builder grows the whole body, hair and clothes again from it at every change, so nothing is ever spoiled by trying. Someone good takes few steps when you **start from a ready-made person, body and haircut**, change what matters, and look after each step. It goes wrong when you start from the bare default, set thirty sliders blind, or judge only the live picture when a game will use the file.

The tools are Wundur's (your agent may put a prefix such as `mcp__wundur__` before the names). If they aren't in your list, search for them.

Pages of this skill, for `read_skill` with `file`. Read one when you come to its subject:

| File | When |
|---|---|
| `body-and-face.md` | Build, age, face, expressions, teeth, skin colour, elves and zombies, wounds and tattoos |
| `hair.md` | Any hair or beard beyond a ready-made cut; grey, curls, hats over hair |
| `clothes.md` | Outfits, layers, wear and dirt, hats, masks, glasses |
| `styles.md` | Anything drawn: comic, painted, cartoon. Read it before the first drawn character |
| `games.md` | The person wants a file: triangles, animations, faces and speech in the game, Unity, checking the export |

To match a picture, read the skill `character-from-picture` too: it has the way of working, these pages have the knowledge.

## Two limits

- Characters are adults, and look it. Don't make a child, or someone meant to pass for one.
- Don't rebuild a real private person unless they are the one asking, or the person says they agreed.

## The quick way

1. **Know what there is.** `character_options` with `what` for one part at a time: "types" first (people, haircuts, bodies, types, styles), then "sliders", or one slot such as "hair", "top", "outer". The answer to "all" is very long.
2. **One call for who they are.** `character_new` with the nearest `person`, and `body`, `haircut`, `style`, `settings` and `wear` in the same call. They are laid on in that order whatever order you write them in, so your settings win.
3. **Look, then change the two or three things most wrong** with `character_edit`. Each answer has pictures: ask in `views` for what the change shows in.
4. **Look from behind, from the side, and in the poses the game uses.** Most faults hide there.
5. **For a game, export early**, as soon as body, hair and clothes are roughly right, and judge the fine points in the file. The live view draws an outline, which thickens hair and glasses, and hair lighter than the file has it. Rounds spent on those there are often wasted.

An example, a night courier in a comic:

```json
{ "name": "characters/Courier", "person": "Daniel", "body": "Slim", "haircut": "Textured crop", "style": "Comic",
  "settings": { "age": 22, "height": 0.58, "beard": 0, "brow_inner": 0, "bold": 0.3,
                "paint_cheek_shade": 0, "paint_jaw_shade": 0, "paint_hatch": 0.15 },
  "wear": { "top": { "id": "base_top", "color": "#b9b4a8", "fit": -0.6, "length": 0 },
            "outer": { "id": "base_jacket", "color": "#1d4a4c", "open": true, "worn": 0.3 },
            "bottom": { "id": "base_bottom", "color": "#2a2d33", "cargo": true },
            "shoes": { "id": "base_boots", "color": "#8a8880" },
            "hat": { "id": "base_cap", "color": "#7a1f1c" } },
  "views": "front, three-quarter, back, face" }
```

A ready-made person brings their own face, beard, brow shape and clothes. Set back what doesn't belong to yours: a smile (`mouth_corners`), a beard, wrinkles, a jacket (`"outer": null`).

## What makes someone look good

In the order it pays off:

1. **A silhouette of their own.** Height, build, hair and one garment that nobody else in the cast has. Check it in the small full-body picture first.
2. **A body that isn't average.** Start from a `body`, then posture: `shoulder_roll`, `head_forward`, `upper_back` and `shoulder_slope` say more about age and mood than wrinkles do.
3. **Two or three marked features in the face**, not ten slight ones: a long nose, heavy lids, a wide jaw. Sliders at 0.1 everywhere give nobody in particular.
4. **Few colours.** Two for the clothes and one accent, darker and greyer than you first think: cloth comes out lighter and stronger than its code. Darken by about a third, look, correct.
5. **Cloth that has been worn:** a real `material`, then `worn` 0.2 to 0.4.

## Rules that save a round

- **Values are absolute.** `"jaw": 0.4` sets it to 0.4. `null` puts back the usual.
- **A call is all or nothing.** One wrong id and nothing is done; the error lists the right ones.
- **Steps:** 0.2 to 0.4 to begin with, 0.1 near the end. `height` is finer: 0.05 is about 6 cm. Read the height in metres in the answer, since every picture is framed to fit.
- **`haircut`, `body` and `style` set all their sliders again**, also in `character_edit`: a new haircut undoes your `cut_` ones, `cut_toned` and `scalp_dark`. Give them first, or with your settings in the same call, and read the "Changed" line.
- **"Held back"** in the answer means the face would have crossed itself there; ease the slider it names, or one beside it.
- **The person can move sliders too.** The answer says what they changed. Keep it.
- **A character saved by an older Wundur** keeps how it was then. A new one starts with better joints, skin and hair (`natural_joints`, `skin_natural`, `skin_even`, `cut_real` and others), so when an old one looks plain beside a new one, compare those.
- **Wundur's own pieces** (ids that begin with `base_`) are cut to this body, move cleanly and need no credit. Use another item only for something they can't be. Those marked "must credit" oblige the game to name their makers: tell the person.

## When it looks wrong

| You see | Do this |
|---|---|
| Very dark skin turns orange or red | A thin brown over it: `skin_color` 0.3, `skin_hue` 30, `skin_vivid` 0.2, `skin_light` -0.1 (on a realistic one `skin_color` 0.2 and `skin_light` 0). `skin_warmth` doesn't cure it |
| A long beard is only painted on | It needs `cut_real` 1 |
| A brown patch along the jaw of a drawn, shaved face | `paint_cheek_shade` 0 and `paint_jaw_shade` 0 |
| Scratches on the cheeks and forehead | `paint_hatch` 0.15 or less |
| Brows like chalk lines | Give `brows` a colour of their own, a dark warm brown (`#33291f`), also under white hair |
| Brows gone in a drawn style | Wear `base_brows` |
| Looks sad or worried | `brow_inner` 0, `mouth_corners` 0.2; in Comic also `bold` 0.3 |
| Looks angry or stern | `brow_inner` 0.2 to 0.3, less `lid_heavy`; older faces need this |
| A smile looks creepy or false | The whole face `Smile` or `Grin`, never `mouthSmile` alone; brows and eyes stay relaxed |
| All teeth, or a row of white tiles | Less of the face ("Grin 0.7"), then `teeth_yellow` 0.2 and `teeth_upper` -0.3 (less of them shows) |
| Skin shines through dyed or bright hair | `scalp_dark` 0.7. Leave it at 0 for grey hair, or the crown goes dark |
| Shirt comes through the jacket | Top `fit` about -0.6 (tighter doesn't help), a short sleeve, jacket `fit` 0.2 to 0.3, both nearly one colour; in a file, more triangles for them (`games.md`) |
| Clothes hang like a tube or a sack | `drape` up, `fit` down |
| Stains look like camouflage | Give `stain_color` the cloth's own code, with `stain` 0.45 and `stain_size` 0.8 |
| Skirt tears or leaves a flap when sitting | Shorter, or fuller (`leg`), or trousers |
| A hand goes into the body in an animation | `character_motion`, then `motion` in `character_edit` |
| An elbow, knee or wrist thins as it bends | `natural_joints` 1; in a game see helper bones in `games.md` |
| It was fine in Wundur and looks plain in the game | The live view has light the file can't carry: `games.md` |

## A cast or a crowd

- Agree on **one** person's look first. Make them, get a yes, then save their drawing with `character_look` (`from`) and give it to the others (`to`). It carries the style alone, never who somebody is.
- Give each a different `person` or `body` to start from, or they come out as sisters and brothers. Vary height first.
- For passers-by, copy the file of one and use `another` with a number: a different face, build, age and colouring in the same clothes and style. Then recolour the clothes and change one piece. `scatter` keeps two stained coats from matching.
- Look at everyone side by side with `look_at_model` on the exported files: the twin, the odd one out and the wrong height show at once.

## Characters on Google's model

There is a second maker, whose people have the body, face and teeth of Google's GNM, learned from scans of people. The person starts one with **New Character, Google's Model…**, or with **Google copy** in a character's tab; you can't make one or change which maker a character is of. The answer to a call says when a character is one.

- Everything here goes for them too: the same sliders, hair, clothes, skins, tattoos, animations and exports.
- They have a few sliders of their own, `character_options` lists them under "Google's model": `gnm_real` from drawn (0) to real (1), `gnm_jaw` how sharp the jaw is, `gnm_smile`, and `gnm_face` and `gnm_body`, how much of their shape is the sliders' and how much a scanned person's.
- Their expressions are their own: Happy, Glaring, Angry, Sad, Shocked, Disgusted, Doubtful and Winking. `face` puts one on to look at, "Angry" or "Sad 0.6". `faces` makes more, of other parts than the usual maker's: `{ "Sly": { "like": "Doubtful", "Brows down": 0.4 } }`, each from -1 (the other way) to 1.5. `character_options` with `what` faces and their `character` lists all of it. A game that looks for a face called Smile needs one made by that name.
- `"talking": true` in one of `faces` isn't for them. For somebody who speaks with a smile on, make a face of "Smile" and "Cheeks raised", which leave the lips closed; "Big smile", "Grin" and "Snarl" hold them apart.
- Google copy leaves a character's own faces behind. Make them again on the copy.
- Of the sliders of the teeth they have only `teeth_size`, `teeth_upper` and `teeth_lower`: theirs are a grown person's, so a small mouth looks better with `teeth_size` -0.6 or less.
- `character_export` writes them as it does the others, with the same skeleton, sounds and Blink, so a game can have one in place of the other. Only `capture` isn't for them.

## What it can't make

Children. Wings, muzzles, hooves, claws. Armour, coats below the thigh, aprons, scarves, headphones, helmets, gloves, jewellery, bags, weapons; a hood that is up. Braids and dreads beyond the ready-made ones. Hair and hems that swing beyond the bones a few of them have. A face at rest that is uneven beyond `lid_uneven` and `mouth_crooked` (an expression can be one-sided). Tears, wrinkles that come and go with an expression, a face taken from a video.

Say so before you start when it matters, and name the nearest thing there is: an open overshirt at `length` 1 for a coat, a dark tee and a badge for a uniform. Props such as a bag or a tool can be made apart (`voxel_new`, or a generated model) and hung on a bone in the engine.

## Handing it over

Say what you made, what you looked at (which poses, live view or file), and what still isn't right. Don't call a character finished for a game when you haven't looked at its export.
