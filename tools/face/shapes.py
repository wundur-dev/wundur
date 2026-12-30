"""Google's 68 named movements as they move our face, and what we change in them for our people."""

import numpy as np
from scipy.interpolate import LinearNDInterpolator
from scipy.spatial import cKDTree

from body import LOWER_LIP, UPPER_LIP
from geometry import MIRROR, distances, facing, smooth, unit
from gnm import mirrored

# How high the middle of our brows is so far from the middle of the face, and that of Google's on the fitted head; and
# how far a brow reaches up and down from there.
FROM_MIDDLE = (0, 11, 26, 36, 46, 56, 61)
OUR_BROWS, OUR_HALF = (737, 738, 739.5, 739.5, 739, 736, 732.5), 4
ITS_BROWS, ITS_HALF = (747, 747, 750, 751, 748, 741, 737.5), 6
# Not packed: this muscle alone bends a mouth to a hook. A whole smile takes its place (`smiles.py`).
LEFT_OUT = ('lip_corner_puller_l', 'lip_corner_puller_r')
# What `face.rs` has the brows go down with (`browDownLeft`), beside the muscle that lowers them.
WITH_LOWERED = {'inner_brow_raiser': -0.45, 'outer_brow_raiser': 0.35}
# These go along the side of the face, neither in nor out.
ALONG_THE_SIDE = ('cheek_raiser_l', 'cheek_raiser_r', 'dimpler_l', 'dimpler_r')


def named(face):
    """All of them: how far each place of our face goes, (68, places, 3)."""
    names = face.fitted.gnm.names
    moves = even(face, names)
    # What raises the brows goes by where ours are.
    raisers = [name for name in names if 'brow_raiser' in name]
    moves[[names.index(name) for name in raisers]] = even(face, raisers, face.find(_by_the_brows(face)))
    return face.ease(moves)


def even(face, names, spots=None):
    """Some of the movements, each made the same on both sides of the face."""
    known = face.fitted.gnm.names
    moves = face.carry(face.fitted.moves[[known.index(name) for name in names]], spots)
    others = moves[[names.index(mirrored(name)) for name in names]]
    return (moves + others[:, face.other] * MIRROR) / 2


def _by_the_brows(face):
    """Where our places lie on Google's head, but brow on brow: ours are lower over the eyes than its, and what raises
    its brows has to raise ours where they are. From the lids to the brows and from there up the forehead each place is
    as far on the way as it was."""
    x, y, z = abs(face.at[:, 0]), face.at[:, 1], face.at[:, 2]

    def heights(brows, half, lids, forehead, least):
        """At each place's distance from the middle: above the lids, the brow's lower and upper edge, the forehead,
        and where nothing is moved any more. `least`: what is left between the lids and the brow."""
        brow = np.interp(x, FROM_MIDDLE, brows)
        return np.stack([np.minimum(lids, brow - half - least), brow - half, brow + half, np.full(len(x), forehead),
                         np.full(len(x), 800.0)], 1)

    ours, its = heights(OUR_BROWS, OUR_HALF, 731.0, 768.0, 1.5), heights(ITS_BROWS, ITS_HALF, 733.0, 772.0, 3)
    on = face.spots.known & (z > 70) & (y > ours[:, 0]) & (y < 800) & (x < 70)
    lies = face.lies.copy()
    lies[on, 1] += [np.interp(height, a, b) - height for height, a, b in zip(y[on], ours[on], its[on])]
    # Back onto the skin at that height.
    for _ in range(3):
        height = lies[on, 1]
        lies[on] = face.skin.at[face.skin.tree.query(lies[on])[1]]
        lies[on, 1] = height
    return lies


def keep_the_outline(face, moves):
    """The side of the face is its outline from the front: what raises a cheek or makes a dimple slides along it. Puts
    that into those of the named movements, in place."""
    x, y, z = abs(face.at[:, 0]), face.at[:, 1], face.at[:, 2]
    much = 0.9 * smooth(22, 36, x) * smooth(8, 24, np.hypot(x - 27, y - 661)) * smooth(10, 50, z)
    much = much * smooth(600, 612, y) * (1 - smooth(690, 712, y))
    out = _facing_widely(face, np.where(much > 0)[0], 9.0)
    for name in ALONG_THE_SIDE:
        i = face.fitted.gnm.names.index(name)
        moves[i] = moves[i] - out * ((moves[i] * out).sum(1) * much)[:, None]


def slide_onto_the_nose(face, moves):
    """Brows that go down push the skin between them onto the nose. Google's stops at its root, where ours would have a
    step: here the bridge takes some of it, half way down the nose. In place, in what lowers the brows."""
    names, (x, y, z) = face.fitted.gnm.names, face.at.T
    down = sum(moves[names.index(f'{name}_{side}')] * much
               for name, much in {'brow_lowerer': 1, **WITH_LOWERED}.items() for side in 'lr')
    around = face.seen & (abs(x) < 30) & (y > 680) & (y < 775) & (z > 125)
    height = LinearNDInterpolator(face.at[around, :2], z[around])

    def bone(moves):
        """How far out the face is at rest where each of the places around comes to."""
        return height(face.at[around, :2] + moves[around, :2])

    # It slides over the bone: how far off that it is, is what goes evenly on, and not how far out.
    goes = down.copy()
    goes[around, 2] = z[around] + down[around, 2] - bone(down)
    known = ~(around & (abs(x) < 12.5) & (y > 702) & (y < 742.5))
    face.fill(goes[None], known)
    goes[around, 2] += bone(goes) - z[around]
    more = np.where(known[:, None], 0, goes - down)
    left = smooth(-9, 9, x)[:, None]
    moves[names.index('brow_lowerer_l')] += more * left
    moves[names.index('brow_lowerer_r')] += more * (1 - left)


def _facing_widely(face, places, wide):
    """Which way the face faces at those places, as the mean of what is within about `wide` mm."""
    out = facing(face.at, face.triangles)
    # Of the outside only: in the mouth and behind the lids it faces the other way.
    from_middle = face.at - [0, 700, 20]
    outside = np.where((unit(out) * from_middle).sum(1) > 0.35 * np.linalg.norm(from_middle, axis=1))[0]
    mean = np.zeros_like(face.at)
    for place, near in zip(places, cKDTree(face.at[outside]).query_ball_point(face.at[places], wide * 2.2)):
        near = outside[near]
        off = ((face.at[near] - face.at[place]) ** 2).sum(1)
        mean[place] = (out[near] * np.exp(-off / wide ** 2)[:, None]).sum(0)
    return unit(mean)


def to_rest(face):
    """How much of every movement is left at each place: down the neck it comes to rest over two centimetres, not at a
    line across the throat."""
    still = np.where(face.at[:, 1] < 598)[0]
    return smooth(0, 22, distances(face.at, face.triangles, still, nearest=True))


def mouth_seal(body):
    """Which lip each of the body's places is of, for lips that rest a little apart on some face to come together. It is
    packed like a movement: 10 mm up for the lower lip, 10 down for the upper, and less and less towards the corners of
    the mouth and away from where the lips meet."""
    # What isn't joined to the lips at all is far away.
    to_upper, to_lower = distances(body.mm, body.head, [UPPER_LIP, LOWER_LIP], least=1e-6).clip(None, 1e6)
    x, y, z = body.mm.T
    near = 1 - smooth(0, 9, abs(y - 660.4))
    near *= (np.minimum(to_upper, to_lower) < 34) * (abs(x) < 29) * (z > 100)
    moves = np.zeros_like(body.mm)
    moves[:, 1] = np.clip((to_upper - to_lower) / 4, -1, 1) * near * 10
    return moves
