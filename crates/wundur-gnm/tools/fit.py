"""Lays Wundur's own body on Google's GNM body, once: `fit.py <gnm_body.npz> <places dir> <face map.npz> <head.npy> <out.npz>`.

GNM's template is first posed as ours stands. As its shapes are linear and the pose is the same for
everyone, the pose goes into the template and the shapes, and nothing is posed when they are used.
`places dir` is what `wundur-human`'s example `places` writes; the face map says where the places
of our face are on GNM's head, and `head.npy` which of the body's points is each of that head's (`head.py`)."""
import json, sys
import numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sl
from scipy.spatial import cKDTree

gnm, places, facemap, head, out = sys.argv[1:6]
z = np.load(gnm, allow_pickle=False)
rd = lambda n, t: np.fromfile(f'{places}/{n}', t)
A = rd('places.f32', '<f4').reshape(-1, 3).astype(float); vt = rd('verts.u32', '<u4').astype(int)
SK = vt[rd('indices.u32', '<u4').astype(int)[:80268]].reshape(-1, 3)
JO = json.load(open(f'{places}/joints.json')); T = z['template_vertex_positions'].astype(float); J = z['template_joint_positions'].astype(float)
tri = z['triangles'].astype(int); G = dict(zip(z['vertex_group_names'], z['vertex_groups'] > .5)); par = z['joint_parent_indices']; N = list(z['joint_names'])
unit = lambda v: v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-12)
def vn(P, F):
    n = np.zeros_like(P); x = np.cross(P[F[:, 1]] - P[F[:, 0]], P[F[:, 2]] - P[F[:, 0]])
    for k in range(3): np.add.at(n, F[:, k], x)
    return unit(n)

# --- the pose
ours = {j['name'].split(':')[1]: (A[j['head']].mean(0), A[j['tail']].mean(0)) for j in JO}
def name(n):
    if n in (plain := {'hips': 'Hips', 'spine_1': 'Spine', 'spine_2': 'Spine1', 'spine_3': 'Spine2', 'neck': 'Neck', 'head': 'Head'}): return plain[n]
    if n.endswith('eye'): return None
    side, rest = n.split('_', 1); side = side.capitalize()
    if rest.startswith('hand_'): _, f, k = rest.split('_'); return f'{side}Hand{f.capitalize()}{k}'
    return side + {'shoulder': 'Shoulder', 'arm': 'Arm', 'elbow': 'ForeArm', 'hand': 'Hand', 'leg': 'UpLeg', 'knee': 'Leg', 'foot': 'Foot', 'toe_base': 'ToeBase'}[rest]
def at(n):
    m = name(n)
    if m is None: return None
    return ours[m[:-1] + '3'][1] if m.endswith('4') else ours[m][0]
want = [at(n) for n in N]
def swing(a, b):
    a, b = unit(a), unit(b); v = np.cross(a, b); c = a @ b; K = np.array([[0, -v[2], v[1]], [v[2], 0, -v[0]], [-v[1], v[0], 0]]); return np.eye(3) + K + K @ K / (1 + c)
def frame(a, b): x = unit(a); n = unit(np.cross(a, b)); return np.stack([x, n, np.cross(x, n)], 1)
kid = {}
for j, n in enumerate(N):
    s, _, r = n.partition('_')
    nx = {'arm': 'elbow', 'elbow': 'hand', 'leg': 'knee', 'knee': 'foot', 'foot': 'toe_base'}.get(r)
    if nx: kid[j] = N.index(f'{s}_{nx}')
    elif r.startswith('hand_') and r[-1] in '123': kid[j] = j + 1
R = [np.eye(3)] * len(N)
for j, n in enumerate(N):
    up = R[par[j]] if par[j] >= 0 else np.eye(3); R[j] = up
    if n.endswith('_hand'):
        i = [N.index(f'{n}_{f}_1') for f in ('middle', 'index', 'pinky')]; f = lambda p, o: frame(p[i[0]] - o, p[i[1]] - p[i[2]]); R[j] = f(want, want[j]) @ f(J, J[j]).T
    elif n.endswith('_foot'):
        # The soles stay flat: only which way it points.
        a, b = (J[kid[j]] - J[j]) * [1, 0, 1], (want[kid[j]] - want[j]) * [1, 0, 1]; R[j] = swing(a, b)
    elif n.endswith('toe_base'): R[j] = up
    elif j in kid: R[j] = swing(up @ (J[kid[j]] - J[j]), want[kid[j]] - want[j]) @ up
R = np.array(R)
ax = z['bone_aligned_template_joint_orientations'][:, :, 2].astype(float)
def about(a, t): K = np.array([[0, -a[2], a[1]], [a[2], 0, -a[0]], [-a[1], a[0], 0]]); return np.eye(3) + np.sin(t) * K + (1 - np.cos(t)) * K @ K
def twist(L, a): v = np.array([L[2, 1] - L[1, 2], L[0, 2] - L[2, 0], L[1, 0] - L[0, 1]]); s = 1 + np.trace(L); return 2 * np.arctan2(v @ a, s)
C, D, F = (z['deformation_rig/' + k] for k in ('control_joint_indices', 'twist_driver_indices', 'twist_fractions')); W = z['deformation_rig/skinning_weights'].astype(float)
Rd = []
for c, d, f in zip(C, D, F):
    Q = R[c]
    if d >= 0: L = R[par[d]].T @ R[d]; t = twist(L, ax[c]); Q = Q @ about(ax[c], (f - 1 if d == c else f) * t)
    Rd.append(Q)
