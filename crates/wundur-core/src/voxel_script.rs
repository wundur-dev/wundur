//! `voxel_script`: a short JavaScript program run against a voxel model, so one call can use
//! loops, variables, functions and maths instead of a long list of ops. It runs in a fresh
//! QuickJS engine with no file or network access, at most 64 MB and [`TIME_LIMIT`]. The shapes
//! are functions that apply at once (so `get` sees what was built); `params` become globals,
//! so one script builds every variant of a design.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use wundur_voxel::Model;
use wundur_voxel::edit::apply;

pub const TIME_LIMIT: Duration = Duration::from_secs(20);
/// Most ops (shape calls) one run may make. Reads (`get`, `exposed`) don't count.
pub const MAX_CALLS: usize = 200_000;
const MAX_LOG: usize = 60;

/// The functions scripts see, defined over the engine's own: `__op`, `__get`, `__exposed`,
/// `__colour`, `__log`.
/// A module of its own, so an error's stack tells its lines from the script's.
const PRELUDE: &str = r#"
const call = (o) => {
  const r = JSON.parse(globalThis.__op(JSON.stringify(o)));
  if (r.error) throw new Error(r.error);
  return r.changed;
};
const opts = (o) => (o && typeof o === "object" ? o : {});
const g = globalThis;
g.op = (o) => call(o);
g.add = (shape, f) => call({ ...opts(f), op: "add", shape });
g.subtract = (shape, f) => call({ ...opts(f), op: "subtract", shape });
g.cut = g.subtract;
g.paint = (shape, f) => call({ ...opts(f), op: "paint", shape });
g.box = (color, from, to, o) => g.add("box", { ...opts(o), color, from, to });
g.sphere = (color, center, radius, o) => g.add("sphere", { ...opts(o), color, center, radius });
g.ellipsoid = (color, center, radii, o) => g.add("ellipsoid", { ...opts(o), color, center, radii });
g.cylinder = (color, base, height, radius, o) => g.add("cylinder", { ...opts(o), color, base, height, radius });
g.cone = (color, base, height, radius, o) => g.add("cone", { ...opts(o), color, base, height, radius });
g.torus = (color, center, radius, tube, o) => g.add("torus", { ...opts(o), color, center, radius, tube });
g.lathe = (color, base, profile, o) => g.add("lathe", { ...opts(o), color, base, profile });
g.extrude = (color, axis, polygon, from, to, o) => g.add("extrude", { ...opts(o), color, axis, polygon, from, to });
g.line = (color, from, to, radius, o) => g.add("line", { ...opts(o), color, from, to, radius: radius ?? 0.5 });
g.voxel = (color, x, y, z, o) => g.add("voxels", { ...opts(o), color, at: [[x, y, z]] });
g.part = (name, pivot, parent) => call({ op: "part", name, pivot, ...(parent === undefined ? {} : { parent }) });
g.point = (name, at, part) => call({ op: "point", name, at, ...(part ? { part } : {}) });
g.colour = (name, color, o) => {
  const r = JSON.parse(globalThis.__colour(JSON.stringify({ ...opts(o), name, color })));
  if (r.error) throw new Error(r.error);
  return name;
};
g.color = g.colour;
g.get = (x, y, z, part) => globalThis.__get(Math.floor(x), Math.floor(y), Math.floor(z), part ?? "");
// Open faces of a voxel (nothing in any part beyond them), as FACES bits; 0 when empty.
g.FACES = Object.freeze({ px: 1, nx: 2, py: 4, ny: 8, pz: 16, nz: 32, top: 4, bottom: 8, front: 16, back: 32, sides: 51, any: 63 });
g.exposed = (x, y, z, part) => globalThis.__exposed(Math.floor(x), Math.floor(y), Math.floor(z), part ?? "");
// Many voxels in one call: [[x, y, z], ...].
const many = (kind, color, at, o) => (at && at.length ? call({ ...opts(o), op: kind, shape: "voxels", color, at }) : 0);
g.setMany = (color, at, o) => many("add", color, at, o);
g.paintMany = (color, at, o) => many("paint", color, at, o);
// A colour pass: paints over the whole model, one per rule, in order. A voxel a rule has
// recoloured no longer matches a later rule's where.color, so rules on base colours read
// first match wins.
g.shade = (rules, o) => (Array.isArray(rules) ? rules : [rules]).reduce((n, r) => n + call({ shape: "all", ...opts(o), ...r, op: "paint" }), 0);
g.log = (...a) => globalThis.__log(a.map((v) => (typeof v === "string" ? v : JSON.stringify(v))).join(" "));
// Seeded, so a script gives the same model every run (params.seed changes it).
let s = (globalThis.params && Number(globalThis.params.seed)) || 1;
g.rand = () => {
  s |= 0; s = (s + 0x6d2b79f5) | 0;
  let t = Math.imul(s ^ (s >>> 15), 1 | s);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
};
g.randInt = (lo, hi) => lo + Math.floor(g.rand() * (hi - lo + 1));
g.pick = (list) => list[Math.floor(g.rand() * list.length)];
"#;

