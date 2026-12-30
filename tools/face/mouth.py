"""What is behind the lips, as one mesh: our teeth and gums and Google's tongue; how open each place of it is to the
light; and how it goes. The upper teeth stay, the lower ones go with the jaw as one piece, and the tongue goes as
Google's does.
"""

from dataclasses import dataclass

import numpy as np
from scipy.spatial import cKDTree

from geometry import MIRROR, normals, smooth
from teeth import Jaw

UPPER, LOWER, TONGUE = 1, 2, 3
# How far the jaw is down as it is looked at how open each place is: a mouth is mostly seen a little open.
AJAR = 0.35
# How far under the edges of the lower teeth the sides of the tongue are when the mouth is open (mm).
UNDER_THE_EDGES = 1.2


@dataclass
class Mouth:
    """All of it at rest, and how the jaw goes. How the tongue goes: `tongue_moves`."""
    jaws: list  # the upper and the lower: our teeth and gums
    at: np.ndarray
    triangles: np.ndarray
    what: np.ndarray  # what each place is of: UPPER, LOWER (that jaw's teeth or gum) or TONGUE
    tooth: np.ndarray  # and of which tooth: the upper ones from its right to its left, then the lower; else -1
    of_tongue: np.ndarray  # which place of Google's head one of the tongue is; else -1
    out: np.ndarray  # which way each faces
    motions: dict  # how the lower jaw goes in each of the movements that are the jaw's own: see `jaw_motion`
    open: np.ndarray = None  # how open each place is to the light, from 0 to 1


def make(fitted):
    """Our teeth and gums in the jaws of the fitted head, and its tongue."""
    gnm = fitted.gnm
    parts = gnm.parts
    # Both sides alike.
    at = (fitted.at + fitted.at[gnm.mirror] * MIRROR) / 2
    old = parts['teeth'] | parts['gums'] | parts['tongue']
    out = normals(at, gnm.triangles[old[gnm.triangles].all(1)])

    def lying(jaw, up):
        """How high the roof of Google's mouth is at some x and z, or its floor: the gum there that faces the tongue."""
        gum = at[parts['gums'] & parts[jaw] & (out[:, 1] * up > 0.2) & (abs(at[:, 0]) < 24)]

        def height(x, z):
            off = np.hypot(gum[:, 0] - x, gum[:, 2] - z)
            near = np.exp(-(off / 4) ** 2) + 1e-9 * np.exp(-off / 20)
            return float((near * gum[:, 1]).sum() / near.sum())
        return height

    upper, lower = Jaw('U', lying('upper_teeth_and_gums', -1)), Jaw('L', lying('lower_teeth_and_gums', 1))
    of_tongue, tongue = np.unique(gnm.triangles[parts['tongue'][gnm.triangles].all(1)], return_inverse=True)
    # A little narrower and further back than Google's: our rows of teeth are shorter.
    pieces = [upper.at, lower.at, at[of_tongue] * [0.92, 1, 1] - [0, 0, 1.2]]
    sizes = [len(piece) for piece in pieces]
    in_jaws = sizes[0] + sizes[1]
    places = np.concatenate(pieces)
    triangles = np.concatenate([upper.triangles, lower.triangles + sizes[0], tongue.reshape(-1, 3) + in_jaws])
    of_lower = np.where(lower.tooth >= 0, lower.tooth + len(upper.teeth), -1)
    mouth = Mouth([upper, lower], places, triangles,
                  what=np.repeat([UPPER, LOWER, TONGUE], sizes),
                  tooth=np.r_[upper.tooth, of_lower, np.full(sizes[2], -1)],
                  of_tongue=np.r_[np.full(in_jaws, -1), of_tongue],
                  out=normals(places, triangles),
                  motions={name: jaw_motion(fitted, at, name) for name in gnm.names if name.startswith('jaw_')})

    down = np.zeros_like(places)
    down[mouth.what == LOWER] = goes(lower.at, mouth.motions['jaw_drop'])
    down[mouth.what == TONGUE] = fitted.even('jaw_drop')[of_tongue]
    light = _light(places + down * AJAR, mouth.out, triangles)
    mouth.open = np.r_[upper.lit(light[:sizes[0]]), lower.lit(light[sizes[0]:in_jaws]), light[in_jaws:]]
    teeth = mouth.tooth >= 0
    print(f'mouth: {len(places)} places, {len(triangles)} triangles; the teeth are {mouth.open[teeth].mean():.0%} open '
          f'to the light, the gums and the tongue {mouth.open[~teeth].mean():.0%}')
    return mouth


