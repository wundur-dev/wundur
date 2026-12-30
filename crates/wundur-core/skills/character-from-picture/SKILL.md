---
name: character-from-picture
description: Use when a game character should look like a picture, with Wundur's character builder. Agree on a picture of the character (theirs, or one you propose), then build and compare until it matches as closely as the builder can. Use for "make me a character", "a character that looks like this", "turn this concept art into a character", "design my hero", or when someone asks whether to build a character or generate one with Tripo or Meshy.
---

# A character from a picture

Agree on a picture, build the character with sliders and a wardrobe, and compare the two until no change brings them closer. The result has clean joints, separate clothes and a skeleton, so it animates. The price is that it can only be what the builder can make: say so early.

The tools are Wundur's (your agent may put a prefix such as `mcp__wundur__` before the names). If they aren't in your list, search for them.

## 1. Who is it?

Use what the person has said. Ask only what would change the picture, in one message: who they are (age, build, role), realistic or drawn, what they wear, anything that must be there. If they said to go ahead, choose and tell them what you chose.

If they have a picture, use it and skip step 3.

Two limits, whatever is asked:
- Characters are adults. The builder starts at 18; don't make someone who is meant to be a child, or to look like one.
- Don't rebuild a real private person from a photo unless it is the person asking, or they say that the one shown has agreed. Otherwise offer someone new with the same general look.

## 2. Can the builder make it?

Look at `character_options` (`what`: types, then the slots you need). Check the idea against it before you promise anything. What the builder can't do is in the skill `character-builder`, under "What it can't make": read that skill now, as everything about sliders, hair, clothes, drawn styles and files is there and in its pages, and only what a picture adds is here.

If what matters most to them is on that list, say so now and offer step 7. If it is a detail, name the nearest thing there is and go on.

## 3. Propose a picture

Making a picture spends the person's credits or their own key. Say so first, make one, and don't make more without being asked. If there is no `make_image`, work from their words: write the description down as a short list (face shape, hair, colours, proportions) and compare against that.

Steer the picture to what the wardrobe has: describe the actual top, bottom, shoes and hair you would pick. A picture full of things that can't be built only disappoints. A prompt that gives something to measure, portrait size:

> Full-body character reference of [age, build, heritage, face, hair, clothes with colours]. One adult [woman | man], whole body from head to shoes, seen straight from the front at chest height, standing relaxed, arms straight and held about 45 degrees away from the body, hands open, feet slightly apart, neutral face, hair off the face. Plain light grey background, soft even light, no shadows, no props, no text. [Realistic | comic style with inked lines and painted shading].

Show it with `ask_to_choose` and wait for a yes before building. For a small change use `edit_image`. Once the figure is approved, a close-up makes the face far easier to match: offer one made with `edit_image` from the approved picture ("the same person, head and shoulders, straight from the front, same light"). It is a second charge.

## 4. Measure the picture

Look at the picture and write down, before touching a slider:

- **Head-heights:** whole height divided by crown to chin. Most adults are 7 to 8; drawn heroes 8 or more.
- **Widths:** shoulders, waist and hips, each in head-widths; where the crotch falls (halfway down is usual).
- **Face:** width to height; widest at cheekbones or jaw; the gap between the eyes in eye-widths (one is usual); nose and mouth width against that gap; how far down the eyes, nose and mouth sit.
- **Colours:** skin, hair, eyes, each garment, as `#rrggbb` from evenly lit parts. If you can run code, sample them instead of judging by eye.

## 5. Build and compare

Start with `character_new` and the ready-made `person` nearest to the picture (`character_options` says who each is): face, body, skin, hair and clothes come with it, and all of it can be changed. `body` and `haircut` do the same for one part. Then change what differs with `character_edit`. Every answer brings pictures, so ask in `views` for what the change shows in. Keep to the default neutral light. The person can watch, and move sliders too.

In this order, as each step moves what the later ones are judged by. The page of `character-builder` to read is in brackets:

1. **Build** (`body-and-face.md`): `body`, `age`, heritage, `height`, `weight`, `muscle`, posture. Views: front, left, three-quarter.
2. **Proportions:** `shoulders`, `waist`, `hips`, `legs`, `head`, `neck_length`, against the head-heights and head-widths you measured.
3. **Face, with the hair off** (`"hair": null`), because hair hides its outline: outline first, then eyes and brows, nose, mouth. Views: face, face left, face three-quarter. With a realistic face straight from the front, let `character_match` do it: see below.
4. **Skin:** `tone`, then `wrinkles`, `freckles`, `blush`, `tired`.
5. **Hair** (`hair.md`): judge by outline and length, not by name; the nearest `haircut`, then its sliders.
6. **Clothes** (`clothes.md`): the item, its `fit`, its `material`, then its colour. Colours come out lighter and stronger on cloth than the code you give: compare with the picture, then correct.
7. **Tattoos and scars**, if there are any (`body-and-face.md`).
8. **Style**, only if the picture is drawn (`styles.md`). Give the nearest `style` at the start, so you judge colours in it, and tune it last: it changes how the face reads.

