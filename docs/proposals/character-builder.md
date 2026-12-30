# Character builder

Status: first slice approved 2026-12-19; the other sliders, then hair, brows and lashes, added 2026-12-20. Branch `character-builder`.

## Why

Humanoid characters are a common need and take a long chain of outside tools. Generated
(image to 3D) characters are one fused mesh that deforms badly. A parametric human has clean
joints by construction. The prototype (Blender and MPFB behind a web page) worked but took
about 3 seconds per change; the goal is to see every change at once.

## Approaches

| | Trade-off |
|---|---|
| **Native, blended on the CPU (chosen)** | No Blender. The renderer already sends the whole mesh each frame, so nothing new on the GPU; the agent's tools and the tab share one crate. |
| Native, blended in a GPU shader | Faster with many targets at once, but a second path to keep in step with the CPU one that export and the agent need. Revisit only if blending is measured to be slow. |
| Keep Blender, talk to it live | Least new code, but needs Blender installed and is never instant. |

## Design

- `wundur-human` (no UI): the packed body, shape blending, joints, retargeting, and the
  `.character.json` file. Written from MakeHuman's data formats; none of MPFB's GPL code.
- The tab (`character_view` in `wundur-app`) draws on its own thread with the GPU renderer.
- Joints are defined by body vertices, so the skeleton follows the shape. Clips are retargeted
  as they play, so a slider moved mid-animation shows at once.
- Never undressed. What goes under the clothes (`src/under.rs`) is an upper and a lower layer, none
  unless chosen, each from small to full. It is painted on the skin, so it can't clip. With none
  chosen, a plain charcoal cover is drawn wherever nothing is worn, and a small one where clothes
  leave a gap; under clothes that cover the body nothing is drawn. The skin pictures are plain
  there and the body is smoothed. No genital targets. No bust sliders for ages under 18 (the
  first slice starts at 18).
- Sliders are limited together where several at once distort the body.

## Licences

- Base mesh: CC0, stated in `base.obj`. Targets, rigs and weights: CC0 (MPFB `LICENSE.md`,
  section C; the Mixamo weights file says CC0 itself). System skins: CC0, stated in each file.
- Community hair and clothes are mixed: CC BY ones are in, with credit (see Clothes and
  credits); AGPL ones are left out.
- Mixamo clips are not bundled: the person picks their own GLB.

## First slice

1. Pack the data (`examples/pack.rs`), checked against Blender and MPFB's own result.
2. Shape, joints, retargeting, file; tests for each.
3. The tab: age, weight, muscle, waist, head size; play and scrub clips from a GLB.
4. Frame times and close-ups of elbows, wrists and hips.

Not in it: clothes, hair, export, agent tools, children.

## The sliders

In groups, all in one table (`SLIDERS` in `doc.rs`) that the packer, the body, the tab
and the file read. A new detail slider is a line there and a run of `examples/pack.rs`.

- Alone, every slider has its whole range. What others are set to can stop one (a waist on a
  thin body, legs on a tall one), and a group of the body's is eased off when many of its
  sliders are far out. The face's are not: one is held only where the lids, the lips or the skin
  would cross itself (`whole.rs`). The tab says which and at what, and the file keeps what was
  asked for.
