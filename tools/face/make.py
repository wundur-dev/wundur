"""Makes the character builder's `face.bin`, `mouth.jpg` and `mouth-open.jpg`. README.md says what from, and how."""

import argparse
import shutil
import tempfile
import time
import zlib
from pathlib import Path

import numpy as np
from PIL import Image

import finer
import lay
import mouth
import picture
import shapes
import smiles
from body import Body
from face import Face
from fit import fit
from gnm import Gnm
from lining import Lining
from pack import pack

HERE = Path(__file__).resolve().parent
DATA = HERE.parents[1] / 'crates/wundur-human/data'
FILES = ('face.bin', 'mouth.jpg', 'mouth-open.jpg')


def make(gnm_folder, out, work=None):
    """Runs every stage and writes the three files to the folder `out`. If there is a folder `work`, what comes out of
    each stage is kept there."""
    def keep(stage, result):
        """Its arrays, as a file to look at or to compare."""
        if work:
            arrays = result if isinstance(result, dict) else vars(result)
            np.savez(work / f'{stage}.npz', **{name: a for name, a in arrays.items() if isinstance(a, np.ndarray)})

    # Google's head gets the shape of ours, and ours is laid on it, roughly.
    body, gnm = Body(DATA / 'body.bin'), Gnm(gnm_folder)
    fitted = fit(body, gnm)
    keep('fit', fitted)
    rough, known = lay.roughly(body, fitted, lay.read_lips(HERE / 'lips.txt'))
    keep('lay', {'at': rough, 'known': known})
    # Then our face with its finer pieces, closely.
    cut = finer.cut(body, finer.read(HERE / 'finer.txt'))
    keep('finer', cut)
    face = Face(body, cut, fitted, rough)
    keep('face', face)
    keep('spots', face.spots)
    # What is behind the lips.
    inside = mouth.make(fitted)
    keep('mouth', inside)
    lining = Lining(body, inside)
    keep('lining', lining)

    # How the face moves.
    moves = shapes.named(face)
    lining.go_with(face, moves)
    # Single precision is plenty: in the end they are rounded to a hundredth of a millimetre.
    moves = moves.astype(np.float32)
    shapes.keep_the_outline(face, moves)
    shapes.slide_onto_the_nose(face, moves)
    moves = {name: move for name, move in zip(gnm.names, moves) if name not in shapes.LEFT_OUT}
    whole = smiles.on_our_face(face, smiles.sampled(gnm))
    moves |= {name: move.astype(np.float32) for name, move in whole.items()}
    keep('shapes', moves)
    rest = shapes.to_rest(face)[:, None]
    skin = {name: (face.numbers, move * rest) for name, move in moves.items()}
    # Two more that are packed like movements, of the body's own places. Less than 0.05 mm of them is nothing.
    places = np.arange(len(body))
    skin['mouth_room'] = places, lining.room.astype(np.float32), 0.05
    skin['mouth_seal'] = places, shapes.mouth_seal(body), 0.05

    # The files.
    layout = picture.lay_out(inside)
    keep('layout', layout)
    picture.paint(inside, layout, out / 'mouth.jpg', out / 'mouth-open.jpg')
    pack(out / 'face.bin', body, cut, skin, inside, mouth.tongue_moves(fitted, inside), mouth.jaw_turns(inside), layout)


def compared(made, shipped):
    """Whether a file is the one the crate has, in words. If it is not, by how much: on another machine a last digit may
    be rounded otherwise."""
    if made.read_bytes() == shipped.read_bytes():
        return 'the same'
    if made.suffix == '.jpg':
        a, b = (np.asarray(Image.open(path)).astype(int) for path in (made, shipped))
    else:
        a, b = (np.frombuffer(zlib.decompress(path.read_bytes()), np.uint8).astype(int) for path in (made, shipped))
    if a.shape != b.shape:
        return 'NOT the same, nor as large'
    if (a == b).all():
        return 'the same contents, but packed into other bytes'
    return f'NOT the same: {(a != b).sum():,} of its {a.size:,} numbers are others, by up to {abs(a - b).max()} of 255'


def main():
    """The command."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--gnm', type=Path, required=True, help="the folder with Google's four files (see README.md)")
    parser.add_argument('--out', type=Path, default=DATA, help="where to write the three files (the crate's data)")
    parser.add_argument('--work', type=Path, help='a folder to keep what comes out of each stage in')
    parser.add_argument('--check', action='store_true', help='only say whether they come out as the crate has them')
    options = parser.parse_args()
    if options.work:
        options.work.mkdir(parents=True, exist_ok=True)
    begun = time.monotonic()
    # In a folder of their own first: a run that stops half way leaves everything as it was.
    with tempfile.TemporaryDirectory() as folder:
        folder = Path(folder)
        make(options.gnm, folder, options.work)
        print(f'made in {time.monotonic() - begun:.0f} s')
        if options.check:
            found = [compared(folder / name, DATA / name) for name in FILES]
            print(*(f'{name}: {how}' for name, how in zip(FILES, found)), sep='\n')
            raise SystemExit(any(how.startswith('NOT') for how in found))
        options.out.mkdir(parents=True, exist_ok=True)
        for name in FILES:
            shutil.copyfile(folder / name, options.out / name)
        print(f'written to {options.out}')


if __name__ == '__main__':
    main()
