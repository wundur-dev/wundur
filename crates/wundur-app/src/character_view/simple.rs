//! The simple view of the panel: who they are (a type) and how they are drawn (a style), both
//! chosen by picture, with the few sliders that matter most for the two. It changes nothing the
//! Advanced view doesn't have, and says what was changed there.

use super::*;
use crate::character_cast::{name, types};
use std::sync::OnceLock;
use wundur_human::kinds::{self, ALWAYS, ENDS, KINDS, Recipe, is_type};

const PEOPLE: &str = "People to start from";
const BODY: &str = "Body";
const HAIRCUT: &str = "Haircut";
const PERSON: &str = "Person";
const HAIR_AND_EYES: &str = "Hair and eyes";
const CLOTHES: &str = "Clothes";
/// What was changed in the other view, by hand.
pub const BESIDES: &str = "Also changed, in Advanced";
/// What sliders are called here, where nothing over them says what they are of.
const NAMES: [(&str, &str); 31] = [
    ("ear_point", "Ears pointed"), ("ear_long", "Ears long"), ("ear_back", "Ears swept back"), ("ear_side", "Ears to the sides"), ("ear_large", "Ears tiny / huge"), ("ear_broad", "Ears broad"), ("ear_lobe", "Ear lobes"),
    ("tusk_long", "Tusks"), ("tusk_thick", "Tusks thick"), ("fang_long", "Fangs"),
    ("horn_long", "Horns"), ("horn_middle", "One horn"), ("horn_thick", "Horns thick"), ("horn_curl", "Horns curled"), ("horn_side", "Horns to the sides"), ("horn_light", "Horns dark / light"),
    ("tail_long", "Tail"), ("tail_spade", "Tail with an arrow"),
    ("skin_color", "Skin colour"), ("skin_hue", "Skin's hue"), ("skin_vivid", "Skin vivid"), ("skin_light", "Skin dark / light"), ("drained", "Drained of blood"), ("cheeks", "Cheeks thin / full"), ("head_forward", "Head forward"), ("shoulder_roll", "Shoulders rolled / back"),
    ("eye_size", "Eyes"), ("nose_width", "Nose width"), ("mouth_width", "Mouth width"), ("beard", "Beard"), ("weight", "Weight"),
];

