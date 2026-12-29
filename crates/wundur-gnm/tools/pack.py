"""Packs GNM's body for Wundur: `pack.py <gnm_body.npz> <gnm_openxr_head.npz> <places dir> <face map.npz> <head.npy> <fit.npz> <out.bin> [faces.npz]`.

Its shapes as we stand, its named expressions, and how our body, and so all that is made for it, follows it.
The file is read by `src/data.rs`, which says how it is laid out."""
import json, struct, sys, zlib
import numpy as np
from scipy.spatial import cKDTree
xr, fitted, to = sys.argv[2], sys.argv[6], sys.argv[7]; whole = sys.argv[8] if len(sys.argv) > 8 else None
sys.argv = [sys.argv[0], sys.argv[1], sys.argv[3], sys.argv[4], sys.argv[5], fitted]
from fit import *
f = np.load(fitted); use, Y, P, inner = f['use'], f['Y'], f['P'], f['inner']; ix = -np.ones(len(A), int); ix[use] = np.arange(len(use)); Fo = ix[SK]
uv = rd('uv.f32', '<f4').reshape(-1, 2).astype(float); FI = rd('indices.u32', '<u4').astype(int)[:80268].reshape(-1, 3)

# --- its points: the skin, the teeth, gums and tongue, and the middle of each eye
eye = G['left_eye'] | G['right_eye']; keep = np.where(~eye)[0]; to_new = -np.ones(len(T), int); to_new[keep] = np.arange(len(keep)); eyes = [np.where(G[k])[0] for k in ('left_eye', 'right_eye')]
pick = lambda X: np.r_[X[keep], [X[e].mean(0) for e in eyes]]
Vp = pick(V); nk = len(keep)
skt = to_new[tri[G['skin'][tri].all(1)]]; mt = to_new[tri[~G['skin'][tri].all(1) & ~eye[tri].any(1)]]

# --- its shapes
B_, BJ = z['vertex_identity_basis'], z['joint_identity_basis']; names = list(z['identity_names'])
rows = []
def shape(name, X):
    q = np.round(X * 1e5).astype(int); i = np.where(np.abs(q).max(1) >= 2)[0]; assert np.abs(q).max() < 32768, name; rows.append((name, i, q[i]))
for k, n in enumerate(names):
    if n.startswith('eyes') or n.startswith('teeth') and int(n[-3:]) >= 12: continue
    shape(n, pick(pose(B_[k].astype(float), BJ[k].astype(float))[0]))
X = np.load(xr, allow_pickle=False); hd = np.load(sys.argv[4])[0]
for k, n in enumerate(X['expression_names']):
    D_ = np.zeros_like(T); e = X['expression_basis'][k].astype(float); mv = np.abs(e).max(1) > 1e-6; D_[hd[mv]] = e[mv]; D_[eye] = 0; shape('x_' + n, pick(D_))
if whole:
    # whole faces, as its own sampler makes them (`faces.py`)
    w_ = np.load(whole)
    for n, D_ in zip(w_['names'], w_['D'].astype(float)): D_[eye] = 0; shape(f'x_{n}', pick(D_))

# --- where a point is on a mesh: a triangle and shares of it
def nearest(Q, nq, M, F, normal=.2, k=40):
    N_ = vn(M, F); c = np.concatenate([np.einsum('c,ncd->nd', w, M[F]) for w in ((1/3, 1/3, 1/3), (.8, .1, .1), (.1, .8, .1), (.1, .1, .8))]); cf = np.tile(np.arange(len(F)), 4); fn = unit(N_[F].sum(1)); _, ii = cKDTree(c).query(Q, k=k)
    best = np.full(len(Q), 1e9); bt = np.zeros(len(Q), int); bk = np.zeros((len(Q), 3))
    for j in range(k):
        t = cf[ii[:, j]]; a, b, e = M[F[t, 0]], M[F[t, 1]], M[F[t, 2]]; m = np.cross(b - a, e - a); r = (m * m).sum(1) + 1e-20; s = np.stack([(np.cross(b - Q, e - Q) * m).sum(1), (np.cross(e - Q, a - Q) * m).sum(1), (np.cross(a - Q, b - Q) * m).sum(1)], 1) / r[:, None]
        s = np.clip(s, 0, None); s /= np.maximum(s.sum(1, keepdims=True), 1e-9); d = np.linalg.norm(np.einsum('nc,ncd->nd', s, M[F[t]]) - Q, axis=1) + np.where((fn[t] * nq).sum(1) < normal, .05, 0); g = d < best; best[g], bt[g], bk[g] = d[g], t[g], s[g]
    return bt, bk, best
