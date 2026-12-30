"""Our head is laid on Google's, roughly: each of our places goes to the nearest skin that faces as it does, and what
is between them bends as little as it can. The finer face (`face.py`) starts from there.
"""

from dataclasses import dataclass

import numpy as np
import scipy.sparse as sparse
import scipy.sparse.linalg as solvers
from scipy.spatial import cKDTree

from geometry import crosses, normals, points_on, sides, unit

# How stiff our skin is, less and less so.
STIFFNESS = (60, 30, 15, 8, 5)
ROUNDS_EACH = 6


@dataclass
class Skin:
    """Google's face as something to lie on: points all over it."""
    at: np.ndarray
    corners: np.ndarray  # the three places of Google's head each point is between
    shares: np.ndarray  # and how much it has of each
    out: np.ndarray  # which way the skin faces there
    lip: np.ndarray  # which lip it is of there: 1 the upper, -1 the lower, 0 neither

    def __post_init__(self):
        self.tree = cKDTree(self.at)

    def nearest(self, at, out, lip, within):
        """For each place at `at` that faces `out` the nearest point that faces much as it does and is not of the
        other lip, and whether there is one no further than `within`."""
        near = self.tree.query(at, k=40)[1]
        fits = ((self.out[near] * out[:, None]).sum(2) > 0.35) & (lip[:, None] * self.lip[near] >= 0)
        point = near[np.arange(len(at)), fits.argmax(1)]
        return point, fits.any(1) & (np.linalg.norm(self.at[point] - at, axis=1) < within)


def on_lines(at, seen, lines):
    """Our places on the edges of the lids and between the lips: their numbers, where on Google's face each belongs,
    as far along the same line, and how firmly it is held there."""
    *lids, lips = lines
    held = []
    for (ours, theirs), mm, firm, all_ in [(lid, 0.9, 3.0, True) for lid in lids] + [(lips, 1.4, 2.0, False)]:
        off, near = cKDTree(ours).query(at)
        which = np.where((off < mm) & (seen | all_))[0]
        held.append((which, theirs[near[which]], np.full(len(which), firm)))
    return [np.concatenate(part) for part in zip(*held)]


def read_lips(path):
    """Which of the body's places are of the upper lip and which of the lower, where the two lie on each other."""
    lips = {'upper': [], 'lower': []}
    for line in path.read_text().splitlines():
        if not line.startswith('#'):
            lip, *places = line.split()
            lips[lip] += map(int, places)
    return lips['upper'], lips['lower']


def _skin(fitted, lips):
    """Google's face with the lips told apart by what goes down with the jaw. `lips`: the line between them."""
    at, on, shares = points_on(fitted.at, fitted.face, 4)
    corners = fitted.face[on]
    jaw = fitted.moves[fitted.gnm.names.index('jaw_drop')][:, 1]
    down = (shares * jaw[corners]).sum(1) / jaw.min()
    wide = 26.2
    x = abs(at[:, 0])
    near = (x < wide) & (abs(at[:, 1] - np.interp(at[:, 0], lips[:, 0], lips[:, 1])) < 12) & (at[:, 2] > 108)
    # At each distance from the middle: how far does what goes down the most go? The lower lip goes half that at least.
    steps = np.linspace(0, wide, 25)
    most = np.interp(x, steps, [down[near & (abs(x - step) < 2.5)].max(initial=0) for step in steps])
    lip = np.where(near & (most > 0.1), np.where(down > 0.5 * most, -1, 1), 0)
    return Skin(at, corners, shares, unit(crosses(fitted.at, fitted.face))[on], lip)


def roughly(body, fitted, lips):
    """Where every place of our head comes to lie on Google's, and whether there was skin of its for it. `lips`: the
    places of our upper lip and of our lower, as `read_lips` has them."""
    places = np.unique(body.head)
    n = len(places)
    index = np.full(len(body), -1)
    index[places] = np.arange(n)
    triangles, at, seen = index[body.head], body.mm[places], fitted.seen[places]
    lip = np.zeros(n, int)
    for side, which in zip((1, -1), lips):
        lip[index[which]] = side
    skin = _skin(fitted, fitted.lines[-1][1])
    held, held_to, firm = on_lines(at, seen, fitted.lines)

    # How far each place goes from the middle of those it is joined to: that is what bending is.
    a, b = sides(triangles).T
    joined = sparse.coo_matrix((np.ones(2 * len(a)), (np.r_[a, b], np.r_[b, a])), shape=(n, n)).tocsr()
    apart = sparse.eye(n) - sparse.diags(1 / np.asarray(joined.sum(1)).ravel()) @ joined
    lines = sparse.coo_matrix((firm ** 2 * 4, (held, held)), shape=(n, n)).tocsr()
    goes = np.zeros_like(at)
    for stiff in np.repeat(STIFFNESS, ROUNDS_EACH):
        now = at + goes
        point, found = skin.nearest(now, normals(now, triangles), lip, 12)
        found &= seen & (at[:, 1] > 590)
        pulls = np.where(found, 1.0, 0.0)
        matrix = stiff * (apart.T @ apart) + sparse.diags(pulls) + lines + 1e-6 * sparse.eye(n)
        pulled = pulls[:, None] * (skin.at[point] - at)
        np.add.at(pulled, held, (firm ** 2 * 4)[:, None] * (held_to - at[held]))
        goes = solvers.splu(matrix.tocsc()).solve(pulled)
    off = np.linalg.norm(skin.at[point] - now, axis=1)
    known = found & (off < 4)
    print(f'lay roughly: {known.sum()} of our {n} places are on its skin, {off[found].mean():.2f} mm off')
    laid, on_skin = body.mm.copy(), np.zeros(len(body), bool)
    laid[places], on_skin[places] = at + goes, known
    return laid, on_skin