def jaw_motion(fitted, at, name):
    """How the lower jaw goes in one of Google's movements, as its lower teeth and their gum do: as one piece. A matrix
    for `goes`. `at`: where the places of Google's head are."""
    parts = fitted.gnm.parts
    lower = parts['lower_teeth_and_gums'] & (parts['teeth'] | parts['gums'])
    return np.linalg.lstsq(np.c_[at[lower], np.ones(lower.sum())], fitted.even(name)[lower], rcond=None)[0]


def goes(at, motion):
    """How far places go with something that moves as one piece."""
    return np.c_[at, np.ones(len(at))] @ motion


def jaw_turns(mouth):
    """Where the jaw's hinge is, and how it goes in each of its movements as a game has it: a turn about the hinge (a
    quaternion: x, y, z, w), then a shift."""
    lower = mouth.at[mouth.what == LOWER]
    solid = {name: _solid(lower, lower + goes(lower, motion)) for name, motion in mouth.motions.items()}
    # The hinge is what stays where it is as the jaw drops.
    turn, shift = solid['jaw_drop']
    hinge = np.r_[0, np.linalg.lstsq((np.eye(3) - turn)[1:, 1:], shift[1:], rcond=None)[0]]
    return hinge, {name: (_quaternion(turn), turn @ hinge + shift - hinge) for name, (turn, shift) in solid.items()}


def _solid(at, to):
    """The turn and the shift that bring `at` nearest to `to`, one to one, without stretching it."""
    a, b = at.mean(0), to.mean(0)
    u, _, v = np.linalg.svd((at - a).T @ (to - b))
    turn = v.T @ np.diag([1, 1, np.sign(np.linalg.det(v.T @ u.T))]) @ u.T
    return turn, b - turn @ a


def _quaternion(turn):
    """A turn that is less than half way round, as x, y, z, w."""
    w = np.sqrt(max(0, 1 + np.trace(turn))) / 2
    return [(turn[2, 1] - turn[1, 2]) / 4 / w, (turn[0, 2] - turn[2, 0]) / 4 / w, (turn[1, 0] - turn[0, 1]) / 4 / w, w]


def tongue_moves(fitted, mouth):
    """How far each place of the mouth goes with the tongue, by name: in those of the named movements that move it by
    more than 0.2 mm somewhere, and in `tongue_low`, which goes with a jaw that drops."""
    of = mouth.of_tongue >= 0
    moves = {}
    for name in fitted.gnm.names:
        move = np.zeros_like(mouth.at)
        move[of] = fitted.even(name)[mouth.of_tongue[of]]
        if np.linalg.norm(move, axis=1).max() > 0.2:
            moves[name] = move
    return moves | {'tongue_low': _tongue_low(mouth)}


