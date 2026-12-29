"""Whole faces, as GNM's own sampler makes them: `faces.py <gnm_body.npz> <expression_decoder_model.npz> <out.npz>`.

The sampler (`gnm/shape/data/semantic_sampler` in its repository) turns a kind of face and some
numbers by lot into GNM's 383 expression numbers. Its mouths are far better than what its single
muscles add up to; its brows hardly move, so faces are finished with those. Of many tried, these are
the ones that say something clearly on different people. `pack.py` packs them."""
import sys
import numpy as np

# The kinds the sampler knows, in the order it knows them.
KINDS = ('surprise disgust suck compress_face stretch_face happy squint platysma blow funneler smile_wide corners_down '
         'pucker wink_left wink_right mouth_left mouth_right lips_roll_in snarl tongue_center').split()
# What a face is called here, its kind, and the lot it was drawn with.
CHOSEN = [('whole_grin', 'happy', 4), ('whole_smile', 'happy', 7), ('whole_glum', 'corners_down', 2), ('whole_sulk', 'corners_down', 1),
          ('whole_snarl', 'snarl', 3), ('whole_sneer', 'snarl', 7), ('whole_gasp', 'surprise', 2), ('whole_shock', 'surprise', 1)]

body, sampler, out = sys.argv[1:4]
basis = np.load(body, allow_pickle=False)['expression_basis']
net = np.load(sampler, allow_pickle=False)


def numbers(kind, lot):
    x = np.zeros(int(net['condition_dim']), 'f4')
    x[KINDS.index(kind)] = 1
    x = np.r_[np.random.default_rng(lot).standard_normal(int(net['latent_dim'])), x].astype('f4')
    for i, then in enumerate(net['activations']):
        x = x @ net[f'kernel_{i}'] + net[f'bias_{i}']
        if then == 'relu':
            x = np.maximum(x, 0)
    return x


moved = np.array([np.einsum('k,kvd->vd', numbers(kind, lot), basis) for _, kind, lot in CHOSEN], 'f4')
for (name, *_), m in zip(CHOSEN, moved):
    print(f'{name:12} moves {np.linalg.norm(m, axis=1).max() * 1e3:.1f} mm at most')
np.savez(out, names=np.array([c[0] for c in CHOSEN]), D=moved)
