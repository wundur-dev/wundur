# Body, face and skin

## Build

Start from `body` (Slim, Average, Athletic, Strong, Curvy, Broad, Full, Heavy). It is a woman's or a man's by `masculine`, so set `masculine` to 1 in the same call for a man, and give him his own hair.

- **Bigger and smaller:** `weight` and `muscle` do most. `natural_build` 1 makes them show as on real people.
- **Broad:** `shoulders`, `chest_muscle`, `lats`, `deltoids`, `arms`. **Stout:** `weight` with `belly`, `under_chin`, `cheeks` and a thicker `neck_width`, or the head looks borrowed.
- **Defined:** `definition`, and `abs` where the stomach shows.
- **Height:** 0.5 is average for the sex. 0.05 is about 6 cm, but heritage, `legs` and thick soles move it by as much: read the metres in the answer.
- **Posture:** `shoulder_roll` below 0 rolls the shoulders in, `upper_back` below 0 rounds the back, `head_forward` pokes the head out. Tired or old: about -0.3, -0.3 and 0.3. Proud: the other way.
- **Neck and chest:** `collarbones`, `neck_cords` and `neck_hollows` are what shows under the skin from the jaw to the chest. New characters have some (about 0.5), age brings more and `weight` hides it. Raise all three for somebody thin, worn or straining; a file from before they existed has 0, a smooth chest that looks wrong in a low neckline.
- **Age:** with `natural_age` 1 (new characters have it), `age` alone does it: jowls, eye bags, thin lips, a loose neck, collarbones that stand out, spots and wrinkles from about 40 to 90. It is meant to add up by itself, so set `age` first and look before touching anything else. Older files have `natural_age` 0, where 90 looks like a fit 60: set it to 1. `hair_grey` and `brows`' colour are yours to set, and `soft_face` above 0.5 smooths age away.
- **How they aged:** `jowls`, `eye_bags`, `cheek_folds`, `loose_neck`, `gaunt`, `age_spots` and `worn_skin` add to what age brings, or take it away below 0. A heavy old person has jowls and little `gaunt`; a thin one the other way round.
- **Wrinkles:** `wrinkles` is all of them. Each group (`forehead_lines_`, `frown_lines_`, `crow_lines_`, `under_eye_lines_`, `fold_lines_`, `mouth_lines_`, `lip_lines_`, `neck_lines_`) has depth, width and length, and most have many, apart, wavy and broken: `forehead_lines_depth` 0.5. They work at any age. `line_pattern` (0 to 100) is which wrinkles somebody has: give everyone in a cast another one. For one line alone use `creases`, like `{ "forehead_2": { "depth": 0.5, "up": -3 } }`; `own_1` to `own_6` are extra lines to put anywhere.

With nothing on they wear plain underwear; `mannequin` 1 makes the bare body a grey mannequin. A man with no top has a bare chest. `under_top` with `size` 1, `length` 1 and `sleeve` -0.6 is an undershirt, with `sleeve` -1 a tank top.

## Face

Work with the hair off (`"hair": null`) when the shape matters, as hair hides the outline. Views: `face, face left, face three-quarter`.

1. **Outline:** `round`, `oval`, `jaw`, `jaw_width`, `chin_width`, `chin_length`, `cheeks`, `cheekbones`.
2. **Eyes and brows:** `eye_size`, `eye_spacing`, `eye_inner` (the outer corners up or down; `eye_tilt` is the inner ones), `lid_heavy`, `eye_fold`; `brow_thick`, `brow_lift`, `brow_arch`.
3. **Nose:** `nose_length`, `nose_width`, `nose_bridge`, `nose_hump`, and `nose_forward` from the side.
4. **Mouth:** `mouth_width`, `upper_lip`, `lower_lip`, `mouth_corners`.
5. **From the side:** `chin_forward`, `forehead_forward`, `brow_ridge`, `mouth_forward`. A face that is only right from the front looks flat in a game.

- **Mood** sits in the brows and mouth corners. The ready-made people have their inner brows a little raised, which reads as worry: `brow_inner` 0 makes a young one calm. An older or heavy-lidded face looks angry at 0: leave it 0.2 to 0.3. `mouth_corners` 0.15 to 0.3 is friendly. `brow_inner` up and `brow_outer` up is sad.
- **Less like a doll:** `lid_uneven` and `mouth_crooked` at 0.2 to 0.3, `nose_hump`, a few `moles` or `freckles`, `ear_out`. Nobody is even.
- **A handle** in `shape` moves one place by millimetres, for what no slider reaches. 1 to 3 mm is much.
- `character_match` fits a **realistic face seen straight from the front** in a picture. On a cartoon face it spoils the proportions and drops the brows: set those by eye.

## Expressions

Nothing has to be set for these: everyone can make 19 whole faces (Smile, Grin, Laugh, Smirk, Wink, Surprised, Shocked, Afraid, Worried, Sad, Crying, Hurt, Angry, Furious, Shouting, Disgusted, Doubtful, Determined, Tired), blink and speak. Put one on to look at with `face`, "Angry" or "Smile 0.6"; the game does the same with the file (`games.md`).

- **A face lies on top of the one at rest.** Get that one calm first: brows that are up at rest are up in Angry too. The mood sliders above are how somebody looks all the time, not a way to make them smile.
- **Look at the ones the game uses on this very character.** On small features or heavy lids one can come out too mild or too much. Then give them their own way to do it, under the same name: `faces` `{ "Angry": { "browDown": 1.3, "noseSneer": 0.5 } }` in `character_edit`. What isn't given stays.
- **A new one** starts from another: `{ "Sly": { "like": "Smirk", "browDown": 0.4 } }`. `character_options` with `what` faces has the parts, which go by ARKit's names: both sides, unless Left or Right is said. A few at 0.2 to 0.8 read better than many. Brows and eyes say which feeling it is, the mouth how strong. One side going further than the other looks alive.
- **Smiles:** start from Smile or Grin, which are taken from real people's. `mouthSmile` alone and strong looks creepy, and so does a smile with raised brows.

## Teeth

Look with `face` "Grin". They come white, even and whole; most people's aren't. `teeth_yellow` 0.2 and `teeth_crooked` 0.2 look real. `teeth_upper` and `teeth_lower` are how much of them shows, `teeth_gap` the gap in front, and `teeth_worn`, `teeth_missing`, `teeth_gold` and `gums_dark` tell a life. `teeth_which` picks others of them. Sharp: `teeth_eye` 1. A drawn style has them as one clean band (`teeth_plain`).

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