/// Names a param may not take (they'd hide the API).
const RESERVED: &[&str] = &[
    "op", "add", "subtract", "cut", "paint", "box", "sphere", "ellipsoid", "cylinder", "cone", "torus", "lathe", "extrude", "line", "voxel", "part", "point",
    "colour", "color", "get", "exposed", "setMany", "paintMany", "shade", "FACES", "log", "rand", "randInt", "pick", "params", "W", "H", "D", "VOXEL",
];

/// What a run did.
#[derive(Debug, Default)]
pub struct Ran {
    pub calls: usize,
    pub changed: usize,
    pub log: Vec<String>,
}

/// The line in the script an error came from, from QuickJS's stack (`eval_script:12`).
fn script_line(stack: &str) -> Option<u32> {
    let at = stack.find("eval_script:")? + "eval_script:".len();
    stack[at..].chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()
}

/// Run `source` on `model` with `params`. On an error the model may be half changed; the
/// caller keeps the model only on success.
pub fn run(model: Model, source: &str, params: &serde_json::Map<String, Value>) -> Result<(Model, Ran), String> {
    run_within(model, source, params, TIME_LIMIT)
}

fn run_within(model: Model, source: &str, params: &serde_json::Map<String, Value>, limit: Duration) -> Result<(Model, Ran), String> {
    for k in params.keys() {
        let ok = k.chars().next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_') && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if !ok || RESERVED.contains(&k.as_str()) {
            return Err(format!("param \"{k}\" can't be used: params need plain names (letters, digits, _) other than the script's functions ({})", RESERVED.join(", ")));
        }
    }
    let shared = Rc::new(RefCell::new(model));
    let ran = Rc::new(RefCell::new(Ran::default()));
    let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run_inner(&shared, &ran, source, params, limit)));
    match out {
        Ok(Ok(())) => {}
        Ok(Err(e)) => return Err(e),
        Err(_) => return Err("the script stopped unexpectedly".into()),
    }
    let model = Rc::try_unwrap(shared).map_err(|_| "the script's engine kept the model".to_string())?.into_inner();
    let ran = Rc::try_unwrap(ran).map_err(|_| "the script's engine kept its log".to_string())?.into_inner();
    Ok((model, ran))
}

