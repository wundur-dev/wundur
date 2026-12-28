# Clothes and things worn on the head

Dress from `base_` pieces: `base_top`, `base_bottom`, `base_skirt`, `base_dress` (in `whole`), `base_jacket`, `base_overshirt`, `base_hoodie` (in `outer`), `base_boots`. They are cut to the body at every change. A few sliders turn one into many garments:

| Wanted | How |
|---|---|
| Vest, tee, long sleeve | `base_top`, `sleeve` -1, -0.4, 1 |
| Shirt | `base_top`, `front` buttons, `collar`, `cuff`, `sleeve` 1; `tucked` for office |
| Roll-neck jumper | `base_top`, `neck` high, `collar`, `material` knit, `sleeve` 1 |
| Jeans | `base_bottom`, `material` denim, `worn` 0.4, `leg` -0.35 |
| Work or street trousers | `base_bottom`, `cargo`, `fit` 0.2 |
| Shorts | `base_bottom`, `length` -0.3 or less |
| Denim or leather jacket | `base_jacket`, that `material`, `front` buttons or zip |
| College jacket | `base_jacket`, `pattern` two-tone with a `pattern_color` |
| Parka, short coat | `base_overshirt`, `length` 1 (to mid-thigh), `fit` 0.3, open |
| Pencil skirt, full skirt | `base_skirt`, `leg` -1 or 1, with `pleats` |
| Trainers | `base_boots` at the lowest `length`: near, not the same. Or `shoes01` to `shoes06` |

Under a low neckline the chest is drawn smooth; `neckline_shape` 1 gives it its natural shape.

## Order

1. **Item and `fit`.** -0.2 is regular to the eye; from 0.5 up it is a costume.
2. **`material`**, before the colour, as each has its own colour and grain. Denim and leather want few `folds`, thin loose cotton more.
3. **`color`**, darker than you want it. Look, then correct.
4. **`worn`, then dirt.**

`drape` decides whether cloth rests on the body (1) or hangs round it like a tube (-1). If someone looks as if they wear a sack, raise `drape` before you tighten `fit`.

## Layers

A jacket goes in `outer` over a top. Keep the thing under it close: top `fit` about -0.6, a short `sleeve`, a `length` of 0 or less so its hem stays inside, no `collar` under a collar. Put it in a colour that would not shout if a speck came through. At a game's triangle count this matters more than in the live view.

## Dirt and damage

- **Lived in:** `worn` 0.3 to 0.5 and nothing else.
- **Dirty:** `stain` 0.45, `stain_size` 0.8, `stain_place` -0.5 (low down), and for `stain_color` **the same code as the cloth's own `color`**: cloth comes out lighter than its code, so that reads as old dirt. A darker or stranger colour in middling spots reads as camouflage.
- **Paint, blood, mud on purpose:** the strong colour, `stain` 0.15 to 0.3, `stain_size` -0.5.
- **On denim** smaller marks look right: `stain` 0.35, `stain_size` 0.5, a code just darker than the jeans'.
- **Torn:** `ragged` 0.3 for hems, `holes` 0.2. Holes at the knees open wide when someone sits: look at it.
- `scatter`: any number from 0 to 1, another for everyone.

## Head

`hat`, `mask` and `eyewear` go on together, over any hair.

- Hats: `base_cap` (it can be turned back to front), `base_beanie`, `base_fedora`, `base_cowboy`, `base_bucket`, `base_beret`, `base_top_hat`. `trim` is the peak, band or turn-up.
- Masks: `base_mask`, `base_cup_mask`, `base_bandana`. `rise` -0.5 leaves the nose out, -1 is under the chin; `hang` true lets a mask dangle from one ear.
- Eyewear: `base_glasses`, `base_sunglasses`, `base_goggles`, `base_eyepatch`. `rise` pushes them up on the head. `trim` is the lenses. Judge glasses in the file: the outline makes them heavy in the tab. `thick` 0 is a good start; at -0.8 they are wire.
- **A logo or badge** is an entry in `tattoos` at the `place` "hat front", "mask front" or "eyepatch", printed as the picture is, white and all. Shirts and jackets can't take one yet: say so.

`character_options` with `what` hat, mask or eyewear lists each one's own settings.

## Look at it moving

Views `front, back, legs` with the animations Walk and Sitting, and whichever the game uses most. Trousers and boots: the legs go over boots unless the bottom has `boots` true. Long or narrow skirts tear in a wide stride and when sitting.
