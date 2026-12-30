"""A smile, a grin and a laugh as people really do them: whole faces out of Google's sampler, the mean of all those that
smile as they should, on our face. The muscle that pulls the corners of the mouth does not make a smile by itself.

The eyes and the brows are left to their own shapes and the chin stays where it is, so that these can be put together
with any others; lips that are together stay so; and what the jaw does is taken out, for `jaw_drop` to do.
"""

import numpy as np

from geometry import MIRROR, smooth

# So many faces of each of these kinds are looked at, by the seed of their random numbers.
SAMPLED = 24000
SEEDS = {'happy': 11, 'smile_wide': 12}
# Which of them are taken, by how far things go (mm, more than and less than): the corners of the mouth up and out, the
# middle of the upper lip up, that of the lower one down, and the two apart.
TAKEN = {
    'smile': dict(up=(7, 20), out=(5, 20), apart=(-1, 2.2)),
    'grin': dict(up=(6.5, 9.5), out=(5, 20), upper=(3.4, 4.7), lower=(-1, 4.5), apart=(4.5, 8.5)),
}
# The marks those are told by: the corners of the mouth, right and left, and the lips' inner edges in the middle.
RIGHT, LEFT, UPPER, LOWER = 48, 54, 62, 66


def sampled(gnm):
    """The mean face of each kind in `TAKEN`: how much it has of each of the sampler's movements."""
    faces = np.concatenate([gnm.faces(kind, np.random.default_rng(seed).normal(size=(SAMPLED, 64)))
                            for kind, seed in SEEDS.items()])

    def goes(mark):
        """How far one of the marks goes in each of the faces (mm)."""
        places, shares = gnm.marks[mark]
        return np.einsum('w,nwd->nd', shares, gnm.moved(faces, places)) * 1e3

    right, left, upper, lower = (goes(mark) for mark in (RIGHT, LEFT, UPPER, LOWER))
    far = dict(up=(left[:, 1] + right[:, 1]) / 2, out=(left[:, 0] - right[:, 0]) / 2, upper=upper[:, 1],
               lower=-lower[:, 1], apart=upper[:, 1] - lower[:, 1])
    means = {}
    for name, limits in TAKEN.items():
        taken = np.all([(far[what] > low) & (far[what] < high) for what, (low, high) in limits.items()], axis=0)
        print(f'smiles: a {name} is the mean of {taken.sum()} faces')
        means[name] = faces[taken].mean(0)
    return means


def on_our_face(face, means):
    """The smile, its two sides apart, the grin and the laugh: how far each place goes, by name."""
    lips = Lips(face)
    smile, grin = (_chin_still(face, _on_ours(face, means[name]) * _below_the_eyes(face)[:, None])
                   for name in ('smile', 'grin'))
    smile = lips.together(smile)
    grin = lips.corners_shut(grin, 0.8)
    # A laugh has the upper lip of the grin over the lower one of the smile, for a jaw that drops.
    lower = 0.5 + 0.5 * np.clip((face.to_upper - face.to_lower) / 9, -1, 1)[:, None]
    laugh = grin * (1 - lower) + smile * lower
    left = smooth(-9, 9, face.at[:, 0])[:, None]
    return {'grin': grin, 'laugh': laugh, 'smile_l': smile * left, 'smile_r': smile * (1 - left)}


def _on_ours(face, mean):
    """A face of the sampler's on ours, without what the jaw does in it, and the same on both sides."""
    gnm = face.fitted.gnm

    def even(moves):
        """The same on both sides."""
        return (moves + moves[..., gnm.mirror, :] * MIRROR) / 2

    moves = even(gnm.moved(mean[None])[0])
    jaw = even(gnm.moves[[gnm.names.index(name) for name in ('jaw_drop', 'jaw_thrust')]])
    teeth = gnm.parts['lower_teeth_and_gums'] & gnm.parts['teeth']
    share = np.linalg.lstsq(np.stack([one[teeth].ravel() for one in jaw], 1), moves[teeth].ravel(), rcond=None)[0]
    moves = moves - sum(much * one for much, one in zip(share.clip(0), jaw))
    ours = face.carry(face.fitted.movements(moves[None]))
    return face.ease((ours + ours[:, face.other] * MIRROR) / 2)[0]


