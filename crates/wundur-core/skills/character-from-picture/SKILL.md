---
name: character-from-picture
description: Make a game character that looks like a picture, with Wundur's character builder. Agree on a picture of the character (theirs, or one you propose), then build and compare until it matches as closely as the builder can. Use for "make me a character", "a character that looks like this", "turn this concept art into a character", "design my hero", or when someone asks whether to build a character or generate one with Tripo or Meshy.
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

Call `character_options` once and keep the answer: every slider, every item to wear, the animations. Check the idea against it before you promise anything. What the builder can't do today:

- **Bodies:** adult women and men, and anything between (`masculine`, 0 to 1). Beards go from a shadow to a full one that hangs (`beard`, then `beard_length`, with `cut_real` 1, as somebody new has).
- **Clothes and hair:** only what the wardrobe lists, recoloured and refitted. Over a top there is a jacket, an overshirt or a hoodie, open or closed, its hood down; seven kinds of hat, masks, a bandana, glasses, goggles and an eyepatch; no suits' lapels, long coats or armour, helmets, scarves, headphones, gloves, jewellery, bags or weapons. A colour laid on a patterned piece turns the pattern into shades of that colour.
- **Anatomy:** human, with ears that can be pointed, long, huge or hanging (`ear_point` and those after it), horns (`horn_long`, `horn_middle` for one), tusks and fangs (`tusk_long`, `fang_long`) and a tail (`tail_long`): each shows once its length is above 0, and the sliders after it shape and colour it. Wounds and scars go on like tattoos (step 7). No wings, muzzles, hooves or claws.
- **Face:** one expression, the same on both sides.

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

In this order, as each step moves what the later ones are judged by:

1. **Build:** `age`, heritage, `height`, `weight`, `muscle`, and `abs` (0 to 1) for a defined stomach where it shows. Views: front, left, three-quarter.
2. **Proportions:** `shoulders`, `waist`, `hips`, `legs`, `head`, `neck_length`.
   For a man set `masculine` to 1 before anything else, and give him his own hair at once (`base_crop` and `base_side_part`, the first to try for short hair, are shaped with sliders of their own: `cut_length`, `cut_volume`, `cut_part`, `cut_fringe`, `cut_lift`, `cut_fade`, `cut_wave` and a few more; `base_bob` is the same for hair to the chin or the shoulders; `base_waves` is long wavy hair with bones that swing in animations, `cut_swing` stiffer or looser; `short02` is a plain crop, `short04` combed back, `short03` has a long fringe; also `short01`, `base_undercut`): the usual hair is a ponytail. `chest_muscle`, `lats`, `deltoids`, `arms` and `proportions` make him broad beyond what `muscle` does; `belly` and `weight` make him stout. A man who isn't given a top has a bare chest and trunks. `under_top` with `size` 1, `length` 1 and a `sleeve` of -0.6 is an undershirt, with -1 a tank top.
3. **Face, with the hair off** (`"hair": null`), because hair hides its outline: first the outline (`round`, `oval`, `jaw`, `chin_width`, `cheeks`, `cheekbones`), then the eyes and brows, nose, mouth. Views: face, face left, face three-quarter.
   With a picture of the face straight from the front, don't do this by eye: `character_match` finds the eyes, brows, nose, mouth and jaw in it and works out the sliders. See below.
