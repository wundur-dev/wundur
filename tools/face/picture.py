"""The picture on the teeth, the gums and the tongue (`mouth.jpg`), and how much light gets to each spot of it
(`mouth-open.jpg`). Most of it is for what is seen: the fronts of the teeth in front.
"""

from dataclasses import dataclass

import numpy as np
from PIL import Image
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

from geometry import crosses, lengths, smooth, unit
from mouth import LOWER, TONGUE, UPPER

SIZE = 1024
# It is painted this much larger and then made smaller, for soft edges.
FINER = 2
# Room between two pieces (pixels).
BORDER = 3
# How large each piece is beside the others: a tooth's front by how far it is from the middle of the mouth, its chewing
# face, what else there is of it, the gum before the teeth and the rest of that, the tongue's back and its underside.
FRONTS = (11.5, 11.5, 11.5, 9.5, 7, 5, 5)
CHEWING, REST, GUM, INNER_GUM, TONGUE_BACK, TONGUE_UNDER = 4.5, 2.4, 7.0, 2.2, 4.2, 1.8
# It gets darker further in: from where to where (mm behind the front teeth), and how much of the red, of the other
# colours and of the light is gone there. Red goes the furthest. A grin would end before its corners if the upper teeth
# got dark as soon as the gums do; the sides of the lower ones would be two white spots whenever the lips part if they
# got dark as late as the upper ones.
SHADE = {
    'tongue': (6, 44, 0.74, 0.87, 0.82),
    'upper gum': (6, 38, 0.80, 0.92, 0.90),
    'lower gum': (5.4, 34, 0.80, 0.92, 0.90),
    'upper tooth': (9, 46, 0.80, 0.90, 0.85),
    'lower tooth': (6.3, 31, 0.76, 0.86, 0.85),
}
# How much of the light doesn't get to what the side teeth chew with: it comes in between the lips, and that faces the
# other row. As light as the rest of them, the far row would be a white hook in an open mouth seen from one side.
OFF_THE_CHEWING = 0.6


@dataclass
class Layout:
    """Where the mouth is on its picture. A corner is a place with its spot there: along the edge of a piece there are
    several at one place."""
    place_of: np.ndarray
    uv: np.ndarray  # from 0 to 1, down from the top
    triangles: np.ndarray  # by corner


@dataclass
class Pixels:
    """What is painted at once: the pixels of one triangle."""
    at: np.ndarray  # where in the mouth each is
    out: np.ndarray  # which way the surface faces there
    open: np.ndarray  # how open it is to the light
    grain: dict  # a little unevenness of each kind


def lay_out(mouth):
    """Cuts the mouth into pieces that lie flat, and puts them on the picture as large as they fit."""
    pieces = [piece for piece in _pieces(mouth) if len(piece[0])]
    scale, (spots, high) = 1.0, _shelved(mouth, pieces, 1.0)
    while high > SIZE:
        scale *= 0.98
        spots, high = _shelved(mouth, pieces, scale)
    while (larger := _shelved(mouth, pieces, scale * 1.01))[1] <= SIZE:
        scale *= 1.01
        spots, high = larger
    print(f'picture: {FRONTS[0] * scale:.1f} pixels to a mm on the front teeth')
    place_of, uv, triangles = [], [], np.zeros_like(mouth.triangles)
    for (which, flat, much), corner in zip(pieces, spots):
        places, order = np.unique(mouth.triangles[which], return_inverse=True)
        at = flat[places] * much * scale
        at = at - at.min(0)
        at[:, 1] = at[:, 1].max() - at[:, 1]
        triangles[which] = order.reshape(-1, 3) + sum(map(len, place_of))
        place_of.append(places)
        uv.append((at + (np.array(corner) + BORDER)) / SIZE)
    return Layout(np.concatenate(place_of), np.concatenate(uv), triangles)


