"""Our finer face laid on Google's, closely, so that each place of ours knows where on Google's it is: what moves
the skin there moves it.
"""

from dataclasses import dataclass

import numpy as np
import scipy.sparse as sparse
import scipy.sparse.linalg as solvers
from scipy.spatial import cKDTree

from body import LOWER_LIP, UPPER_LIP
from geometry import MIRROR, distances, normals, points_on, unit
from lay import Skin, on_lines

# How stiff our skin is as it is laid, less and less so.
STIFFNESS = (8, 6, 5, 5)
# How firmly a place is held where it is along Google's skin, beside how firmly on it: it may slide there.
ALONG = 0.03


@dataclass
class Spots:
    """Where on Google's face each place of ours is."""
    on: np.ndarray  # the three places of Google's head it is between
    shares: np.ndarray  # and how much it has of each
    off: np.ndarray  # how far off that skin it lies
    known: np.ndarray  # whether that is where it belongs; False where Google's face has nothing for it


class Face:
    """All of our head, with the finer face on it. Its places are those of the body and the further ones of `finer`
    that are on the head; everything here goes by their order in `numbers`."""

    def __init__(self, body, finer, fitted, rough):
        """`rough`: where the rough laying put the body's places."""
        triangles = finer.head(body)
        self.fitted = fitted
        self.numbers = np.unique(triangles)
        self.index = np.full(len(body) + len(finer.on), -1)
        self.index[self.numbers] = np.arange(len(self.numbers))
        self.triangles = self.index[triangles]
        self.at = finer.spread(body.mm)[self.numbers]
        self.seen = np.r_[fitted.seen, fitted.seen[finer.on].all(1)][self.numbers]
        self.out = normals(self.at, self.triangles)
        # The same place on the other side of the face.
        self.other = cKDTree(self.at).query(self.at * MIRROR)[1]
        # Which lip a place is of (1 the upper, -1 the lower, 0 neither) goes by the way over the skin to the middle
        # of either's edge: the two meet only round the corners of the mouth.
        middles = self.index[[UPPER_LIP, LOWER_LIP]]
        self.to_upper, self.to_lower = distances(self.at, self.triangles, middles, least=1e-6)
        nearer = (self.to_lower - self.to_upper) / (self.to_upper + self.to_lower)
        near = np.minimum(self.to_upper, self.to_lower) < 34
        self.lip = np.where(near & (abs(nearer) > 0.02), np.sign(nearer), 0).astype(int)
        self.bending, self.area = _bending(self.at, self.triangles)
        self.skin = _skin(fitted)
        self.lies = self._lay(finer.spread(rough)[self.numbers])
        self.spots = self.find(self.lies)
        off = self.spots.off[self.spots.known]
        print(f'lay the finer face: {self.spots.known.sum()} of its {len(self.at)} places are on Google\'s, '
              f'{off.mean():.2f} mm off, 95 in 100 less than {np.percentile(off, 95):.2f}')

    def _lay(self, start):
        """Where each place comes to lie on Google's head: on the nearest skin that fits, the edges of the lids and
        the lips on its own, and all of it bent as little as can be. `start`: where each is at first."""
        n = len(self.at)
        # Each pulls as much as it has skin round it: a finer piece no more than a coarse one.
        pulls = np.where(self.seen & (self.at[:, 1] > 590), 1.0, 0.0) * self.area.clip(0.2, 6)
        held, held_to, firm = on_lines(self.at, self.seen, self.fitted.lines)
        lines = sparse.coo_matrix((firm ** 2 * 2, (held, held)), shape=(n, n)).tocsr()
        goes = start - self.at
        for stiff in STIFFNESS:
            now = self.at + goes
            point, found = self.skin.nearest(now, normals(now, self.triangles), self.lip, 10)
            pull, out, to = np.where(found, pulls, 0), self.skin.out[point], self.skin.at[point] - self.at
            # Three unknowns to a place, x of all of them first: they go together, as the skin is slanted.
            rows = [[sparse.diags(pull * out[:, i] * out[:, j] * (1 - ALONG)) for j in range(3)] for i in range(3)]
            for i in range(3):
                rows[i][i] = (rows[i][i] + sparse.diags(pull * ALONG) + stiff ** 4 * self.bending + lines
                              + 1e-7 * sparse.eye(n))
            pulled = pull[:, None] * ((to * out).sum(1, keepdims=True) * out * (1 - ALONG) + to * ALONG)
            np.add.at(pulled, held, (firm ** 2 * 2)[:, None] * (held_to - self.at[held]))
            goes = solvers.spsolve(sparse.bmat(rows).tocsc(), pulled.T.reshape(-1)).reshape(3, n).T
        return self.at + goes

    def find(self, lies):
        """Where on Google's face each place is, when they lie at `lies`: on the nearest triangle that faces much as
        ours does and is not of the other lip."""
        n = len(lies)
        out = normals(lies, self.triangles)
        # Between the corners of the mouth a lip is on a lip, not on the skin beside it.
        on_lip = (self.lip != 0) & (abs(lies[:, 0]) < 21) & (abs(lies[:, 1] - 660) < 7)
        spots = Spots(np.zeros((n, 3), int), np.zeros((n, 3)), np.full(n, 1e9), None)
        for point in self.skin.tree.query(lies, k=24)[1].T:
            corners = self.skin.corners[point]
            a, b, c = (self.fitted.at[corners[:, k]] for k in range(3))
            across = np.cross(b - a, c - a)
            shares = np.stack([(np.cross(p - lies, q - lies) * across).sum(1) for p, q in ((b, c), (c, a), (a, b))], 1)
            shares = np.clip(shares / ((across * across).sum(1) + 1e-18)[:, None], 0, None)
            shares /= shares.sum(1, keepdims=True)
            off = np.linalg.norm(np.einsum('nc,ncd->nd', shares, self.fitted.at[corners]) - lies, axis=1)
            lip = self.skin.lip[point]
            wrong = ((self.skin.out[point] * out).sum(1) < 0.3) | (self.lip * lip < 0) | (on_lip & (lip == 0))
            better = ~wrong & (off < spots.off)
            spots.on[better], spots.shares[better], spots.off[better] = corners[better], shares[better], off[better]
        x, y, z = self.at.T
        # The side of a lip that looks into the mouth goes as the lip's edge does, not as what it lies near.
        within = (self.lip != 0) & (self.out[:, 2] < 0.15) & (abs(y - 660.7) < 14) & (abs(x) < 24) & (z > 120)
        spots.known = self.seen & (spots.off < 3) & (y > 595) & ~within
        return spots

    def carry(self, moves, spots=None):
        """Movements of Google's places (n, places, 3) as they move ours. What has nothing of Google's face to go by
        goes between what is round it."""
        spots = spots or self.spots
        on_ours = np.einsum('nc,kncd->knd', spots.shares, moves[:, spots.on])
        x, y, z = self.at.T
        # The neck stays, and so do the sockets behind the eyeballs and what is deep in the mouth.
        still = (y < 598) | (~spots.known & (z < 100) & (abs(x) < 50) & (y > 620) & (y < 700))
        for middle, radius in self.fitted.eyes:
            to = self.at - middle
            still |= (np.linalg.norm(to, axis=1) < 1.7 * radius) & (to[:, 2] < 0.62 * radius) & ~spots.known
        on_ours = np.where((spots.known & ~still)[None, :, None], on_ours, 0.0)
        self.fill(on_ours, spots.known | still)
        return on_ours

    def fill(self, moves, known):
        """Works out, in place, how the places go that are not `known`, so that the skin bends the least."""
        matrix = (self.bending + 1e-9 * sparse.eye(len(self.at))).tocsr()
        solve = solvers.splu(matrix[~known][:, ~known].tocsc()).solve
        between = matrix[~known][:, known]
        for move in moves:
            move[~known] = solve(-between @ move[known])

    def ease(self, moves, by=1.6):
        """Movements made a little evener: what is smaller than `by` mm goes, folds stay."""
        x, y, z = self.at.T
        # More of it under the eyes, where a raised cheek would be a ledge.
        under = np.exp(-((abs(x) - 37) / 13) ** 2 - ((y - 708) / 8) ** 2) * (z > 95)
        keeps = np.where(self.spots.known, 1.0, 0.05) * self.area / (by * (1 + 1.1 * under)) ** 4
        solve = solvers.splu((sparse.diags(keeps) + self.bending).tocsc()).solve
        eased = np.stack([solve(keeps[:, None] * move) for move in moves])
        # What didn't move at all still doesn't.
        eased[np.abs(moves).max(2) < 1e-6] = 0
        return eased


