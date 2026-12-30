"""Our face with more triangles where a shape folds it.

The skin's triangles come in pairs: 2q and 2q + 1 are the quad q, and its four places are in order round it, seen
from outside. A quad can be halved across (along its first side and its third), up (along the others) or both, up to
three times each. The places put in that way lie flat on the body's own triangles, so a face at rest looks as it did
without them. `finer.txt` says which quads, and how often; `choose.py` makes it.
"""

from dataclasses import dataclass, field

import numpy as np
from scipy.spatial import Delaunay


def quads(body):
    """The four places of every quad of the skin."""
    return np.c_[body.skin[0::2], body.skin[1::2][:, 2]]


def read(path):
    """How often each quad that is cut is halved across and up, by its number."""
    lines = [line.split('#')[0].split() for line in path.read_text().splitlines()]
    return {int(quad): (int(across), int(up)) for quad, across, up in filter(None, lines)}


def write(path, body, cuts):
    """The same as a file. The middle of each quad is only for people to find their way."""
    lines = ['# How often each quad of the skin is halved, made by choose.py. The others stay whole.',
             '# quad across up  # its middle: x y z (mm)']
    middles = body.mm[quads(body)].mean(1).round().astype(int)
    lines += [f'{quad} {across} {up}  # {" ".join(map(str, middles[quad]))}'
              for quad, (across, up) in sorted(cuts.items()) if across or up]
    path.write_text('\n'.join(lines) + '\n')


@dataclass
class Finer:
    """What is put in the place of the quads that are cut. The further places' numbers go on from the body's own."""
    own: int  # how many places the body has
    on: np.ndarray  # the three of the body's places each further one lies between
    shares: np.ndarray  # and how much it has of each
    triangles: np.ndarray  # by place
    of: np.ndarray  # the quad each triangle is of
    quads: np.ndarray  # the quads that are cut
    # A further place's number by where it is: (lower end, higher end, how far from the lower) on a side,
    # (quad, across, up) within a quad.
    numbers: dict = field(repr=False)

    def spread(self, values):
        """What every place has of something the body's own have, the further ones as they lie between those."""
        return np.r_[values, np.einsum('nc,ncd->nd', self.shares, values[self.on])]

    def head(self, body):
        """The triangles of all of the head, by place, with those of the cut quads replaced."""
        whole = body.on_head.copy()
        whole[2 * self.quads] = whole[2 * self.quads + 1] = False
        return np.r_[body.skin[whole], self.triangles]

    def closed(self):
        """The triangles without gaps between them, and the quad each is of.

        In a few long and narrow quads the triangulation leaves a place in the middle of a side out, while the quad
        beside has it: a gap would open there as the face moves. The triangle along that side is halved at it."""
        triangles, of = self.triangles.tolist(), self.of.tolist()
        while gap := _gap(triangles, self.own):
            a, b, middle = gap
            n = next(n for n, t in enumerate(triangles) if (a, b) in _around(t))
            c, = set(triangles[n]) - {a, b}
            triangles[n] = [a, middle, c]
            triangles.append([middle, b, c])
            of.append(of[n])
        order = np.argsort(of, kind='stable')
        return np.array(triangles)[order], np.array(of)[order]


def _around(triangle):
    """Its three sides, in order round it."""
    a, b, c = triangle
    return (a, b), (b, c), (c, a)


def _gap(triangles, own):
    """A side a-b of a triangle which on its other side is two, b-middle and middle-a; None if there is none left."""
    all_sides = {side for t in triangles for side in _around(t)}
    is_open = sorted((a, b) for a, b in all_sides if (b, a) not in all_sides)
    then = {}
    for a, b in is_open:
        then.setdefault(a, []).append(b)
    return next(((a, b, m) for a, b in is_open for m in then.get(b, []) if m >= own and a in then.get(m, [])), None)