def _pieces(mouth):
    """Each piece: its triangles, where every place would be on it (mm), and how large it is beside the others."""
    at, triangles = mouth.at, mouth.triangles
    faces = unit(crosses(at, triangles))
    middles = at[triangles].mean(1)
    on_tooth, what = (mouth.tooth[triangles] >= 0).all(1), mouth.what[triangles[:, 0]]
    for t, tooth in enumerate(_teeth(mouth)):
        of = on_tooth & (mouth.tooth[triangles[:, 0]] == t)
        out, across = tooth.out * [tooth.side, 1, 1], tooth.across * [tooth.side, 1, 1] * tooth.side
        nth = _from_middle(t)
        front = of & (faces @ out > 0.02)
        chewing = of & ~front & (faces[:, 1] * -tooth.up[1] > 0.35) & (nth > 2)
        upright = np.stack([at @ across, at[:, 1]], 1)
        yield np.where(front)[0], upright, FRONTS[nth]
        yield np.where(chewing)[0], np.stack([at @ across, at @ out], 1), CHEWING
        yield np.where(of & ~front & ~chewing)[0], upright, REST
    from_above = np.stack([at[:, 0], -at[:, 2]], 1)
    for jaw, gum in enumerate((UPPER, LOWER)):
        of = ~on_tooth & (what == gum)
        # Before the teeth it is laid out along their row, else as seen from above.
        _, way = _along(mouth, jaw, middles)
        way = np.where((way * (middles * [1, 0, 1] - [0, 0, 85])).sum(1, keepdims=True) > 0, way, -way)
        outer = of & ((faces * way).sum(1) > 0.05) & (((middles * [1, 0, 1] - [0, 0, 100]) * way).sum(1) > 0)
        yield np.where(outer)[0], np.stack([_along(mouth, jaw, at)[0], at[:, 1]], 1), GUM
        yield np.where(of & ~outer)[0], from_above, INNER_GUM
    under = faces[:, 1] <= -0.05
    yield np.where((what == TONGUE) & ~under)[0], from_above, TONGUE_BACK
    yield np.where((what == TONGUE) & under)[0], from_above, TONGUE_UNDER


def _teeth(mouth):
    """All of them, by the numbers in `mouth.tooth`."""
    return [tooth for jaw in mouth.jaws for tooth in jaw.teeth]


def _from_middle(t):
    """How many teeth there are between tooth `t` (from 0) and the middle of its jaw."""
    return int(abs(t % 14 - 6.5))


def _along(mouth, jaw, at):
    """How far along a jaw's row of teeth each of the places is, from its middle, and which way it is across the row
    there."""
    middles = np.array([mouth.at[mouth.tooth == t].mean(0) for t in range(14 * jaw, 14 * jaw + 14)])[:, [0, 2]]
    # On past the last ones.
    before, after = middles[0] + (middles[0] - middles[1]) * 1.5, middles[-1] + (middles[-1] - middles[-2]) * 1.5
    row = np.r_[[before], middles, [after]]
    starts, flat = lengths(row), at[:, [0, 2]]
    off, along, way = np.full(len(at), 1e9), np.zeros(len(at)), np.zeros((len(at), 3))
    for a, b, start in zip(row[:-1], row[1:], starts):
        to, long = b - a, np.linalg.norm(b - a)
        t = ((flat - a) @ to / (to @ to)).clip(0, 1)
        far = np.linalg.norm(flat - (a + t[:, None] * to), axis=1)
        nearer = far < off
        off[nearer], along[nearer] = far[nearer], start + t[nearer] * long
        way[nearer] = np.array([-to[1], 0, to[0]]) / long
    return along - starts[-1] / 2, way


def _shelved(mouth, pieces, scale):
    """Puts the pieces next to each other on shelves, the highest first: where each one's corner is, and how high it
    all is."""
    boxes = [np.ptp(flat[np.unique(mouth.triangles[which])] * much * scale, axis=0) + 2 * BORDER
             for which, flat, much in pieces]
    if max(wide for wide, _ in boxes) > SIZE:
        return None, np.inf
    spots, shelves, top = [None] * len(boxes), [], 0
    for i in sorted(range(len(boxes)), key=lambda i: -boxes[i][1]):
        wide, high = boxes[i]
        shelf = next((shelf for shelf in shelves if shelf['used'] + wide <= SIZE and high <= shelf['high']), None)
        if shelf is None:
            shelf = dict(top=top, used=0, high=high)
            shelves.append(shelf)
            top += high
        spots[i] = shelf['used'], shelf['top']
        shelf['used'] += wide
    return spots, top


