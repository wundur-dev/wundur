# Hair and beards

Start from a `haircut` and change its Hair shape sliders (`cut_`). Those cuts are Wundur's own: light, shaped by sliders, and they keep the hair's colour. Judge by outline and length, not by name.

| Wanted | Start from | Then |
|---|---|---|
| Short, tidy | Crop, Side part, Slicked back | `cut_fade`, `cut_part`, `cut_volume` |
| Short, choppy | Textured crop | `cut_tufts`, `cut_sides`, `cut_fringe` |
| Very short | Buzz cut, Fade | `cut_fade` |
| Tight curls | Short curls, Curly fade | `cut_curl`, `cut_volume`, `cut_frizz` |
| Round, standing out | Afro | `cut_length` for its size, `cut_volume`, `cut_fade` for a high top |
| Chin to shoulder | Bob, Bob with a fringe, Curly bob | `cut_length`, `cut_ends`, `cut_bangs` |
| Long | Long, Long waves, Long curls | `cut_wave`, `cut_before`, `cut_swing` |
| Tied up, plaits, buns | an item: `ponytail01`, `braid01`, `elvs_braid_bun` | `hair_` sliders; many need credit |

`cut_` sliders shape only `base_` hair (what the haircuts wear). `hair_` sliders (`hair_length`, `hair_up`, `hair_size`, `hair_grey`...) work on every hair.

## What the sliders do that you might not expect

- **`cut_real` 1** is single strands, what a new character has. 0 is smooth drawn shapes, good in a cartoon. **A beard that hangs (`beard_length`) needs it on**; at 0 only a painted short one is left.
- **`cut_toned`** redraws the hair in many painted strips. At 0.25 it makes a beard fuller. In a file it costs some 3,000 triangles: for a game use it on beards. On a curly bob it leaves dark loops and a hole at the crown. Above 0.6 it is rough.
- **`cut_round`** makes short hair (Crop, Side part) stand out all round the head, cut to one round shape: 1 is an Afro, 0.5 a short natural one. `cut_length` is then its size, from 3 cm to a hand's breadth. It needs `cut_curl` from about 0.5: straight hair looks like a haystack. Bobs and long hair ignore it.
- **`cut_spikes`** is nearer a switch than a scale: 0.2 is a tufty crop, from 0.35 it is spikes.
- **`cut_curl` with `cut_wave`** on a bob fight each other and leave a ragged crown. Use one.
- **`cut_uneven`, `cut_strays`, `cut_volume`** a little above 0 keep hair from looking like a helmet. All three high look unwashed, which is sometimes wanted.
- **`hair_ink`** draws ink strokes along strands. 0 to 0.3 on pale hair; near-black hair hardly shows them.
- **`hair_mirror`** 1 turns any hair the other way round, for a parting on the wrong side.

## Colour

- Give a real hair colour, not the highlight you see: `#2a1d16` dark brown, `#0f0d0d` black, `#6b3a22` auburn, `#b08a55` fair.
- **Grey all over:** a mid-grey `color` (`#5c5550`) with `hair_grey` 0.5, and `scalp_dark` 0. **Going grey:** the colour they had, `hair_grey` 0.4 and `grey_salt` 1, strand by strand. A near-black colour with `hair_grey` 0.7 looks grey in the tab but dark in the file, with a black crown. 1 is white, and so is any greying of a pale colour. `grey_temples` with `grey_narrow` 1 does the temples alone.
- **Brows follow the hair.** For grey or white hair give `brows` a dark warm brown of their own, such as `#33291f`: greys look blue on skin.
- Dark hair hides gaps. After making hair lighter, look again at the parting, crown and back; `scalp_dark` 0.7 hides what shows, but not on grey hair, which it gives a dark crown.

## Beards

`beard` alone is painted: 0.1 a day's shadow, 0.25 stubble, 0.6 short, 1 full. `beard_length` then lets it grow (with `cut_real` 1): 0.3 is a full one, 1 hangs on the chest. `beard_moustache`, `beard_chin` and `beard_sides` at 0 take that part away. `beard_edge` low and `beard_neck` up is a man who doesn't trim. A ready-made man may bring his own beard: `beard` 0 shaves him.

## Under a hat

Choose the hair as it is without the hat, then put the hat on. Hair under it is pressed or left out by itself, and what hangs below stays. High hair, such as an Afro, is pushed out at the edge: look from the side. In an exported file the hidden hair is gone, and in a light one its triangles go to the body, the clothes and the hat (a full beard stays, 1,200 to 2,200 of them). So for a hat that comes off in the game export them once with it and once without.

## The undercut

`base_undercut` has sliders of its own (`hairline`, `sweep`, `lock_tip`, `stubble`...). `lock_separation` 0.5 makes separate locks, and `front_variety` 1 and `full_sides` 1 only work with it. Its shaved side, and that of the ready-made Undercut, ends over the ear in a point: `stubble_ear` 1 takes it on down in front of the ear, rounded at the temple.

## Before you call it done

`face, face left, face right, back`, then Walk. Look for skin at the crown and nape, hair inside collars, and a straight cut edge.