ns = skt.max() + 1; assert set(np.unique(skt)) <= set(range(ns)); Nk = vn(Vp, skt)
# What is seen lies on what is seen of ours, and never on the red in a socket or a mouth.
red = ((uv[FI][:, :, 0] > .5) & (uv[FI][:, :, 1] > .89)).any(1); so = np.where(~inner[Fo].any(1) & ~red)[0]; print('red', red.sum(), 'of which only the picture says so', (red & ~inner[Fo].any(1)).sum()); outer_ = (G['skin_exterior'] if G['skin_exterior'].sum() > 20000 else G['skin'] & ~G['mouth_sock'] & ~G['eye_sockets'])[keep][:ns]
def lies(Q, nq, out):
    t, s, d = nearest(Q, nq, Y, Fo); a, b, c = nearest(Q[out], nq[out], Y, Fo[so]); t[out], s[out], d[out] = so[a], b, c; return t, s, d
on, sh, far = lies(Vp[:ns], Nk[:ns], outer_); print('its skin from ours, mm', np.percentile(far * 1e3, [50, 90, 99, 100]).round(2))

# --- our skin's picture on it: each of its triangles on one piece of the picture, past its edge if need be
cuv = uv[FI]; mid = Vp[skt].mean(1); tn = unit(np.cross(Vp[skt[:, 1]] - Vp[skt[:, 0]], Vp[skt[:, 2]] - Vp[skt[:, 0]])); mo, _, _ = lies(mid, tn, outer_[skt].all(1))
chart = np.arange(len(uv)); 
import scipy.sparse as sp; from scipy.sparse.csgraph import connected_components
e = np.r_[FI[:, :2], FI[:, 1:], FI[:, [2, 0]]]; _, chart = connected_components(sp.coo_matrix((np.ones(len(e)), e.T), shape=(len(uv),) * 2)); tc = chart[FI[:, 0]]
cu = np.zeros((len(skt), 3, 2)); out_ = 0
for k in range(3):
    v = skt[:, k]; same = tc[on[v]] == tc[mo]; own_ = np.einsum('nc,ncd->nd', sh[v], cuv[on[v]])
    t = mo; Q = Vp[v]; a, b, e = (Y[Fo[t, c]] for c in range(3)); m = np.cross(b - a, e - a); r = (m * m).sum(1) + 1e-20
    s = np.stack([(np.cross(b - Q, e - Q) * m).sum(1), (np.cross(e - Q, a - Q) * m).sum(1), (np.cross(a - Q, b - Q) * m).sum(1)], 1) / r[:, None]; s = np.clip(s, -1.5, 2.5); s /= s.sum(1, keepdims=True); ext = np.einsum('nc,ncd->nd', s, cuv[t]); far_ = ~same | (np.abs(ext - own_).max(1) > .012); out_ += far_.sum(); cu[:, k] = np.where(far_[:, None], ext, own_)
print('corners past an edge', out_, 'charts', chart.max() + 1); w_ = np.ptp(cu, axis=1).max(1); print('widest in the picture', np.percentile(w_, [50, 99, 99.9, 100]).round(4))
qu = np.round(np.clip(cu, 0, 1) * 65535).astype(np.int64).reshape(-1, 2); key = np.c_[skt.reshape(-1), qu]; un, inv = np.unique(key, axis=0, return_inverse=True); print('corners', len(un), 'of', ns)

