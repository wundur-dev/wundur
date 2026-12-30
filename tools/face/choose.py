"""Chooses anew where the face is drawn finer, and writes it to `finer.txt`, which `make.py` reads.

First a face that is fine all over is laid on Google's. Then each of its quads is looked at by itself: how wrong would
the movements be on it if it were halved less often? It is halved as often as is worth its triangles, the same on both
sides of the face.
"""

import argparse
from pathlib import Path

import numpy as np
from scipy.spatial import cKDTree

import finer
import lay
import shapes
from body import Body
from face import Face
from fit import fit
from geometry import MIRROR
from gnm import Gnm
from make import DATA, HERE

# How often a quad can be halved, across and up.
TIMES = [(across, up) for across in range(4) for up in range(4)]
# On the fine face it is halved until its sides are no longer than this (mm), if three times are enough for that.
FINE = 2.2
# How much less wrong the movements have to be for each triangle more. For less there are more triangles.
PRICE = 0.035
# These movements don't count, and these count twice.
NOT_COUNTED = ('eyes_look', 'tongue', 'cheek_suck', 'lip_tightener', 'lips_toward')
TWICE = ('lip_corner_puller', 'cheek_raiser', 'nose_wrinkler', 'upper_lip_raiser', 'inner_brow_raiser',
         'outer_brow_raiser', 'brow_lowerer', 'lip_corner_depressor')


class Zone:
    """The quads that may be cut: those of the face that lie on Google's.

    `quads`: their numbers; `places`: the four places of each; `sides`: how long each is across and up (mm); `other`:
    which of them is the same on the other side of the face; `turned`: whether what is across here is up there."""

    def __init__(self, body, usable):
        """`usable`: which of the body's places can be seen and have been laid on Google's skin."""
        places = finer.quads(body)
        x, y, z = body.mm[places].mean(1).T
        on = (y > 598) & (y < 800) & (z > 45) & (abs(x) < 68) & usable[places].all(1)

        # The place on the other side of the face for each of the skin's: other places lie at the same spots.
        skin = np.unique(body.skin)
        mirrored = np.full(len(body), -1)
        mirrored[skin] = skin[cKDTree(body.mm[skin]).query(body.mm[skin] * MIRROR)[1]]
        # And the quad between those four.
        number = {frozenset(quad): i for i, quad in enumerate(places.tolist())}
        other = np.array([number.get(frozenset(quad), -1) for quad in mirrored[places].tolist()])
        on |= on[other] & (other >= 0)
        self.quads, self.places = np.where(on)[0], places[on]
        self.other = np.searchsorted(self.quads, other[on])
        assert (self.quads[self.other] == other[on]).all(), 'a quad has none like it on the other side of the face'
        # Is this one's first side, which is across, the first or the third of the other too?
        first, theirs = np.sort(mirrored[self.places[:, :2]], 1), self.places[self.other]
        across = [(np.sort(theirs[:, ends], 1) == first).all(1) for ends in ([0, 1], [2, 3])]
        self.turned = ~(across[0] | across[1])

        a, b, c, d = body.mm[self.places].transpose(1, 0, 2)
        self.sides = np.stack([np.maximum(np.linalg.norm(a - b, axis=1), np.linalg.norm(c - d, axis=1)),
                               np.maximum(np.linalg.norm(b - c, axis=1), np.linalg.norm(d - a, axis=1))], 1)

    def cuts(self, times):
        """How often each is halved as `finer.cut` takes it."""
        return dict(zip(self.quads.tolist(), map(tuple, times.tolist())))


def errors(zone, times, cut, face):
    """How wrong the movements would be on each quad if it were halved as often as each of `TIMES` has it, beside those
    on the fine face, where it is halved as `times` has it: how much steeper or flatter the skin would get, squared, by
    its area. `inf` for more often than there."""
    names = [name for name in face.fitted.gnm.names if not name.startswith(NOT_COUNTED)]
    counts = np.array([2.0 if name.startswith(TWICE) else 1.0 for name in names])
    moves = shapes.even(face, names).astype(np.float32)
    wrong = np.full((len(zone.quads), len(TIMES)), np.inf)
    for i, (quad, places) in enumerate(zip(zone.quads.tolist(), zone.places.tolist())):
        fine = moves[:, face.index[_grid(cut, quad, places, *times[i])]]
        # How long a piece of it is across and up.
        wide, high = zone.sides[i] / [fine.shape[1] - 1, fine.shape[2] - 1]
        for k, (across, up) in enumerate(TIMES):
            if across <= times[i][0] and up <= times[i][1]:
                off = fine - _flat_between(fine, across, up)
                slopes = [(np.diff(off, axis=axis) / long) ** 2 for axis, long in ((1, wide), (2, high))]
                slopes = sum(slope.sum(-1).mean((1, 2)) for slope in slopes)
                wrong[i, k] = (counts * slopes).sum() * zone.sides[i, 0] * zone.sides[i, 1]
    return wrong


