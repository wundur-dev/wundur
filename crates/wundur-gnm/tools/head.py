"""Which of GNM body's points is each of GNM head's: `head.py <gnm_body.npz> <gnm_head.npz> <head.npy>`.

The files order the same head differently. What moves in an expression is told by how it moves,
which is the same in both; the rest by where it is. Written with whether that is certain."""
import sys
import numpy as np
from scipy.spatial import cKDTree
from scipy.optimize import linear_sum_assignment
z, h = (np.load(p, allow_pickle=False) for p in sys.argv[1:3])
E, F = (x['expression_basis'].astype(float) for x in (z, h)); I = np.where(z['vertex_groups'][list(z['vertex_group_names']).index('head')] > .5)[0]
a = E[:, I].transpose(1, 0, 2).reshape(len(I), -1); b = F.transpose(1, 0, 2).reshape(F.shape[1], -1); r = np.random.default_rng(0).standard_normal((a.shape[1], 24))
i = cKDTree(a @ r).query(b @ r)[1]; m = np.where(abs(b).max(1) > 1e-6, I[i], -1)
T = h['template_vertex_positions'].astype(float); S = z['template_vertex_positions'].astype(float); g = m >= 0; sure = g.copy()
for _ in range(12):
    # carry what is known on to what is next to it: the heads differ a little, smoothly
    x, y = T[g], S[m[g]]; d, k = cKDTree(x).query(T[~g], k=24); w = 1 / (d + 1e-4) ** 2; w /= w.sum(1, keepdims=True); at = T[~g] + (w[..., None] * (y - x)[k]).sum(1)
    free = np.setdiff1d(I, m[g]); dd, j = cKDTree(S[free]).query(at); back = cKDTree(at).query(S[free])[1]; v = np.where(~g)[0]; ok = (back[j] == np.arange(len(v))) & (dd < .004)
    m[v[ok]] = free[j[ok]]; g = m >= 0; sure |= g & (T[:, 1] > T[sure][:, 1].min() + .09) if _ < 3 else False; print('left', (~g).sum())
    if g.all() or not ok.any(): break
if (~g).any(): v = np.where(~g)[0]; m[v] = I[cKDTree(S[I]).query(T[v])[1]]
print('off mm', np.linalg.norm(T - S[m] - (T - S[m]).mean(0), axis=1).mean() * 1e3); np.save(sys.argv[3], np.stack([m, sure]))