# --- ours on its: every one of our positions as shares of its points, and what is left over
sf = np.zeros(nk, bool); outer = G['skin_exterior'] if G['skin_exterior'].sum() > 20000 else G['skin'] & ~G['mouth_sock'] & ~G['eye_sockets']; ot = skt[outer[keep][skt].all(1)]
st, ss, _ = nearest(Y, vn(Y, Fo), Vp, ot)
own = [dict(zip(map(int, ot[st[i]]), ss[i])) for i in range(len(Y))]; W_ = [None] * len(A); at0 = np.zeros_like(A)
good = np.where(~inner)[0]
for i in good: W_[use[i]] = own[i]; at0[use[i]] = Y[i]
rest = np.array([i for i in range(len(A)) if W_[i] is None]); d, near = cKDTree(P[good]).query(A[rest], k=48)
for i, dd, nn in zip(rest, d, near):
    w = 1 / (dd + .3 * dd[0] + 1e-4) ** 2; w /= w.sum(); at0[i] = A[i] + w @ (Y - P)[good[nn]]; o = {}
    for k, x in zip(good[nn], w):
        for v, s in own[k].items(): o[v] = o.get(v, 0) + s * x
    o = dict(sorted(o.items(), key=lambda x: -x[1])[:24]); s = sum(o.values()); W_[i] = {k: x / s for k, x in o.items()}
# our eyes are its eyes: ours, as large as its are, where they are
ev = np.unique(vt[rd('indices.u32', '<u4').astype(int)[80268:]])
for k, s in enumerate((1, -1)):
    v = ev[A[ev, 0] * s > 0]; c = (A[v].min(0) + A[v].max(0)) / 2; r = np.ptp(A[v], axis=0)[1] / 2; e = V[eyes[k]]; ce = (e.min(0) + e.max(0)) / 2; re = np.ptp(e, axis=0)[1] / 2; print('eye mm', r * 1e3, re * 1e3)
    at0[v] = ce + (A[v] - c) * re / r
    for i in v: W_[i] = {nk + k: 1.0}
off = np.array([len(w) for w in W_]); wi = np.array([k for w in W_ for k in w], int); ww = np.array([x for w in W_ for x in w.values()]); left = at0 - np.add.reduceat(ww[:, None] * Vp[wi], np.r_[0, np.cumsum(off)[:-1]]); print('left over mm', np.percentile(np.linalg.norm(left, axis=1) * 1e3, [50, 90, 99, 100]).round(1))

order = [n for n in names if n.startswith(('body', 'face', 'hand'))]

# --- what is what in the mouth: 0 a tooth, 1 gums, 2 the tongue
kind = np.where(G['tongue'], 2, np.where(G['teeth'], 0, 1))[keep][ns:]
b = bytearray()
def put(a, t): b.extend(np.ascontiguousarray(a).astype(t).tobytes())
def planes(a, t):
    # low bytes, then high: they pack better so
    x = np.ascontiguousarray(a).astype(t).view(np.uint8).reshape(-1, 2); put(x[:, 0], 'u1'); put(x[:, 1], 'u1')
gaps, d = [], []; spans = []; s0 = 0
for n, i, q in rows: spans.append(dict(name=str(n), start=s0, len=len(i))); s0 += len(i); gaps.append(np.diff(np.r_[0, i])); d.append(np.diff(q, axis=0, prepend=np.zeros((1, 3), int)).astype(np.int16) if len(q) else q)
gaps = np.concatenate(gaps); d = np.concatenate(d); print('rows', len(gaps))
head = dict(points=len(Vp), skin=int(ns), corners=len(un), triangles=len(skt), mouth=len(mt), ours=len(A), shares=len(wi), rows=len(gaps), shapes=spans, order=order, mix=np.round(z['skeletal_pca_mapping'].astype(float), 6).reshape(-1).tolist())
hj = json.dumps(head, separators=(',', ':')).encode(); put(np.array([len(hj)]), '<u4'); b.extend(hj)
put(Vp, '<f4'); put(un[:, 0], '<u2'); put(un[:, 1:], '<u2'); put(inv.reshape(-1), '<u4'); put(mt, '<u2'); put(kind, 'u1'); put(SK[on], '<u2'); put(np.round(sh * 65535), '<u2'); put(off, 'u1'); put(wi, '<u2'); put(ww, '<f4'); put(left, '<f4'); planes(gaps, '<u2')
for k in range(3): planes(d[:, k], '<i2')
c = zlib.compress(bytes(b), 9); open(to, 'wb').write(c); print('MB', len(b) / 1e6, len(c) / 1e6)