def _tongue_low(mouth):
    """How much lower the tongue lies as the mouth opens: Google's stays as high over the lower teeth as it is at rest.
    Its middle sinks. Its sides stay up at the lower teeth: if they sank too, the whole inner side of the far teeth
    would be seen from one side, as a white post in the mouth."""
    of = mouth.what == TONGUE
    x, y, z = mouth.at[of].T
    # From its underside, which stays, to its back.
    near = abs(z[:, None] - z) < 3
    high, low = np.where(near, y, -1e9).max(1), np.where(near, y, 1e9).min(1)
    much = ((y - low) / (high - low).clip(4)).clip(0, 1)
    # The lower teeth beside it: how far they are from the middle at each z, and how high.
    teeth = [mouth.at[mouth.tooth == t] for t in np.unique(mouth.tooth[mouth.what == LOWER]) if t >= 0]
    beside = np.array([(tooth[:, 2].mean(), abs(tooth[:, 0]).min(), tooth[:, 1].max()) for tooth in teeth])
    beside = beside[beside[:, 0].argsort()]
    room, top = (np.interp(z, beside[:, 0], beside[:, k]) for k in (1, 2))
    # Its sides end a little under their edges.
    at_side = np.where(near & (abs(x) > room[:, None] - 3), y, -1e9).max(1)
    sides = (at_side - (top - UNDER_THE_EDGES)).clip(0, 13)
    middle = 13.0 * (1 - 0.74 * smooth(106, 139, z))
    side = smooth(0.4, 0.95, abs(x) / room)
    moves = np.zeros_like(mouth.at)
    moves[of, 1] = -(middle + (np.minimum(sides, middle) - middle) * side) * smooth(64, 88, z) * much
    moves[of, 2] = -2.5 * smooth(110, 139, z)
    # There it lies between them, not through them.
    _, y, z = (mouth.at + moves)[of].T
    room, top = (np.interp(z, beside[:, 0], beside[:, k]) for k in (1, 2))
    over = (abs(x) - (room - 0.7)).clip(0) * (1 - smooth(-1, 4, y - top))
    moves[of, 0] = -np.sign(x) * over * (much > 0)
    print(f'tongue: lies up to {-moves[:, 1].min():.1f} mm lower in an open mouth, its sides up to {over.max():.1f} mm '
          'further in')
    return moves


def _light(at, out, triangles, rays=90, far=30.0):
    """How open each place is to the light: how many rays out of it, evenly all round, meet no triangle within `far`.
    One counts the more the straighter out it goes."""
    golden = (1 + 5 ** 0.5) / 2
    i = np.arange(rays) + 0.5
    down, round_ = np.arccos(1 - 2 * i / rays), 2 * np.pi * i / golden
    a, b, c = (at[triangles[:, k]] for k in range(3))
    ab, ac = b - a, c - a
    # A little off its own triangles.
    start = at + out * 0.12
    free, all_ = np.zeros(len(at)), np.zeros(len(at))
    for way in np.stack([np.cos(round_) * np.sin(down), np.sin(round_) * np.sin(down), np.cos(down)], 1):
        counts = (out @ way).clip(0)
        across = np.cross(way, ac)
        det = (ab * across).sum(1)
        # Looked at along the ray all of it is flat, and only what is within a circle round a triangle can meet it. That
        # leaves few places for each triangle, to look closer at.
        flat = np.linalg.svd(way[None])[2][1:].T
        places, faces = np.where(counts > 0)[0], np.where(abs(det) > 1e-9)[0]
        corners = at[triangles[faces]] @ flat
        middle = corners.mean(1)
        reach = np.linalg.norm(corners - middle[:, None], axis=2).max(1) + 1e-6
        near = cKDTree(start[places] @ flat).query_ball_point(middle, reach)
        place, face = places[np.concatenate(near).astype(int)], np.repeat(faces, [len(some) for some in near])
        # Where in the triangle the ray goes through its plane, and how far off that is.
        to = start[place] - a[face]
        u = (to * across[face]).sum(1) / det[face]
        turned = np.cross(to, ab[face])
        v = (turned @ way) / det[face]
        off = (turned * ac[face]).sum(1) / det[face]
        met = np.zeros(len(at), bool)
        met[place[(u >= 0) & (v >= 0) & (u + v <= 1) & (off > 0.04) & (off < far)]] = True
        free += counts * ~met
        all_ += counts
    return free / all_.clip(1e-6)
