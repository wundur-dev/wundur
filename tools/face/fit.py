"""Google's head is made as like ours as it can be: the ways in which heads differ are mixed, and it is sized,
turned and moved, until its lids, its lips and its skin lie on ours.

Metres in here, as in its files; what comes out is in millimetres.
"""

from dataclasses import dataclass

import numpy as np
from scipy.spatial import cKDTree

from features import GOOGLES, OURS, Features, lid_edges
from geometry import MIRROR, crosses, evenly, normals, points_on, unit
from gnm import mirrored

ROUNDS = 40
# None of the ways heads differ goes further than this (standard deviations).
MOST = 3.5
# How much a place on a line counts beside one of the skin, and how many such places the tip of the nose is.
LINES, NOSE = 2.0, 20
# What our head is looked at from, to tell what of it can be seen, and how large a pixel is.
VIEWS = ((0, 0, 1), (0.6, 0, 1), (-0.6, 0, 1), (0, 0.5, 1), (0, -0.5, 1), (1, 0, 0.2), (-1, 0, 0.2),
         (0.5, -0.6, 0.8), (-0.5, -0.6, 0.8))
PIXEL = 0.0006


@dataclass
class Fitted:
    """Google's head once it has our head's shape, in millimetres and where ours is."""
    gnm: object
    at: np.ndarray
    out: np.ndarray  # which way its skin faces at each place
    scale: float
    turn: np.ndarray
    # Which places of our body can be seen from outside the head.
    seen: np.ndarray
    # Our two eyeballs, the left first: middle and radius.
    eyes: list
    # The edges of the lids (the left eye's lower and upper, then the right's) and the line between the lips: 600
    # points along each on our head, and as many on this one.
    lines: list

    def __post_init__(self):
        self.moves = self.movements(self.gnm.moves)
        # The triangles of its face, from the neck up, but not what is within the mouth and the eyes.
        skin = self.gnm.skin
        self.face = skin[self.gnm.parts['skin_exterior'][skin].all(1) & (self.at[skin].mean(1)[:, 1] > 580)]

    def movements(self, moves):
        """Movements of its places as Google has them (n, places, 3), as they are on this head."""
        return self.scale * np.einsum('kvd,ed->kve', moves, self.turn) * 1e3

    def even(self, name):
        """One of the named movements, made the same on both sides of the face."""
        one, other = (self.moves[self.gnm.names.index(n)] for n in (name, mirrored(name)))
        return (one + other[self.gnm.mirror] * MIRROR) / 2


def seen_from_outside(body):
    """Which places can be seen: not the inside of the mouth, the nostrils and the sockets. From each side the head
    is drawn as how near it is, pixel by pixel, and what lies more than 1.5 mm behind that is hidden."""
    skin, _, _ = points_on(body.metres, body.head, 5)
    places = np.unique(body.head)
    seen = np.zeros(len(body), bool)
    for view in VIEWS:
        view = unit(np.array(view, float))
        right = unit(np.cross([0, 1, 0], view))
        up = np.cross(view, right)
        corner = np.array([(skin @ right).min(), (skin @ up).min()]) - PIXEL

        def pixel(p):
            """Which one each of those points is on."""
            return ((p @ right - corner[0]) / PIXEL).astype(int), ((p @ up - corner[1]) / PIXEL).astype(int)

        a, b = pixel(skin)
        near = np.full((a.max() + 2, b.max() + 2), -9.0)
        np.maximum.at(near, (a, b), skin @ view)
        a, b = pixel(body.metres[places])
        a, b = a.clip(0, near.shape[0] - 1), b.clip(0, near.shape[1] - 1)
        seen[places] |= body.metres[places] @ view > near[a, b] - 0.0015
    return seen