fn called(s: &'static Setting) -> std::borrow::Cow<'static, str> {
    if let Some(n) = NAMES.iter().find(|n| n.0 == s.id) {
        return n.1.into();
    }
    let of = match s.group {
        "Ear shape" => "Ears",
        "Horns" => "Horns",
        "Tusks and fangs" => "Teeth",
        "Tail" => "Tail",
        "Undercut" | "Hair shape" | "Hair position" | "Hair cut and colour" => "Hair",
        "Facial hair" => "Beard",
        "Skin colour" => "Skin",
        "Painted face" => "Paint",
        _ => return s.label.into(),
    };
    if s.label.starts_with(of) { s.label.into() } else { format!("{of}: {}{}", s.label[..1].to_lowercase(), &s.label[1..]).into() }
}

/// The group of a type of the person's own.
const OWN: &str = "Your type";

const PICTURES: [(&str, &[u8]); 56] = [
    ("person-nora", include_bytes!("../../assets/character/person-nora.png")),
    ("person-amara", include_bytes!("../../assets/character/person-amara.png")),
    ("person-mei", include_bytes!("../../assets/character/person-mei.png")),
    ("person-lucia", include_bytes!("../../assets/character/person-lucia.png")),
    ("person-ingrid", include_bytes!("../../assets/character/person-ingrid.png")),
    ("person-priya", include_bytes!("../../assets/character/person-priya.png")),
    ("person-daniel", include_bytes!("../../assets/character/person-daniel.png")),
    ("person-kofi", include_bytes!("../../assets/character/person-kofi.png")),
    ("person-kenji", include_bytes!("../../assets/character/person-kenji.png")),
    ("person-omar", include_bytes!("../../assets/character/person-omar.png")),
    ("person-walter", include_bytes!("../../assets/character/person-walter.png")),
    ("person-jonas", include_bytes!("../../assets/character/person-jonas.png")),
    ("cut-crop", include_bytes!("../../assets/character/cut-crop.png")),
    ("cut-textured", include_bytes!("../../assets/character/cut-textured.png")),
    ("cut-fade", include_bytes!("../../assets/character/cut-fade.png")),
    ("cut-buzz", include_bytes!("../../assets/character/cut-buzz.png")),
    ("cut-curly-fade", include_bytes!("../../assets/character/cut-curly-fade.png")),
    ("cut-short-curls", include_bytes!("../../assets/character/cut-short-curls.png")),
    ("cut-afro", include_bytes!("../../assets/character/cut-afro.png")),
    ("cut-side-part", include_bytes!("../../assets/character/cut-side-part.png")),
    ("cut-slick", include_bytes!("../../assets/character/cut-slick.png")),
    ("cut-swept", include_bytes!("../../assets/character/cut-swept.png")),
    ("cut-bob", include_bytes!("../../assets/character/cut-bob.png")),
    ("cut-fringe", include_bytes!("../../assets/character/cut-fringe.png")),
    ("cut-curly-bob", include_bytes!("../../assets/character/cut-curly-bob.png")),
    ("cut-long", include_bytes!("../../assets/character/cut-long.png")),
    ("cut-waves", include_bytes!("../../assets/character/cut-waves.png")),
    ("cut-undercut", include_bytes!("../../assets/character/cut-undercut.png")),
    ("cut-long-curls", include_bytes!("../../assets/character/cut-long-curls.png")),
    ("slim-woman", include_bytes!("../../assets/character/body-slim-woman.png")),
    ("slim-man", include_bytes!("../../assets/character/body-slim-man.png")),
    ("average-woman", include_bytes!("../../assets/character/body-average-woman.png")),
    ("average-man", include_bytes!("../../assets/character/body-average-man.png")),
    ("athletic-woman", include_bytes!("../../assets/character/body-athletic-woman.png")),
    ("athletic-man", include_bytes!("../../assets/character/body-athletic-man.png")),
    ("strong-woman", include_bytes!("../../assets/character/body-strong-woman.png")),
    ("strong-man", include_bytes!("../../assets/character/body-strong-man.png")),
    ("curvy-woman", include_bytes!("../../assets/character/body-curvy-woman.png")),
    ("curvy-man", include_bytes!("../../assets/character/body-curvy-man.png")),
    ("broad-woman", include_bytes!("../../assets/character/body-broad-woman.png")),
    ("broad-man", include_bytes!("../../assets/character/body-broad-man.png")),
    ("full-woman", include_bytes!("../../assets/character/body-full-woman.png")),
    ("full-man", include_bytes!("../../assets/character/body-full-man.png")),
    ("heavy-woman", include_bytes!("../../assets/character/body-heavy-woman.png")),
    ("heavy-man", include_bytes!("../../assets/character/body-heavy-man.png")),
    ("human", include_bytes!("../../assets/character/type-human.png")),
    ("elf", include_bytes!("../../assets/character/type-elf.png")),
    ("orc", include_bytes!("../../assets/character/type-orc.png")),
    ("demon", include_bytes!("../../assets/character/type-demon.png")),
    ("undead", include_bytes!("../../assets/character/type-undead.png")),
    ("realistic", include_bytes!("../../assets/character/style-realistic.png")),
    ("painted", include_bytes!("../../assets/character/style-painted.png")),
    ("comic", include_bytes!("../../assets/character/style-comic.png")),
    ("noir", include_bytes!("../../assets/character/style-noir.png")),
    ("film", include_bytes!("../../assets/character/style-film.png")),
    ("saturday", include_bytes!("../../assets/character/style-saturday.png")),
];

/// A haircut's name where its whole one doesn't fit under its picture.
fn short(c: &people::Haircut) -> &'static str {
    match c.id {
        "short-curls" => "Curls",
        "slick" => "Slicked",
        "swept" => "Swept",
        "fringe" => "Fringe",
        _ => c.name,
    }
}

fn picture(id: &str) -> Option<Arc<Image>> {
    static ALL: OnceLock<Vec<Arc<Image>>> = OnceLock::new();
    let all = ALL.get_or_init(|| PICTURES.iter().map(|p| Arc::new(Image::from_bytes(ImageFormat::Png, p.1.to_vec()))).collect());
    Some(all[PICTURES.iter().position(|p| p.0 == id)?].clone())
}

