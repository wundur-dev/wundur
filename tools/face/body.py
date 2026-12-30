"""Our own body, read from the file the character builder ships (`crates/wundur-human/data/body.bin`).

`crates/wundur-human/src/data.rs` reads the same file and says how it is laid out. Here only its head
matters, and of that where it is and how it is drawn: the bones and the sliders are skipped.
"""

import json
import struct
import zlib
from pathlib import Path

import numpy as np

# The places in the middle of the upper and of the lower lip's edge, where the two meet.
UPPER_LIP, LOWER_LIP = 474, 523
# What is higher than this belongs to the head, some of the neck with it (metres).
HEAD = 0.57


class Body:
    """The body at rest. A place is one of its positions; a corner is a place as it is drawn, with its own spot on
    the skin's picture, so along that picture's seams several corners are at one place."""

    def __init__(self, path):
        raw = zlib.decompress(Path(path).read_bytes())
        size, = struct.unpack_from('<I', raw)
        header = json.loads(raw[4:4 + size])
        at = 4 + size

        def take(kind, count):
            nonlocal at
            read = np.frombuffer(raw, kind, count, at)
            at += read.nbytes
            return read

        places = header['positions']
        # In decimetres there, in metres and in millimetres here.
        self.metres = take('<f4', 3 * places).reshape(-1, 3).astype(float) * 0.1
        self.mm = self.metres * 1e3
        take('u1', places * (4 + 16))  # each place's four bones and how much each holds it
        self.place_of = take('<u2', header['verts']).astype(int)
        self.uv = take('<f4', 2 * header['verts']).reshape(-1, 2)
        corners = take('<u4', header['indices']).astype(int)
        parts = {p['name']: corners[p['start']:p['start'] + p['len']].reshape(-1, 3) for p in header['parts']}
        # The skin's triangles by corner and by place, and the eyeballs' by place.
        self.skin_corners = parts['skin']
        self.skin = self.place_of[parts['skin']]
        self.eyes = self.place_of[parts['eyes']]
        # Which of the skin's triangles are of the head, and those by place.
        self.on_head = (self.metres[self.skin][:, :, 1] > HEAD).all(1)
        self.head = self.skin[self.on_head]

    def __len__(self):
        """How many places it has. The further ones a finer face has are numbered from there on."""
        return len(self.mm)