def paint(mouth, layout, picture, openness):
    """Paints both and writes them to the two paths."""
    size = SIZE * FINER
    colours, light = np.zeros((size, size, 3), np.float32), np.zeros((size, size), np.float32)
    painted = np.zeros((size, size), bool)
    random = np.random.default_rng(3)

    def noise(blur):
        """Unevenness as large as that, as strong as any other."""
        a = gaussian_filter(random.standard_normal((size, size)), blur)
        return a / a.std()
    grain = {'fine': noise(1.2), 'streaks': noise((16, 2.2)), 'rough': noise(5), 'patches': noise(14)}

    teeth = _teeth(mouth)
    lows = [low for jaw in mouth.jaws for low in jaw.lows]
    near_teeth = cKDTree(mouth.at[mouth.tooth >= 0])
    foremost = mouth.at[mouth.tooth >= 0][:, 2].max()
    of_tongue = mouth.at[mouth.what == TONGUE][:, 2]
    # What is hidden comes first, so that what is seen lies over it where a piece folds.
    for f in mouth.open[mouth.triangles].mean(1).argsort():
        places = mouth.triangles[f]
        y, x, shares = _pixels(layout.uv[layout.triangles[f]] * size, size)
        if not len(y):
            continue
        pixels = Pixels(shares @ mouth.at[places], shares @ mouth.out[places], shares @ mouth.open[places],
                        {kind: uneven[y, x] for kind, uneven in grain.items()})
        what, t = mouth.what[places[0]], mouth.tooth[places[0]]
        on_tooth = (mouth.tooth[places] >= 0).all()
        behind = np.zeros(len(y))
        if on_tooth:
            colour, behind = _tooth_colour(pixels, t, teeth[t], lows[t])
        elif what == TONGUE:
            colour = _tongue_colour(pixels, of_tongue.min(), of_tongue.max())
        else:
            colour = _gum_colour(pixels, near_teeth.query(pixels.at)[0])
        kind = 'tongue' if what == TONGUE else f"{'lower' if what == LOWER else 'upper'} {'tooth' if on_tooth else 'gum'}"
        near, far, red, others, all_ = SHADE[kind]
        dark = smooth(near, far, foremost - pixels.at[:, 2])
        colour = colour * np.stack([1 - red * dark, 1 - others * dark, 1 - others * dark], 1)
        # Light goes through teeth: what is behind their fronts is only a little darker.
        colour = colour * np.stack([1 - 0.11 * behind, 1 - 0.14 * behind, 1 - 0.14 * behind], 1)
        lit = (0.25 + 0.75 * smooth(0.02, 0.45, pixels.open)) * (1 - all_ * dark) * (1 - 0.10 * behind)
        lit = np.clip(lit, 0.34 if on_tooth and what == LOWER else 0, 1)
        if on_tooth and _from_middle(t) > 2:
            to_the_other = pixels.out[:, 1] * (1 if what == LOWER else -1)
            less = OFF_THE_CHEWING * smooth(0.2, 0.75, to_the_other)
            colour = colour * np.stack([1 - 0.45 * less, 1 - less, 1 - 1.05 * less], 1)
            # Not so little light that the crate would have them shine as metal does.
            lit = np.maximum(lit * (1 - less), np.minimum(lit, 0.42))
        colours[y, x], light[y, x] = colour, lit
        painted[y, x] = True
    # Round each piece its edge goes on, or the colour of nothing would come in from there.
    y, x = distance_transform_edt(~painted, return_distances=False, return_indices=True)
    Image.fromarray(_smaller(colours[y, x], 1)).save(picture, quality=92, subsampling=0)
    Image.fromarray(_smaller(light[y, x], 255)).save(openness, quality=85)


def _smaller(image, times):
    """The painted image at the size it is kept in, `times` as bright, as bytes."""
    small = image.reshape(SIZE, FINER, SIZE, FINER, -1).mean((1, 3)).squeeze()
    return (small * times).clip(0, 255).round().astype(np.uint8)


def _pixels(corners, size):
    """The pixels of a triangle on the picture: their rows and columns, and how much each has of its three corners."""
    a, b, c = corners
    area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    if abs(area) < 1e-6:
        return [], [], []
    low = np.floor(corners.min(0)).astype(int).clip(0, size - 1)
    high = np.ceil(corners.max(0)).astype(int).clip(0, size - 1)
    x, y = np.meshgrid(np.arange(low[0], high[0] + 1) + 0.5, np.arange(low[1], high[1] + 1) + 0.5)
    of_b = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area
    of_c = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area
    shares = np.stack([1 - of_b - of_c, of_b, of_c], -1)
    on = (shares >= -1e-6).all(-1)
    return y[on].astype(int), x[on].astype(int), shares[on]


def _mixed(colour, other, much):
    """A colour for each pixel, with so much of another in it."""
    return colour * (1 - much[:, None]) + np.asarray(other, float) * much[:, None]


def _lit(open_, dark, light, red, others):
    """How much of each colour is left where it is not all open to the light: half where it is no more open than `dark`,
    all of it from `light` on; more is left of red (`red`) than of green and blue (`others`), so shadows are warm."""
    lit = 0.5 + 0.5 * smooth(dark, light, open_)
    return np.stack([lit ** red, lit ** others[0], lit ** others[1]], 1)


def _gum(from_tooth, grain):
    """The gum's own colour: paler where it is firm at the teeth, redder towards the lip."""
    colour = np.repeat([[196.0, 112.0, 106.0]], len(from_tooth), 0)
    colour = _mixed(colour, [206, 128, 120], (1 - smooth(0.9, 3.4, from_tooth)) * 0.8)
    colour = _mixed(colour, [176, 82, 80], smooth(4.5, 9.0, from_tooth))
    return colour * (1 + 0.018 * grain['rough'] + 0.022 * grain['fine'] + 0.02 * grain['patches'])[:, None]


