# How a face moves, and what is behind its lips

This makes three files of the character builder, in `crates/wundur-human/data`:

- `face.bin`: how the skin of the face goes in every expression and sound of speech, with more triangles where it folds;
  the teeth, the gums and the tongue, and how those go. `crates/wundur-human/src/face.rs` reads it and says how it is
  laid out.
- `mouth.jpg`: the picture on the teeth, the gums and the tongue.
- `mouth-open.jpg`: how much light gets to each spot of them.

They need to be made again only when something in this folder changes, or the head in `body.bin`.

## What it is made from

- **Our own head**, read from `crates/wundur-human/data/body.bin`.
- **Google's [GNM head](https://github.com/google/GNM)**, under the Apache License 2.0: 68 named movements of a face,
  most of them one muscle's, and a sampler that makes whole expressions. We lay our head on it once, so that each spot
  of our skin knows where on Google's it is and goes as that does. The movements of its tongue were adapted from work
  by Salvador Medina, under the MIT License. Both licences are in `crates/wundur-human/data/GNM-LICENSE.txt`.
- **Teeth and gums** we make ourselves, to the measures of a grown person's, along the jaws of Google's head.

## How to run it

Download Google's four files into a folder of their own. They are only read as data: nothing in them is run.

```sh
mkdir -p ~/gnm && cd ~/gnm
curl -LO "https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_openxr_head.npz"
curl -LO "https://huggingface.co/google/gnm-v4/resolve/main/v4_0/gnm_head.npz"
curl -LO "https://raw.githubusercontent.com/google/GNM/main/gnm/shape/data/semantic_sampler/expression_decoder_model.npz"
curl -LO "https://raw.githubusercontent.com/google/GNM/main/gnm/shape/data/landmarks/head_sparse_68.txt"
```

Google may change them some day. `shasum -a 256 *` gave this for the ones that were used:

```
92b12b276fa9612c529ff58ff68847691ba31ec3551f498f8f7e32a5dc544229  gnm_openxr_head.npz
89bfb586614cf9baf7afbbe552877d6e96ea9d1877117fb8d01ebca0b0a2fc44  gnm_head.npz
c49f8c409bb179ead7765aaea1606eaf3b7d2220064f8bdfe3db4a1b833eec4a  expression_decoder_model.npz
d8b6066a87ca37c48bcf4d0834542db841709b65cb983e873fa1e441a22219d0  head_sparse_68.txt
```

Then, from the root of the repo, with Python 3.12:

```sh
python3.12 -m venv ~/gnm-python
~/gnm-python/bin/pip install -r tools/face/requirements.txt
~/gnm-python/bin/python tools/face/make.py --gnm ~/gnm --check
~/gnm-python/bin/python tools/face/make.py --gnm ~/gnm
```

With `--check` it writes nothing and says whether the three files come out as the crate has them; without it, it writes
them there. Either takes about half a minute. `--out DIR` writes them somewhere else. `--work DIR` keeps what comes out
of each stage, as `.npz` files to look at or to compare.

With the versions in `requirements.txt` the files come out the same byte for byte on an Apple silicon Mac (made on an M3
Pro with macOS 26.5 and Homebrew's Python 3.12, which calculate and pack with macOS's own Accelerate and zlib). Other
versions or another machine may round a last digit otherwise, or pack the same numbers into other bytes. `--check` then
says how much is different.

## The stages

In the order `make.py` runs them:

| | |
|---|---|
| `body.py`, `gnm.py` | Read our head and Google's. |
| `features.py`, `fit.py` | Find the eyeballs, the lids' edges, the line between the lips and the tip of the nose on both, and give Google's head the shape, the size and the place of ours. |
| `lay.py` | Lays our head on it, roughly: each place on the nearest skin that faces as it does. |
| `finer.py` | Cuts the quads that `finer.txt` names, where our face folds, into smaller ones that lie flat on the old. |
| `face.py` | Lays that finer face closely, and with it can carry any movement of Google's face over to ours. |
| `teeth.py`, `mouth.py` | Make the teeth and the gums, put Google's tongue between them, and work out how open each place is to the light and how it goes with the jaw and the tongue. |
| `lining.py` | Gives the skin behind the lips room for the teeth, and has it go with the jaw. |
| `shapes.py` | The 68 movements on our face, and our own rules for them. |
| `smiles.py` | A smile, a grin and a laugh, each the mean of many faces of the sampler's. |
| `picture.py` | Lays the mouth out flat and paints both pictures. |
| `pack.py` | Writes `face.bin`. |

`geometry.py` has what several of them need. `choose.py` is a command of its own: see below.

## Words, units and directions

- Everything is in **millimetres**, but for `features.py` and `fit.py`, which work in metres as Google's files do.
- **x** goes to the face's own left, **y** up and **z** out of the face, for our head and, once it is fitted, for
  Google's. The middle of the face is at x 0. The top of the head is at y 849, the brows at 739, the eyes at 728 (31 to
  either side, z 125), the tip of the nose at 691 (z 168), the line between the lips at 660 (z 153, its corners 26 to
  either side), the point of the chin at 633, and the neck begins below 600.
- A **place** is one of a mesh's positions. A **corner** is a place as it is drawn, with its spot on the picture: along
  a seam of the picture several corners are at one place. The body's own places come first; the **further** ones, which
  the finer face has, are numbered on from there.
- The skin's triangles come in pairs, 2q and 2q + 1. Such a pair is the **quad** q.
- In the code `at` is where places are, `out` which way the surface faces there, and `moves` how far they go.

## To change something

Change it, run `make.py`, look at a face in the builder, and run `cargo test -p wundur-human`.

- **The teeth**: `MEASURES` in `teeth.py` has the measures of each tooth, `SIZE`, `HIGH`, `LONG` and `wide` how much of
  them our face gets, `ROWS` where the rows stand and `STANDS` how single teeth are turned or stand out. Their colours,
  and those of the gums and the tongue, are in `picture.py`.
- **An open mouth**: `_tongue_low` in `mouth.py` is how the tongue lies there: its middle sinks, its sides stay up at the
  lower teeth. `SHADE` and `OFF_THE_CHEWING` in `picture.py` are how dark it gets further in. The crate has what is
  darkest there shine less, and as metal does, so look at the back teeth in a gasp, from one side, after a change.
- **The smiles**: `TAKEN` in `smiles.py` says which of the sampler's faces a smile and a grin are the mean of, by how
  far the corners of the mouth and the lips go.
- **The chin and the eyes in a smile**: `_chin_still` in `smiles.py` keeps the chin where it is, `_below_the_eyes`
  leaves the lids and the brows alone, and `Lips` keeps the lips together.
- **The brows**: `OUR_BROWS` and `ITS_BROWS` in `shapes.py` are how high the brows are on our head and on Google's, so
  that what raises its brows raises ours. The rules for the side of the face and for the neck are there as well.
- **Where the face is finer**: `finer.txt` has a line for each quad that is cut. Change it by hand, or choose anew:

  ```sh
  ~/gnm-python/bin/python tools/face/choose.py --gnm ~/gnm
  ```

  That takes about a minute and writes `finer.txt`; `--to FILE` writes another file, and a `--price` below 0.035 gives
  more triangles. The `finer.txt` that is here was chosen with an older version of these scripts. A new choice differs
  from it a little, in 54 of 2,002 quads, so even with nothing else changed it gives another `face.bin`.
- **A new movement, or another name**: `face.rs` looks them up by name, so it has to know of it too.
- **Another head in `body.bin`**: `lips.txt`, `finer.txt` and the two places in `body.py` go by the numbers of its places
  and quads, and many a number in here by where things are on it (see above).