4. **Skin:** `tone`, then `wrinkles`, `freckles`, `blush`, `tired`. Wrinkles come with age by themselves from 35.
   For skin no person has, or a sick or dead one: `skin_color` (how much), `skin_hue` (degrees: red 0, green 120, blue 240, purple 280) and `skin_vivid`; `skin_light` towards near black (-1) or near white (1), and below 0 for a deep colour; `drained` for skin without blood, grey lips included. Combine small amounts: a corpse is `drained` 0.9 with `skin_color` 0.3 and a dull green. Eyes take any `color` in `wear` (it colours the iris), then `eye_cloudy`, `eye_yellow` and `eye_bloodshot`. There are no sliders for "zombie" or "elf": build them from these, `cheek_hollow`, `tired` and the rest.
   For an elf, orc, demon or zombie (`Undead`; tear and stain the clothes and add wounds yourself) start from `type` (`{ "name": "Orc", "much": 0.6 }`), which only sets sliders, and go on from there; `style` (Realistic, Painted, Comic, Noir, Animated film, Saturday cartoon) does the same for how they are drawn. For a crowd of them, `another` with a number each.
   Ears: `ear_point`, `ear_long`, `ear_back` (swept back), `ear_side` (out to the sides, near 1 hanging), `ear_broad`, `ear_large` and `ear_lobe`. An elf: point 1, long 0.35, back 0.5. An orc or goblin: point 0.9, long 0.35, side 0.5, broad 1, large 0.3. Hair stays where it was, so long ears come out through it: look at both sides.
   A man's `beard` is about 0.1 for a day's shadow, 0.25 stubble, 0.6 a short beard, 1 a full close one, in the hair's colour (`beard_shade` makes it lighter or darker). `beard_moustache`, `beard_chin` and `beard_sides` at 0 take that part away: a goatee has no sides, a moustache neither chin nor sides. `beard_line` is the cheek line, `beard_edge` how trimmed it is, `beard_neck` how far down it goes, and `beard_dots` 1 draws it as dots for a drawn face. `chest_hair` and `limb_hair` are for bare skin.