- Posture is in "Body shape": `neck_angle`, `head_forward`, `shoulder_roll` and `upper_back`
  (`body::stand`). The spine bends as one curve from the small of the back to the skull, the
  shoulders ride on it and the face stays level. It changes the rest pose, skin and bones together,
  so clothes, every animation and an export follow, and an export still rests in a T. The mesh was
  made stooped (its neck 23 degrees forward, where the animations' own skeleton has 11), so everyone
  is first brought upright by as much.
- Adults: age starts at 18, and near it neither the face nor the height can be made younger.
- Three CC0 skins are mixed by heritage; the skin tone leaves the underwear alone.
- `masculine` ("Feminine / masculine", added 2026-12-22) goes from a woman's body at 0, the usual, to
  a man's at 1, mixing MakeHuman's own shapes for each at every age, build and heritage; every other
  slider works on top. The skin follows (three CC0 men's skins, mixed the same way). A bust fades
  out by 0.8, and from there on the chest may be bare; below that everyone has something on it, and
  below the waist everyone always has: trunks on a man. A file without the slider looks as it did.

- Beards and body hair are painted on the skin (`beard.rs`), in the hair's colour (the brows' on a
  bare head): `beard` from a shadow over stubble to a short close beard, with a slider each for the
  moustache, chin, sides, neck, cheek line, edge, shade and a dotted, drawn look; `chest_hair` and
  `limb_hair`. Where each hair is depends on the place on the packed body alone, so it follows any
  face, and more of it only adds. There is no relief and nothing stands off the skin.
- The layer under the clothes (`under.rs`): `under_top` goes from a bandeau over a tank top to an
  undershirt with sleeves (`sleeve`), `under_bottom` from briefs over trunks to long johns, with a
  waistband in another shade (`cuff`).

## The face: shaped by hand, and matched to a picture

- 27 handles (`handles.rs`) move a place on the face and what is round it, up to 25 mm out, up
  and forward, the same on both sides. They are added after the sliders, so later slider changes
  still work, kept in the file as `settings.shape`, and part of every export. The mesh, its
  pictures, skeleton and weights are the same whatever the face.
- `likeness.rs` compares 24 marks on a picture from the front with the same places on the
  character, in distances between the pupils, and works out the sliders (then, for what is left,
  up to 6 mm by hand) that bring them together: from the face as it is, staying near it.
- Marks are found with macOS Vision, on the machine (`face_finder.rs`); elsewhere they are placed by
  hand. It finds no ears, skull or hairline, and is a little out on drawn faces, so every mark can
  be dragged. The picture and its marks are in the character's file (`picture`).
- The front says nothing about depth: nothing is moved forward or back by a match, except to keep
  room between the nose and the lip.
- Not there: a face that differs from side to side at rest. (One that does as it moves: "The face moves", below.)

## Hair, brows and lashes

Added 2026-12-20: 46 hair styles, 12 brows and 4 lashes, in `data/wear.bin`
(`examples/pack_wear.rs`, `src/wear.rs`).

- They are refitted to the shape with MakeHuman's own maths and move with the bones under them.
  Long hair follows the head stiffly: nothing swings.
- The pictures are kept as light and dark only, evened out, and the colour chosen is laid on
  them. The braid's was painted for black hair and stays a little streaky when blond.
- Brows take a darker shade of the hair's colour until they are given their own.
- In the file: `"wear": { "hair": { "id": "braid01", "color": "#211c1d" }, "lashes": null }`.
- Wundur's own hair, `base_undercut` ("Undercut", CC0, `src/hairdo.rs`): an asymmetric
  undercut. Its shape is a side sweep modelled for the owner (19 solid locks, made lighter to
  23k triangles, with the shade between them baked into its picture), packed in
  `data/undercut.bin` and `data/undercut.png` already placed on the packed body's head, the
  fringe lifted off the left eye. It is fitted like packed hair, so it suits any head and moves
  with it, and it is opaque. The shaved right side and back are painted on the scalp as stubble
  in the hair's colour, wherever the locks don't lie close over it, fading in from the hairline
  and on into the dark just under them.

- "Hair position" sliders turn, tilt, raise and size any hair. Wherever it is put, and however
  wide the skull, hair is kept as far off the skin as it was made (`Piece::lift`).
- `base_undercut` has sliders for its hairline, how low its front lock sweeps and its tip hangs,
  and how far forward, how dark and how crisp the stubble is.
- "Hair position" also makes any hair fuller on either side by itself, and the crown higher or
  flatter; the hairline stays.
- "Hair cut and colour" (`src/barber.rs`) works on any hair, by the locks it is made of and which
  way the strands run on its picture. `hair_mirror` turns it the other way round. `hair_length`
  shortens it, down to the ears: what is above the cut stays as it was, and each lock ends in
  points on its own surface instead of being squeezed or cut flat. Hair that ends about the ears
  already stays as it is, and so does the solid undercut, whose picture is in pieces that run no
  one way (its separate locks can be cut). `hair_front` brings what hangs beside the face closer
  or further out. `hair_strands` draws finer strands on smooth hair.
  `hair_ink` draws ink strokes along the strands of any hair, a few together and thin at both
  ends, and `hair_ink_width` makes them finer or bolder; on nearly black hair they hardly show. `hair_grey` greys all of it,
  the beard too; `grey_temples` greys only the sides, with the top as it was, `grey_narrow` keeps that to the
  temples and `grey_salt` greys strand by strand; `grey_streak` is a
  streak, with `grey_streak_side` and `grey_streak_width`, by where round the head each strand
  comes down, wherever it is parted. Locks share a picture, so one that is partly grey gets a
  piece of its own beside it, painted smoothly: the picture is twice as wide in the export. On
  hair made as one cap, which has no strands to follow, the streak goes by place. A lock that
  begins below a cut goes entirely.
- `base_crop`, `base_side_part` and `base_bob` ("Crop", "Side part", "Bob", CC0, `src/grown.rs`)
  are grown by code instead of modelled, at about 1,500 to 1,900 triangles as they start and
  under 3,000 however they are set: a smooth cap over the scalp, its strands painted the way it is
  combed and its edge going strand by strand, one sheet over it, and broad locks on that. The
  "Hair shape" sliders (`cut_...`) shape them: length, volume, where it is parted (the crop: which
  way its front lies), a fringe down to the brows, the front lifted, sides and back faded into
  stubble, waves, ends in or out, ends uneven, fewer or more locks, and how light and dark the
  strands are. The mesh is made again for each, so nothing is stretched. "Hair position" and "Hair
  cut and colour" work on them too; `hair_length` grows them shorter instead of cutting them. What
  hangs below the head moves with the neck and the chest.
- `base_waves` ("Waves", 2026-12-23) is grown the same way: long wavy locks, each with waves of its
  own, that go before or behind the shoulders and stand off the body there (`Group::drape`), just
  under 3,000 triangles as it comes. The "Hair shape" sliders work on it. It has bones of its own
  (`src/swing.rs`): six chains of three under the head (`Hair_Front_L_1` and so on). In every
  animation they lag behind the head, hang when it tips, and are kept off the neck, the chest and
  the back; `cut_swing` makes that stiffer or looser. An exported file has the bones and their turns
  in each animation, so an engine needs nothing more; animations from elsewhere don't move them,
  but an engine's spring bones can. They are kept off the body as it stands, not off raised arms
  or thick clothes.
- `lock_separation` ("Locks apart") draws the undercut again as 22 separate locks
  (`src/locks.rs`): each is a line of places from the shaved edge over the top to the left, a
  rounded blade along it that ends in a point, and its own part of a picture. At 0 it is the
  solid hair above, exactly; just over 0 it is the other mesh, so the look changes at once
  there, and from then on the slider only parts them. They have fewer triangles (20k), the
  stubble darkens towards them without an edge, and their own ends turn in and out a little;
  `end_flick` turns them all. `strands` paints lighter and darker strands along the locks, for
  both meshes.
- `full_sides` ("Sides and back full") needs `lock_separation` above 0, and turns the sides and
  back into broad waves that lie over each other (`SIDES` in `src/locks.rs`), traced from pictures
  of the left, back and right: each place is where it is seen in one of them, on the outside of
  the hair (`SHELL`). The varied front hangs further back then (`HANG`), and looks the same from
  in front. There are ten more locks, about 4,500 triangles. At 0 it is what it was, exactly.
- `soft_face` ("Light on the face soft") evens which way the skin of the head faces, over the
  cheeks, jaw, skull and neck, so that the small dents sliders and handles leave don't catch the
  light as smudges. The shape stays, and the eyes, nose, lips, chin and ears keep theirs. It is in the
  exported normals.
- `neckline_shape` ("Shape in a low neckline") gives the chest its shape where a top is cut low;
  the skin is otherwise smoothed flat there, as cloth would lie. It works only under a top or a
  whole outfit, goes by how far the bust stands out, and is less in loose clothes. The clothes are
  fitted first and the skin only goes in behind them, so nothing comes through. The crease itself
  is a little darker in the skin's picture, as deep as it goes: light from all round would leave
  it as bright as the rest.
- `neckline_height` ("Neckline shape lower / higher") moves that shape down or up, no deeper; 0 is where it
  has always been. It does nothing with `neckline_shape` at 0 or without a top.
- `eye_ring`, `iris_light`, `lid_shadow` and `eye_light` (with `eye_light_size` and `eye_light_side`)
  are drawn into the eyes' picture (`eyes.rs`): a dark ring round the iris, light low in it, the
  upper lid's shadow, which follows the lid as it is shaped, and a catchlight with a small second
  one across from it. In a game they show under any light, and move with the eye.
- Tusks and fangs grow out of the mouth: the root is in the gum behind the lip, and `tusk_lip` pushes
  the lip out and down round it (the upper one over a fang's). They leave the mouth outward and curve
  up, thickest a third of the way, with `tusk_worn` tips; `tusk_uneven` makes the two differ.
- `lid_uneven` and `mouth_crooked` (Face proportions) lower one upper lid or one corner of the mouth.
- `crease_ink` draws creases in ink on what Wundur cuts: up from the edge of a collar, and off the
  edges of an open front. They begin in the line `ink` draws there.
- `stylized` (Style, "Stylized shapes", 2026-12-23, `src/toon.rs`) gives any character the proportions
  of a stylized game or film: a larger head, larger eyes, a smaller nose, a tapered jaw, a slimmer
  neck, larger hands and feet, a more pronounced figure, longer legs and fewer, smoother planes.
  Each has a `toon_` slider of its own on top, most of them both ways. It is worked out on the body
  as the other sliders made it, so who it is stays, and hair, clothes, bones, blinking and speaking
  follow. The skin round the eyes slides along the face, so cheeks and temples keep their form.
  By itself that is people, exaggerated.
- Cartoons (Style, "Cartoon shapes" and the last of "Effects", 2026-12-23) go past that by leaving things
  out. All are `toon_` sliders, nothing at 0, so any character can have some of them:
  - Shape: `toon_face` (short below the eyes), `toon_corner` (a round face, or a square jaw), `toon_plain`
    (a nose without wings and nostrils, plain lips), `toon_mouth`, `toon_round` (tall, open eyes),
    `toon_iris` (small in the white, or larger still), `toon_build` (lanky or chunky), `toon_shoulders`,
    `toon_taper` (limbs), `toon_posture` (a stoop becomes a hunch; nothing for one who stands straight),
    `toon_proportions` (head, hands and feet larger still on shorter legs, to read from far off) and
    `toon_likeness` (a caricature: what the face and build sliders say of someone, exaggerated, so
    people stay different under one style).
  - Drawing: `toon_flat` (one skin colour; hollow cheeks and tired eyes are then drawn on it),
    `toon_light` (lit evenly: part of each colour shines by itself, in exported files too),
    `toon_cloth` (no grain, no small folds), `toon_stubble` (one patch), `toon_lashes` (a thick line
    on the upper lid, plain on a man), `toon_lid` (that plain line, on anyone), `toon_lines` (age in a
    few bold lines, as many as age and `wrinkles` say), `toon_brows`, `toon_hair` (fewer and bigger locks, for hair that is grown).
  - However narrow a jaw is, a cartoon's stays wide enough for its teeth; tusks and fangs lean out
    over the lips; the outline leaves the eyes' sockets alone, where it showed as ticks.
  - A style leaves what someone is: heavy lids aren't opened, brows that hang aren't lifted, small and
    clouded eyes stay so, and mouths that turn down do.
  - Big hair that hangs is one closed sheet with its locks modelled in it. Loose locks showed gaps.
    Exports keep grown hair whole and take their triangles from the body and clothes.
  - The styles are two: Animated film (soft, round, large eyes) and Saturday cartoon (flat colour,
    bold lines, square, small irises). "Cartoon", which they replace, still names the first.
  - Dots for eyes and mittens for hands would need another mesh.
- `mannequin` (Body, "Build") makes a character with nothing on a shop's mannequin up to the neck
  instead of someone in plain underwear: neutral grey, one smooth form at the chest and the seat,
  and nothing to see. It is on from 0.5, and not in between. Dressed above and below (a man: below),
  or in underwear that was chosen, it changes nothing: arms and legs are skin. It is grey because the
  same form in the colour of skin looks like a naked person, which the builder never makes. Tattoos
  still show on it, to place them.
- `brow_taper` thins both ends of any brows. `brow_hairs` draws Wundur's own (`base_brows`) as hair
  strokes instead of one solid shape; the others are hairs already.

Added 2026-12-22, for variations (another outfit for another scene): Clone, in the tab's toolbar,
writes what is seen, saved or not, to a file beside it named -1, -2 and so on, and opens it with
its name ready to be typed over. "Save as…" goes on in a file of another name; the first stays as
it was last saved. A character renamed in the file list keeps its open tab.
- `stubble_dots` ("Stubble dotted") draws the shaved side as an artist would: an even tone with a
  clean grainy edge and round dots.
- `front_variety` ("Front varied") needs `lock_separation` above 0, and turns the front and top of those separate locks into another
  set (`DRAWN` in `src/locks.rs`), drawn after a picture: nine that fan out of one knot at the
  hairline, cross over and under each other and end each by itself, and three behind them by the
  ear. At 0 it is the front before, exactly; in between, each lock is part of the way. Their
  places are in the picture's lengths (one is the distance between the pupils), and they lie on
  the picture at the sliders in `AS_DRAWN`; the hair's other sliders move them from there. The
  locks at the back keep their places but where they would fill the notch or the gaps between
  the ends, as the outline from behind is the one from the front. It also has `strands` painted
  another way: one broad light on each lock's bend, darker roots and ends, and a few thin lines.
- `base_brows` ("Drawn", `src/brows.rs`): solid, thick, even brows. Lift, spacing, thickness, length,
  arch, the inner ends and the outer ends have sliders that work on all the brows, and
  `brow_soft` draws the inner ends out thin and fades them into the skin.
- `lid_heavy` lowers the upper lids over the eyes, or raises them, as a share of how far they are
  open. The corners, the lower lids and the pupils stay (`handles::lids`).

## Skin details

Added 2026-12-20: wrinkles, freckles and how dark they are, moles, blush and tired eyes
(`examples/pack_skin.rs`, `src/skin.rs`), laid on the mixed skin and never on the underwear.

- Wrinkles are what MakeHuman's CC0 old skins have that the young ones haven't, kept as light
  and dark so they suit any skin. They come with age from 35; the slider adds or takes away.
- Freckles and moles are made by us: a fixed list with a rank each, so a slider adds to the
  ones already there.
- Wrinkles are in the normal map too, so light catches in them; freckles and the rest are paint.
- `abs` ("Ab definition", 0 to 1, added 2026-12-21, in Body: Torso and hips): MakeHuman has no shape
  for them and its belly is too coarse to carve, so they are relief in the skin's normal map, a few
  millimetres deep: two columns of rounded blocks, three pairs over the navel growing shorter
  toward the ribs and a longer, softer one under it, the lines between rising to the sides and
  a little uneven, and lines from the hips toward the groin (`painting::abs`, on the body as it
  usually stands, so they sit right on any shape). With a painted skin they are painted too,
  as much as the skin is. Not on the silhouette: from the side nothing changes.

## Clothes and credits

Added 2026-12-20: 19 tops, 21 bottoms, 32 whole-body pieces and 29 pairs of shoes, from
MakeHuman's own clothes and its site's asset packs.

- Which slot a piece belongs in is measured: the packer sends rays out from the skin and sees
  which parts of the body it covers. The table in `pack_wear.rs` has to agree or packing stops.
  Names and tags are not trusted.
- A whole-body piece takes the place of the top and the bottom, and either of those of it.
- Skin under cloth, well away from its edges, isn't drawn, nor is cloth under other cloth: tops
  go over bottoms, and of trousers and boots the one further from the leg is the outer.
- Skin near an edge of cloth Wundur cuts, where one can still look in, goes in up to 7 mm and is
  held by the bones as that cloth is, less so towards the edge (`Garment::sinks`): held each their
  own way, they came through each other where a joint bends. Under trousers that lie on the skin it
  ends 1 cm in from the waistband (`Human::end_skin`). It is so in an export too, for any clip.
- They come in the colours they were made in. A colour chosen is laid on the picture's light
  and dark, so a patterned piece becomes shades of one colour.
- Where no clothes are, and under those that leave skin bare, there is a plain band and shorts.
- Shoes lift the character so their soles are on the floor.
- Credits: each item has its author, licence, page and, where it was made after somebody's
  work, whose. The licence is the stricter of what its own file and the pack say; the packer
  refuses anything but CC0 and CC BY. Items that must be credited are listed apart in the menus,
  the tab lists what this character's game must credit (with a button that copies it), and About
  has a Credits tab with everything.
- Left out: items whose own file says AGPL though the pack says otherwise, fan art, what carries
  or looks like a brand, what has over 28,000 triangles, and an open cardigan (a coat).
- Skirts and long gowns follow the legs: a floor-length hem tears into points in a long stride.
  Cloth needs its own bones or simulation for that, which is the game's to do.

## How clothes sit

- A top hangs: from the armpits down it goes straight from what stands out above to what stands
  out below, all round, instead of following every hollow. Those cut close (a camisole, a bodice)
  don't. Then it is pushed out of the body and of the trousers under it, and its outer layers stay
  outside its inner ones.
- A top, a bottom and a whole-body piece each have a fit: `loose` (tight to loose), `length` and
  `raise`, from -1 to 1. It is kept with the item (`"fit": { "length": 0.4 }`). A longer hem
  goes with the bones it then lies on. A shorter one is cut at a level line, not squeezed up, and
  the skin it bares is drawn again. Tight brings cloth to the body, inner layers still under outer.
- Clothes of under 1,000 triangles are made finer when they are put on (cargo pants 392 to 1,568),
  curved between their corners and held by the skin there, or they fold in creases. So they are the
  same in the tab, in how animations fit and in an export.
- Known: a polo shirt's own hem, a band by itself, is ragged unless cut; long hems over loose
  trousers can bunch at the sides; bent far over, trousers come through the back of a shirt.

## Clothes Wundur cuts

Added 2026-12-20: a T-shirt (`base_top`) and trousers (`base_bottom`), the first offered in each
slot. `tailor.rs` cuts them for the body as it is each time it changes; no mesh is stored.

- The body is cut in slices a centimetre apart, each as far as it reaches every way. Cloth goes
  straight over the hollows, with room, and down the body it comes in only as fast as its fit
  lets it. Tight, regular and baggy each have their own room, fall, shoulder drop and armhole or
  crotch depth; both neighbours of the fit asked for are cut in full, with the same rows, and
  what is worn lies between them.
- Controls, -1 to 1: `fit`, `length`, `sleeve` and the `neck` (crew, scoop, v, high) of a top;
  `fit`, `length`, `rise` and `leg` (tapered to wide) of a bottom. A length is where the cloth
  ends, with its edge folded in, not a mask. In a file they are beside the id:
  `{ "id": "base_top", "fit": 0.4, "sleeve": -1, "neck": "scoop" }`.
- One layout each, 2 m of cloth on the picture's side, nothing mirrored: front, back, sleeves or
  legs apart. 1,000 (sleeveless and cropped, shorts) to 4,000 triangles.
- Each place moves with the skin it hangs over, not with what is nearest, or a wide sleeve would
  be held by the ribs. Skin is left out where no ray from it gets past the cloth.
- `nothing_comes_through_as_it_moves` measures it: in the T an export rests in, Crouch, Sit
  down, Sitting, Jog, Sprint and Reach up, what was under cloth and is seen through it, at each end of the fit.
  `measure_through` prints the same for a heavy and a light body.
- Known: with the arms straight up, a few millimetres of collar bone can come through beside a
  scoop neck, or a baggy V.
- Each panel is laid flat as its pattern would be cut: every triangle as near its own shape as can
  be, the hem level (`flatten`). So weaves and stripes run straight; front and back stripes can
  miss each other by a centimetre or two at the side seam, as on most shirts.
- `collar`, `cuff` and `tucked`, true or false, beside them. They are sewn on once the cloth has
  settled, or smoothing would take their folds out, and each place of them goes with the cloth it
  lies on. A collar stands up inside the opening and folds over: a shirt collar on a crew neck, an
  open polo on a v, a flat round one on a scoop, a turned-over roll-neck on a high one. A bottom's
  `cuff` is a turn-up, its pale side out when it is denim.
- `tucked` turns the order round: the bottom is cut first with a little more room at the waist, then
  the top without it in the way, drawn in to the body at the waistband, kept inside it, and ended
  under its rim (4 cm, or 2 in a community bottom), followed all the way round, as many are cut
  higher or lower behind. The skin there is left out. `length` then does nothing, and Wundur's own
  bottom gets a waistband. Any bottom will do; only Wundur's own top can be tucked.
- `front`: plain, `zip` or `buttons`, a strip laid down the middle of a top or a jacket. Its rows are
  the cloth's, so it bends with it.
- `outer`: a jacket, an overshirt or a hoodie, worn over a top or a whole-body piece, cut like a top
  with more room and over what is under it. `open` cuts its front in two and slides each half aside;
  `cuff` ribs a jacket's and a hoodie's cuffs and hem. A `collar` or a `hood` lies down; a hood can't
  go up, as hair would have to go with it.
  - What is under it is drawn in to a closer fit than its own, its cuffs aren't turned up inside a
    sleeve, and what one can't see isn't drawn, so it can't come through. It stays near the neck, the
    sleeves' ends and an open front, where one sees in.
  - It bends with the body, like a top. Only its sleeves below the shoulder and the edges of its front
    go with the cloth they lie on: all of it doing so tore the collar and creased the armpits.
  - `nothing_comes_through_a_jacket_as_it_moves` allows 2 mm, behind the zip at the hem.
    `measure_jackets` prints it for heavy and slim bodies and over every top there is. Community tops
    show a few millimetres in places; a polo's own collar and a hooded sweater's hood do more.
- With everything on, a garment is up to 5,300 triangles (a long overshirt with buttons).
- `hat`, `mask` and `eyewear` (added 2026-12-28): worn on the head, all three at once.
  - Seven hats (`hats.rs`) are worked out round the skull as it is: a smooth band, a crown over it, a
    brim, a peak or a turn-up. Hair above the band's edge isn't drawn, hair just under it is pressed
    between the skin and the band and goes with the head, and below that it is as it was cut. So any cut
    goes with any hat. In a file the hair is cut the same way: taking the hat off in a game needs the
    character exported without it as well.
  - Masks, a bandana, glasses, goggles and an eyepatch (`gear.rs`) are laid over the face as cloth drawn
    tight over it would lie. The skin well inside a mask isn't drawn, so lips don't come through as
    they speak. Beards go under a mask and come out below it; hair that falls over the face lies over it.
  - Lenses are a mesh of their own (`Lenses`), with a see-through material, in a file too.
  - Art on them is in `tattoos`, at places of their own; a picture keeps the white inside it.
  - They go with the head bone (a bandana's tip and a hanging mask partly with the chest). Nothing on them
    swings by itself yet.
- `shoes`: `base_boots` (added 2026-12-21), flat ankle boots cut round the feet as they are: rings
  round the foot by height (each takes in all of the foot above it, to the ankle, as a last does), a
  box over the toes, a shaft that goes up as a tube, and a flat rubber sole under a welt. Sliders:
  `fit`, `length` (just over the ankle to mid-calf), `sole` (thin to chunky; it lifts the body by its
  thickness, as any shoe's lowest point does) and `toe` (rounder than the foot, as it is, or
  square). Leather unless chosen; the sole is `pattern_color`, nearly black unless given.
  - Trousers and shoes: Wundur's trousers go over shoes, cut round boots, or into them with
    `boots: true`. The layer beneath is pressed in under the other, against its outside only (what
    is folded in at a hem faces the other way and pushed shoes out), and what of the trousers is in
    a shoe or lies over its top moves as the shoe does, so a bending foot doesn't push one through
    the other. `nothing_comes_through_shoes_as_they_move` checks ours and three community pairs,
    either way: 3 mm at most, a toe under a hem sitting down.
  - A trouser waistband can stand further out than the shirt a close jacket was cut over: what of
    a top or a bottom still lies outside the jacket is pressed in under it
    (`nothing_stands_out_of_a_jacket_at_rest`).
- `bottom`: `base_skirt`, and `whole`: `base_dress` (added 2026-12-22). A skirt is closed rings round
  both legs together, from the waist to the hem; a dress is a T-shirt's cut whose lower part is the
  same skirt. Sliders: `fit`, `length` (mini, the knee, the ankle), `rise`, `leg` (a pencil's to a full
  one), `pleats`, `dip` (the hem longer in front or behind), `slit` (their left side), `folds`; a dress
  also `sleeve` and `waist` (how far it is drawn in), with a neck, a collar, cuffs and a front to the
  waist.
  - Each place goes with the leg on its side, changing over only in the gap between them, or a knee
    comes up through it. Below the knee it hangs from both legs more and more, so one shin going back
    doesn't take the hem with it, and as they sit both do the same. A short one's hem in front stays
    back a little and lies down on the thighs. There are no bones or simulation of its own: a long full
    skirt in a sprint swings with the legs and no more.
  - One can see up it: skin is left out only 20 cm in from the hem, and there is always cover below.
  - A full one is wider than its half of the picture, so both panels are drawn smaller there, as much
    (`zoom`), and a pattern on them with them, to be as large on the cloth as on a top.
- `folds`, -1 (smooth) to 1: loose cloth falls. A garment is cut as an offset of the body, which
  looks blown up when it is wide; so a mesh of the same cloth 16 times as fine is let go
  (`drape.rs`): it can't stretch, bends as stiffly as its fabric, is held where it is sewn tight and
  lies on what is under it. Broad folds become the garment's shape, fine ones its normal map, and
  its colour is a little darker deep in them. There is more cloth where a limb bends and over cuffs,
  waistbands and shoes, and only more width where a shirt hangs free. How much goes by the room under
  it: what fits close stays smooth. It is worked out standing: folds move with the bones and don't
  change as the character moves. It settles on a coarse cloth first, then a little on the fine one.
- `drape`, -1 to 1, of tops, jackets and trousers: how it hangs. At -1 cloth goes straight down from
  what stands out, with its room all round, which looks like a tube whatever the fit. At 1 it rests
  on the shoulders, chest, shoulder blades and seat with less than a centimetre under it, and falls in
  below them (`Slices::rest`), less the more cloth there is. Straight legs end a little narrower.
- `seams` and `texture`, 0 to 1, and `pockets` and `cargo`, true or false (`stitch.rs`): seams, hems
  and stitches (yellow on denim), a waistband with its button and fly, a jeans' yoke, pockets of each
  garment's kind; all drawn on the picture and the relief by where a place is on the cloth before it
  fell, in metres. Only cargo pockets are also in the mesh, standing off the leg. `texture` is a deeper weave
  and dye that took unevenly.
- What is put on has `folds` 0 (-0.2 a top and trousers), `drape` 0.5 (0 a jacket), `seams` 1, `texture` 0.4 and pockets, written into the file. A file
  without them is drawn as before.
- Not yet: logos on clothes (tattoos are below). Sleeves hung wide flare when arms go up: cloth
  that falls as it moves needs simulation, which is the game's to do.

### What they are made of

`fabric.rs` draws it into the garment's own pictures (colour, normal, roughness; 2,048 wide), so any
engine's plain material shows it and an export carries it.

- `material`: cotton, denim, knit, leather, canvas or shell, under the colour chosen; each has a
  colour of its own when none is. The weaves are Poly Haven's scans (CC0, checked 2026-12-20:
  cotton_jersey, denim_fabric_03, knitted_fleece, leather_red_02, rough_linen, terlenka), packed by
  `examples/pack_fabric.rs` without their own light and dark patches, 5 MB in all. They are drawn
  about twice their real size: a texel is a millimetre, and real threads are finer.
- `pattern`: solid, stripes, pinstripes, plaid, camo or two-tone (sleeves, neckband, collar and cuffs; a band down
  each leg), with `pattern_color` and `pattern_scale`. Collar and cuffs are plain beside stripes. Camo is worked out in space, so it has no seams.
- `worn`, 0 to 1: fades where it rubs (thighs, knees, seat, elbows, shoulders, edges) and gathers
  grime at hems and knees. Joints are found by which bones hold the cloth.
- Stains (`stain`, `stain_color`, `stain_size`, `stain_place`, `stain_wet`) are painted by place, so
  they run on over seams and from a shirt to the trousers. Drops lie round them; dried ones have a
  darker rim, wet ones shine.
- Tears (`ragged` for hems and sleeve ends, `holes` with `hole_size` and `hole_place`) are cut out
  of the picture (glTF's `MASK`), with loose threads and pale edges where the cloth frays. What
  is under a hole is drawn again where cloth usually hides it: skin, or the shirt under a jacket.
  With a torn top or bottom the full plain cover is painted on the skin, the middle between the
  legs always stays whole, and so do necklines and waistbands. `scatter` puts all of it elsewhere.
- A painted look leaves most of the weave out and keeps the pattern.
- Only for what Wundur cuts: the others have their own pictures, at no known size.

## Style

Five sliders, all in the model itself, so they go out with it:

- `painted`: grain is brushed out of skin, and the shape's own light and shade is painted in,
  warm. `paint.rs` works it out from the shape, so it follows any body.
- `painted_clothes`: the same for cloth and hair. A file from before it was a slider of its own
  uses its `painted` for both.
- `ink`: lines at lids and hems; brows and lashes as strokes.
- `outline`: a dark shell round everything. The tab's and the agent's pictures show it; an export
  leaves it out, as a game's toon shader draws its own, as wide on the screen from near and far.
- `bold`: larger eyes and lips, a simpler and narrower lower face.

`STYLES` are places to start from (Realistic, Soft, Comic, Bold comic), buttons in the tab. The
light menu has toon shading, to see it as a comic game would draw it.

## Skin painted by hand

What an artist would lay on a face with a brush, each part a slider (`paint_lids` to
`paint_body`), and `paint_all` for how strong all of it is. All but `paint_all` start at 0.

- `painting.rs` has the strokes: a line, its widths, how soft it is, and what it does to the skin
  under it. That is added to the logarithm of the skin's colour, so it suits any skin tone.
- Strokes are drawn in the skin's picture, which lies on the mesh, so they go wherever sliders and
  `shape` take the lids, the nose and the lips. Shade under the brows and the hair is worked out
  from what is worn and where. Under the jaw, on the hands and in the brush's changes it goes by
  the place on the body, so it runs over the join at the neck.
- Nothing is lit from one side: a game adds its own light.
- `skin_warmth` is the skin's own colour, from pink to golden, painted or not.

### Skin of any colour, and eyes that aren't well

Added 2026-12-23, all off at first: general sliders, from which a pale, sick, dead, green or stone
person can be made without one for each.

- `tint.rs` colours the skin's picture under tattoos, beards and brushwork, never the cloth.
  `skin_color` is how much of another colour there is, `skin_hue` which (0 to 360 round the colour
  wheel), `skin_vivid` how strong it is. It is as light as the skin was, so `tone`, lines, freckles
  and hollows stay; a colour too light to be that vivid gets paler instead.
- `skin_light` goes to near black or near white, with or without a colour. A deep red or blue needs
  it below 0.
- `drained` takes the blood out: little colour is left, and lips and cheeks are as pale as the rest.
- `eye_cloudy` lays a veil over iris and pupil, `eye_yellow` and `eye_bloodshot` colour the whites,
  the last with veins. The iris takes any colour from the eyes' own `color`.
- `paint_crisp` gives the shade under the jaw, the cheekbones, the hair, the nose and the lip an
  edge, as flat shapes that are one where they meet. The shapes are the same on both sides.
- `paint_lines` draws ink in the skin: the lids' crease, the nose's wings, the corners of the mouth,
  the ears' folds, the neck and the collarbones. `paint_hatch` hatches the shade under the hair, the
  jaw and the cheekbones; strokes grow with the shade.
- `paint_patches` lays areas a little redder, more golden, lighter and darker, and `paint_marks`
  small strokes, nicks of light and dots on the face. `paint_pattern` chooses which, so that
  characters differ. All of these are drawn in the colour picture, so any engine shows them.
- `pores` brings back the skin's own fine detail, which `painted` brushes out, or adds to it.

### Tattoos

`wundur-human/src/tattoo.rs`; `tattoos` in the file, a list, the later over the earlier.

- One is a `design` (thirteen drawn for Wundur, SVG), `text` in one of four letterings (fonts under
  the OFL, in `data/tattoos`), or an `image` (PNG, JPEG, SVG). Paper that is light at all four corners
  of an opaque picture is left out, so a drawing on white works as it is.
- It is at one of 48 places, moved from there by `right` and `up` in metres over the skin. The skin round
  its middle is laid flat edge by edge (a discrete exponential map), so it goes round an arm unsmeared.
  Up is along the bone on limbs. Where both ways round a limb meet, it ends.
- It is worked out on the usual body and painted into the skin's picture, under the painted-on
  underclothes and the painted face. So any shape, movement and export has it. The body's half has about
  0.8 mm a texel: finer lines blur.
- In the tab it is dragged by a dot; a full repaint takes about 25 ms.
- Not yet: bands that close round a limb, and the same art as logos on clothes.

### Wounds and scars

`wundur-human/src/wound.rs`; in the same list as tattoos, as `{"wound": "cut", "place": "left cheek"}`.

- They are placed, dragged, turned, bent and mirrored as tattoos are, but nothing is a picture: a
  kind (ten: cut, gash, stitches, scratches, scrape, hole, bite, burn, sores, bruise) says at each
  spot how broken the skin is, how swollen and how sore, and one look for all makes that open, a
  scab, a pink scar or a pale one (`age`). So one slider heals any of them.
- Besides the colour they change the skin's normal picture (they go in, a scar stands out) and its
  roughness and occlusion (wet, scabbed, smooth), so an engine lights them with nothing more to do.
- `depth`, `blood` (from 0.3 it runs, down the skin whichever way the wound is turned), `sore`,
  `vary` (another like it) and `color` (the blood's) are theirs alone.
- The surface doesn't change: a hole is painted deep, and seen from the side it is flat.
- Blood runs as it would on someone standing, and doesn't go onto clothes; stains on clothes are
  their own (`stain`).

### The skin's picture

`sheet.rs`. It is 4096 x 2048: on the left the body, where MakeHuman has it, and on the right the
head alone, upright, most of it for the face (about 1300 x 980 texels; it was 510 x 320). It is
still one mesh, `Body`, with one material and one picture, and the same triangles. The normal and
roughness pictures are laid out alike.

## Surfaces, light and eyes

- Skin, hair and cloth are told apart by what every engine's plain material has: a colour, a
  normal map, roughness and occlusion. No shader of our own, so what is seen is what is exported.
- The skin's fine relief and its sheen (nose, forehead, lips) are in `data/skin-surface.jpg`; the
  hollows are painted a little warmer, standing in for light that passes through skin.
- Hair takes the light as the head's shape does, so one soft sheen runs over all its locks.
- Seven lights. Neutral is the tab's and the agent's usual one: colours come out as chosen.
- Eyes are a piece of their own, in many colours; the lids' shadow on them is painted in.

## Animations

Fingers are lined up to their last joint, so they bend as much as they do in the animation. The
library's hands were drawn for a mannequin's, so the packer sets them: hands that hit, push, or
hold a wheel, torch, sword or pistol are held as people hold them; free hands are let go, with no
finger curled or fanned out further than goes with the others; and no finger snaps from one frame
to the next. Hands that say something (talking, a thumb up, a zombie's) stay as they were made.

MakeHuman's Mixamo weights tie the first joints of the right index and middle finger half to the
shoulder, which moved those knuckles when the body was stood up. `pack.rs` mirrors the left hand's
weights. Its toes and feet are uneven between the sides too, and are left so.

84 come with Wundur (`examples/pack_clips.rs`): 43 from Quaternius's Universal Animation Library
(CC0) and three made here, a reach overhead, a relaxed idle (weight on both feet, arms hanging)
and sitting upright, in `data/clips.bin`; and 38 from the library's second part (CC0) in
`data/clips-2.bin`. Where the two parts have a move for the same thing they were compared side by
side, and none replaced another: the second part's sword cuts start and end standing, the first's
in the guard of "Sword idle"; its leap is tucked, the other jump is not; its lantern is held out,
the torch close. "Climb up" really goes, a metre up and over a metre and a half on; everything else
stays in place. An attack and its recovery, two clips there, are one here. Mixamo's are not bundled: its terms
don't let the files be handed on. A person's own GLB of them still works.

`character_options` says how fast each goes over the ground for that character, for a game to move
them by. For ours it is what their maker's moving versions cover, by the length of the legs; for
others it is measured from the feet on the floor (the two agree within a fifth on ours).

## Animations that fit the body

A clip was made for one body; on another, hands sink into thighs or clothes. `contact.rs` goes
through a clip on the body as it is shaped and dressed, 30 times a second of it:

- The body is a cloud of skin points, each with how thick the clothes over it are. Hands and
  forearms inside it are moved out by bending the arm (two bones, the elbow swung round), and a
  hand that should touch something is laid on it. Hands that hold one thing stay together. The
  whole body and the feet are moved so the soles stand on the floor; swimmers have none.
- Each moment is worked out alone, then evened out over time and worked out again. It is evened out
  most where hands are nearly still, where the least jump is seen. Loops close as they did.
- What is kept is rules, never poses. Those for the clips that come with Wundur are `MADE`: sitting (both),
  sitting down and getting up have hands on their own thighs. The others were measured and touch
  nothing, but a phone is held to the head. A character's file has only what a person changed:
  `"motion": { "Sitting": { "touch": { "left hand": null }, "move": { "right hand": [0, 0.02, 0] } } }`.
  `touch` names a place (and " when near"), null for nothing; `move` is out, up and forward in
  metres on a body 1.7 m tall, for the whole clip.
- What can't be put right is flagged, not forced: a hand still over 5 mm inside, one short of what it
  should touch, a foot over 2 cm in the floor; and, apart, a hand moved over 10 cm to fit.
- In the tab: "Fit to body" turns it off to compare, marks under the slider are the flagged moments,
  a dot on each hand is dragged to move it, and the group Animation says what each hand rests on.
  An agent has `character_motion` (the list) and `motion` in `character_edit`.
- Over the first 46 clips, in a sweater and cargo pants, those with a hand over 5 mm inside went from 15
  to 3 on a narrow body, 25 to 6 on an average one and 27 to 5 on a wide one. Left: Fall dead
  (1.9 cm), Roll (1.1), Get up (1.0), Sit down (0.9), and less in Kneel and fix, Jump and Hit in the head.
- Those 46 take about 0.55 s. An export writes each clip as it was fitted (`fit: false` in
  `character_export` writes them as they came), so exporting those 46 takes some 25 s more.

## Export

`wundur-human/src/export.rs` makes the model, `wundur-render/src/glb.rs` writes it.

- One skeleton with Mixamo's bone names; a skinned mesh each for the body and everything worn.
- Chosen colours are put into the pictures, as a file can't ask for lighter than white. Hair and
  lace are cut out, brows and lashes blend.
- It rests in a T-pose, though the body is made in a relaxed stance: Unity's Humanoid measures
  a clip from the rest pose, and Mixamo's are made on a T. Checked in Unity with a Mixamo idle,
  walk and run: the knees' distance over the hips' was 1.29, 1.11 and 0.81 on Mixamo's own
  skeleton; 1.68, 1.51 and 1.20 on ours resting relaxed; 1.23, 1.06 and 0.77 resting in a T.
- With a triangle budget, eyes, brows, lashes and clothes of under 2,100 triangles are
  kept whole; hair loses the inner sides of its
  locks first, but no lock. About 20,000 holds up close; at 8,000 skin comes through the collar.
- What must be credited is in the file (`asset.copyright`) and a `.credits.txt` beside it; the
  settings are in `asset.extras.character`.
- The skeleton is always called `Skeleton`, whatever the file is: engines find a clip's bones by
  their path, so a name taken from the file broke the animations of a character exported again
  under another one.
- `Blink` is a morph target of the body and the lashes (`blink.rs`), with normals: 0 is the face
  as it rests, 1 is shut. It is worked out from the face as it is, so it holds for any sliders.
  In each column across an eye the lids' edges are found by looking out from the middle of the
  eyeball, and the lids turn about the ball until they meet: the upper goes about 80% of the way,
  the line rises to half way up at both corners, and it fades out a few millimetres past them. A
  morph goes in a straight line, which would cut through the ball, so the shape ends as far out
  as keeps every place on the way outside. Where the mesh still leaves a slit, the upper lid goes
  on. A lash moves with the skin it grows from. With a triangle budget, the lids are kept whole.
- "Eyes shut", in the Face tab's Eyes and as `eyes_shut` in `character_view`, shows it. It is not
  saved, and an export doesn't take it on.
- With every eye slider at its end at once and an old face, hairlines of the eyeball (0.1 mm) can
  still be seen from very near, and a lid that is folded at rest shows the folds when shut.
- Speech and whole faces: "The face moves", below.
- Looked at in Unity 6000.5 with URP and glTFast 6.22: materials, skeleton and animations come
  through. It is a Generic rig there; Humanoid needs an FBX.

### The face moves

Added 2026-12-29, in place of the speech shapes from MakeHuman's packs (2026-12-22). Every character has
all of it, of any age, style or type, without anything to set.

- **Where it comes from.** The shapes, the tongue and how the jaw goes are those of Google's GNM head
  (Apache License 2.0, `NOTICE`): 68 movements, most of them one muscle each. `tools/face` lays that head
  on the packed body's once and writes `data/face.bin`; its README says how to make it again. A smile
  and a grin are averages of 61 and 47 natural ones, picked out of 48,000 whole faces from its sampler, and
  a laugh is put together from both: the muscle that pulls the corners of the mouth, alone and strong, was
  "creepy as hell".
- **On another face** each movement is turned and stretched as the skin round it is (`face.rs`). The jaw is
  not: it is one solid piece that turns 21° about its hinge, with the lower teeth and the chin on it, or
  chins melt as mouths open.
- **Skin that can fold.** 1,594 pairs of the face's triangles are drawn as 12,194 (`Face`). The corners
  between lie flat on the old triangles: a face at rest looks as it did, and hair, brows, beards and
  masks know nothing of them. With a triangle budget they go first; from 25,000 down only the body's own
  corners at the lids and the lips are held.
- **The names in a file** are the ones tools look for: ARKit's 52 (`ARKIT`, each made of those movements),
  `Blink`, Meta's 14 visemes, and 19 ready faces from Smile to Tired (`moods.rs`), each made of ARKit's.
  A ready face is one shape, so a game blends to it in one step.
- **Faces of their own** are in the character's file (`faces`): a name, and how far it goes in which parts
  (0 to 1.5; one for both sides, or one side), checked as it is read. One with a ready face's name takes its
  place. "Expressions", in the Face tab, puts on, changes and makes them; `character_edit` has `faces`.
- **Talking with a face on.** Sounds go on top of a face. Ten of the 19 hold the lips apart (Laugh, Shocked,
  Furious...), and nobody can say p, b or m with those on. `moods::to_talk_with` makes the same face with the
  mouth left to the sounds: "One to talk with" in the Face tab, `talking: true` in `character_edit`'s `faces`.
  It is a face of their own like any other.
- **Lids that are part of the way down already** (Sad 0.18, Tired 0.42, Crying 0.5, Hurt 0.75, a Wink's
  one side 1) shut at that much less than a whole blink (`Faces::shut`). Here that is taken care of; a game
  has to do it, and the answer to an export says how far for each. With the eyes wide open (Shocked, Afraid)
  a whole blink leaves a slit: bring the face down as it blinks.
- **Teeth and gums** are made, not taken: 28 crowns to the measures of a grown person's, set along the
  jaws' rows, then sized with the mouth they are in (`mouth.rs`). 15 sliders (Teeth): size, how much shows,
  gaps, crooked, worn, missing, gold and so on, and `teeth_plain` for one clean band, which drawn styles
  have. The lips are closed to their corners at rest, whatever the sliders say.
- **Sounds look right when little but the edges of the upper teeth shows**: the lower lip stays up. A mouth
  that shows both rows on every "e" was the first thing people laughed at.
- **In a file** every mesh a face moves (Body, Brows, Lashes, Eye water, Mouth, horns) has the same shapes in
  the same order, so a game sets one number on all of them. They are sparse: only the corners that move.
  Two bones, `LeftEye` and `RightEye` under the head, turn the eyes; so do the eight `eyeLook` shapes. Use
  one or the other. Sophia with 1024 px pictures, MB:

  | Triangles | none | sounds | and 19 faces | and ARKit's 52 |
  |---|---|---|---|---|
  | 66,691 (all) | 7.8 | 11.4 | 16.0 | 19.5 |
  | 24,000 | 6.1 | 6.8 | 8.0 | 9.0 |
  | 10,000 | 5.4 | 5.9 | 6.8 | 7.5 |

- An export says which faces go in (`faces`; all unless told), `speech`, and `capture` for ARKit's 52, which
  only face capture and faces put together in the game need. `Blink` is always there.
- Read without fault by Blender's importer, three.js and Godot; glTFast's source reads sparse shapes too.
  Not tried in Unreal.
- An agent looks at the faces in a file with `look_at_model` and its `shapes` ("Smile 0.6, viseme_aa").
- What GNM's licence and that of the tongue in it ask for is in the `.credits.txt` beside each file with
  shapes from it.
- **Not there:** wrinkles that come and go with a face (a picture for each, blended by the engine), tears,
  and faces from a video or a camera.

### Ears no person has

Added 2026-12-23, all 0 at first: `ear_large`, `ear_broad`, `ear_point`, `ear_long`, `ear_back`,
`ear_side` and `ear_lobe`, for elves, orcs, fairies, goblins and aliens.

- `ears.rs` works on the ear the other sliders made. Its upper half is laid along a line that is
  drawn out and bent, and turns on itself as it goes to the side, so that it opens to the front.
- Which points are the ear's goes by the mesh: all that is cut off from the head by what stands
  out from it. The first steps from the head are spread evenly, so nothing folds there.
- Hair is fitted to the head as it was without them, and doesn't go with long ears.

### Horns, tusks and tails

Added 2026-12-23. `horn_long` (two), `horn_middle` (one), `tusk_long`, `fang_long` and `tail_long`
are 0 at first; the other sliders of each group say how one is once it is there.

- `growths.rs` draws each as a tube along a line, worked out on the body as it is. Where a horn
  or a tooth grows is where a line from inside the head comes out of the skin, so it follows
  every shape of face. They are meshes of their own (`Horns`, `Tail`), with a picture and a relief.
- Horns go with the head. Tusks stand behind the lower lip and go with it in every sound.
- A tail has eight bones (`Tail_1` to `Tail_8`) under the hips. They are worked out for each
  animation as long hair's are (`swing.rs`), with a sway of its own (`tail_swing`), and are in the
  exported animations, so an engine needs nothing to play them. On the floor it lies; it knows
  nothing of chairs. A tail goes through the clothes: there is no hole cut for it.

## World look

Added 2026-12-23: one art style for a whole cast. `wundur-human/src/world_look.rs`,
`character_cast.rs` and `character_view/world_look.rs` in `wundur-app`.

- A look is `<name>.look.json` beside the characters. It has the sliders of style alone (the group
  "Style", `stylized` and `toon_*`, `paint_*`, ink in hair, pores, soft brows, the light in the
  eyes): how everyone is drawn, never who one is. A slider not in the file is left to each character.
- Style › World look saves how this one is drawn as a look, puts a look on this one, or gives it to
  every character in the folder. One open in a tab is changed there, as a step to undo, and isn't
  saved when there was more that wasn't; the others' files are written.
- "Give their own back" puts back the style sliders everyone had before, and keeps all else that
  changed since. It is kept until Wundur closes.
- Agents have `character_look`: save from a character, change, give, take back.
- It is given, not linked: changing the look's file changes nobody until it is given again. So a
  character can go its own way after, and a file alone always says how it is drawn.

## Simple and Advanced

Added 2026-12-23. The panel has two views. Advanced is every slider, in six tabs. Simple is one
page: a type and a style chosen by picture, and the sliders that matter most.
`wundur-human/src/kinds.rs`, `character_view/simple.rs` in `wundur-app`.

- A type (Human, Elf, Orc, Demon, Undead) only puts sliders somewhere, and names up to fifteen to show for
  it. It is no mode: every slider still works, and an elf can have horns. It leaves sex, age, hair,
  clothes and how they are drawn.
- The file keeps, in `type`, what the type set and what was there before. So another type takes its
  place cleanly, "How orc" mixes the two (hues and the shapes of horns and tusks are whole from the
  start), and a slider moved by hand since is left where it was put. It also means a later change to
  a type here moves nobody made from it before.
- Undead is nothing but sliders anyone has: drained and sallow skin, clouded and bloodshot eyes, hollow
  cheeks, a thin body with its head hanging forward. A quarter of it is someone ill. Torn and stained
  clothes (`ragged`, `holes`, `stain`) and wounds are put on by hand, as on anyone: they aren't sliders of
  the person, and a type leaves them.
- A style (Realistic, Painted, Comic, Noir, Animated film, Saturday cartoon) sets every style slider, except shapes the type
  gave. The two sets of brows everyone starts with are swapped for each other: photographed ones
  hardly show on a drawn face. Looks saved beside the character are offered with them.
- "Another one like it" is someone else of the same type and sex, drawn and dressed the same. A type
  whose people differ more than most names the sliders and how far they go (`varies`): the undead come
  in many colours, fresher and longer dead. The same number always gives the same one.
- "Save as a type" writes `<name>.type.json` beside the characters: every slider off average, but for
  what types leave. A face shaped by hand isn't in it.
- What was changed in Advanced and isn't on the page is counted and listed at its end.
- The pictures are made by `cargo run --release -p wundur-human --example tiles`: run it again when
  a type or a style changes.
- Agents have `type`, `style` and `another` in `character_new` and `character_edit`.
- More types are to come: ogre, fairy, alien, dragonkin.

## Making one, and the agent's tools

- New Character… in the Files menus asks for a name and opens it in the builder.
- `character_new`, `character_edit`, `character_match`, `character_view`, `character_look`, `character_motion`, `character_export`, `character_options` and
  `show_character`
  (`character_tools.rs` in `wundur-app`) give an agent all the tab can do, and eyes.
- The tab is where the work happens. A change by the agent goes into the open tab (opened if
  need be, never taking the keyboard), shows there at once, is one step the person can undo,
  and is saved together with what the person had moved. The agent's pictures are drawn from
  what the tab holds; `panel` is the person's own view.
- Every answer tells what the person changed since the agent last looked. The agent can undo
  its own changes only.
- A change is made whole or not at all, and everything a call asks for (views, light, animation)
  is checked before any of it is done; errors name what there is to choose from.
- A character file written by something else is taken in when the tab is shown, when the agent
  edits it, and at the next tool call, as a step to undo.

## Later, in order

Fitted animations written into the export; FBX export (for Unity's Humanoid rig); clothes of our own, cut from the body's surface by settings
(hem, sleeves, neckline, width, a picture printed on them); chunky drawn hair; an outer layer (coats, hats); more hair, short natural curls
and fades first; wrinkles that come with an expression, faces from a video; long beards and moustaches, as hair of their own; more of men's hair and outfits.

After animations that fit the body: 2D sprite sheets from a character, so one works in a 2D game.
Chosen clips drawn from fixed cameras (side-on, top-down, three-quarter, isometric in 4 or 8
directions) at a chosen frame rate, every frame the same size with the feet at the same pivot, on
nothing, loops closing, in the sheet-plus-JSON layout `pack_sprites` writes. It needs the drawn
style (realistic skin turns to noise at 64 to 128 pixels) and clips without flaws, which sprites
would inherit. The outline's width is to be set in pixels there, so it stays readable when small.
