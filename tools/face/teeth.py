"""Teeth and gums: each crown made to the measures of a grown person's teeth, in rows along the jaws of Google's head,
and gums that follow them.

On a crown a place is told by `t`, from -1 to 1 across it, the side towards the middle of the mouth first, and by
`v`, how far it is from the crown's edge towards the gum. A crown's own ways are across it, from its edge to the gum,
and out to the lips.
"""

from dataclasses import dataclass

import numpy as np
from scipy.interpolate import CubicSpline

from geometry import MIRROR, crosses, lengths, smooth, unit


@dataclass(frozen=True)
class Measures:
    """Of one crown, in mm. What there are two of is for the side towards the middle of the mouth, then the other."""
    width: float  # where it touches the next ones
    neck: float  # how wide it is at the gum
    height: float  # from its edge to the gum
    depth: float  # from front to back
    round: tuple[float, float]  # how round the corners of its edge are (radius)
    touch: tuple[float, float]  # how far from its edge it touches the next
    flat: float  # how flat it is in front: 2 is an ellipse
    lean: float  # how far it leans in towards its edge, for each mm of its height; less than 0 is out
    cusp: tuple[float, float, float] | None = None  # a point on its edge: where, and how steep on either side of it
    inner: float = 0  # a second cusp behind that one: how much lower it is
    molar: bool = False


# Upper (U) and lower (L), from the middle of the mouth to the back.
MEASURES = {
    #              width  neck  height  depth  round        touch       flat  lean   cusp                 inner
    'U1': Measures(8.6,   7.0,  10.3,   7.0,   (0.6, 1.2),  (2.6, 3.6), 4.2,  0.00),
    'U2': Measures(6.7,   5.2,  8.9,    6.2,   (0.85, 1.5), (3.0, 3.8), 3.6,  0.00),
    'U3': Measures(7.7,   6.0,  10.0,   7.8,   (1.2, 1.7),  (3.6, 4.6), 2.7,  0.02,  (-0.35, 0.25, 0.36)),
    'U4': Measures(7.1,   5.5,  8.3,    8.8,   (1.3, 1.5),  (3.0, 3.2), 2.3,  0.04,  (0.1, 0.34, 0.34),   1.0),
    'U5': Measures(6.9,   5.4,  7.7,    8.8,   (1.3, 1.5),  (2.9, 3.1), 2.3,  0.05,  (-0.1, 0.32, 0.32),  0.6),
    'U6': Measures(10.3,  8.6,  7.4,    11.0,  (1.4, 1.7),  (2.8, 3.0), 2.7,  0.06,  molar=True),
    'U7': Measures(9.7,   8.2,  7.0,    10.8,  (1.5, 1.9),  (2.8, 3.0), 2.6,  0.06,  molar=True),
    'L1': Measures(5.4,   4.0,  8.7,    6.0,   (0.4, 0.5),  (1.8, 2.0), 3.6,  0.00),
    'L2': Measures(5.9,   4.4,  8.9,    6.2,   (0.45, 0.8), (1.9, 2.4), 3.6,  0.00),
    'L3': Measures(6.9,   5.6,  10.0,   7.5,   (1.0, 1.5),  (3.0, 4.0), 2.8,  0.02,  (-0.35, 0.27, 0.36)),
    'L4': Measures(7.1,   5.5,  8.2,    7.8,   (1.3, 1.4),  (3.0, 3.1), 2.3,  0.10,  (-0.1, 0.40, 0.42),  1.9),
    'L5': Measures(7.2,   5.6,  7.6,    8.2,   (1.4, 1.5),  (2.9, 3.0), 2.3,  0.14,  (-0.1, 0.34, 0.36),  0.9),
    'L6': Measures(11.0,  9.4,  7.1,    10.4,  (1.5, 1.7),  (2.7, 2.9), 2.7,  0.20,  molar=True),
    'L7': Measures(10.5,  9.0,  6.8,    10.2,  (1.5, 1.8),  (2.7, 2.9), 2.6,  0.22,  molar=True),
}
# How much of that they have here: across and from front to back, in height, and in the length of a row. A little less
# than life: on faces drawn large they are soon too much.
SIZE, HIGH, LONG = 0.80, 0.85, 0.885


def wide(z):
    """And how much of its width a row has: more further back, where a wide smile shows it."""
    return 0.92 + 0.12 * smooth(141, 119, z)


