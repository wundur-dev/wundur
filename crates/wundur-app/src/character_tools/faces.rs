//! The whole faces somebody has, as an agent asks for them, makes their own and is told of them. On our own model
//! they are made of ARKit's shapes, on Google's of what a face of that one can do.

use super::*;
use wundur_gnm::moves;
use wundur_human::moods::{Made, Own};

/// Somebody's: everyone's, and their own.
pub(super) enum Whole {
    Ours(Faces),
    Googles(moves::Faces),
}

impl Whole {
    /// Those of a character, and in words what in its file is none.
    pub fn of(doc: &CharacterDoc) -> (Whole, Vec<String>) {
        Whole::read(doc.settings.is_googles(), &doc.faces)
    }

    fn read(googles: bool, own: &Own) -> (Whole, Vec<String>) {
        if googles {
            let (faces, wrong) = moves::Faces::read(own);
            return (Whole::Googles(faces), wrong);
        }
        let (faces, wrong) = Faces::read(own);
        (Whole::Ours(faces), wrong)
    }

    /// By name: everyone's, then their own.
    pub fn ready(&self) -> Vec<&str> {
        match self {
            Whole::Ours(f) => f.ready(),
            Whole::Googles(f) => f.ready(),
        }
    }

    /// The name of one of those as it is written there, however someone writes it.
    fn named(&self, name: &str) -> Option<&str> {
        match self {
            Whole::Ours(f) => f.named(name).filter(|n| f.parts(n).is_some()),
            Whole::Googles(f) => f.named(name),
        }
    }

    pub fn is_own(&self, name: &str) -> bool {
        match self {
            Whole::Ours(f) => f.is_own(name),
            Whole::Googles(f) => f.is_own(name),
        }
    }

    /// What one is made of, as a file has it.
    fn written(&self, name: &str) -> Made {
        match self {
            Whole::Ours(f) => f.written(name),
            Whole::Googles(f) => f.moves(name).unwrap_or_default().iter().filter(|m| m.1 != 0.0).map(|(m, k)| (m.to_string(), *k)).collect(),
        }
    }

    /// The same in words: nothing for a name that is none of theirs.
    pub fn made_of(&self, name: &str) -> Option<String> {
        let name = self.named(name)?;
        // Some of Google's moves have a comma in their names.
        let part = |(n, k): (&String, &f32)| if n.contains(',') { format!("\"{n}\" {}", value(*k)) } else { format!("{n} {}", value(*k)) };
        let made: Vec<String> = self.written(name).iter().map(part).collect();
        Some(if made.is_empty() { "nothing: at rest".into() } else { made.join(", ") })
    }

    /// Which of them go with an export: all, none, or those named.
    pub fn chosen(&self, v: Option<&Value>) -> Result<Vec<&str>, String> {
        let names: Vec<&str> = match v {
            None | Some(Value::Null | Value::Bool(true)) => vec!["all"],
            Some(Value::Bool(false)) => vec![],
            Some(Value::String(s)) => s.split(',').collect(),
            Some(Value::Array(a)) => a.iter().map(|x| x.as_str().ok_or("faces are names.")).collect::<Result<_, _>>()?,
            _ => return Err("faces is all, none, or names with commas between them.".into()),
        };
        let names: Vec<&str> = names.into_iter().map(str::trim).filter(|n| !n.is_empty()).collect();
        match names[..] {
            [one] if one.eq_ignore_ascii_case("none") => Ok(vec![]),
            [one] if one.eq_ignore_ascii_case("all") => Ok(self.ready()),
            _ => names.into_iter().map(|n| self.named(n).ok_or_else(|| format!("There is no whole face \"{n}\". There are: {}.", self.ready().join(", ")))).collect(),
        }
    }

    /// How far a blink still has to go with each of these that has the lids part of the way down.
    pub fn shares(&self, faces: &[&str]) -> Option<String> {
        let shut = |n: &str| match self {
            Whole::Ours(f) => f.shut(n),
            Whole::Googles(f) => {
                let much = |of: &str| f.moves(n).into_iter().flatten().find(|m| m.0 == of).map_or(0.0, |m| m.1);
                [much("Eyes shut") + much("Wink"), much("Eyes shut")]
            }
        };
        let of = |n: &&str| { let shut = shut(n); (shut[0] > 0.0 && shut[0] == shut[1] && shut[0] < 1.0).then(|| format!("{} with {n}", value(1.0 - shut[0]))) };
        let said: Vec<String> = faces.iter().filter_map(of).collect();
        (!said.is_empty()).then(|| said.join(", "))
    }