def _below_the_eyes(face):
    """How much of a smile each place takes: all of it at the mouth, the cheeks and the nose, none at the lids and over
    them."""
    x, y, _ = face.at.T
    from_eye = np.hypot((abs(x) - 31.5) / 27, (y - 728.5) / 19)
    return smooth(0.8, 1.75, from_eye) * np.where(y > 716, 1 - smooth(716, 738, y), 1.0)


def _chin_still(face, moves):
    """The skin under the lower lip stretches; the point of the chin and what is under it do not go up, nor forward or
    back."""
    x, y, _ = face.at.T
    # From a twelfth at the point of the chin to all of it further off: to the sides only, for what is under it.
    keeps = 0.08 + 0.92 * smooth(0.4, 1.5, np.hypot(x / 24, np.maximum(y - 626, 0) / 20))
    moves = moves.copy()
    up = moves[:, 1] > 0
    moves[up, 1] *= keeps[up]
    moves[:, 2] *= keeps
    return moves


class Lips:
    """Where the lips meet at rest, to keep them as near to each other in a smile."""

    def __init__(self, face):
        self.x, self.y, self.z = face.at.T
        self.columns, self.edges = self._edges(face)
        # How much a place near that line goes to bring them together: up for one of the lower lip, down for the upper.
        off, nearest = abs(self.y - 660.4), np.minimum(face.to_upper, face.to_lower)
        near = (1 - smooth(1.5, 10, off)) * (1 - smooth(19, 25, abs(self.x)))
        near *= (nearest < 34) * (abs(self.x) < 30) * (self.z > 105)
        self.towards = np.clip((face.to_upper - face.to_lower) / 4, -1, 1) * near

    def _edges(self, face):
        """In each column across the mouth the lowest spot of the upper lip and the highest of the lower one: between
        which two places it is, and how far from the first to the second."""
        around = face.at[face.triangles]
        lips = face.triangles[(face.lip[face.triangles] != 0).any(1) & (around[:, :, 2] > 118).all(1)
                              & (abs(around[:, :, 0]) < 29).all(1)]
        of = np.sign(face.lip[lips].sum(1))
        columns, edges = [], []
        # A little off the middle, where many places are.
        for x in np.linspace(-23, 23, 47) + 0.013:
            both = []
            for side in (1, -1):
                a, b = (lips[of == side][:, order].ravel() for order in ([0, 1, 2], [1, 2, 0]))
                cut = (face.at[a, 0] - x) * (face.at[b, 0] - x) < 0
                a, b = a[cut], b[cut]
                t = (x - face.at[a, 0]) / (face.at[b, 0] - face.at[a, 0])
                spots = face.at[a] + (face.at[b] - face.at[a]) * t[:, None]
                heights = np.where(spots[:, 2] > 118, side * spots[:, 1], np.inf)
                if np.isfinite(heights).any():
                    i = heights.argmin()
                    both.append((a[i], b[i], t[i]))
            if len(both) == 2:
                columns.append(x)
                edges.append(both)
        return np.array(columns), edges

    def apart(self, moves):
        """How much further apart than at rest they are in each column."""
        def goes(a, b, t):
            """How far a spot between two places goes."""
            return moves[a] * (1 - t) + moves[b] * t
        return np.array([(goes(*upper) - goes(*lower))[1] for upper, lower in self.edges])

    def together(self, moves, press=0.35):
        """The lips stay together, a little pressed."""
        moves = moves.copy()
        before = self.apart(moves)
        for _ in range(8):
            missing = np.convolve(np.pad(self.apart(moves) + press, 2, 'edge'), [0.1, 0.2, 0.4, 0.2, 0.1], 'valid')
            moves[:, 1] += self.towards * np.interp(self.x, self.columns, missing) * 0.5
        moves = self.corners_shut(moves, 1.0)
        print(f'smiles: the lips of the smile were up to {before.max():.1f} mm apart, now '
              f'{max(self.apart(moves).max(), 0):.1f}')
        return moves

    def corners_shut(self, moves, much):
        """The little pit at each corner of the mouth, which turns to the front as that is drawn back, stays shut."""
        moves = moves.copy()
        up = self.y - 660.95
        near = np.exp(-(((abs(self.x) - 25.6) / 3.4) ** 2 + (up / 3.2) ** 2)) * (self.z > 132)
        moves[:, 1] -= much * np.tanh(up / 0.35) * near
        return moves
