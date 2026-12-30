"""Google's GNM head (https://github.com/google/GNM, Apache License 2.0), read from the four files it comes in.

They were downloaded, so they are read as data only: nothing in them is run.
"""

from pathlib import Path

import numpy as np

# The head and 68 movements of its face, each with a name, most of them one muscle's.
NAMED = 'gnm_openxr_head.npz'
# The same head, how heads differ, and the 383 movements without names which the sampler mixes.
HEAD = 'gnm_head.npz'
# The sampler: a small network that makes the mix for a kind of face out of random numbers.
SAMPLER = 'expression_decoder_model.npz'
# 68 marks on the face, each between three of its places.
MARKS = 'head_sparse_68.txt'

# The kinds of face the sampler knows, in its order.
KINDS = ('surprise', 'disgust', 'suck', 'compress', 'stretch', 'happy', 'squint', 'platysma', 'blow', 'funneler',
         'smile_wide', 'corners_down', 'pucker', 'wink_left', 'wink_right', 'mouth_left', 'mouth_right',
         'lips_roll_in', 'snarl', 'tongue')

OTHER_SIDE = {'l': 'r', 'left': 'right', 'lb': 'rb', 'lt': 'rt'}
OTHER_SIDE |= {b: a for a, b in OTHER_SIDE.items()}


def mirrored(name):
    """What a movement is called on the other side of the face: its own name, if it is one of both sides."""
    return '_'.join(OTHER_SIDE.get(word, word) for word in name.split('_'))


class Gnm:
    """Google's head at rest, how heads differ, and how a face moves. In metres."""

    def __init__(self, folder):
        named, head, self.sampler = (self._arrays(Path(folder) / name) for name in (NAMED, HEAD, SAMPLER))
        self.at = head['template_vertex_positions'].astype(float)
        self.triangles = head['triangles']
        # Which places are of the lips, the teeth and so on, by the part's name.
        self.parts = dict(zip(head['vertex_group_names'].tolist(), head['vertex_groups'] > 0.5))
        self.skin = self.triangles[self.parts['skin'][self.triangles].all(1)]
        # The place on the other side of the face for each.
        self.mirror = head['mirror_indices']
        # How heads differ in shape, each as far as one in three people is (one standard deviation). The eyes'
        # and the teeth's own differences come after these, and are left out.
        of_heads = [name.startswith('head_') for name in head['identity_names'].tolist()]
        self.heads = head['vertex_identity_basis'][of_heads].astype(float)
        self.names = named['expression_names'].tolist()
        self.moves = named['expression_basis'].astype(float)
        self.free_moves = head['expression_basis']
        self.marks = self._marks(Path(folder) / MARKS)

    @staticmethod
    def _found(path):
        """The path, if there is something."""
        if not path.exists():
            raise SystemExit(f'{path.name} is not in {path.parent}: README.md says where to download it.')
        return path

    def _arrays(self, path):
        """What is in one of the .npz files, by name."""
        with np.load(self._found(path), allow_pickle=False) as file:
            return {name: file[name] for name in file.files}

    def _marks(self, path):
        """Each mark's three places, and how much it has of each."""
        lines = [line.split() for line in self._found(path).read_text().splitlines() if line.strip()]
        return [(np.array(line[0::2], int), np.array(line[1::2], float)) for line in lines if line[0][0] != '#']

    def faces(self, kind, numbers):
        """The sampler's faces of one kind: how much of each of the 383 movements each has. `numbers`: (faces,
        64), at random; all 0 is the plainest of that kind."""
        x = np.zeros((len(numbers), len(self.sampler['kernel_0'])), np.float32)
        x[:, :numbers.shape[1]] = numbers
        x[:, int(self.sampler['latent_dim']) + KINDS.index(kind)] = 1
        layers = len(self.sampler['activations'])
        for i in range(layers):
            x = x @ self.sampler[f'kernel_{i}'] + self.sampler[f'bias_{i}']
            if i < layers - 1:
                x = np.maximum(x, 0)
        return x

    def moved(self, faces, of=slice(None)):
        """How far those faces' places go: (faces, places, 3). `of`: only these places."""
        return np.einsum('ne,evd->nvd', faces, self.free_moves[:, of]).astype(float)