@dataclass(frozen=True)
class Row:
    """The line along a jaw on which the teeth touch, as Google's stand, and how high their edges are."""
    up: int  # which way it is from the edges to the gum
    line: tuple[tuple[float, float], ...]  # (x, z) from the middle to the back
    front: float  # the z the height of the edges is for
    edge: float
    rise: float  # how much higher the edges are with each mm further back
    each: tuple[float, ...]  # and each tooth's beside that, from the middle on


ROWS = {
    'U': Row(1, ((0, 145.4), (4.1, 144.9), (10.6, 141.9), (15.8, 136.6), (19.6, 129.8), (22.6, 121.8), (25.6, 111.5),
                 (28.2, 100.5), (29.6, 90)), 145.0, 657.8, 0.135, (0, 0.5, -0.15, -0.1, 0.0, 0.1, 0.1)),
    'L': Row(-1, ((0, 143.3), (2.7, 143.1), (8.2, 141.4), (13.4, 137.0), (17.0, 130.6), (19.8, 123.6), (23.6, 113.8),
                  (27.6, 102.6), (30.4, 92)), 143.0, 659.1, 0.105, (0, 0, 0.3, 0.0, 0.0, -0.1, -0.1)),
}
# No row is perfect: how far a tooth is turned (degrees), how far out it stands, and how much longer it is.
STANDS = {'U2': (2.5, -0.25, 0.0), 'U3': (-2.0, 0.25, 0.0), 'L1': (-1.5, 0.1, 0.05), 'L2': (3.0, -0.1, -0.05),
          'L3': (0.0, 0.2, 0.0)}

# A crown is drawn as rings of twelve places: these across its front, from the side towards the middle of the mouth to
# the other (a pointed one has its point among them), and these behind on the way back.
FRONT = (-1, -0.92, -0.72, -0.38, 0, 0.38, 0.72, 0.92, 1)
POINTED = (-1, -0.92, -0.72, -0.42, -0.12, 0.30, 0.70, 0.92, 1)
BEHIND = (0.62, 0, -0.62)
RING = len(FRONT) + len(BEHIND)