Each round:

- Put the same view beside the picture (its own angle first, then side and three-quarter to catch a face that only works from the front).
- Name the two or three largest differences, as measurements where you can: "shoulders 2.1 head-widths, the picture has 2.4". Change those and nothing else.
- Move sliders by 0.2 to 0.4 at first, by 0.1 near the end. `height` is finer: 0.05 is already several centimetres. Face sliders can go far out together: one is held back only where the face would cross itself, and the answer says which and by how much.
- Look again. If it got worse, set it back.

### A face from a picture

`character_match` with `picture` (PNG or JPEG, one face straight from the front, large enough to see the eyelids):

- Set `head`, `under_chin`, age and heritage first, choose the brows and hair, and set `round`, `oval`, `brow_angle` and `brow_height` back to 0: a match starts from the face as it is and stays as near to it as it can.
- It answers with the marks it used and how far off each measurement is; the unit is the distance between the pupils. Within 0.05 nobody sees it.
- The marks are found by a program that is a little wrong on drawn faces, most at the brows, lids and jaw. Look at the picture yourself and give the wrong ones again in `marks`, in its pixels. It never finds the ears or the skull above them: mark those too if they can be seen.
- What the sliders can't reach it shapes by hand, up to `by_hand` millimetres (6). `character_edit` with `shape` moves the same places one by one. Sliders moved later still work on top.
- It doesn't set the hairline, the size of the iris, or anything the front doesn't show. Set `hairline` and `iris` by eye, then check the side: `nose_forward`, `nose_bridge`, `chin_forward`, `forehead_forward`, `mouth_forward`.
- It is for realistic faces. On a cartoon (a head, eyes or hands larger than a person's, a tiny nose) it spoils the proportions and drops the brows: set `style` or `stylized` and the `toon_` sliders by eye instead.

Good to know:

- Every picture is framed to fit the character, so a taller one doesn't look bigger. Read the height in metres in the answer, and compare proportions in the picture.
- The answer says what the body held back, and what the person changed since you last looked. Keep what they changed, unless they ask.
- Don't copy the picture's lighting into the skin: a shadow under a cheek isn't a darker cheek.

Stop when two rounds in a row bring no visible gain, or when all that is left is on the list in step 2. Six to ten rounds is usual. Then show the person and say plainly what matches, what still differs and why ("the scarf isn't there: the builder has none"). Don't call it identical.

## 6. Finish

- **Moving:** `character_view` with `animation` "Walk", then "Sitting", and one the game needs. Look at elbows, hips, hems, and hair against the shoulders, and tell them what is left.
- **Shut eyes, faces and speech**, if the game has it blink, show feelings or talk: `character_view` with `eyes_shut` 1, then with `face` "Smile" and "Angry", then with `mouth` "jawOpen", "PP", "aa" and "O", and views of the face.
- **Export**, when they want the file, by `games.md`: what to take out first, and how to look at the file.
- **More of a cast** drawn alike: "A cast or a crowd" in `character-builder`.
- **Credits:** items marked "must credit" oblige the game to name their makers. Give the person the list; the export also writes it to a `.credits.txt` beside the model.

## 7. The other way: a generated model

Tripo and Meshy make a 3D model straight from the picture. Offer this when the builder can't make what matters (a creature, armour, a long coat, unusual clothes or anatomy), or when they ask. Don't start it without their yes.

- **How:** `model_from_image`, or `model_from_views` for a truer back and sides, then `rig_model` for a skeleton. These use Tripo and are there only when the person's tool pack is set up. For Meshy, use its tool if you have one; otherwise they can make the model on its website and bring the GLB back. Check any result with `look_at_model`.
- **Cost:** the service's credits for each model, again for each retry, and again for rigging. Say so before each one.
- **Tell them this before they choose:** it will look closer to the picture, but it comes as one fused mesh, with hair, clothes and skin in one piece. **Cleaning it up, rigging it and animating it need a person's work to get right**, in a tool such as Blender: joints that bend badly, fingers stuck together, cloth that stretches with the arm, uneven triangles. Automatic rigging is a start, not a finished character, and you can't do that cleanup for them by asking again.

For someone in the background or standing still it may be fine as it comes. For a character who moves and is seen close up, recommend the builder if it can come near enough.
