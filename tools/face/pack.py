"""Everything in one file, `face.bin`: how the face moves, where it is drawn finer, and what is behind the lips.

`crates/wundur-human/src/face.rs` reads it, and its header comment says how it is laid out. A change to one of the two
is a change to the other.
"""

import json
import struct
import zlib

import numpy as np

# The shares of a further place are written in eighths: a side is halved three times at most.
EIGHTHS = 8
# The crate has the body in decimetres.
DECIMETRE = 100


class Rows:
    """The movements one after the other: a row for each place that goes, with how far (hundredths of a millimetre)."""

    def __init__(self):
        self.places, self.goes, self.count = [], [], 0

    def add(self, name, places, moves, least=0.03):
        """`moves`: how far each of the `places` goes; those that go less than `least` are left out. Gives what the
        header says of it: which rows are its."""
        far = np.linalg.norm(moves, axis=1) > least
        self.places.append(places[far])
        self.goes.append(np.round(moves * 100).astype(int)[far])
        start, self.count = self.count, self.count + int(far.sum())
        return {'name': name, 'start': start, 'len': int(far.sum())}

    def packed(self):
        """All of them, each as it differs from the row before: along a movement most are nearly the same."""
        assert np.concatenate(self.places).max() < 1 << 16, 'too many places for the file'
        assert abs(np.concatenate(self.goes)).max() < 1 << 15, 'a place goes too far for the file'
        gaps = np.concatenate([np.diff(places, prepend=0) for places in self.places])
        steps = np.concatenate([np.diff(goes, axis=0, prepend=np.zeros((1, 3), int)) for goes in self.goes])
        return b''.join(_plane(numbers) for numbers in (gaps, *steps.T))


def pack(path, body, finer, shapes, mouth, inner, turns, layout):
    """Writes the file.

    `shapes`: the skin's movements by name: the places, how far each goes, and what is too little to pack; `inner`: how
    far every place of the mouth goes, by name; `turns`: the hinge and the jaw's movements, as `mouth.jaw_turns` has
    them; `layout`: where the mouth is on its picture."""
    triangles, of = finer.closed()
    quads, many = np.unique(of, return_counts=True)
    eighths = np.round(finer.shares * EIGHTHS).astype(int)
    assert (eighths / EIGHTHS == finer.shares).all(), 'a quad is halved more than three times'
    corners, drawn = _drawn(body, finer, eighths, triangles, of)
    rows = Rows()
    skin = [rows.add(name, *shape) for name, shape in shapes.items()]
    within = [rows.add(name, np.arange(len(mouth.at)), moves) for name, moves in inner.items()]
    hinge, turns = turns
    header = {
        'places': len(finer.on), 'corners': len(corners), 'quads': len(quads), 'triangles': len(drawn),
        'rows': rows.count, 'shapes': skin,
        'mouth': {'places': len(mouth.at), 'corners': len(layout.place_of), 'triangles': len(layout.triangles),
                  'shapes': within, 'teeth': [_stands(tooth) for jaw in mouth.jaws for tooth in jaw.teeth]},
        'jaw': {name: _rounded(turn, 6) + _rounded(shift / DECIMETRE, 6) for name, (turn, shift) in turns.items()},
        'hinge': _rounded(hinge / DECIMETRE, 5),
    }
    text = json.dumps(header, separators=(',', ':')).encode()
    # 1 the upper gum, 2 the lower, 3 the tongue; 4 more for a tooth, and 8 more for the two in the middle of a jaw.
    on_tooth, in_row = mouth.tooth >= 0, mouth.tooth % 14
    what = mouth.what + 4 * on_tooth + 8 * (on_tooth & ((in_row == 6) | (in_row == 7)))
    raw = b''.join([
        struct.pack('<I', len(text)), text,
        _two(finer.on), _one(eighths),
        _two([place for place, _, _ in corners]), _two([on for _, on, _ in corners]), _one([k for _, _, k in corners]),
        _two(quads), _one(many), _two(drawn),
        # A fiftieth of a millimetre, with room for what is less than 0.
        _two(np.round(mouth.at * 50 + [8192, 0, 8192])), _one(what), _one(mouth.tooth + 1),
        _two(layout.place_of), _two(np.round(layout.uv * 65535)), _two(layout.triangles),
        rows.packed(),
    ])
    packed = zlib.compress(raw, 9)
    path.write_bytes(packed)
    print(f'pack: {len(drawn)} triangles in the place of {len(quads)} quads; {len(skin)} movements of the skin and '
          f'{len(within)} of the mouth in {rows.count} rows; {len(raw) / 1e6:.2f} MB, packed {len(packed) / 1e6:.2f}')


def _drawn(body, finer, eighths, triangles, of):
    """The further places as they are drawn: where the skin's picture has a seam each of its sides needs a corner of its
    own, so a corner is a place and the body's corners it lies between. Those (the place, the three corners, their
    shares), and the finer triangles by corner; the further corners' numbers go on from the skin's own."""
    own = body.skin_corners.max() + 1
    corners, numbers, drawn, corner_at = [], {}, [], {}
    for quad, places in zip(of.tolist(), triangles.tolist()):
        if quad not in corner_at:
            its = body.skin_corners[2 * quad:2 * quad + 2].ravel()
            corner_at[quad] = dict(zip(body.place_of[its].tolist(), its.tolist()))
        at = corner_at[quad]
        triangle = []
        for place in places:
            if place < len(body):
                triangle.append(at[place])
                continue
            place -= len(body)
            between = [(at[on], share) for on, share in zip(finer.on[place].tolist(), eighths[place].tolist()) if share]
            key = place, tuple(sorted(between))
            if key not in numbers:
                numbers[key] = own + len(corners)
                on, shares = zip(*between, *[(between[0][0], 0)] * (3 - len(between)))
                corners.append((place, on, shares))
            triangle.append(numbers[key])
        drawn.append(triangle)
    return corners, drawn


def _stands(tooth):
    """Where a tooth stands, for one of another shape to be put there: its middle at the gum, which way it faces (from
    straight ahead towards the face's left, in radians), and how high and how wide it is."""
    crown = tooth.crown
    at, out = tooth.place([0, crown.height, crown.thick * 0.2]), tooth.out * [tooth.side, 1, 1]
    way, large = np.arctan2(out[0], out[2]), np.array([crown.height, crown.width])
    return _rounded(at / DECIMETRE, 5) + _rounded([way, *large / DECIMETRE], 4)


def _rounded(numbers, digits):
    """As the header has them."""
    return [round(float(x), digits) for x in numbers]


def _one(numbers):
    """As bytes, one each."""
    return np.asarray(numbers).astype(np.uint8).tobytes()


def _two(numbers):
    """Two each, the lower first."""
    return np.asarray(numbers).astype('<u2').tobytes()


def _plane(numbers):
    """Two each, but first all the lower ones, then all the higher: that packs better."""
    return np.asarray(numbers).astype('<u2').view(np.uint8).reshape(-1, 2).T.tobytes()