class Crown:
    """One tooth's crown by itself, for its left half of the mouth."""

    def __init__(self, name):
        m = MEASURES[name]
        self.name, self.upper = name, name[0] == 'U'
        self.width, self.neck, self.depth, self.inner = (mm * SIZE for mm in (m.width, m.neck, m.depth, m.inner))
        self.height = m.height * HIGH
        self.round = tuple(mm * SIZE for mm in m.round)
        self.touch = tuple(mm * HIGH for mm in m.touch)
        self.flat, self.lean, self.cusp, self.molar = m.flat, m.lean, m.cusp, m.molar
        # An incisor or a canine, which has an edge and not a face to chew on.
        self.cuts = not (m.inner or m.molar)
        # How deep it is before the plane through its middle.
        self.thick = 1.9 * SIZE if self.cuts else self.depth * 0.40

    def half(self, v, away):
        """How wide it is from its middle to one side: `away` from the middle of the mouth (1) or towards it (0)."""
        v = np.asarray(v, float)
        r, touch, half = self.round[away], self.touch[away], self.width / 2
        corner = r - np.sqrt(np.maximum(r * r - (r - np.clip(v, 0, r)) ** 2, 0))
        to_gum = np.clip((v - touch) / (self.height - touch), 0, 1.35)
        to_edge = np.clip((touch - v) / touch, 0, 1)
        return half - corner - (half - self.neck / 2) * to_gum ** 1.45 - 0.035 * self.width * to_edge ** 1.6

    def edge(self, x):
        """How far its edge is at `x` from where it is the longest."""
        x = np.asarray(x, float)
        if self.cusp:
            at, before, after = self.cusp
            off = np.where(x < at, at - x, x - at)
            return np.where(x < at, before, after) * (np.sqrt(off * off + 0.4) - 0.632)
        half = self.width / 2
        return 0.16 * (x / half) ** 2 + 0.10 * (x / half + 1) / 2 * (1 if self.upper else 0)

    def front(self, v):
        """How far out its front is: bent back towards the edge and towards the gum."""
        v = np.asarray(v, float)
        top = 0.33 * self.height
        to_edge, to_gum = np.clip((top - v) / top, 0, 1), np.clip((v - top) / (self.height - top), 0, 1.6)
        out = np.where(v < top, -0.8 * to_edge ** 2.0, -(1.25 if self.upper else 1.0) * to_gum ** 1.8)
        return self.thick + out + self.lean * (v - self.height * 0.4)

    def before(self, v):
        """How thick it is before its middle: less towards the edge."""
        if self.cuts:
            return self.thick * (0.2 + 0.8 * smooth(0, 0.36 * self.height, v))
        return self.thick * (0.62 + 0.38 * smooth(0, 0.3 * self.height, v))

    def behind(self, v):
        """How thick it is behind its middle."""
        rest = self.depth - self.thick
        if self.cuts:
            return 0.5 + (rest - 0.5) * smooth(0.02 * self.height, 0.85 * self.height, v) ** 0.9
        return rest * (0.62 + 0.38 * smooth(0, 0.3 * self.height, v))

    def at(self, t, v, behind=False):
        """Where a place on it is, in its own ways: on its front, or on its back."""
        t, v = np.broadcast_arrays(np.asarray(t, float), np.asarray(v, float))
        x = np.where(t < 0, t * self.half(v, 0), t * self.half(v, 1))
        middle = self.front(v) - self.before(v)
        off = np.abs(t).clip(0, 1)
        if behind:
            out = middle - self.behind(v) * (1 - off ** 2.4) ** (1 / 2.4)
        else:
            out = middle + self.before(v) * (1 - off ** self.flat) ** (1 / self.flat)
        up = v + self.edge(x) * (1 - smooth(0, 0.5 * self.height, v)) * (1 if self.cuts or not behind else 0)
        return np.stack([x, up, out], -1)

    def across(self, x, v):
        """The `t` of a place that is `x` across."""
        x, v = np.asarray(x, float), np.asarray(v, float)
        return np.where(x < 0, x / self.half(v, 0), x / self.half(v, 1))

    def gum(self, t, low):
        """How far from its edge the gum begins at `t`: in an arch, highest a little away from the middle of the mouth.
        `low`: how far at its two sides."""
        t = np.asarray(t, float)
        top = 0.05 if self.cuts else 0.0
        off = np.where(t < top, (top - t) / (top + 1), (t - top) / (1 - top)).clip(0, 1)
        low = np.where(t < top, low[0], low[1])
        return low + (self.height - low) * (1 - off ** 2.6) ** (1 / 2.0)

    def rings(self):
        """How far from its edge each ring of places is, as it is drawn: the last one is under the gum."""
        h = self.height
        if not self.cuts:
            return [0, 0.7, 2.0, 4.4, h + 0.9]
        if self.upper:
            return [0, 0.32, 1.0, 2.3, 4.3, 6.6, h - 1.0, h + 1.0]
        return [0, 0.32, 1.1, 2.8, 5.2, h - 0.9, h + 1.0]

    def mesh(self):
        """Its places, ring by ring, and its triangles. One that chews has one more ring, within its cusps."""
        front = POINTED if self.cusp and self.cuts else FRONT
        rings = self.rings()
        at = np.concatenate([np.r_[self.at(front, v), self.at(BEHIND, v, behind=True)] for v in rings])
        last = 0
        if not self.cuts:
            last = len(rings) * RING
            at = np.r_[self._cusps(at), at[RING:]]
            at = np.r_[at, self._hollow(at)]
        triangles = []
        for ring in range(len(rings) - 1):
            for i in range(RING):
                a, b = ring * RING + i, ring * RING + (i + 1) % RING
                triangles += [(a, b, b + RING), (a, b + RING, a + RING)]
        if last:
            for i in range(RING):
                j = (i + 1) % RING
                triangles += [(j, i, last + i), (j, last + i, last + j)]
        # Closed with a strip from front to back: which of the places behind each of those in front goes with.
        front, back = range(last, last + len(FRONT)), [last + i for i in (8, 9, 10, 11, 0)]
        pairs = list(zip(front, (back[i] for i in (4, 4, 3, 3, 2, 2, 1, 0, 0))))
        for (a, b), (c, d) in zip(pairs[:-1], pairs[1:]):
            triangles += [t for t in ((c, a, b), (c, b, d)) if len(set(t)) == 3]
        return at, np.array(triangles)

    def _cusps(self, at):
        """The first ring of one that chews, with its cusps: how far below the highest of them it is all round."""
        ring = at[:RING].copy()
        middle = ring.mean(0)
        n = len(FRONT)
        if self.molar:
            half = self.width / 2

            def low(x):
                """A groove a little before the middle, and lower to both sides."""
                return 0.75 * np.exp(-((x + 0.05 * self.width) / 0.75) ** 2) + 0.95 * smooth(0.62 * half, half, abs(x))
            ring[:n, 1] = low(ring[:n, 0])
            ring[n:, 1] = 0.25 + low(ring[n:, 0])
        else:
            ring[n:, 1] = self.inner + 0.35 * np.abs(ring[n:, 0])
            ring[[0, n - 1], 1] = np.maximum(ring[[0, n - 1], 1], 1.35)
        ring[:, [0, 2]] = middle[[0, 2]] + (ring[:, [0, 2]] - middle[[0, 2]]) * [0.90, 0.86]
        return ring

    def _hollow(self, at):
        """The ring within the cusps, deeper."""
        middle, ring = self.at(FRONT, 0), at[:RING]
        middle = np.r_[middle, self.at(BEHIND, 0, behind=True)].mean(0)
        hollow = ring.copy()
        hollow[:, [0, 2]] = middle[[0, 2]] + (ring[:, [0, 2]] - middle[[0, 2]]) * [0.55, 0.40]
        hollow[:, 1] = ring[:, 1] * 0.45 + 0.95
        return hollow


