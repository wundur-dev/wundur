"""What two heads are laid on each other by: the eyeballs, the edges of the lids, the line between the lips and
the tip of the nose, found on a mesh by its shape alone. In metres.
"""

from dataclasses import dataclass

import numpy as np

from geometry import cut_at, evenly

# As seen from an eyeball's middle, the lids' edges are not further up or down than this.
LIDS_WITHIN = np.radians(42)


@dataclass(frozen=True)
class Look:
    """Where on a head to look."""
    mouth: float  # how far the corners of the mouth are from the middle
    lips: tuple[float, float]  # between which heights the lips meet
    nose: tuple[float, float]  # between which heights the tip of the nose is


OURS = Look(mouth=0.0267, lips=(0.64, 0.68), nose=(0.68, 0.71))
GOOGLES = Look(mouth=0.0244, lips=(0.215, 0.25), nose=(0.25, 0.28))


class Features:
    """One head's. `eyes`: the places of its left eyeball and of its right."""

    def __init__(self, places, triangles, eyes, look):
        self.eyes = [ball(places[eye]) for eye in eyes]
        self.lids = [edge for eye in self.eyes for edge in lid_edges(places, triangles, eye)]
        self.lips = lips_line(places, triangles, look)
        self.nose = nose_tip(places, triangles, look)


def ball(points):
    """The ball that fits `points` best: its middle and its radius."""
    x = np.linalg.lstsq(np.c_[2 * points, np.ones(len(points))], (points ** 2).sum(1), rcond=None)[0]
    return x[:3], np.sqrt(x[3] + (x[:3] ** 2).sum())


def lid_edges(places, triangles, eye):
    """The edges of the lower and of the upper lid, each as 15 points from the right corner of the eye to the left."""
    middle, radius = eye
    near = triangles[np.linalg.norm(places[triangles].mean(1) - middle, axis=1) < 0.04]
    columns = middle[0] + np.linspace(-1.35, 1.35, 121) * radius
    edges = np.array([_opening(places, near, eye, x) for x in columns])
    # From the middle to either side as far as the eye is open by more than 0.6 mm.
    wide = np.linalg.norm(edges[:, 1] - edges[:, 0], axis=1)
    is_open = ~np.isnan(wide) & (wide > 0.0006)
    first = last = len(columns) // 2
    while first > 0 and is_open[first - 1]:
        first -= 1
    while last < len(columns) - 1 and is_open[last + 1]:
        last += 1
    return [evenly(edges[first:last + 1, k], 15) for k in (0, 1)]


def _opening(places, near, eye, x):
    """The lower and the upper end of the widest gap in the skin in the column at `x`, as it is seen from the
    middle of the eyeball; nan where there is none."""
    middle, radius = eye
    skin = cut_at(places, near, x) - middle
    # What is before the middle, but not within the ball: that is the socket behind it.
    skin = skin[(skin[:, :, 2] > 0).all(1) & (np.linalg.norm(skin, axis=2) > 0.8 * radius).all(1)]
    up = np.arctan2(skin[:, :, 1], skin[:, :, 2])
    low, high = up.min(1), up.max(1)
    seen_to, below, widest, ends = -LIDS_WITHIN, None, 0, (None, None)
    for i in low.argsort():
        gap = min(low[i], LIDS_WITHIN) - seen_to
        lowest = up[i].argmin()
        if low[i] > seen_to and seen_to < LIDS_WITHIN and gap > widest:
            widest, ends = gap, (below, skin[i, lowest] + middle)
        if high[i] > seen_to:
            seen_to, below = high[i], skin[i, 1 - lowest] + middle
    return np.full((2, 3), np.nan) if ends[0] is None else np.array(ends)


def lips_line(places, triangles, look):
    """The line where the lips meet, as 33 points from the mouth's right corner to its left: in each column the
    deepest valley of the profile."""
    line = []
    heights = np.linspace(*look.lips, 400)
    for x in np.linspace(-look.mouth, look.mouth, 33) * 0.985:
        out = _front(places, triangles, x, heights)
        # Where one sees in between them there is no skin, or none until far behind: a line from lip to lip
        # instead, with a notch in its middle.
        skin = out > out.max() - 0.02
        hole = np.where(~skin)[0]
        if len(hole):
            out[~skin] = np.interp(heights[~skin], heights[skin], out[skin])
            out[hole[len(hole) // 2]] -= 0.002
        above, below = np.maximum.accumulate(out[::-1])[::-1], np.maximum.accumulate(out)
        deepest = (np.minimum(below, above) - out).argmax()
        line.append((x, heights[deepest], out[deepest]))
    return np.array(line)


def _front(places, triangles, x, heights):
    """How far out the foremost skin is at each of the heights, in the plane at `x`; -inf where there is none."""
    skin = cut_at(places, triangles, x)
    out = np.full(len(heights), -np.inf)
    for a, b in skin[(skin[:, :, 2] > 0).all(1)]:
        if a[1] > b[1]:
            a, b = b, a
        at = (heights >= a[1]) & (heights <= b[1])
        t = (heights[at] - a[1]) / max(b[1] - a[1], 1e-12)
        out[at] = np.maximum(out[at], a[2] + (b[2] - a[2]) * t)
    return out


def nose_tip(places, triangles, look):
    """The place that is the tip of the nose: the foremost one near the middle."""
    on = np.unique(triangles)
    x, y, _ = places[on].T
    on = on[(y > look.nose[0]) & (y < look.nose[1]) & (abs(x) < 0.004)]
    return on[places[on][:, 2].argmax()]
