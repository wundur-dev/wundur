"""Geometry that several stages need. A mesh is its places (n, 3) and its triangles (m, 3), each of them three
places' numbers, seen from outside; a line is its points (n, 3) in order."""

import numpy as np
import scipy.sparse as sparse
from scipy.sparse.csgraph import dijkstra

# What a place or a movement is multiplied by to get the one on the other side of the face.
MIRROR = np.array([-1, 1, 1])


def smooth(a, b, x):
    """0 at `a` to 1 at `b` (either way round), eased."""
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def unit(v):
    """Each vector made 1 long; one of no length stays as it is."""
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)


def crosses(places, triangles):
    """Which way each triangle faces, as long as it is large."""
    a, b, c = (places[triangles[:, k]] for k in range(3))
    return np.cross(b - a, c - a)


def facing(places, triangles):
    """Which way a mesh faces at each place, as long as the triangles round it are large."""
    out = np.zeros_like(places)
    of = crosses(places, triangles)
    for k in range(3):
        np.add.at(out, triangles[:, k], of)
    return out


def normals(places, triangles):
    """Which way a mesh faces at each place."""
    return unit(facing(places, triangles))


def points_on(places, triangles, k):
    """Points spread over the triangles, none of them on a side: where they are, which triangle each is on, and
    how much each has of that one's three corners. `k`: how many times a side is divided."""
    grid = np.array([(i / k, j / k, 1 - (i + j) / k) for i in range(k + 1) for j in range(k + 1 - i)])
    shares = (grid * k + 1 / 3) / (k + 1)
    points = np.einsum('kc,ncd->nkd', shares, places[triangles]).reshape(-1, 3)
    return points, np.repeat(np.arange(len(triangles)), len(shares)), np.tile(shares, (len(triangles), 1))


def cut_at(places, triangles, x):
    """The segments in which the plane at `x`, which looks at the face from the side, cuts the triangles: (n, 2, 3)."""
    corners = places[triangles]
    left = corners[:, :, 0] < x
    across = left.any(1) & ~left.all(1)
    corners, left = corners[across], left[across]
    segments = np.empty((len(corners), 2, 3))
    found = np.zeros(len(corners), int)
    for i in range(3):
        j = (i + 1) % 3
        cut = left[:, i] != left[:, j]
        a, b = corners[cut, i], corners[cut, j]
        t = (x - a[:, 0]) / (b[:, 0] - a[:, 0])
        segments[np.where(cut)[0], found[cut]] = a + (b - a) * t[:, None]
        found[cut] += 1
    return segments


def lengths(line):
    """How far each point of a line is from its start, along it."""
    return np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]


def evenly(line, n):
    """`n` points along a line, all as far apart."""
    is_at = lengths(line)
    to = np.linspace(0, is_at[-1], n)
    return np.stack([np.interp(to, is_at, line[:, k]) for k in range(line.shape[1])], 1)


def sides(triangles):
    """Every side of the triangles once: two places' numbers, the lower first."""
    return np.unique(np.sort(np.r_[triangles[:, [0, 1]], triangles[:, [1, 2]], triangles[:, [2, 0]]], 1), axis=0)


def distances(places, triangles, starts, nearest=False, least=0.0):
    """How far every place is from each of the `starts`, along the triangles' sides (or, `nearest`, from the one
    that is nearest). `least` is added to each side: two places at one spot would else not count as joined."""
    a, b = sides(triangles).T
    long = np.linalg.norm(places[a] - places[b], axis=1) + least
    graph = sparse.coo_matrix((long, (a, b)), shape=(len(places),) * 2).tocsr()
    return dijkstra(graph, directed=False, indices=starts, min_only=nearest)