@dataclass(frozen=True)
class Tooth:
    """A crown where it stands: the middle of its edge, and its own three ways, on the left half of the mouth. One on
    the right (`side` -1) is the same mirrored."""
    crown: Crown
    edge: np.ndarray
    across: np.ndarray
    up: np.ndarray
    out: np.ndarray
    side: int = 1

    def place(self, own):
        """From the crown's own ways to where that is in the mouth."""
        own = np.asarray(own, float)
        at = self.edge + own[..., :1] * self.across + own[..., 1:2] * self.up + own[..., 2:3] * self.out
        return at * [self.side, 1, 1]

    def own(self, at):
        """The other way round."""
        off = np.asarray(at, float) * [self.side, 1, 1] - self.edge
        return np.stack([off @ self.across, off @ self.up, off @ self.out], -1)

    def mirrored(self):
        """The same one on the other side of the mouth."""
        return Tooth(self.crown, self.edge, self.across, self.up, self.out, -self.side)


def half_row(jaw):
    """The seven teeth of the left half of a jaw ('U' or 'L'), from the middle to the back."""
    row = ROWS[jaw]
    line = np.array(row.line, float)
    line[:, 0] *= wide(line[:, 1]) * LONG
    line[:, 1] = line[0, 1] - (line[0, 1] - line[:, 1]) * LONG
    # Of both halves, so that it is round in the middle.
    line = np.r_[line[:0:-1] * [-1, 1], line]
    along = lengths(line)
    along -= along[len(along) // 2]
    line = CubicSpline(along, line)(np.linspace(0, along[-1], 4000))
    along = lengths(line)
    teeth, end = [], 0.0
    for i in range(7):
        crown = Crown(f'{jaw}{i + 1}')
        # Each is straight, so it takes a chord of the line: from where the last one ended to where that is as long as
        # it is wide, but for a tenth of a millimetre, which leaves no gap.
        a = np.array([np.interp(end, along, line[:, k]) for k in (0, 1)])
        stop = np.argmax((along > end) & (np.linalg.norm(line - a, axis=1) >= crown.width - 0.10))
        b, end = line[stop], along[stop]
        x, z = unit(b - a)
        across, out = np.array([x, 0, z]), np.array([-z, 0, x])
        out = out if out[2] + 0.3 * out[0] > 0 else -out
        turned, further, longer = STANDS.get(crown.name, (0, 0, 0))
        r = np.radians(turned)
        across, out = across * np.cos(r) + out * np.sin(r), out * np.cos(r) - across * np.sin(r)
        x, z = (a + b) / 2
        y = row.edge + (row.front - z) * row.rise + row.each[i] - row.up * longer
        teeth.append(Tooth(crown, np.array([x, y, z]) + out * further, across, np.array([0, row.up, 0.0]), out))
    return teeth


class Jaw:
    """One jaw's teeth and gum, as one mesh.

    `teeth`: its fourteen, from the back of its right to the back of its left; `lows`: how far from each one's edge
    the gum comes down to at its two sides; `at` and `triangles`: the mesh; `tooth`: which of the teeth each place is
    of, from 0 on, and -1 for the gum."""

    def __init__(self, jaw, roof):
        """`jaw`: 'U' or 'L'. `roof`: how high what lies within the row is at some x and z."""
        self.up, self.half = ROWS[jaw].up, half_row(jaw)
        lows = self._between()
        self.teeth = [tooth.mirrored() for tooth in self.half[::-1]] + self.half
        self.lows = lows[::-1] + lows
        meshes, self.first, places = [], [], 0
        for tooth in self.teeth:
            at, triangles = tooth.crown.mesh()
            at = tooth.place(at)
            self.first.append(places)
            places += len(at)
            meshes.append((at, _turned_to(at, triangles, at[triangles].mean(1) - at.mean(0))))
        gum, self.gum_columns = self._outer_gum(lows)
        self.gum_first = places
        meshes += [gum, self._inner_gum(roof)]
        starts = np.cumsum([0] + [len(at) for at, _ in meshes])
        self.at = np.concatenate([at for at, _ in meshes])
        self.triangles = np.concatenate([triangles + start for (_, triangles), start in zip(meshes, starts)])
        numbers = [*range(len(self.teeth)), -1, -1]
        self.tooth = np.repeat(numbers, [len(at) for at, _ in meshes])

    def _between(self):
        """Between two teeth the gum comes down to the same height on both: how far from its edge that is for each of
        the left half's, on the side towards the middle of the mouth and on the other."""
        teeth = self.half
        share = [0.50 if self.up > 0 else 0.42 if i < 3 else 0.48 for i in range(len(teeth))]
        y = [t.edge[1] + t.up[1] * k * t.crown.height for t, k in zip(teeth, share)]
        lows = []
        for i, tooth in enumerate(teeth):
            before = (y[i] + y[i - 1]) / 2 if i else y[0]
            after = (y[i] + y[i + 1]) / 2 if i + 1 < len(teeth) else y[i] + tooth.up[1] * 0.2 * tooth.crown.height
            lows.append((abs(before - tooth.edge[1]), abs(after - tooth.edge[1])))
        return lows

    def _outer_gum(self, lows):
        """The gum before the teeth, in columns from its edge on the crowns to where the lip begins; and how many
        columns there are."""
        # Below, it has less room before the chin.
        high, back = (8.2, 1.0) if self.up > 0 else (5.6, 1.5)
        # Fewer on the teeth further back.
        in_front, behind = (-0.95, -0.84, -0.62, -0.32, 0.03, 0.36, 0.66, 0.86, 0.95), (-0.93, -0.55, 0, 0.55, 0.93)
        columns = []
        for i, tooth in enumerate(self.half):
            columns += [self._on_crown(tooth, t, lows[i], high) for t in (in_front if i < 4 else behind)]
            if i + 1 < len(self.half):
                after = self.half[i + 1]
                a, b = tooth.crown, after.crown
                start = (tooth.place(a.at(1.0, lows[i][1])) + after.place(b.at(-1.0, lows[i + 1][0]))) / 2
                off = abs(start[1] - (tooth.edge[1] + after.edge[1]) / 2)
                columns.append(self._between_crowns(start, unit(tooth.out + after.out), tooth.up,
                                                    min(a.thick, b.thick) * 0.70, (a.height + b.height) / 2, off,
                                                    high, back))
        # The other half, and one column in the middle, where the two halves meet.
        first = self.half[0]
        start = first.place(first.crown.at(-1.0, lows[0][0])) * [0, 1, 1]
        middle = self._between_crowns(start, np.array([0, 0, 1.0]), first.up, first.crown.thick * 0.66,
                                      first.crown.height, lows[0][0], high, back)
        columns = np.array([column * MIRROR for column in columns[::-1]] + [middle] + columns)
        # Evened along the row, more so further from the teeth, but for its edge.
        for row, times in ((2, 3), (3, 8), (4, 14)):
            for _ in range(times):
                columns[1:-1, row] = columns[1:-1, row] * 0.5 + (columns[:-2, row] + columns[2:, row]) * 0.25
        at, triangles = _sheet(columns)
        return (at, _turned_to(at, triangles, at[triangles].mean(1) * [1, 0, 1] - [0, 0, 95])), len(columns)

    def _on_crown(self, tooth, t, low, high):
        """A column of the outer gum over a crown at `t`: a rolled edge, then flatter, then back to the lip."""
        crown = tooth.crown
        v = float(crown.gum(t, low))
        x, up, out = crown.at(t, v)

        def over(v):
            """How far out the gum lies over the crown and its root."""
            root = max(v - crown.height, 0) * (0.16 if self.up > 0 else 0.30)
            return float(crown.front(min(v, crown.height)) - root - 0.5 * t * t) + 0.42
        rolled = max(out + 0.28, min(over(v + 0.34), out + 0.42 - 0.08 * t * t))
        column = [[x, up, out - 0.10], [x, up + 0.34, rolled]]
        for to, k in ((crown.height + 0.9, 0.42), (crown.height + 3.4, 0.85), (crown.height + high, 1.0)):
            y = up + 1.3 * (1 - k) + (to - up) * k
            column.append([x * (1 + 0.012 * (y - up)), y, over(y)])
        return tooth.place(column)

    @staticmethod
    def _between_crowns(start, out, up, deep, height, off, high, back):
        """A column between two teeth. `start`: where they touch the gum there, `off` from their edges; `deep`: how far
        before that the gum is."""
        column = [start + out * (deep - 0.55), start + out * deep + up * 0.4]
        for to, k, less in ((height + 0.9, 0.42, 0.0), (height + 3.4, 0.85, 0.35), (height + high, 1.0, 1.15)):
            column.append(start + out * (deep + 0.30 - less * back) + up * (1.3 * (1 - k) + (to - off) * k))
        return np.array(column)

    def _inner_gum(self, roof):
        """The gum behind the teeth, and the roof of the mouth or its floor."""
        columns = []
        for i, tooth in enumerate(self.half):
            crown = tooth.crown
            for t in ((-0.5, 0.0, 0.5) if i < 3 else (-0.6, 0.6)):
                edge = crown.at(t, crown.height * (0.82 if crown.cuts else 0.86), behind=True)
                columns.append(tooth.place([edge + [0, 0, 0.10], edge + [0, 0.4, -0.45], edge + [0, 2.6, -1.0]]))
        columns = [column * MIRROR for column in columns[::-1]] + columns
        rows = []
        for column in columns:
            # On to the middle of the mouth, bent up or down to its roof or floor.
            start = column[-1]
            middle = np.array([0, 0, min(start[2], 128.0)])
            for k in (0.3, 0.65, 1.0):
                to = start * (1 - k) + middle * k
                y = roof(to[0], to[2])
                column = np.r_[column, [[to[0], start[1] * (1 - k) ** 2 + y * (1 - (1 - k) ** 2), to[2]]]]
            rows.append(column)
        at, triangles = _sheet(np.array(rows))
        # In the middle the two halves are at the same places.
        triangles = triangles[np.linalg.norm(crosses(at, triangles), axis=1) > 1e-3]
        into = np.array([0, 664 if self.up > 0 else 662, 112.0])
        return at, _turned_to(at, triangles, into - at[triangles].mean(1))

    def lit(self, light):
        """How open each place is, for how open rays say it is: the edges of teeth let light through, and where a tooth
        and the gum or the next tooth touch there is less of a shadow than the rays say."""
        light = light.copy()
        for tooth, first in zip(self.teeth, self.first):
            # An eighth ring is under the gum.
            rings = min(len(tooth.crown.rings()), 7)
            ring = light[first:first + RING * rings].reshape(rings, RING)
            front = ring[:, :len(FRONT)]
            front[:2] = np.maximum(front[:2], front[2 if tooth.crown.cuts else 1])
            front[:, 0] = np.maximum(front[:, 0], front[:, 1] * 0.9)
            front[:, -1] = np.maximum(front[:, -1], front[:, -2] * 0.9)
            if not tooth.crown.cuts:
                hollow = light[first + RING * rings:first + RING * (rings + 1)]
                hollow[:] = np.maximum(hollow, ring[0] * 0.72)
        rows = 5
        gum = light[self.gum_first:self.gum_first + self.gum_columns * rows].reshape(-1, rows)
        gum[:, 0] = np.maximum(gum[:, 0], gum[:, 1] * 0.8)
        return light


def _sheet(columns):
    """Columns of places side by side, (columns, rows, 3), as a mesh."""
    n, rows = columns.shape[:2]
    a = (np.arange(n - 1)[:, None] * rows + np.arange(rows - 1)).ravel()
    triangles = np.stack([a, a + rows, a + rows + 1, a, a + rows + 1, a + 1], 1).reshape(-1, 3)
    return columns.reshape(-1, 3), triangles


def _turned_to(at, triangles, out):
    """Triangles that all go round the same way, turned over if most of them do not face `out`."""
    return triangles if (crosses(at, triangles) * out).sum() > 0 else triangles[:, ::-1]