5. **Hair:** judge by outline and length, not by name; start from the nearest `haircut` and shape it with the Hair shape sliders; `cut_bangs` cuts a full fringe over the brows, on short hair of strands `cut_tufts` gathers it into choppy pointed tufts and `cut_sides` makes the sides longer (both in the haircut "Textured crop"), and `cut_fringe` makes it longer. Brows follow the hair's colour unless given their own.
6. **Clothes:** the item, then its `fit`, then its colour. A jacket goes in `outer` (`base_jacket`, `base_overshirt`, `base_hoodie`), over the top: `open` or closed, with a `front` of zip or buttons. Wundur's own (`base_top`, `base_bottom` and those) also take a `collar` (on a crew neck a shirt collar, on a v a polo), a `cuff`, `tucked` for a top that goes into the trousers, a `material`, a `pattern` with its colour and size, and `worn`: set the material before the colour, as a small `worn` (0.2 to 0.4) is often what makes clothes look real. For someone who has been through something, `stain` with any `stain_color` (mud, blood, soot, paint), where and how large it is, and `ragged` hems and `holes`; `scatter` keeps two people from matching. Loose clothes need `folds` (-1 to 1) to hang like cloth, stiff ones (leather, denim) fewer; `drape` is whether tops, jackets and trousers rest on the body and fall in at the waist (1) or hang round it like a tube (-1); `seams` and `texture` (0 to 1), `pockets` and, on trousers, `cargo` are what they are made with. What you put on has some of each; a character saved before has none until you set them. For a skirt use `base_skirt` in `bottom`, for a dress `base_dress` in `whole` (it takes the place of top and bottom): `length` is -1 for a mini, 0 at the knee, 1 at the ankle; `leg` goes from a pencil skirt to a full one; then `pleats`, `dip` (longer behind), `slit` and for a dress `waist`, `sleeve` and `neck`. Look at one sitting and walking too if the game has those. Colours come out lighter and stronger on cloth than the code you give: compare the picture, then correct. For boots, `base_boots` in `shoes` is cut to the feet: its `length`, `sole` (thick soles lift the character), `toe` and the sole's colour as `pattern_color`; trousers go over them unless the bottom has `boots: true`. On the head, `hat`, `mask` and `eyewear` go on together, over any hair: choose the hair as it is without them, then put them on. `trim` is the colour of a hat's band or peak, or of lenses; `rise` pushes glasses up on the head and pulls a mask under the chin; `hang` lets one dangle from an ear. A logo or a badge on one is an entry in `tattoos` at the `place` "hat front", "mask front" or "eyepatch".
7. **Tattoos**, if they have any: `tattoos` in `character_edit`, each a `design` (thirteen simple ones), `text` with a `lettering`, or an `image`, at a `place` with a `size` in metres, then `right`, `up`, `turn` and `bend` to put it right. For anything particular use a picture of the drawing alone, black or coloured on plain white; `make_image` can make one (it costs, so ask). `strength` and `age` make it look worn in. Look at each with the view "tattoo 1". Lines finer than a millimetre blur, so a detailed one needs to be large. **Wounds and scars** go in the same list: a `wound` (`cut`, `stitches`, `scratches`, `burn`, `bruise` and others) at a `place`; `age` heals it, from open at 0 over a scab at 0.35 to a pale scar at 1, `blood` from 0.3 up runs down from it, and `vary` makes two of a kind differ.
8. **Style:** only if the picture is drawn. Start from one of the looks in the options (Comic, say). `bold` enlarges eyes and lips, so look at the face again after it. For a comic drawn in ink, `paint_lines` (lines inside the outline), `paint_crisp` (shade with edges) and a little `paint_hatch` do more than a thicker `outline`; `paint_patches`, `paint_marks` and `paint_pattern` keep skin from being one even colour.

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
- For thick, even, drawn brows wear `base_brows`; `brow_inner` up and `brow_outer` give a sad or worried look. `hair_up`, `hair_forward`, `hair_turn`, `hair_lean` and `hair_size` place any hair; `hair_left`, `hair_right` and `hair_crown` make it fuller there. Any hair can also be changed: `hair_mirror` 1 turns it the other way round (so try a style that parts on the wrong side), `hair_length` below 0 shortens it with fine ends (-1 is at the ears; short hair and the solid undercut stay as they are), `hair_front` below 0 brings the front closer to the face, `hair_strands` adds finer strands to smooth hair, `hair_ink` draws comic ink strokes along the strands (`hair_ink_width` finer or bolder; near-black hair hardly shows them), `hair_grey` greys it, `grey_temples` only its sides (`grey_narrow` 1 keeps that to the temples, and `grey_salt` 1 greys strand by strand, for salt and pepper: with `hair_grey` about 0.4 a few wisps on top are silver too), and `grey_streak` gives a streak, placed with `grey_streak_side` (-1 is by their right ear, 0 over the forehead, 1 by their left ear, whichever way round the hair is; on hair that hangs beside the face try 0.6 or more) and `grey_streak_width`. The undercut has its own (`hairline`, `sweep`, `lock_tip`, `stubble`, `stubble_reach`, `stubble_fade`), and `lock_separation` above 0 (try 0.5) draws it as separate tapered locks, with `end_flick` and `strands`; `front_variety` 1 (only with `lock_separation` above 0) then gives it a loose front of crossing locks, with a high top and separate tips, instead of one smooth sweep, and `full_sides` 1 makes the sides and back thick, overlapping waves. `stubble_dots` 1 (with `stubble_fade` 0) draws the shaved side with dots and a clean edge. For bright or dyed hair raise `scalp_dark` (0.7), or the scalp under it glows in its colour. If a shaped face shows smudges at the jaw or temple, `soft_face` (try 0.8) evens the light on it without changing its shape. Look at it from the back too.
- Under a low-cut top the chest is smoothed flat; `neckline_shape` (1 is natural, less is fainter) gives it its shape. It does nothing without a top or a whole outfit. `neckline_height` moves it lower or higher.
- `brow_soft` tapers and fades the inner ends of the brows; `lid_heavy` lowers the upper lids and leaves the corners and pupils.
- When the picture is of a stylized character (a head, eyes or hands larger than a person's, a tiny nose, a very tapered jaw), set `stylized` (0.3 to 1) early, then `toon_head`, `toon_eyes`, `toon_nose`, `toon_jaw`, `toon_neck`, `toon_hands`, `toon_figure`, `toon_legs` and `toon_smooth` for what is still off. When it is a real cartoon, start from the style `Animated film` (soft, round, large eyes) or `Saturday cartoon` (flat colour, bold lines, square), then `toon_face`, `toon_corner`, `toon_plain`, `toon_mouth`, `toon_round`, `toon_iris`, `toon_build` (lanky or chunky), `toon_shoulders`, `toon_taper`, `toon_posture`, `toon_proportions` (bigger head, hands and feet), `toon_likeness` (caricature), `toon_lines` (age lines), `toon_flat` and `toon_light`. Dots for eyes and mitten hands can't be made: say so.
- With nothing on, a character stands in plain underwear; `mannequin` 1 makes the bare body a smooth grey mannequin instead (for showing clothes, or a base to dress in an engine). It changes nothing once they are dressed.
- With `ink` on, `crease_ink` adds drawn creases to collars and open fronts.
- `brow_taper` thins both ends of the brows, and `brow_hairs` draws `base_brows` as hair strokes. For livelier eyes: `eye_light` (a catchlight; `eye_light_side`, `eye_light_size`), `eye_ring` (a dark edge round the iris), `iris_light` and `lid_shadow`; try 0.6 to 0.9.

Good to know:

- Every picture is framed to fit the character, so a taller one doesn't look bigger. Read the height in metres in the answer, and compare proportions in the picture.
- The answer says what the body held back, and what the person changed since you last looked. Keep what they changed, unless they ask.
- Don't copy the picture's lighting into the skin: a shadow under a cheek isn't a darker cheek.

Stop when two rounds in a row bring no visible gain, or when all that is left is on the list in step 2. Six to ten rounds is usual. Then show the person and say plainly what matches, what still differs and why ("the hat isn't there: the builder has none"). Don't call it identical.

## 6. Finish

- **Moving:** `character_view` with `animation` "Walk", then "Sitting", and one the game needs. Look at elbows, hips, hems, and hair against the shoulders. Hair and skirts don't swing, and long skirts tear in a wide stride: if it shows, try a shorter or looser fit, or other hair, and tell them what is left.
- **Shut eyes:** `character_view` with `eyes_shut` 1 and views of the face, if the game has it blink: the file has a morph target `Blink` on Body and Lashes (0 open, 1 shut), made from this face.
- **Speech:** `character_view` with `mouth` "jawOpen", then "PP", "aa", "O", and views of the face, if they talk in the game: the file has these shapes on Body and Mouth (teeth and tongue). For someone never seen talking up close, export with `speech` false, which is lighter.
- **Export**, when they want the file: `character_export`, with the animations they need.
- **More of a cast:** when others in the game are to be drawn alike, save this one's style with `character_look` (`from`), and give it to them (`to`). It changes painting, ink, outline and stylized shapes, never who they are. Look at each afterwards.
- **Credits:** items marked "must credit" oblige the game to name their makers. Give the person the list; the export also writes it to a `.credits.txt` beside the model.

## 7. The other way: a generated model

Tripo and Meshy make a 3D model straight from the picture. Offer this when the builder can't make what matters (a long beard, a creature, armour, a coat, unusual clothes or anatomy), or when they ask. Don't start it without their yes.

- **How:** `model_from_image`, or `model_from_views` for a truer back and sides, then `rig_model` for a skeleton. These use Tripo and are there only when the person's tool pack is set up. For Meshy, use its tool if you have one; otherwise they can make the model on its website and bring the GLB back. Check any result with `look_at_model`.
- **Cost:** the service's credits for each model, again for each retry, and again for rigging. Say so before each one.
- **Tell them this before they choose:** it will look closer to the picture, but it comes as one fused mesh, with hair, clothes and skin in one piece. **Cleaning it up, rigging it and animating it need a person's work to get right**, in a tool such as Blender: joints that bend badly, fingers stuck together, cloth that stretches with the arm, uneven triangles. Automatic rigging is a start, not a finished character, and you can't do that cleanup for them by asking again.

For someone in the background or standing still it may be fine as it comes. For a character who moves and is seen close up, recommend the builder if it can come near enough.