def _gum_colour(pixels, from_tooth):
    """The gum's as it is lit: darker close to a tooth. `from_tooth`: how far from the nearest one each pixel is."""
    colour = _gum(from_tooth, pixels.grain)
    colour *= (0.88 + 0.12 * smooth(0.05, 0.55, from_tooth))[:, None]
    return colour * _lit(pixels.open, 0.02, 0.42, 0.85, (1.1, 1.1))


def _tongue_colour(pixels, back, tip):
    """The tongue's: a little paler at its tip, bluer underneath. `back`, `tip`: the z it begins and ends at."""
    along = (pixels.at[:, 2] - back) / (tip - back)
    colour = np.repeat([[186.0, 82.0, 76.0]], len(along), 0)
    colour = _mixed(colour, [198, 96, 88], smooth(0.75, 1, along) * 0.35)
    # The furrow down its middle, on its back.
    furrow = np.exp(-(pixels.at[:, 0] / 1.6) ** 2) * smooth(0.98, 0.75, along) * smooth(0, 0.3, along)
    furrow = furrow * (pixels.out[:, 1] > 0)
    uneven = 1 + 0.045 * pixels.grain['fine'] + 0.03 * pixels.grain['rough']
    colour = colour * (1 - 0.20 * furrow[:, None]) * uneven[:, None]
    colour = _mixed(colour, [165, 72, 74], smooth(0.2, -0.5, pixels.out[:, 1]) * 0.5)
    return colour * _lit(pixels.open, 0.03, 0.5, 0.85, (1.05, 1.05))


def _tooth_colour(pixels, t, tooth, low):
    """A tooth's colour, with the gum on it past its line: that is a true curve so, however few triangles there are. And
    how far behind its front each pixel is, from 0 to 1. `low`: how far from its edge the gum comes down to at its
    sides."""
    crown = tooth.crown
    high, nth = crown.height, _from_middle(t)
    x, up, out = tooth.own(pixels.at).T
    v = up - crown.edge(x) * (1 - smooth(0, 0.5 * high, up))
    across = crown.across(x, v).clip(-1, 1)
    on_back = out < crown.front(v) - crown.before(v) - 0.05
    # The canine is the darkest, and no two are quite alike.
    colour = np.array([(201, 192, 176), (201, 192, 176), (195, 184, 164)][nth] if nth < 3 else (197, 187, 169), float)
    colour = np.repeat((colour * (1 + 0.010 * np.sin(t * 7.3)))[None], len(v), 0)
    # Warmer to the gum.
    colour = _mixed(colour, [188, 167, 133], smooth(0.45 * high, 1.02 * high, v) * 0.45)
    if crown.cuts:
        # Clearer to the edge, with the light through it in three soft lobes, and a thin bright rim.
        lobes = 0.5 + 0.5 * np.cos(across * np.pi * 2.1)
        clear = (1 - smooth(0.35, 0.27 * high, v + 0.9 * lobes - 0.45)) * smooth(-0.05, 0.35, v)
        colour = _mixed(colour, [168, 169, 168], clear * (0.42 if nth < 2 else 0.22))
        colour = _mixed(colour, [208, 203, 192], (1 - smooth(0.05, 0.32, v)) * 0.6)
    # Grooves between the lobes, barely, and darker where the next tooth stands.
    grooves = np.exp(-((abs(across) - 0.34) / 0.10) ** 2)
    middle = smooth(0.1 * high, 0.4 * high, v), 1 - smooth(0.6 * high, 0.9 * high, v)
    colour *= (1 - 0.022 * grooves * middle[0] * middle[1])[:, None]
    colour = _mixed(colour, colour * [0.88, 0.80, 0.71], smooth(0.88, 1.0, abs(across)) * ~on_back * 0.5)
    colour *= (1 + 0.010 * pixels.grain['streaks'] + 0.005 * pixels.grain['fine'])[:, None]
    # The gum's shadow on it, a narrow one and a wide one.
    to_gum = np.where(on_back, (0.82 if crown.cuts else 0.86) * high, crown.gum(across, low)) - v
    colour = _mixed(colour, colour * [0.80, 0.60, 0.54], np.exp(-(to_gum.clip(0) / 0.15) ** 1.3) * 0.7)
    colour = _mixed(colour, colour * [0.95, 0.89, 0.84], np.exp(-(to_gum.clip(0) / 0.8) ** 1.5) * 0.7)
    colour = colour * _lit(pixels.open, 0.02, 0.42, 0.9, (1.05, 1.2))
    gum = _gum((-to_gum).clip(0), pixels.grain) * (0.78 + 0.22 * smooth(0, 0.5, -to_gum))[:, None]
    colour = _mixed(colour, gum, 1 - smooth(-0.10, 0.02, to_gum))
    return colour, smooth(0.10 * crown.depth, 0.42 * crown.depth, crown.front(v) - out)