impl CharacterView {
    /// Whether a tab of the Advanced view is what is shown.
    pub(super) fn at_tab(&self, tab: Tab) -> bool {
        !self.simple && self.tab == tab && !self.changed_only && self.query.trim().is_empty()
    }

    /// Go from one view to the other; the next character opens in the one last used.
    pub(super) fn show_simple(&mut self, simple: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.query.is_empty() {
            self.find.update(cx, |s, cx| s.set_value("", window, cx));
            self.query.clear();
        }
        (self.simple, self.changed_only) = (simple, false);
        if let Some(settings) = cx.try_global::<crate::AppSettings>().map(|s| s.0.clone())
            && settings.borrow().character_advanced == simple
        {
            settings.borrow_mut().character_advanced = !simple;
            let _ = settings.borrow().save();
        }
        self.find_looks(cx);
        // What is over the picture comes and goes with its tab.
        self.request(cx);
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    /// Make them another type, as much of it as there was of the last: a step to undo.
    pub(super) fn make(&mut self, to: &Recipe, window: &mut Window, cx: &mut Context<Self>) {
        let much = self.doc.kind.as_ref().map_or(1.0, |k| if k.much > 0.0 { k.much } else { 1.0 });
        self.note = None;
        self.change(self.doc.typed(to, much), window, cx);
    }

    /// More or less of their type, while its slider is dragged.
    pub(super) fn have_much(&mut self, much: f32, window: &mut Window, cx: &mut Context<Self>) {
        let doc = self.doc.with_much(much);
        if doc == self.doc {
            return;
        }
        let was = std::mem::replace(&mut self.doc, doc);
        self.before.get_or_insert(was);
        self.note = None;
        let moved: Vec<&str> = self.doc.kind.iter().flat_map(|k| k.sets()).collect();
        for (s, state) in SLIDERS.iter().zip(&self.sliders).filter(|s| moved.contains(&s.0.id)) {
            let at = self.doc.settings.of(s.id);
            state.update(cx, |x, cx| x.set_value(at, window, cx));
        }
        self.request(cx);
        cx.notify();
    }

    /// Give them a ready-made body: a step to undo.
    fn embody(&mut self, to: &bodies::Figure, window: &mut Window, cx: &mut Context<Self>) {
        self.note = None;
        self.change(CharacterDoc { settings: to.on(self.doc.settings), ..self.doc.clone() }, window, cx);
    }

    /// Put a ready-made person in the place of whoever is here: a step to undo.
    fn become_one(&mut self, to: &people::Person, window: &mut Window, cx: &mut Context<Self>) {
        self.change(to.instead_of(&self.doc), window, cx);
        self.note = Some(format!("{}: {}. Everything about them can be changed; undo brings back who was here.", to.name, to.says));
        cx.notify();
    }

    /// Cut their hair so, in the colour it is: a step to undo.
    fn cut_hair(&mut self, to: &people::Haircut, window: &mut Window, cx: &mut Context<Self>) {
        self.note = None;
        self.change(to.on(&self.doc), window, cx);
    }

    pub(super) fn someone_else(&mut self, seed: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.change(self.doc.another(seed), window, cx);
        self.note = Some("Someone else, drawn and dressed the same. Undo brings back who was here.".into());
        cx.notify();
    }

    fn pick_type_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picked = cx.prompt_for_new_path(&self.dir(), Some(&format!("{}{ENDS}", name(&self.path))));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(to))) = picked.await else { return };
            let _ = this.update(cx, |v, cx| v.save_type(to, cx));
        })
        .detach();
    }

    /// Write whoever this is as a type.
    pub(super) fn save_type(&mut self, chosen: PathBuf, cx: &mut Context<Self>) {
        let to = if is_type(&chosen) {
            chosen.clone()
        } else {
            let n = chosen.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let n = n.strip_suffix(".json").unwrap_or(&n).trim_end_matches(".type");
            chosen.with_file_name(format!("{n}{ENDS}"))
        };
        let made = Recipe::from(&name(&to), &self.doc.settings);
        // Only the name as it was typed was asked about.
        self.note = Some(if to != chosen && to.exists() {
            format!("{} exists already: choose another name.", name(&to))
        } else if made.is_empty() {
            "Everything is average: there is nothing to make a type of yet.".into()
        } else {
            match made.write(&to) {
                Ok(()) => format!("Saved the type {}.", name(&to)),
                Err(e) => format!("Couldn't save the type: {e}"),
            }
        });
        self.find_looks(cx);
    }

    /// The group for what matters most to their type.
    fn kind_group(&self) -> &'static str {
        match &self.doc.kind {
            None => KINDS[0].name,
            Some(k) => kinds::kind(&k.name).map_or(OWN, |k| k.name),
        }
    }

    /// Every slider the simple view has, but for those only listed as changed elsewhere.
    fn simple_ids(&self) -> Vec<&'static str> {
        ALWAYS.into_iter().chain(self.doc.foremost()).collect()
    }

    /// The sliders it shows open.
    pub(super) fn simple_sliders(&self) -> Vec<&'static str> {
        let open = |g: &str| !self.folded.contains(&g);
        let mut out = vec![];
        if open(PERSON) {
            out.extend(ALWAYS);
        }
        if open(self.kind_group()) {
            out.extend(self.doc.foremost());
        }
        if open(BESIDES) {
            out.extend(self.doc.moved_besides(&self.simple_ids()));
        }
        out
    }

    /// A picture to choose, with its name, `across` in a row.
    fn tile(&self, key: String, label: &'static str, id: &str, on: bool, across: f32, cx: &Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let (border, ring, hover) = (theme.border, theme.ring, theme.secondary_hover);
        div()
            .id(SharedString::from(key))
            .w(relative(1.0 / across))
            .p(px(2.))
            .cursor_pointer()
            .child(
                div()
                    .rounded(px(5.))
                    .border_1()
                    .overflow_hidden()
                    .border_color(if on { ring } else { border })
                    .when(on, |d| d.bg(ring.opacity(0.16)))
                    .hover(|d| d.bg(hover))
                    .children(picture(id).map(|p| div().w_full().aspect_square().child(img(p).size_full().rounded_t(px(4.)))))
                    .child(div().py(px(1.)).text_xs().text_center().truncate().child(label)),
            )
    }

    fn grid() -> Div {
        div().flex_none().px(px(4.)).flex().flex_wrap()
    }

    pub(super) fn simple_rows(&self, rows: &mut Vec<AnyElement>, cx: &mut Context<Self>) {
        let muted = cx.theme().muted_foreground;
        let small = |text: String| div().flex_none().px(px(6.)).text_xs().text_color(muted).child(text).into_any_element();
        if self.group(PEOPLE, people::PEOPLE.len(), &[], rows, cx) {
            let tiles = people::PEOPLE.iter().map(|p| {
                self.tile(format!("cv-person-{}", p.id), p.name, &format!("person-{}", p.id), p.is(&self.doc), 6.0, cx).tooltip(move |window, cx| Tooltip::new(p.says).build(window, cx)).on_click(cx.listener(move |v, _, window, cx| v.become_one(p, window, cx)))
            });
            rows.push(Self::grid().children(tiles).into_any_element());
        }
        let of = self.doc.kind.as_ref().map(|k| k.name.clone());
        if self.group("Type", KINDS.len() + self.world.types.len(), &[], rows, cx) {
            let tiles = KINDS.iter().map(|k| {
                let on = of.as_deref().map_or(k.sets.is_empty(), |n| n.eq_ignore_ascii_case(k.name));
                self.tile(format!("cv-type-{}", k.id), k.name, k.id, on, KINDS.len() as f32, cx).on_click(cx.listener(move |v, _, window, cx| v.make(&Recipe::of(k), window, cx)))
            });
            rows.push(Self::grid().children(tiles).into_any_element());
            if !self.world.types.is_empty() {
                let own = self.world.types.iter().enumerate().map(|(i, (_, r))| {
                    let (r, on) = (r.clone(), of.as_ref() == Some(&r.name));
                    Button::new(("cv-type-own", i)).ghost().xsmall().label(r.name.clone()).selected(on).on_click(cx.listener(move |v, _, window, cx| v.make(&r, window, cx)))
                });
                rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(own).into_any_element());
            }
            if let Some(k) = &self.doc.kind {
                rows.push(self.slider_row(&format!("How {}", k.name.to_lowercase()), &self.much, format!("{:.0}", k.much * 100.0), false, cx).into_any_element());
            }
            let other = Button::new("cv-another").ghost().xsmall().label("Another one like it").tooltip("Someone else of the same type and sex, drawn and dressed the same. Undo brings this one back").on_click(cx.listener(|v, _, window, cx| {
                let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos() as u64);
                v.someone_else(now, window, cx);
            }));
            let save = Button::new("cv-type-save").ghost().xsmall().label("Save as a type…").tooltip("Make a type of whoever this is, to start others from").on_click(cx.listener(|v, _, window, cx| v.pick_type_file(window, cx)));
            rows.push(div().flex_none().px(px(6.)).pt_1().flex().flex_wrap().gap_1().child(other).child(save).into_any_element());
        }
        if self.group(BODY, bodies::FIGURES.len(), &[], rows, cx) {
            let sex = if self.doc.settings.of("masculine") >= 0.5 { "man" } else { "woman" };
            let now = bodies::of(&self.doc.settings).map(|f| f.id);
            let tiles = bodies::FIGURES.iter().map(|f| {
                self.tile(format!("cv-body-{}", f.id), f.name, &format!("{}-{sex}", f.id), now == Some(f.id), 4.0, cx).tooltip(move |window, cx| Tooltip::new(f.says).build(window, cx)).on_click(cx.listener(move |v, _, window, cx| v.embody(f, window, cx)))
            });
            rows.push(Self::grid().children(tiles).into_any_element());
        }
        if self.group(HAIRCUT, people::HAIRCUTS.len(), &[], rows, cx) {
            let now = people::cut_of(&self.doc).map(|c| c.id);
            let tiles = people::HAIRCUTS.iter().map(|c| {
                self.tile(format!("cv-cut-{}", c.id), short(c), &format!("cut-{}", c.id), now == Some(c.id), 4.0, cx).tooltip(move |window, cx| Tooltip::new(c.name).build(window, cx)).on_click(cx.listener(move |v, _, window, cx| v.cut_hair(c, window, cx)))
            });
            rows.push(Self::grid().children(tiles).into_any_element());
        }
        if self.group("Style", kinds::STYLES.len() + self.world.looks().len(), &[], rows, cx) {
            let tiles = kinds::STYLES.iter().map(|s| {
                self.tile(format!("cv-draw-{}", s.id), s.name, s.id, self.doc.is_styled(s), 3.0, cx).on_click(cx.listener(move |v, _, window, cx| v.change(v.doc.styled(s), window, cx)))
            });
            rows.push(Self::grid().children(tiles).into_any_element());
            if !self.world.looks().is_empty() {
                let own = self.world.looks().iter().enumerate().map(|(i, (path, look))| {
                    let on = self.doc.drawn(look) == self.doc;
                    Button::new(("cv-draw-own", i)).ghost().xsmall().label(name(path)).selected(on).on_click(cx.listener(move |v, _, window, cx| v.give_look(i, false, window, cx)))
                });
                rows.push(div().flex_none().px(px(6.)).flex().flex_wrap().gap_1().children(own).into_any_element());
            }
        }
        let limits = limited(&self.doc.settings);
        let sliders = |ids: &[&'static str], rows: &mut Vec<AnyElement>, cx: &mut Context<Self>| {
            rows.extend(ids.iter().filter_map(|id| wundur_human::doc::slider(id)).map(|s| self.setting_row_as(&called(s), s, limits.held.contains(&s.id), cx).into_any_element()));
        };
        if self.group(PERSON, ALWAYS.len(), &[], rows, cx) {
            sliders(&ALWAYS, rows, cx);
        }
        let foremost = self.doc.foremost();
        if self.group(self.kind_group(), foremost.len(), &[], rows, cx) {
            sliders(&foremost, rows, cx);
        }
        for (title, slots) in [(HAIR_AND_EYES, &["hair", "brows", "eyes"][..]), (CLOTHES, &["top", "bottom", "outer", "whole", "shoes", "hat", "mask", "eyewear"][..])] {
            if self.group(title, slots.len(), &[], rows, cx) {
                for i in slots.iter().filter_map(|s| SLOTS.iter().position(|x| x.0 == *s)) {
                    rows.push(self.slot_row(i, cx).into_any_element());
                }
            }
        }
        self.credit_rows(rows, cx);
        // Nothing is hidden without a word.
        let besides = self.doc.moved_besides(&self.simple_ids());
        let (inks, shaped) = (self.doc.tattoos.len(), self.doc.settings.unshaped() != self.doc.settings);
        if besides.len() + inks + usize::from(shaped) > 0 && self.group(BESIDES, besides.len() + inks + usize::from(shaped), &[], rows, cx) {
            let mut there = |key: &'static str, text: String, tab: Tab, open: &'static str, cx: &mut Context<Self>| {
                let go = Button::new(key).ghost().xsmall().label("Open").on_click(cx.listener(move |v, _, window, cx| {
                    v.folded.retain(|g| *g != open);
                    v.open_tab(tab, window, cx);
                }));
                rows.push(div().flex_none().px(px(6.)).flex().items_center().gap_1().child(div().flex_1().min_w_0().truncate().child(text)).child(go).into_any_element());
            };
            if inks > 0 {
                there("cv-besides-inks", format!("{inks} of tattoos and wounds"), Tab::Skin, inking::INKS, cx);
            }
            if shaped {
                there("cv-besides-shape", "The face, shaped by hand".into(), Tab::Face, matching::SHAPE, cx);
            }
            sliders(&besides, rows, cx);
        } else if besides.is_empty() && inks == 0 && !shaped {
            let all = SLIDERS.iter().filter(|s| if s.group == wundur_human::GOOGLES { self.is_googles() && s.id != "gnm" } else { true }).count();
            rows.push(div().pt_2().child(small(format!("Everything else, {all} sliders in all, is in Advanced."))).into_any_element());
        }
    }

    /// `type <name>` (one of its own too), `type save <path>`, `body <name>`, `person <name>`,
    /// `haircut <name>`, `much <0 to 1>`, `another <number>`,
    /// `draw <style>`, `simple on|off`.
    pub(super) fn simple_command(&mut self, cmd: &str, arg: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        match cmd {
            "simple" => self.show_simple(arg != "off", window, cx),
            "type" => {
                if let Some(path) = arg.strip_prefix("save ") {
                    self.save_type(path.trim().into(), cx);
                    return Ok(());
                }
                let own = types(&self.dir()).into_iter().map(|t| t.1).find(|r| r.name.eq_ignore_ascii_case(arg));
                let r = own.or_else(|| kinds::kind(arg).map(Recipe::of)).ok_or_else(|| format!("no type {arg}"))?;
                self.make(&r, window, cx);
            }
            "body" => {
                let f = bodies::figure(arg).ok_or_else(|| format!("no body {arg}"))?;
                self.embody(f, window, cx);
            }
            "person" => {
                let p = people::person(arg).ok_or_else(|| format!("no person {arg}"))?;
                self.become_one(p, window, cx);
            }
            "haircut" => {
                let c = people::haircut(arg).ok_or_else(|| format!("no haircut {arg}"))?;
                self.cut_hair(c, window, cx);
            }
            "much" => {
                let much: f32 = arg.parse().map_err(|_| format!("no number in {arg}"))?;
                self.much.update(cx, |s, cx| s.set_value(much, window, cx));
                self.have_much(much, window, cx);
                self.let_go(cx);
            }
            "another" => self.someone_else(arg.parse().unwrap_or(1), window, cx),
            _ => {
                let s = kinds::style(arg).ok_or_else(|| format!("no style {arg}"))?;
                self.change(self.doc.styled(s), window, cx);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{PICTURES, bodies, kinds, people, picture, KINDS};

    #[test]
    fn every_tile_has_its_picture() {
        let bodies = bodies::FIGURES.iter().flat_map(|f| ["woman", "man"].map(|s| format!("{}-{s}", f.id)));
        let ids = bodies.chain(people::PEOPLE.iter().map(|p| format!("person-{}", p.id))).chain(people::HAIRCUTS.iter().map(|c| format!("cut-{}", c.id))).chain(KINDS.iter().map(|k| k.id.to_string())).chain(kinds::STYLES.iter().map(|s| s.id.to_string()));
        let ids: Vec<String> = ids.collect();
        ids.iter().for_each(|id| assert!(picture(id).is_some(), "{id}"));
        assert_eq!(ids.len(), PICTURES.len());
    }
}
