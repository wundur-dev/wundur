//! The parts of an .obj file MakeHuman's use.

use std::collections::BTreeMap;
use std::path::Path;

use wundur_render::glam::{Vec2, Vec3};

pub struct Obj {
    pub pos: Vec<Vec3>,
    pub uv: Vec<Vec2>,
    /// By group: its faces, each corner a (position, uv).
    pub groups: BTreeMap<String, Vec<Vec<(usize, usize)>>>,
}

pub fn read_obj(path: &Path) -> Obj {
    let text = std::fs::read_to_string(path).expect("base.obj");
    let mut o = Obj { pos: vec![], uv: vec![], groups: BTreeMap::new() };
    let mut group = String::new();
    for l in text.lines() {
        let mut w = l.split_whitespace();
        let nums = |w: std::str::SplitWhitespace| w.map(|x| x.parse::<f32>().unwrap()).collect::<Vec<_>>();
        match w.next() {
            Some("v") => o.pos.push(Vec3::from_slice(&nums(w)[..3])),
            Some("vt") => o.uv.push(Vec2::from_slice(&nums(w)[..2])),
            Some("g") => group = w.next().unwrap_or_default().to_string(),
            Some("f") => {
                let face = w
                    .map(|c| {
                        let mut p = c.split('/').map(|x| x.parse::<usize>().unwrap() - 1);
                        (p.next().unwrap(), p.next().unwrap())
                    })
                    .collect();
                o.groups.entry(group.clone()).or_default().push(face);
            }
            _ => {}
        }
    }
    o
}