Rd = np.array(Rd); Av = np.einsum('dv,dab->vab', W, Rd)
def pose(dV, dJ):
    """A shape, or the template, as we stand: linear in both."""
    P = np.zeros_like(dJ)
    for j in range(len(N)): P[j] = dJ[j] if par[j] < 0 else P[par[j]] + R[par[j]] @ (dJ[j] - dJ[par[j]])
    return np.einsum('vab,vb->va', Av, dV) + W.T @ (P[C] - np.einsum('dab,db->da', Rd, dJ[C])), P
V, PJ = pose(T, J)
if __name__ == '__main__':
    # --- ours on it
    skin = tri[G['skin'][tri].all(1)]; h, sure = np.load(head); M = np.load(facemap)
    outer = G['skin_exterior'] if G['skin_exterior'].sum() > 20000 else G['skin'] & ~G['mouth_sock'] & ~G['eye_sockets']; gs = skin[outer[skin].all(1)]
    print('outside', outer.sum(), 'of', G['skin'].sum())
    jm = np.zeros((len(JO), 3))
    for j, n in enumerate(N):
        m = name(n)
        if m and not m.endswith('4'): jm[[x['name'].split(':')[1] for x in JO].index(m)] = PJ[j] - ours[m][0]
    # as near as moving its joints brings it
    use = np.unique(SK); ix = -np.ones(len(A), int); ix[use] = np.arange(len(use)); Fa = ix[SK]; P = A[use]; n = len(P)
    jp = np.array([A[j['head']].mean(0) for j in JO]); jt = np.array([A[j['tail']].mean(0) for j in JO])
    seg = jt - jp; t = np.clip(np.einsum('vjd,jd->vj', P[:, None] - jp[None], seg) / (seg ** 2).sum(1), 0, 1); d = np.linalg.norm(P[:, None] - jp - t[..., None] * seg, axis=2); w = 1 / (d + .004) ** 4; w /= w.sum(1, keepdims=True)
    Y = P + w @ jm
    a, b, c = Fa.T; E = np.unique(np.sort(np.r_[np.c_[a, b], np.c_[b, c], np.c_[c, a]], 1), axis=0)
    Wt = sp.coo_matrix((np.ones(len(E)), E.T), shape=(n, n)); Wt = (Wt + Wt.T).tocsr(); deg = np.asarray(Wt.sum(1)).ravel(); L = sp.eye(n) - sp.diags(1 / deg) @ Wt; B = (L.T @ L).tocsr()
    # the face, known already
    hv = M['hv'][M['known']]; ht = np.einsum('nc,ncd->nd', M['bary'][M['known']], V[h[M['tri'][M['known']]]]); ok = (ix[hv] >= 0) & (sure[M['tri'][M['known']]] > 0).all(1); hv = ix[hv[ok]]; ht = ht[ok]; print('of the face', len(hv))
    # inside the mouth and the sockets there is nothing to lie on
    # (the map doesn't know the foot of the neck either, where that head ends: it is no inside)
    isin = np.zeros(len(A), bool); isin[M['hv'][~M['known']]] = True; inner = (isin & (A[:, 1] > 1.37))[use]
    q0 = V[gs]; ks = [(1/3, 1/3, 1/3), (2/3, 1/6, 1/6), (1/6, 2/3, 1/6), (1/6, 1/6, 2/3)]; q = np.concatenate([np.einsum('c,ncd->nd', k, q0) for k in ks]); N0 = vn(V, gs); qn = np.concatenate([unit(np.einsum('c,ncd->nd', k, N0[gs])) for k in ks]); tree = cKDTree(q)
    for it, lam in enumerate([60, 40, 25, 16, 10, 7, 5, 3, 2, 1.4, 1, .8, .6, .6]):
        nn = vn(Y, Fa); dd, ii = tree.query(Y, k=30); good = (qn[ii] * nn[:, None]).sum(2) > .55; f = good.argmax(1); j = ii[np.arange(n), f]; g = good.any(1) & (np.linalg.norm(q[j] - Y, axis=1) < max(.05 * .8 ** it, .008)) & ~inner
        w = g.astype(float); w[hv] = 0; nq = qn[j]; tang = .08; cd = np.zeros(n); cd[hv] = 6.
        H = [[None] * 3 for _ in range(3)]
        for a in range(3):
            for b in range(3):
                m = sp.diags(w * nq[:, a] * nq[:, b] * (1 - tang)); H[a][b] = m + sp.diags(w * tang + cd + 1e-6) + lam * B if a == b else m
        r = q[j] - P; rh = w[:, None] * ((r * nq).sum(1, keepdims=True) * nq * (1 - tang) + r * tang); t = np.zeros((n, 3)); t[hv] = ht - P[hv]; rh += cd[:, None] * t + 1e-6 * (Y - P)
        Y = P + sl.spsolve(sp.bmat(H).tocsc(), rh.T.reshape(-1)).reshape(3, n).T
        print(it, lam, 'on it', g.sum(), 'of', n, 'off mm', round(float(np.abs(((q[j] - Y) * nq).sum(1)[g]).mean() * 1e3), 3), flush=True)
    np.savez(out, use=use, Y=Y, P=P, V=V, PJ=PJ, inner=inner)
