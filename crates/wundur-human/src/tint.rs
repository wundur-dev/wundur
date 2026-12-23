//! Skin of any colour: another hue laid over what a person's is, nearly black or white, or with
//! the blood gone from it. Lines, freckles and the shade in hollows stay, as each texel keeps how
//! light it is beside the rest.

use crate::doc::Settings;

/// The "Skin colour" sliders.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Tint {
    much: f32,
    hue: f32,
    vivid: f32,
    light: f32,
    drained: f32,
}

fn luma(c: [f32; 3]) -> f32 {
    c[0] * 0.3 + c[1] * 0.59 + c[2] * 0.11
}

impl Tint {
    pub fn of(s: &Settings) -> Tint {
        let mut t = Tint { much: s.of("skin_color"), light: s.of("skin_light"), drained: s.of("drained"), ..Tint::default() };
        if t.much > 0.0 {
            // Which colour matters once there is some of it.
            (t.hue, t.vivid) = (s.of("skin_hue"), s.of("skin_vivid"));
        }
        t
    }

    pub fn is_any(&self) -> bool {
        *self != Tint::default()
    }

    /// The colour wanted, before it is made as light as the skin.
    fn wanted(&self) -> [f32; 3] {
        let h = self.hue / 60.0;
        let pure = [(h - 3.0).abs() - 1.0, 2.0 - (h - 2.0).abs(), 2.0 - (h - 4.0).abs()].map(|c| c.clamp(0.0, 1.0));
        pure.map(|c| 1.0 - self.vivid * (1.0 - c))
    }

    /// Colour a picture of skin, `wide` texels wide, where `bare` says it is. `usual` is a place
    /// on it with nothing on.
    pub fn paint(&self, px: &mut [u8], usual: (usize, usize), wide: usize, bare: impl Fn(usize) -> f32 + Sync) {
        let px = px.as_chunks_mut::<4>().0;
        const R: usize = 12;
        let mut skin = [0.0f32; 3];
        for y in usual.1 - R..usual.1 + R {
            for x in usual.0 - R..usual.0 + R {
                (0..3).for_each(|c| skin[c] += px[y * wide + x][c] as f32 / 255.0 / (4 * R * R) as f32);
            }
        }
        let wanted = self.wanted();
        let run = px.len().div_ceil(8).max(1);
        std::thread::scope(|s| {
            for (n, part) in px.chunks_mut(run).enumerate() {
                let bare = &bare;
                s.spawn(move || {
                    for (i, p) in part.iter_mut().enumerate() {
                        let k = bare(n * run + i);
                        if k > 0.0 {
                            let was = [0, 1, 2].map(|c| p[c] as f32 / 255.0);
                            let to = self.one(was, skin, wanted);
                            (0..3).for_each(|c| p[c] = ((was[c] + (to[c] - was[c]) * k) * 255.0).round().clamp(0.0, 255.0) as u8);
                        }
                    }
                });
            }
        });
    }

    /// One colour of it, `skin` being the usual one.
    fn one(&self, mut c: [f32; 3], skin: [f32; 3], wanted: [f32; 3]) -> [f32; 3] {
        let usual = luma(skin).max(0.02);
        // How each differs from grey, as a share of how light it is.
        let own = skin.map(|x| x / usual - 1.0);
        if self.drained > 0.0 {
            let l = luma(c).max(1e-3);
            let mine = c.map(|x| x / l - 1.0);
            // Lips and cheeks are redder than the rest and darker for it.
            let blood = ((mine[0] - mine[1]) - (own[0] - own[1])).clamp(0.0, 1.0);
            let l = l * (1.0 + 0.45 * self.drained * blood);
            c = [0, 1, 2].map(|i| l * (1.0 + mine[i] + (own[i] * 0.22 + (mine[i] - own[i]) * 0.12 - mine[i]) * self.drained));
        }
        if self.light < 0.0 {
            // As dark, whatever it was.
            let k = usual.min(0.1) / usual;
            c = c.map(|x| x * (1.0 + (k - 1.0) * -self.light));
        } else if self.light > 0.0 {
            // Blotches that hardly show on dark skin aren't made that much stronger.
            let even = (luma(c) / usual).clamp(0.05, 4.0).powf(-0.4);
            let k = 1.0 + ((0.88 / usual).max(1.0) * even - 1.0) * self.light;
            // What would be lighter than white nears it instead.
            const FROM: f32 = 0.8;
            c = c.map(|x| {
                let y = x * k;
                let soft = if y > FROM { FROM + (1.0 - FROM) * (1.0 - (-(y - FROM) / (1.0 - FROM)).exp()) } else { y };
                y.min(1.0) + (soft - y.min(1.0)) * self.light
            });
            // And white has little colour left.
            let l = luma(c);
            c = c.map(|x| l + (x - l) * (1.0 - 0.65 * self.light));
        }
        if self.much > 0.0 {
            let l = luma(c);
            let k = l / luma(wanted);
            let mut to = wanted.map(|x| x * k);
            // Too light to be that vivid: less vivid, and as light.
            let top = to.iter().fold(0.0f32, |a, b| a.max(*b));
            if top > 1.0 {
                let less = (1.0 - l) / (top - l);
                to = to.map(|x| l + (x - l) * less);
            }
            // Some of what differs in colour still does: lips, knuckles, freckles.
            let stays = [0, 1, 2].map(|i| (c[i] - l - own[i] * l) * 0.3);
            c = [0, 1, 2].map(|i| c[i] + (to[i] + stays[i] - c[i]) * self.much);
        }
        c
    }
}