def _grid(cut, quad, places, across, up):
    """The places on a quad that is halved so often, by where they are on it: rows across, columns up."""
    a, b, c, d = places
    n, m = 1 << across, 1 << up

    def on_side(start, end, far):
        """The place so far on the way from one corner to the next."""
        if far in (0, 1):
            return end if far else start
        return cut.numbers[(start, end, far) if start < end else (end, start, 1 - far)]

    grid = np.zeros((n + 1, m + 1), int)
    for i in range(n + 1):
        for j in range(m + 1):
            if j in (0, m):
                grid[i, j] = on_side(*((d, c) if j else (a, b)), i / n)
            elif i in (0, n):
                grid[i, j] = on_side(*((b, c) if i else (a, d)), j / m)
            else:
                grid[i, j] = cut.numbers[quad, i / n, j / m]
    return grid


def _flat_between(moves, across, up):
    """How the places of a grid would go if it were halved only so often and the skin were flat between the places that
    are left. `moves`: (movements, places across, places up, 3)."""
    n, m = moves.shape[1] - 1, moves.shape[2] - 1
    wide, high = n >> across, m >> up
    # Which piece of the coarser grid each place is on, and where on that.
    i, j = np.minimum(np.arange(n + 1) // wide, (1 << across) - 1), np.minimum(np.arange(m + 1) // high, (1 << up) - 1)
    u, v = np.meshgrid(np.arange(n + 1) / wide - i, np.arange(m + 1) / high - j, indexing='ij')
    shares = np.where(v <= u, [1 - u, u - v, v, 0 * u], [1 - v, 0 * u, u, v - u])[..., None]
    corners = [moves[:, i * wide + x * wide][:, :, j * high + y * high] for x, y in ((0, 0), (1, 0), (1, 1), (0, 1))]
    return sum(corner * share for corner, share in zip(corners, shares))


def choose(zone, wrong, price):
    """How often each quad of the zone is halved, both sides of the face alike."""
    wrong = np.where(np.isfinite(wrong), wrong, 1e9)
    theirs = wrong[zone.other]
    theirs[zone.turned] = theirs[zone.turned][:, [TIMES.index((up, across)) for across, up in TIMES]]
    triangles = np.array([2 << (across + up) for across, up in TIMES])
    times = np.array(TIMES)[((wrong + theirs) / 2 + price * triangles).argmin(1)]
    theirs = times[zone.other]
    theirs[zone.turned] = theirs[zone.turned][:, ::-1]
    return np.maximum(times, theirs)


def main():
    """The command."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--gnm', type=Path, required=True, help="the folder with Google's four files (see README.md)")
    parser.add_argument('--price', type=float, default=PRICE, help='less gives more triangles (default: %(default)s)')
    parser.add_argument('--to', type=Path, default=HERE / 'finer.txt', help='where to write it (default: %(default)s)')
    options = parser.parse_args()
    body, gnm = Body(DATA / 'body.bin'), Gnm(options.gnm)
    fitted = fit(body, gnm)
    rough, known = lay.roughly(body, fitted, lay.read_lips(HERE / 'lips.txt'))
    zone = Zone(body, fitted.seen & known)
    fine = np.ceil(np.log2(zone.sides / FINE)).clip(0, 3).astype(int)
    cut = finer.cut(body, zone.cuts(fine))
    times = choose(zone, errors(zone, fine, cut, Face(body, cut, fitted, rough)), options.price)
    before, now = finer.read(HERE / 'finer.txt'), zone.cuts(times)
    others = sum(before.get(quad, (0, 0)) != now.get(quad, (0, 0)) for quad in before.keys() | now.keys())
    cut = finer.cut(body, now)
    finer.write(options.to, body, now)
    print(f'choose: {len(cut.triangles)} triangles in the place of {len(cut.quads)} quads')
    print(f'{others} of the {len(now)} quads that may be cut are cut otherwise than finer.txt had it')
    print(f'written to {options.to}')


if __name__ == '__main__':
    main()
