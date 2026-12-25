//! A comb, fingers and gel, drawn over the hair by hand: the group in the Hair tab, and the stroke that
//! is being drawn. The hair is laid again once it is let go of.

use super::*;
use wundur_human::comb::{self, APART, SIZES, Stroke, Tool};
use wundur_render::glam::Vec2;

/// The group of these controls in the Hair tab.
pub const COMBING: &str = "Comb and gel";

/// The group of what kind of hair it is, whatever its cut.
pub const HAIR_TYPE: &str = "Hair type";

/// Each kind, what is said of it, and how wavy, curled, coarse and frizzy it is: how it falls comes
/// of that.
#[rustfmt::skip]
const TYPES: [(&str, &str, [f32; 4]); 7] = [
    ("As cut", "The hair the cut comes with", [0.0, 0.0, 0.0, 0.0]),
    ("Fine", "Limp: it hangs straight down and lies flat", [0.0, 0.0, -1.0, 0.0]),
    ("Coarse", "Stiff and thick: it stands away and keeps its shape", [0.0, 0.0, 1.0, 0.0]),
    ("Wavy", "Loose waves, a little shorter and fuller", [0.8, 0.15, 0.0, 0.0]),
    ("Curly", "Ringlets: they hang shorter and weigh less", [0.0, 0.55, 0.0, 0.15]),
    ("Coily", "Tight coils: they spring up and stand out", [0.0, 1.0, 0.2, 0.3]),
    ("Frizzy", "Many hairs go their own way, and take up room", [0.4, 0.2, 0.3, 1.0]),
];
const OF_TYPE: [&str; 4] = ["cut_wave", "cut_curl", "cut_coarse", "cut_frizz"];

pub struct State {
    tool: Option<Tool>,
    /// How far to each side it reaches, in degrees round the head.
    size: Entity<SliderState>,
    /// The other side of the head gets the same.
    both: bool,
    /// The stroke being drawn: where on the scalp, and where on the view.
    line: Vec<([f32; 2], Vec2)>,
    /// Drawn and let go of, until the hair is there.
    wait: bool,
    /// Where the pointer is on the head, and how far the tool reaches there (pixels).
    over: Option<(Vec2, f32)>,
}

impl State {
    pub fn new(subs: &mut Vec<Subscription>, cx: &mut Context<CharacterView>) -> State {
        let size = cx.new(|_| SliderState::new().min(SIZES.0).max(SIZES.1).step(1.0).default_value(SIZES.2));
        subs.push(cx.observe(&size, |_, _, cx| cx.notify()));
        State { tool: None, size, both: false, line: vec![], wait: false, over: None }
    }
}

/// Where on the scalp the view shows at `at`, and how many pixels a degree round the head is there.
pub fn scalp_at(f: &FaceAt, at: Vec2, view: (f32, f32)) -> Option<([f32; 2], f32)> {
    let mut near: Vec<(f32, Vec3, f32)> = f.scalp.iter().filter_map(|(way, p, out)| {
        // Hair stands off the skin.
        let p = *p + *out * 0.02;
        if out.dot((f.camera.eye - p).normalize_or_zero()) < 0.0 {
            return None;
        }
        let q = on_view(&f.camera, p, view)?;
        let deep = (p - f.camera.eye).length();
        // A head is about a tenth of a metre from its middle to its scalp.
        let degree = 0.11f32.to_radians() * view.1 * 0.5 / (f.camera.fov * 0.5).tan() / deep;
        Some((Vec2::new(q.x / px(1.0), q.y / px(1.0)).distance(at), *way, degree))
    }).collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    near.truncate(4);
    let (far, _, degree) = *near.first()?;
    // Beside the head it turns the view.
    if far > degree * 14.0 {
        return None;
    }
    let way: Vec3 = near.iter().map(|n| n.1 / (n.0 * n.0 + 1.0)).sum();
    Some((comb::place(way), degree))
}

impl CharacterView {
    /// Whether what they have on is hair that can be combed.
    fn combable(&self) -> bool {
        self.doc.wear.get("hair").is_some_and(|w| comb::holds(&w.id, &self.doc.settings))
    }

    pub(super) fn combing(&self) -> bool {
        self.combs.tool.is_some() && !self.simple && self.tab == Tab::Hair && self.clip.is_none() && self.combable()
    }

