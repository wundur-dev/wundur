# Body, face and skin

## Build

Start from `body` (Slim, Average, Athletic, Strong, Curvy, Broad, Full, Heavy). It is a woman's or a man's by `masculine`, so set `masculine` to 1 in the same call for a man, and give him his own hair.

- **Bigger and smaller:** `weight` and `muscle` do most. `natural_build` 1 makes them show as on real people.
- **Broad:** `shoulders`, `chest_muscle`, `lats`, `deltoids`, `arms`. **Stout:** `weight` with `belly`, `under_chin`, `cheeks` and a thicker `neck_width`, or the head looks borrowed.
- **Defined:** `definition`, and `abs` where the stomach shows.
- **Height:** 0.5 is average for the sex. 0.05 is about 6 cm, but heritage, `legs` and thick soles move it by as much: read the metres in the answer.
- **Posture:** `shoulder_roll` below 0 rolls the shoulders in, `upper_back` below 0 rounds the back, `head_forward` pokes the head out. Tired or old: about -0.3, -0.3 and 0.3. Proud: the other way.
- **Age:** `age` wrinkles by itself from 35. To look 60 rather than 45 it takes more than `age`: `face_age` 0.3, `wrinkles` 0.5, `lid_heavy` 0.3, `cheek_hollow` -0.3 or a fuller `under_chin`, grey hair and posture. Wrinkles hardly show on very dark skin: there it is the shape of the face, the hair and the stoop that tell.

With nothing on they wear plain underwear; `mannequin` 1 makes the bare body a grey mannequin. A man with no top has a bare chest. `under_top` with `size` 1, `length` 1 and `sleeve` -0.6 is an undershirt, with `sleeve` -1 a tank top.

## Face

Work with the hair off (`"hair": null`) when the shape matters, as hair hides the outline. Views: `face, face left, face three-quarter`.

1. **Outline:** `round`, `oval`, `jaw`, `jaw_width`, `chin_width`, `chin_length`, `cheeks`, `cheekbones`.
2. **Eyes and brows:** `eye_size`, `eye_spacing`, `eye_tilt`, `lid_heavy`, `eye_fold`; `brow_thick`, `brow_lift`, `brow_arch`.
3. **Nose:** `nose_length`, `nose_width`, `nose_bridge`, `nose_hump`, and `nose_forward` from the side.
4. **Mouth:** `mouth_width`, `upper_lip`, `lower_lip`, `mouth_corners`.
5. **From the side:** `chin_forward`, `forehead_forward`, `brow_ridge`, `mouth_forward`. A face that is only right from the front looks flat in a game.

- **Mood** sits in the brows and mouth corners. The ready-made people have their inner brows a little raised, which reads as worry: `brow_inner` 0 makes a young one calm. An older or heavy-lidded face looks angry at 0: leave it 0.2 to 0.3. `mouth_corners` 0.15 to 0.3 is friendly. `brow_inner` up and `brow_outer` up is sad.
- **Less like a doll:** `lid_uneven` and `mouth_crooked` at 0.2 to 0.3, `nose_hump`, a few `moles` or `freckles`, `ear_out`. Nobody is even.
- **A handle** in `shape` moves one place by millimetres, for what no slider reaches. 1 to 3 mm is much.
- `character_match` fits a **realistic face seen straight from the front** in a picture. On a cartoon face it spoils the proportions and drops the brows: set those by eye.

## Skin

- **Heritage** (`african`, `asian`, `caucasian`) shapes the face as well as colouring it, and is a mixture. `tone` then goes lighter (above 1) or darker, `skin_warmth` pinker or more golden.
- **Very dark skin** (`african` 1, low `tone`) comes out reddish, in drawn styles strongly orange. Lay a thin brown over it: `skin_color` 0.2 to 0.35, `skin_hue` 28 to 30, `skin_vivid` 0.15 to 0.25, and set the depth with one of the two, not both: `tone` about 0.95 with `skin_light` -0.1 to -0.25, or `tone` 0.8 with `skin_light` 0. Both low, and the features vanish. That is for a drawn style; on a realistic one `skin_color` 0.2 with `skin_light` 0 is enough, or it goes nearly black. Above 0, `skin_light` soon bleaches it. Compare the arms with the face.
- **Real skin:** `skin_natural` 0.6 and `pores` 0.4, as a new character has; `blush` 0.2 to 0.4, `freckles`, `tired`. `skin_deep` and `eye_wet` look best close up and in Wundur's own view.
- **Skin nobody has:** `skin_color` with `skin_hue` (red 0, green 120, blue 240, purple 280). `drained` takes the blood out, lips too. A corpse: `drained` 0.9, `skin_color` 0.3 and a dull green.

## Elves, orcs, demons, the dead

Start from `type`, `{ "name": "Orc", "much": 0.6 }`: it only sets sliders, and leaves sex, age, hair and clothes. Then go on with `ear_`, `horn_`, `tusk_`, `fang_` and `tail_` sliders. Each part shows once its length is above 0. Long ears come out through hair: look at both sides. For the undead also tear and stain the clothes, and add wounds yourself.

## Tattoos, wounds and scars

All go in `tattoos`: a `design`, `text`, `image` or `wound` at a `place`, with a `size` in metres.

- Look at each with the view `tattoo 1`, and correct with `right`, `up`, `turn`, `bend`.
- Lines finer than a millimetre blur. A detailed one needs 0.1 or more.
- For anything particular, use a picture of the drawing alone on plain white.
- `strength` 0.7 and `age` 0.4 make ink look lived with.
- A wound heals with `age`: 0 open, 0.35 a scab, 1 a pale scar. `blood` from 0.3 runs down. Give each its own `vary`.