fn run_inner(shared: &Rc<RefCell<Model>>, ran: &Rc<RefCell<Ran>>, source: &str, params: &serde_json::Map<String, Value>, limit: Duration) -> Result<(), String> {
    use rquickjs::{Context, Function, Module, Runtime};
    let deadline = Instant::now() + limit;
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(64 << 20);
    rt.set_max_stack_size(1 << 20);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() > deadline)));
    let ctx = Context::full(&rt).map_err(|e| e.to_string())?;
    ctx.with(|ctx| {
        let err = |e: rquickjs::Error| -> String {
            match e {
                rquickjs::Error::Exception => {
                    let ex = ctx.catch();
                    if Instant::now() > deadline {
                        return format!("the script ran longer than {} seconds and was stopped (an endless loop?)", limit.as_secs());
                    }
                    let (msg, stack) = match ex.as_exception() {
                        Some(e) => (e.message().unwrap_or_default(), e.stack().unwrap_or_default()),
                        None => (format!("{ex:?}"), String::new()),
                    };
                    match script_line(&stack) {
                        Some(line) => format!("line {line}: {msg}"),
                        None => msg,
                    }
                }
                other => other.to_string(),
            }
        };
        let g = ctx.globals();
        let (m, r) = (shared.clone(), ran.clone());
        g.set(
            "__op",
            Function::new(ctx.clone(), move |text: String| -> String {
                let mut ran = r.borrow_mut();
                ran.calls += 1;
                if ran.calls > MAX_CALLS {
                    return json!({ "error": format!("more than {MAX_CALLS} shape calls in one run") }).to_string();
                }
                let op: Value = match serde_json::from_str(&text) {
                    Ok(v) => v,
                    Err(e) => return json!({ "error": e.to_string() }).to_string(),
                };
                match apply(&mut m.borrow_mut(), std::slice::from_ref(&op)) {
                    Ok(done) => {
                        ran.changed += done.changed;
                        json!({ "changed": done.changed }).to_string()
                    }
                    // Without apply's "op 1 (...)" prefix: the line number says which call.
                    Err(e) => json!({ "error": e.split_once("): ").map(|(_, rest)| rest.to_string()).unwrap_or(e) }).to_string(),
                }
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        let m = shared.clone();
        g.set(
            "__get",
            Function::new(ctx.clone(), move |x: i32, y: i32, z: i32, part: String| -> i32 {
                let m = m.borrow();
                let p = if part.is_empty() { Some(0) } else { m.part_index(&part) };
                p.map(|p| m.get(p, x, y, z) as i32).unwrap_or(0)
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        let m = shared.clone();
        g.set(
            "__exposed",
            Function::new(ctx.clone(), move |x: i32, y: i32, z: i32, part: String| -> i32 {
                let m = m.borrow();
                let p = if part.is_empty() { Some(0) } else { m.part_index(&part) };
                p.map(|p| wundur_voxel::paint::open_faces(&m, p, x, y, z) as i32).unwrap_or(0)
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        let m = shared.clone();
        g.set(
            "__colour",
            Function::new(ctx.clone(), move |text: String| -> String {
                let entry: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
                match crate::voxel_tools::set_palette(&mut m.borrow_mut(), &Value::Array(vec![entry])) {
                    Ok(_) => "{}".into(),
                    Err(e) => json!({ "error": e }).to_string(),
                }
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        let r = ran.clone();
        g.set(
            "__log",
            Function::new(ctx.clone(), move |line: String| {
                let mut ran = r.borrow_mut();
                if ran.log.len() < MAX_LOG {
                    ran.log.push(line.chars().take(400).collect());
                }
            })
            .map_err(err)?,
        )
        .map_err(err)?;
        // The box and params, as globals.
        let size = shared.borrow().size;
        g.set("W", size[0]).map_err(err)?;
        g.set("H", size[1]).map_err(err)?;
        g.set("D", size[2]).map_err(err)?;
        g.set("VOXEL", shared.borrow().voxel_size).map_err(err)?;
        let p = ctx.json_parse(Value::Object(params.clone()).to_string()).map_err(err)?;
        g.set("params", p).map_err(err)?;
        for (k, v) in params {
            let jv = ctx.json_parse(v.to_string()).map_err(err)?;
            g.set(k.as_str(), jv).map_err(err)?;
        }
        let (_, loaded) = Module::declare(ctx.clone(), "voxel-api.js", PRELUDE).map_err(err)?.eval().map_err(err)?;
        loaded.finish::<()>().map_err(err)?;
        // The script itself: plain (not a module), so `name = ...` without let works too.
        let mut eval = rquickjs::context::EvalOptions::default();
        eval.global = true;
        eval.strict = false;
        ctx.eval_with_options::<(), _>(source, eval).map_err(err)?;
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn model() -> Model {
        Model::new("t", 0.0625, [32, 32, 32]).unwrap()
    }

    fn params(v: Value) -> serde_json::Map<String, Value> {
        v.as_object().cloned().unwrap_or_default()
    }

    #[test]
    fn loops_params_and_get() {
        let script = r#"
            colour('stone', '#888888');
            for (let k = 0; k < steps; k++) box('stone', [k, k, 0], [W - 1 - k, k, 3]);
            if (get(0, 0, 0) === 0) throw new Error('the first step is missing');
            log('top', steps - 1);
        "#;
        let (m, ran) = run(model(), script, &params(json!({ "steps": 4 }))).unwrap();
        assert_eq!(ran.calls, 4);
        assert_eq!(ran.log, vec!["top 3"]);
        assert_eq!(m.counts()[0], (32 + 30 + 28 + 26) * 4);
        let (m2, _) = run(model(), script, &params(json!({ "steps": 2 }))).unwrap();
        assert!(m2.counts()[0] < m.counts()[0], "the same script, other params, another variant");
    }

    #[test]
    fn errors_say_the_line() {
        let script = "colour('a', '#ffffff');\nbox('a', [0,0,0], [1,1,1]);\n\nsphere('a', [4,4,4], -1);\n";
        let e = run(model(), script, &params(json!({}))).unwrap_err();
        assert!(e.starts_with("line 4:"), "{e}");
        assert!(e.contains("radius"), "{e}");
        let e = run(model(), "let x = ;", &params(json!({}))).unwrap_err();
        assert!(e.contains("line 1") || e.to_lowercase().contains("syntax"), "{e}");
        let e = run(model(), "box('nope', [0,0,0], [1,1,1]);", &params(json!({}))).unwrap_err();
        assert!(e.contains("no colour"), "{e}");
    }

    #[test]
    fn helpers_functions_and_sloppy_globals() {
        let script = r#"
            colour('w', '#ffffff');
            wing = (side) => box('w', [side < 0 ? 0 : W - 4, 0, 0], [side < 0 ? 3 : W - 1, 3, 3]);
            wing(-1); wing(1);
            part('lid', [16, 10, 16]);
            box('w', [10, 10, 10], [12, 10, 12], { part: 'lid' });
            point('top', [16, 11, 16], 'lid');
        "#;
        let (m, _) = run(model(), script, &params(json!({}))).unwrap();
        assert_eq!(m.counts(), vec![2 * 64, 9]);
        assert!(m.points.contains_key("top"));
    }

    #[test]
    fn endless_loops_stop_and_bad_params_are_refused() {
        let e = run_within(model(), "while (true) {}", &params(json!({})), Duration::from_secs(1)).unwrap_err();
        assert!(e.contains("seconds"), "{e}");
        assert!(run(model(), "", &params(json!({ "box": 1 }))).is_err());
        assert!(run(model(), "", &params(json!({ "a b": 1 }))).is_err());
    }

    #[test]
    fn rand_is_seeded() {
        let script = "colour('w', '#ffffff'); for (let i = 0; i < 20; i++) voxel('w', randInt(0, 31), randInt(0, 31), randInt(0, 31));";
        let (a, _) = run(model(), script, &params(json!({ "seed": 7 }))).unwrap();
        let (b, _) = run(model(), script, &params(json!({ "seed": 7 }))).unwrap();
        let (c, _) = run(model(), script, &params(json!({ "seed": 8 }))).unwrap();
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn colour_passes_take_few_calls() {
        let script = r#"
            colour('stone', '#888888');
            box('stone', [4, 0, 4], [27, 15, 27]);
            if (exposed(10, 15, 10) !== FACES.top) throw new Error('top: ' + exposed(10, 15, 10));
            if ((exposed(4, 5, 10) & FACES.nx) === 0) throw new Error('side');
            if (exposed(10, 5, 10) !== 0) throw new Error('inside');
            shade([
              { where: { color: 'stone', exposed: 'top' }, lighten: 0.15 },
              { where: { color: 'stone', exposed: 'side', y: [0, 2] }, darken: 0.3 },
              { where: { color: 'stone', exposed: 'side', chance: 0.2 }, darken: 0.1, seed: 4 },
            ]);
            const cracks = [];
            for (let x = 4; x <= 27; x += 3) cracks.push([x, 8, 27]);
            paintMany('#222222', cracks);
        "#;
        let (m, ran) = run(model(), script, &params(json!({}))).unwrap();
        assert_eq!(ran.calls, 5, "a box, three rules, one batch");
        let names: Vec<&str> = m.palette.iter().map(|p| p.name.as_str()).collect();
        assert!(names.contains(&"stone-l15") && names.contains(&"stone-d30") && names.contains(&"stone-d10"), "{names:?}");
        let top = m.palette.iter().position(|p| p.name == "stone-l15").unwrap() as u8 + 1;
        assert_eq!(m.get(0, 10, 15, 10), top);
        assert_eq!(m.get(0, 10, 5, 10), 1, "inside stays the base colour");
        let crack = m.palette.iter().position(|p| p.color == [0x22, 0x22, 0x22, 255]).unwrap() as u8 + 1;
        assert_eq!(m.get(0, 7, 8, 27), crack);
    }
}