def fit(body, gnm):
    """Google's head made as like ours as it can be."""
    parts = gnm.parts
    seen = seen_from_outside(body)
    on_eyes = np.unique(body.eyes)
    left = body.metres[on_eyes][:, 0] > 0
    ours = Features(body.metres, body.head, [on_eyes[left], on_eyes[~left]], OURS)
    whites = [np.where(parts[eye] & parts['scleras'])[0] for eye in ('left_eye', 'right_eye')]
    theirs = Features(gnm.at, gnm.skin, whites, GOOGLES)

    # Its places on the lids' edges and between the lips, and where each belongs on ours: as far along the same line.
    outside = parts['skin_exterior']
    skin = np.unique(gnm.skin[outside[gnm.skin].all(1)])
    held, held_to = [], []
    for its, to in zip([*theirs.lids, theirs.lips], [*ours.lids, ours.lips]):
        off, at = cKDTree(evenly(its, 400)).query(gnm.at[skin])
        near = off < 0.0012
        held.append(skin[near])
        held_to.append(evenly(to, 400)[at[near]])
    held = np.r_[*held, [theirs.nose] * NOSE]
    held_to = np.r_[*held_to, body.metres[[ours.nose] * NOSE]]

    # Our skin, for its skin to lie on: the face and the front of the neck, not the ears.
    face = body.head[seen[body.head].all(1) & (body.metres[body.head].mean(1)[:, 1] > 0.585)]
    points, on, _ = points_on(body.metres, face, 3)
    out = unit(crosses(body.metres, face))[on]
    tree = cKDTree(points)
    laid = np.where(outside & (gnm.at[:, 1] > 0.172) & (gnm.at[:, 2] > -0.02) & ~parts['ears'])[0]

    shape, scale, turn = np.zeros(len(gnm.heads)), 1.0, np.eye(3)
    shift = (ours.eyes[0][0] - theirs.eyes[0][0]) * [0, 1, 1]

    def placed(shaped):
        """Its places as it is sized and stands now."""
        return scale * shaped @ turn.T + shift

    for step in range(ROUNDS):
        shaped = gnm.at + np.tensordot(shape, gnm.heads, 1)
        at = placed(shaped)
        # Each of its places to the nearest of our skin that faces as it does, if that is near: less and less far.
        far, nearest = tree.query(at[laid])
        good = (far < max(0.02 * 0.9 ** step, 0.004)) & ((normals(at, gnm.skin)[laid] * out[nearest]).sum(1) > 0.6)
        v, to, n = laid[good], points[nearest[good]], out[nearest[good]]
        # First how large it is and how it stands. The skin may slide along ours; what is on a line may not, and
        # counts three times.
        onto = at[v] + n * ((to - at[v]) * n).sum(1, keepdims=True)
        scale, turn, shift = _stands(np.r_[shaped[v], np.repeat(shaped[held], 3, 0)],
                                     np.r_[onto, np.repeat(held_to, 3, 0)])
        at = placed(shaped)
        # Then its shape, by how far each way heads differ would take each place out of our skin, and those on a
        # line anywhere. It stays as near to the average head as it can.
        off, off_lines = ((to - at[v]) * n).sum(1), held_to - at[held]
        goes = (scale * np.einsum('kvd,ed->kve', gnm.heads[:, v], turn) * n).sum(2).T
        goes_lines = scale * np.einsum('kvd,ed->kve', gnm.heads[:, held], turn)
        goes_lines = goes_lines.transpose(1, 2, 0).reshape(-1, len(shape))
        average = (0.0006 * np.sqrt(len(v) / 2000)) ** 2 * len(v) * 0.02
        a = goes.T @ goes + LINES ** 2 * goes_lines.T @ goes_lines + average * np.eye(len(shape))
        b = goes.T @ off + LINES ** 2 * goes_lines.T @ off_lines.reshape(-1) - average * shape
        shape = np.clip(shape + np.linalg.solve(a, b), -MOST, MOST)
    print(f'fit: {len(v)} places of Google\'s skin are {np.sqrt((off ** 2).mean()) * 1e3:.2f} mm off ours, its lids '
          f'and lips {np.linalg.norm(off_lines, axis=1).mean() * 1e3:.2f} mm; it is {scale:.3f} times as large')

    at = placed(gnm.at + np.tensordot(shape, gnm.heads, 1))
    # The lines on it: the lids' by its shape as it is now, round its eyeballs, which went along; the lips' as they
    # were found on it before, with the skin there.
    lids = []
    for eye, (middle, radius) in zip(('left_eye', 'right_eye'), theirs.eyes):
        middle = placed(middle + np.tensordot(shape, gnm.heads[:, parts[eye]].mean(1), 1))
        lids += lid_edges(at, gnm.skin, (middle, radius * scale))
    skin = np.unique(gnm.skin)
    near = skin[cKDTree(gnm.at[skin]).query(theirs.lips)[1]]
    lips = at[near] + (theirs.lips - gnm.at[near]) * scale
    lines = [(evenly(a, 600) * 1e3, evenly(b, 600) * 1e3) for a, b in zip([*ours.lids, ours.lips], [*lids, lips])]
    eyes = [(middle * 1e3, radius * 1e3) for middle, radius in ours.eyes]
    return Fitted(gnm, at * 1e3, normals(at, gnm.skin), scale, turn, seen, eyes, lines)


def _stands(points, onto):
    """The size, the turn and the shift that bring `points` nearest to `onto`, one to one."""
    a, b = points.mean(0), onto.mean(0)
    u, s, v = np.linalg.svd((onto - b).T @ (points - a))
    # A turn, and never a mirrored head.
    d = np.diag([1, 1, np.sign(np.linalg.det(u @ v))])
    turn = u @ d @ v
    scale = np.trace(np.diag(s) @ d) / ((points - a) ** 2).sum()
    return scale, turn, b - scale * turn @ a
