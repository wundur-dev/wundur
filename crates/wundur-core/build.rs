//! Lists the skills that come with Wundur: every folder in `skills/` with a SKILL.md, its files
//! built into the programs (`src/shipped_skills.rs` reads the list). Adding a folder adds a skill.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    // Read as this runs, not when it was compiled: worktrees share a build cache (see
    // wundur-app's build.rs).
    let dir = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets CARGO_MANIFEST_DIR for build scripts");
    let skills = Path::new(&dir).join("skills");
    println!("cargo:rerun-if-changed={}", skills.display());
    let mut list = String::from("&[\n");
    for folder in names(&skills).into_iter().filter(|f| skills.join(f).join("SKILL.md").is_file()) {
        writeln!(list, "    ({folder:?}, &[").unwrap();
        for file in names(&skills.join(&folder)) {
            let path = skills.join(&folder).join(&file);
            writeln!(list, "        ({file:?}, include_str!({:?})),", path.display().to_string()).unwrap();
        }
        list.push_str("    ]),\n");
    }
    list.push(']');
    let out = std::env::var("OUT_DIR").expect("cargo sets OUT_DIR for build scripts");
    std::fs::write(Path::new(&out).join("shipped_skills.rs"), list).expect("the list can be written");
}

/// What is in `dir`, in order, without hidden files (macOS leaves `._*` ones on some drives).
fn names(dir: &Path) -> Vec<String> {
    let read = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    let mut names: Vec<String> = read.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect();
    names.sort();
    names
}