    fn set_tool(&mut self, tool: Option<Tool>, window: &mut Window, cx: &mut Context<Self>) {
        self.combs.tool = tool;
        (self.combs.line, self.combs.over) = (vec![], None);
        if tool.is_some() && self.clip.is_some() {
            self.choose(None, window, cx);
        }
        cx.notify();
    }

    fn on_scalp(&self, at: Point<Pixels>) -> Option<([f32; 2], Vec2, f32)> {
        let from = at - self.stage_at;
        let at = Vec2::new(from.x / px(1.0), from.y / px(1.0));
        let (place, degree) = scalp_at(self.matching.face.as_ref()?, at, self.view_size())?;
        Some((place, at, degree))
    }

    /// Begin a stroke, if that is on the head.
    pub(super) fn take_comb(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        if !self.combing() {
            return false;
        }
        let Some((place, on, _)) = self.on_scalp(at) else { return false };
        (self.combs.line, self.combs.wait) = (vec![(place, on)], false);
        cx.notify();
        true
    }

    pub(super) fn holds_comb(&self) -> bool {
        !self.combs.line.is_empty() && !self.combs.wait
    }

    pub(super) fn move_comb(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let on = self.on_scalp(at);
        self.combs.over = on.map(|(_, at, degree)| (at, degree * self.combs.size.read(cx).value().end()));
        if self.holds_comb()
            && let Some((place, on, _)) = on
            && self.combs.line.last().is_some_and(|l| comb::way(l.0).angle_between(comb::way(place)).to_degrees() >= APART)
        {
            self.combs.line.push((place, on));
        }
        cx.notify();
    }

