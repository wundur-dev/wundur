# Drawn styles

Give a `style` (Painted, Comic, Noir, Animated film, Saturday cartoon) in the first call, before you judge any colour or face. It sets about thirty sliders at once, and changes how skin, hair and brows read. Then settle the few that don't suit this face.

## Comic and Noir

What they turn on: painted skin and clothes, ink, an outline, bolder eyes and lips, shading painted into the face, and hatching. What to look at every time:

| Look at | If it is wrong |
|---|---|
| A shaved or young face from the side: a hard brown patch on the jaw | `paint_cheek_shade` 0 and `paint_jaw_shade` 0. Either alone leaves part of it |
| Scratches on forehead and cheeks | `paint_hatch` 0.15, or 0 |
| Grey, white, fair hair or beard: black dashes | Nothing, when it is for a game: the file has none. For the tab, `cut_toned` 0.25 (`hair_ink` 0 doesn't do it; `cut_real` 0 does, in big smooth shapes, but takes a long beard away) |
| Very dark skin: orange or red | the thin brown in `body-and-face.md` |
| Smudges at jaw or temple | `soft_face` 0.7 |
| Brows gone or like chalk | `base_brows`, and a colour of their own |
| Large eyes, a worried stare, everyone alike | `bold` 0.3 and `brow_inner` 0. Often the best single change |
| Loose collars and open fronts look empty | `crease_ink` 0.5 |

To make it more of a drawing, raise `paint_lines` and `paint_crisp` before `outline`: a thicker outline only makes a sticker. To make it less even, `paint_patches` and `paint_marks`.

In a game, keep the painted shade low (`paint_cheek_shade`, `paint_jaw_shade`, `paint_hair_shade` 0.3 or less): it is fixed to the skin, and the game's own light casts a shade too, so they fight when the character turns.

## Painted and animated

- **Hand-painted, as in an animated film for adults:** `painted` 1, `painted_clothes` 0.8, the `paint_` ones about 0.7, `ink` 0.
- **Real cartoons:** `Animated film` (soft, round, large eyes) or `Saturday cartoon` (flat, bold, square).
- **Between the two:** `stylized` 0.3 to 0.6, then the `toon_` slider of what is still off (`toon_eyes`, `toon_head`, `toon_jaw`, `toon_hands`, `toon_build`).
- `toon_likeness` exaggerates what sets this one apart. It does nothing for somebody average, so mark their features first.
- Dots for eyes and mitten hands can't be made.

## Eyes in any style

`eye_light` (a catchlight) 0.7, `eye_ring` 0.6, `lid_shadow` 0.6. Nothing brings a drawn face to life faster.

## The same hand for a whole cast

Settle one face, save it with `character_look` (`from`), change it with `settings`, give it with `to`. In a look, a slider set to `null` is left to each character. Do that for what depends on the face: `cut_toned` for the grey-haired, `paint_jaw_shade` for the bearded. Then look at each: a look tuned on a rough old man is too much on a young woman.

## In the file

Paint and ink are in the pictures and go along. **The outline doesn't**: a game's toon shader draws its own, so the exported character looks less drawn than in the tab. Tell the person that before they are surprised, and judge the drawing with `outline` 0 if the game has no such shader.