    /// Those of these that nobody can speak with (they hold the lips apart), but for one that there is a version to talk
    /// with of.
    pub fn wordless<'a>(&self, faces: &[&'a str]) -> Vec<&'a str> {
        let there: Vec<Made> = faces.iter().map(|n| self.written(n)).collect();
        let parts = |n: &str, of: &Made| match self {
            Whole::Ours(_) => moods::parts_the_lips(of) && !there.contains(&moods::to_talk_with(of)),
            Whole::Googles(f) => moves::parts_the_lips(f.moves(n).unwrap_or_default()),
        };
        let has_one = |name: &str| faces.iter().any(|n| n.eq_ignore_ascii_case(&format!("{name} talking")));
        faces.iter().zip(&there).filter(|(n, of)| parts(n, of) && !has_one(n)).map(|f| *f.0).collect()
    }

    /// How far a part goes in a face of their own.
    fn far(&self) -> [f32; 2] {
        match self {
            Whole::Ours(_) => [0.0, moods::FAR],
            Whole::Googles(_) => moves::FAR,
        }
    }

    /// Have one part of a face go that far. False: there is no such part.
    fn put(&self, made: &mut Made, part: &str, k: f32) -> bool {
        let Whole::Googles(_) = self else { return moods::put(made, part, k) };
        let Some(part) = moves::a_move(part) else { return false };
        made.retain(|p, _| p != part);
        if k != 0.0 {
            made.insert(part.into(), k);
        }
        true
    }
}