def _skin(fitted):
    """Google's face, with the lips as Google has marked them."""
    parts = fitted.gnm.parts
    at, on, shares = points_on(fitted.at, fitted.face, 5)
    corners = fitted.face[on]
    out = unit(np.einsum('sc,scd->sd', shares, fitted.out[corners]))
    upper, lower = parts['upper_lip_region'], parts['lower_lip_region']
    lip = np.where(upper & ~lower, 1, 0) - np.where(lower & ~upper, 1, 0)
    # More than two fifths of a point is enough.
    lip = np.round((lip[corners] * shares).sum(1) * 1.2).astype(int).clip(-1, 1)
    return Skin(at, corners, shares, out, lip)


def _bending(at, triangles):
    """How much a mesh bends as its places move: a matrix with which movement times matrix times movement is that; and
    how much skin each place has round it (mm²)."""
    rows, columns, weights = [], [], []
    area = np.zeros(len(at))
    for k in range(3):
        a, b, c = (triangles[:, (k + i) % 3] for i in range(3))
        u, v = at[b] - at[a], at[c] - at[a]
        twice = np.linalg.norm(np.cross(u, v), axis=1).clip(1e-3)
        # By the angle across from each side, as is usual, but never against it: slivers would else push.
        weight = np.maximum(((u * v).sum(1) / twice * 0.5).clip(-1, 4), 0.02)
        rows += [b, c]
        columns += [c, b]
        weights += [weight, weight]
        np.add.at(area, a, twice / 6)
    joined = sparse.coo_matrix((np.concatenate(weights), (np.concatenate(rows), np.concatenate(columns))),
                               shape=(len(at),) * 2).tocsr()
    apart = sparse.diags(np.asarray(joined.sum(1)).ravel()) - joined
    area = area.clip(0.05)
    return (apart.T @ sparse.diags(1 / area) @ apart).tocsr(), area
