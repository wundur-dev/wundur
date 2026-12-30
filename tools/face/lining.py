"""The lining of our mouth: the skin behind the lips. It gets room for the teeth and the gums, and goes with the jaw."""

import numpy as np
import scipy.sparse as sparse
from scipy.spatial import cKDTree

from geometry import MIRROR, distances, normals, sides, smooth
from mouth import TONGUE, goes, jaw_motion

# How far behind the gums it stays.
CLEAR = 1.3


class Lining:
    """`places`: the numbers of its places. By the numbers of all the body's: `within`, whether a place is of it;
    `depth`, how far it is from the lips' edge, over the lining; and `room`, how far it goes out for the teeth and the
    gums."""

    def __init__(self, body, mouth):
        self.body = body
        self.places = _places(body)
        self.within = np.zeros(len(body), bool)
        self.within[self.places] = True
        # Its triangles, with those that join it to the lips.
        self.triangles = body.skin[self.within[body.skin].any(1)]
        edge = np.unique(self.triangles)
        self.depth = distances(body.mm, self.triangles, edge[~self.within[edge]], nearest=True)
        self.room = self._even(self._needs(mouth.at[mouth.what != TONGUE]))
        far = np.linalg.norm(self.room, axis=1)
        print(f'lining: {len(self.places)} places; {(far > 0.1).sum()} go out for the gums, up to {far.max():.1f} mm')

    def _needs(self, gums):
        """How far each place has to go out so that no gum or tooth comes through it."""
        needs = np.zeros((len(self.body), 3))
        out = -normals(self.body.mm, self.body.skin)
        for place in self.places:
            at = self.body.mm[place]
            # At the cheeks to the side rather than up or down.
            way = out[place] * [1, 0.35 if abs(at[0]) > 20 else 1, 1]
            way /= np.linalg.norm(way)
            to = gums - at
            off = to @ way
            before = off[np.linalg.norm(to - off[:, None] * way, axis=1) < 4.5]
            if before.max(initial=-np.inf) > -CLEAR:
                # The lips' edge stays where it is.
                needs[place] = way * (before.max() + CLEAR) * np.clip(self.depth[place] / 6, 0, 1)
        return needs

    def _even(self, needs):
        """The same without steps: what is beside a place that goes out goes with it. Never less than is needed, and the
        same on both sides."""
        a, b = sides(self.triangles).T
        n = len(needs)
        joined = sparse.coo_matrix((np.ones(2 * len(a)), (np.r_[a, b], np.r_[b, a])), shape=(n, n)).tocsr()
        count = np.asarray(joined.sum(1)).ravel().clip(1)
        least = np.linalg.norm(needs, axis=1)[:, None]
        room = needs
        for _ in range(12):
            mean = (joined @ room) / count[:, None]
            mean[~self.within] = 0
            far = np.linalg.norm(mean, axis=1)[:, None]
            way = np.where(least > 1e-6, needs / least.clip(1e-6), mean / far.clip(1e-6))
            room = np.where(self.within[:, None], way * np.maximum(far * 0.92, least), 0)
        at = self.body.mm[self.places]
        other = cKDTree(at).query(at * MIRROR)[1]
        room[self.places] = (room[self.places] + room[self.places][other] * MIRROR) / 2
        return room

    def go_with(self, face, moves):
        """Its part in every movement of the face, put into `moves` in place."""
        here, depth = face.index[self.places], self.depth[self.places]
        at = self.body.mm[self.places]
        # Deep in, its lower half goes with the jaw as the lower teeth do and its upper half stays; what is between
        # them, and out to the lips, goes between.
        low, high = (at[:, 1] < 656) & (depth > 7), (at[:, 1] > 664) & (depth > 7)
        at = at + self.room[self.places]
        moves[:, here] = 0
        for name, move in zip(face.fitted.gnm.names, moves):
            if name.startswith('jaw_'):
                move[here[low]] = goes(at[low], jaw_motion(face.fitted, face.fitted.at, name))
        known = np.ones(len(face.at), bool)
        known[here[~(low | high)]] = False
        face.fill(moves, known)

        # Where it is close behind the skin it goes with that, or it would come out through it.
        skin = np.where(face.spots.known & (face.at[:, 2] > 50))[0]
        now, filled = face.at.copy(), moves.copy()
        now[here] = at
        for i, deep in zip(here, np.clip((depth - 1.5) / 5, 0, 1)):
            # The skin of the same lip.
            before = skin[face.lip[skin] * face.lip[i] >= 0]
            off = np.linalg.norm(now[before] - now[i], axis=1)
            nearest = off.min()
            close = smooth(12, 5, nearest)
            if close > 0:
                near = np.exp(-((off - nearest) / 3.5) ** 2) * (off <= nearest + 9)
                as_skin = np.einsum('s,ksd->kd', near / near.sum(), filled[:, before])
                moves[:, i] = filled[:, i] * (1 - close * deep) + as_skin * close * deep


def _places(body):
    """The places of the lining: all that has its corners on that part of the skin's picture."""
    corners = np.unique(body.skin_corners)
    u, v = body.uv[corners].T
    x, y, _ = body.mm[body.place_of[corners]].T
    on = (u > 0.753) & (u < 0.929) & (v > 0.859) & (v < 0.993) & (y > 600) & (abs(x) < 60)
    return np.unique(body.place_of[corners[on]])