    pub(super) fn let_go_comb(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tool) = self.combs.tool.filter(|_| self.holds_comb()) else { return };
        self.combs.wait = true;
        let stroke = Stroke { tool, size: self.combs.size.read(cx).value().end(), at: self.combs.line.iter().map(|l| l.0).collect() };
        self.style_hair(stroke, window, cx);
    }

    fn style_hair(&mut self, stroke: Stroke, window: &mut Window, cx: &mut Context<Self>) {
        let other = self.combs.both.then(|| stroke.mirrored());
        let was = self.doc.settings;
        let settings = was.comb(was.combed().and([stroke].into_iter().chain(other)));
        if settings == was {
            self.combs.line.clear();
            return cx.notify();
        }
        self.change(CharacterDoc { settings, ..self.doc.clone() }, window, cx);
    }

    /// The hair is as it was combed.
    pub(super) fn combed(&mut self) {
        if self.combs.wait {
            (self.combs.line, self.combs.wait) = (vec![], false);
        }
    }

    /// The stroke as it is drawn, as wide as it reaches, and the tool's ring at the pointer.
    pub(super) fn comb_lines(&self, cx: &Context<Self>) -> Option<Div> {
        if !self.combing() {
            return None;
        }
        let gel = self.combs.tool == Some(Tool::Gel);
        let color = if gel { cx.theme().blue } else { white() };
        let (line, over) = (self.combs.line.iter().map(|l| l.1).collect::<Vec<_>>(), self.combs.over);
        let wide = over.map_or(0.0, |o| o.1);
        let picture = canvas(|_, _, _| {}, move |bounds, _, window, _| {
            let mut draw = |pts: &[Vec2], alpha: f32, width: f32| {
                let at = |p: &Vec2| point(bounds.origin.x + px(p.x), bounds.origin.y + px(p.y));
                let [first, rest @ ..] = pts else { return };
                let mut b = PathBuilder::stroke(px(width));
                b.move_to(at(first));
                rest.iter().for_each(|p| b.line_to(at(p)));
                if let Ok(path) = b.build() {
                    window.paint_path(path, color.opacity(alpha));
                }
            };
            if line.len() > 1 {
                // The comb's teeth, closer together where it does less.
                for k in -3i32..=3 {
                    let off = k as f32 / 3.0 * 0.7 * wide;
                    let pts: Vec<Vec2> = (0..line.len()).map(|i| {
                        let to = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize_or_zero();
                        line[i] + to.perp() * off
                    }).collect();
                    draw(&pts, 0.85 - 0.2 * k.abs() as f32, 1.5);
                }
            }
            if let Some((at, r)) = over {
                let ring: Vec<Vec2> = (0..=40).map(|i| at + Vec2::from_angle(i as f32 / 40.0 * std::f32::consts::TAU) * r).collect();
                draw(&ring, 0.8, 1.5);
            }
        });
        Some(div().absolute().size_full().top_0().left_0().child(picture.size_full()))
    }

    fn set_type(&mut self, to: [f32; 4], window: &mut Window, cx: &mut Context<Self>) {
        let settings = OF_TYPE.iter().zip(to).fold(self.doc.settings, |s, (id, v)| s.with(id, v));
        self.change(CharacterDoc { settings, ..self.doc.clone() }, window, cx);
    }

    /// Hair drawn as shapes doesn't fall as hair does.
    fn strands_row(&self, id: &'static str, why: &'static str, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        rows.push(div().flex_none().px(px(6.)).text_xs().text_color(cx.theme().muted_foreground).child(why).into_any_element());
        let to = Button::new(id).ghost().xsmall().label("Make it single strands").on_click(cx.listener(|v, _, window, cx| {
            let settings = v.doc.settings.with("cut_real", 1.0).with("toon_hair", 0.0);
            v.change(CharacterDoc { settings, ..v.doc.clone() }, window, cx);
        }));
        rows.push(div().flex_none().flex().child(to).into_any_element());
    }

    /// The kinds of hair, each a click.
    pub(super) fn type_row(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        if !self.combable() {
            self.strands_row("cv-type-real", "Only hair of single strands falls as its type does.", rows, cx);
            return;
        }
        let now = OF_TYPE.map(|id| self.doc.settings.of(id));
        let buttons = TYPES.iter().enumerate().map(|(i, (name, tip, to))| {
            let on = now.iter().zip(to).all(|(a, b)| (a - b).abs() < 0.005);
            Button::new(("cv-hair-type", i)).ghost().xsmall().label(*name).selected(on).tooltip(*tip).on_click(cx.listener(move |v, _, window, cx| v.set_type(*to, window, cx)))
        });
        rows.push(div().flex_none().flex().flex_wrap().gap_1().children(buttons).into_any_element());
    }

    pub(super) fn comb_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let strokes = self.doc.settings.combed();
        let many = strokes.strokes().len();
        if self.doc.wear.get("hair").is_none_or(|w| !comb::could_hold(&w.id)) || !self.group(COMBING, many, &[], rows, cx) {
            return;
        }
        let muted = cx.theme().muted_foreground;
        let small = |t: &str| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(t.to_string()).into_any_element();
        if !self.combable() {
            self.strands_row("cv-comb-real", "Only hair of single strands can be combed.", rows, cx);
            return;
        }
        let tool = |id: &'static str, label: &'static str, tip: &'static str, t: Tool| {
            let on = self.combs.tool == Some(t);
            Button::new(id).ghost().xsmall().label(label).selected(on).tooltip(tip).on_click(cx.listener(move |v, _, window, cx| v.set_tool((!on).then_some(t), window, cx)))
        };
        let both = self.combs.both;
        let tools = div().flex_none().flex().flex_wrap().gap_1()
            .child(tool("cv-comb", "Comb", "Drag over the hair: it lies down, that way", Tool::Comb))
            .child(tool("cv-lift", "Lift", "Drag: it stands up from the roots, then goes over that way", Tool::Lift))
            .child(tool("cv-spike", "Spike", "Drag or click where it should stand in points", Tool::Spike))
            .child(tool("cv-gel", "Gel", "Drag or click where it should stick together and shine, styled as it is", Tool::Gel))
            .child(Button::new("cv-comb-both").ghost().xsmall().label("Both sides").selected(both).tooltip("The other side of the head gets the same").on_click(cx.listener(move |v, _, _, cx| {
                v.combs.both = !both;
                cx.notify();
            })));
        rows.push(tools.into_any_element());
        if self.combs.tool.is_some() {
            rows.push(self.slider_row("Size", &self.combs.size, format!("{:.0}", self.combs.size.read(cx).value().end()), false, cx).into_any_element());
            rows.push(small("Drag over the hair. Drag beside the head to turn the view."));
        }
        if many > 0 {
            let back = Button::new("cv-comb-back").ghost().xsmall().label("Take the last one back").on_click(cx.listener(|v, _, window, cx| {
                let all = v.doc.settings.combed().strokes();
                let settings = v.doc.settings.comb(comb::Combed::of(&all[..all.len() - 1]));
                v.change(CharacterDoc { settings, ..v.doc.clone() }, window, cx);
            }));
            let clear = Button::new("cv-comb-clear").ghost().xsmall().label("Clear").tooltip("The hair as its sliders have it").on_click(cx.listener(|v, _, window, cx| {
                v.change(CharacterDoc { settings: v.doc.settings.comb(Default::default()), ..v.doc.clone() }, window, cx);
            }));
            rows.push(div().flex_none().flex().flex_wrap().gap_1().child(back).child(clear).into_any_element());
        }
    }

    /// Tests and scripting: `comb on|lift|spike|gel|off`, `comb both on|off`, `comb size <degrees>`, `comb clear`,
    /// `comb type <name>`, `comb stroke <az> <el> <az> <el> …` (on the scalp), `comb drag <x> <y> <x> <y> …` (shares of the view).
    pub(super) fn comb_command(&mut self, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        let (what, rest) = arg.split_once(' ').unwrap_or((arg, ""));
        let numbers: Vec<f32> = rest.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        match what {
            "on" => self.set_tool(Some(Tool::Comb), window, cx),
            "gel" => self.set_tool(Some(Tool::Gel), window, cx),
            "lift" => self.set_tool(Some(Tool::Lift), window, cx),
            "spike" => self.set_tool(Some(Tool::Spike), window, cx),
            "off" => self.set_tool(None, window, cx),
            "type" => self.set_type(TYPES.iter().find(|t| t.0.eq_ignore_ascii_case(rest)).ok_or("no such type")?.2, window, cx),
            "both" => self.combs.both = rest != "off",
            "size" => {
                let to = *numbers.first().ok_or("no size")?;
                self.combs.size.update(cx, |s, cx| s.set_value(to, window, cx));
            }
            "clear" => self.change(CharacterDoc { settings: self.doc.settings.comb(Default::default()), ..self.doc.clone() }, window, cx),
            "stroke" if numbers.len() > 1 => {
                let stroke = Stroke { tool: self.combs.tool.unwrap_or(Tool::Comb), size: self.combs.size.read(cx).value().end(), at: numbers.as_chunks::<2>().0.to_vec() };
                self.style_hair(stroke, window, cx);
            }
            "drag" if numbers.len() > 3 => {
                let (w, h) = self.view_size();
                let at: Vec<Point<Pixels>> = numbers.as_chunks::<2>().0.iter().map(|p| self.stage_at + point(px(p[0] * w), px(p[1] * h))).collect();
                if !self.take_comb(at[0], cx) {
                    return Err("that isn't on the head, or there is no comb".into());
                }
                for l in at.windows(2) {
                    (1..=12).for_each(|i| self.move_comb(l[0] + (l[1] - l[0]) * (i as f32 / 12.0), cx));
                }
                self.let_go_comb(window, cx);
            }
            _ => return Err(format!("no comb {arg}")),
        }
        cx.notify();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Camera, FaceAt, Human, Settings, Vec2, Vec3, comb, on_view, px, scalp_at};

    #[test]
    fn what_is_pointed_at_on_the_head_is_found() {
        let mut human = Human::new(Settings::default().with("height", 0.4).with("head", 0.3));
        human.paint();
        let scalp = human.scalp();
        assert!(scalp.len() > 100, "{}", scalp.len());
        let view = (800.0, 600.0);
        for yaw in [0.0f32, 90.0, 180.0] {
            let (s, c) = yaw.to_radians().sin_cos();
            let top = scalp.iter().map(|p| p.1.y).fold(0.0, f32::max);
            let target = Vec3::new(0.0, top - 0.08, 0.0);
            let camera = Camera { eye: target + Vec3::new(s, 0.25, c) * 0.9, target, fov: 0.6, up: Vec3::Y };
            let f = FaceAt { camera, handles: vec![], pupils: [Vec3::ZERO; 2], scalp: scalp.clone() };
            let mut far = vec![];
            for (way, p, out) in &scalp {
                let p = *p + *out * 0.02;
                if out.dot((camera.eye - p).normalize()) < 0.5 {
                    continue;
                }
                let q = on_view(&camera, p, view).unwrap();
                let (at, _) = scalp_at(&f, Vec2::new(q.x / px(1.0), q.y / px(1.0)), view).expect("it is on the head");
                far.push(comb::way(at).angle_between(*way).to_degrees());
            }
            assert!(far.len() > 20 && far.iter().all(|d| *d < 8.0), "{yaw}: {} {:?}", far.len(), far.iter().copied().fold(0.0, f32::max));
            assert!(scalp_at(&f, Vec2::new(5.0, 5.0), view).is_none());
        }
    }
}