def cut(body, cuts):
    """The body's quads halved as `cuts` has it: how often across and up, by quad. The quads beside those get the
    places on the sides they share."""
    corners = quads(body).tolist()
    on_side = {}
    for quad, times in cuts.items():
        for s, side in enumerate(_ends(corners[quad])):
            on_side[side] = max(on_side.get(side, 0), times[s % 2])
    numbers, on, shares, triangles, of = {}, [], [], [], []

    def place(where, between, having):
        """The number of the further place there, a new one if there is none yet."""
        if where not in numbers:
            numbers[where] = len(body) + len(on)
            on.append(between)
            shares.append(having)
        return numbers[where]

    for quad, places in enumerate(corners):
        halved = [on_side.get(side, 0) for side in _ends(places)]
        if not any(halved):
            continue
        # Its places, and where they are on it: across and up, from 0 to 1.
        numbers_here, spots = list(places), [(0, 0), (1, 0), (1, 1), (0, 1)]
        for s, (low, high) in enumerate(_ends(places)):
            for t in range(1, 1 << halved[s]):
                far = t / (1 << halved[s])
                spots.append([(far, 0), (1, far), (1 - far, 1), (0, 1 - far)][s])
                # From the end with the lower number, so that both quads mean the same place.
                far = far if places[s] == low else 1 - far
                numbers_here.append(place((low, high, far), (low, high, low), (1 - far, far, 0.0)))
        across, up = cuts.get(quad, (0, 0))
        a, b, c, d = places
        for u in np.arange(1, 1 << across) / (1 << across):
            for v in np.arange(1, 1 << up) / (1 << up):
                # Flat on whichever of its two triangles is there: it is halved from its first corner to its third.
                between, having = ((a, b, c), (1 - u, u - v, v)) if v <= u else ((a, c, d), (1 - v, u, v - u))
                spots.append((u, v))
                numbers_here.append(place((quad, u, v), between, having))
        wide, high = (np.linalg.norm(body.mm[i] - body.mm[j]) for i, j in ((a, b), (b, c)))
        between = _triangulated(np.array(spots, float), wide, high)
        triangles += np.array(numbers_here)[between].tolist()
        of += [quad] * len(between)
    return Finer(len(body), np.array(on), np.array(shares), np.array(triangles), np.array(of), np.unique(of), numbers)


def _ends(places):
    """A quad's four sides by the two places at their ends, the lower number first."""
    return [(min(a, b), max(a, b)) for a, b in zip(places, places[1:] + places[:1])]


def _triangulated(spots, wide, high):
    """Triangles between a quad's places, by their number in `spots`: where each is on it, from 0 to 1 both ways.
    `wide`, `high`: how large the quad is, so that they are as even as they can be on the skin."""
    u, v = spots.T
    # Its sides bulge out a little, or places in a line on one would not all be joined; and it leans a little, or
    # chance would tell along which diagonal a square is halved.
    bulge = 0.03 * 4
    x = np.stack([u + bulge * v * (1 - v) * ((u == 1) * 1.0 - (u == 0)),
                  v + bulge * u * (1 - u) * ((v == 1) * 1.0 - (v == 0))], 1)
    x *= [max(wide, high * 0.25), max(high, wide * 0.25)]
    x[:, 0] -= 0.04 * x[:, 1]
    triangles = Delaunay(x).simplices
    triangles = np.where((_twice_the_area(x, triangles) > 0)[:, None], triangles, triangles[:, [0, 2, 1]])
    area = _twice_the_area(spots, triangles)
    # On the bulge there may be one that has no area where the side is straight.
    assert abs(abs(area).sum() / 2 - 1) < 1e-6, 'the triangles do not cover the quad once'
    return triangles[abs(area) > 1e-6]


def _twice_the_area(points, triangles):
    """Of flat triangles; less than 0 for one that goes round the other way."""
    a, b = (points[triangles[:, k]] - points[triangles[:, 0]] for k in (1, 2))
    return a[:, 0] * b[:, 1] - a[:, 1] * b[:, 0]