/// Somebody's own faces with what a call asks for: `{ "Sly": { "like": "Smirk", "browDown": 0.4 }, "Angry": null }`,
/// or `{ "Laugh talking": { "like": "Laugh", "talking": true } }`.
pub(super) fn with_faces(from: &CharacterDoc, given: Map<String, Value>) -> Result<Own, String> {
    let googles = from.settings.is_googles();
    let mut own = from.faces.clone();
    for (name, v) in given {
        if let Some(why) = if googles { moves::unfit(&name) } else { moods::unfit(&name) } {
            return Err(why);
        }
        if v.is_null() {
            moods::own(&mut own, &name, None);
            continue;
        }
        let (faces, _) = Whole::read(googles, &own);
        let [least, most] = faces.far();
        let such = if googles { r#"{ "Smile": 0.6, "Inner brows up": 0.3 }"# } else { r#"{ "mouthSmile": 0.6, "browInnerUp": 0.3 }"# };
        let wrong = || format!("The face {name} must be an object with its parts from {least} to {most}, like {such}, or null: as it comes, or gone.");
        let parts = v.as_object().ok_or_else(wrong)?;
        // Those not given stay: of this one, or of the one it is to be like.
        let like = match parts.get("like") {
            None => faces.named(&name),
            Some(l) if l.is_null() || l.as_str().is_some_and(|l| l.trim().eq_ignore_ascii_case("none")) => None,
            Some(l) => Some(l.as_str().and_then(|l| faces.named(l)).ok_or_else(|| format!("{name} can be like one of: {} (or none).", faces.ready().join(", ")))?),
        };
        let mut made = like.map(|l| faces.written(l)).unwrap_or_default();
        if flag(&v, "talking") == Some(true) {
            if googles {
                let apart: Vec<&str> = MOVES.iter().map(|m| m.0).filter(|m| moves::parts_the_lips(&[(m, 1.0)])).collect();
                return Err(format!("talking is for characters on Wundur's own model. Here, give the face to speak with the same moves but for those that hold the lips apart ({}).", apart.join("; ")));
            }
            if made.is_empty() {
                return Err(format!(r#"talking makes the version of a face to speak with: say of which, like {{ "Laugh talking": {{ "like": "Laugh", "talking": true }} }}, not only {name}."#));
            }
            made = moods::to_talk_with(&made);
        }
        for (part, k) in parts.iter().filter(|p| p.0 != "like" && p.0 != "talking") {
            let k = if k.is_null() { Some(0.0) } else { number(k).filter(|k| (least..=most).contains(k)) }.ok_or_else(wrong)?;
            if !faces.put(&mut made, part, k) {
                return Err(format!("A face has no part \"{part}\". They are{}.", if googles { format!(": {}", all_moves()) } else { format!(" (add Left or Right for one side): {}", PARTS.iter().flat_map(|g| g.1).map(|p| p.0).collect::<Vec<_>>().join(", ")) }));
            }
        }
        moods::own(&mut own, &name, Some(made));
    }
    Ok(own)
}

/// What a face on Google's model can do. Some of them have a comma in their names.
fn all_moves() -> String {
    MOVES.map(|m| format!("\"{}\"", m.0)).join(", ")
}

/// The face a call asks for: of somebody on Google's model one of theirs, with how much of it; of others these
/// shapes of the face.
pub(super) fn faced(doc: &CharacterDoc, face: &str) -> Result<Does, String> {
    match Whole::of(doc).0 {
        Whole::Ours(f) => Ok(Does { looks: put_on(&f, face)?, ..Default::default() }),
        Whole::Googles(f) => {
            let (name, much) = f.asked(face).map_err(|e| format!("There is {e}."))?;
            Ok(Does { moves: f.moves(name).unwrap_or_default().iter().map(|(n, k)| (*n, k * much)).collect(), ..Default::default() })
        }
    }
}

/// What `character_options` says of them: each with what it is made of, and what one's own can be made of. Of nobody
/// in particular it is what everyone on our own model has.
pub(super) fn listed(whose: Option<&CharacterDoc>) -> String {
    let faces = whose.map_or(Whole::Ours(Faces::default()), |d| Whole::of(d).0);
    let googles = matches!(faces, Whole::Googles(_));
    let everyones = Whole::read(googles, &Own::new()).0;
    let mut out = String::from("\nWhole faces");
    if googles {
        out.push_str(" of somebody on Google's model, as this one is");
    }
    out.push_str(", each one shape of an export; look at one with character_view's face (name: what it is made of, 1 being as far as people go)\n");
    for n in faces.ready() {
        let whose = if !faces.is_own(n) { "" } else if everyones.named(n).is_some() { " (their own way)" } else { " (their own)" };
        out.push_str(&format!("{n}{whose}: {}\n", faces.made_of(n).unwrap_or_default()));
    }
    let wordless = faces.wordless(&faces.ready()).join(", ");
    if googles {
        let [least, most] = faces.far();
        out.push_str(&format!("What faces are made of, in character_edit's faces: {{ \"Sly\": {{ \"like\": \"Doubtful\", \"Brows down\": 0.4 }}, \"Angry\": {{ \"Mouth open\": 0 }} }}, each {least} to {most} (below 0 is the other way): {}\n", all_moves()));
        out.push_str(&format!("Lips can't close for p, b and m with one of these on: {wordless}. Have a game take such a face down to a third while they speak\n"));
    } else {
        out.push_str(&format!("What faces are made of, in character_edit's faces: {{ \"Sly\": {{ \"like\": \"Smirk\", \"browDown\": 0.4 }}, \"Angry\": {{ \"jawOpen\": 0.1 }} }}, each 0 to {} (more than 1 is a cartoon's); without a side it is both, with Left or Right one (their own left)\n", moods::FAR));
        out.extend(PARTS.iter().map(|(group, parts)| format!("  {group}: {}\n", parts.iter().map(|(id, _, says)| format!("{id}{} ({})", if moods::part(id).is_some_and(|p| p.len() == 2) || *id == "eyeBlink" { "*" } else { "" }, says)).collect::<Vec<_>>().join("; "))));
        out.push_str("  *: also with Left or Right\n");
        out.push_str(&format!("Lips can't close for p, b and m with one of these on: {wordless}. {{ \"Laugh talking\": {{ \"like\": \"Laugh\", \"talking\": true }} }} is such a face to speak with: brows and eyes the same, the mouth left to the sounds\n"));
    }
    out
}
