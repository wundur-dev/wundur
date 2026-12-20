//! `cargo run -p wundur-human --release --example pack_wear -- <mpfb user data dir> <packs dir>
//! <out dir>`: makes `wear.bin` from MakeHuman's own hair, brows, lashes and clothes, and those
//! in its asset packs (each unpacked in a folder of `<packs dir>`: hair01 to hair03, shirts01,
//! shirts02, pants01, pants02, skirts01, dress01, suits01, shoes01 and shoes03, from
//! https://static.makehumancommunity.org/assets/assetpacks.html). Only needed when the list
//! changes. The layout is in `src/wear.rs`.

mod obj;

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

use obj::read_obj;
use serde_json::{Value, json};
use wundur_human::data::Body;
use wundur_human::is_clothes;
use wundur_render::glam::{Vec2, Vec3};

/// Slot, id, name. What is left out of MakeHuman's asset packs, and why: what its own file
/// says is AGPL (whatever the pack says), what was made after somebody's character or looks like a brand's,
/// more triangles than `MOST`, and a coat (nothing can be worn over anything yet).
#[rustfmt::skip]
const LIST: &[(&str, &str, &str)] = &[
    ("hair", "short01", "Cropped"),
    ("hair", "short02", "Short, swept"),
    ("hair", "short03", "Short, parted"),
    ("hair", "short04", "Short, combed back"),
    ("hair", "bob01", "Bob, parted"),
    ("hair", "bob02", "Bob, straight"),
    ("hair", "afro01", "Afro"),
    ("hair", "ponytail01", "Ponytail"),
    ("hair", "braid01", "Braid"),
    ("hair", "long01", "Long"),
    ("hair", "cortu_shaggy_green_hair", "Shaggy"),
    ("hair", "cortu_short_messy_hair", "Messy"),
    ("hair", "cortu_straight_bangs", "Straight, fringe"),
    ("hair", "cortu_strawberry_cloud_hair", "Curled ends"),
    ("hair", "culturalibre_hair_05", "Layered"),
    ("hair", "culturalibre_hair_06", "Feathered"),
    ("hair", "faydaen_hair_1", "Loose strands"),
    ("hair", "toigo_blunt_bob", "Blunt bob"),
    ("hair", "toigo_blunt_bob_with_bangs", "Blunt bob, fringe"),
    ("hair", "toigo_curled_under_bob", "Curled-under bob"),
    ("hair", "toigo_curled_under_bob_with_bangs", "Curled-under bob, fringe"),
    ("hair", "toigo_inverted_bob", "Inverted bob"),
    ("hair", "toigo_inverted_bob_with_bangs", "Inverted bob, fringe"),
    ("hair", "elvs_reverse_french_braid_bun", "French braid bun"),
    ("hair", "o4saken_long01", "Long, ragged"),
    ("hair", "elvs_50s_updo", "Fifties updo"),
    ("hair", "elvs_adrienne_hair", "Long side part, curled"),
    ("hair", "elvs_ashley_may_hair", "Shoulder length, curled"),
    ("hair", "elvs_braid_bun", "Woven bun"),
    ("hair", "elvs_daisy_hair", "Long, half up"),
    ("hair", "elvs_grump_hair", "Swept back, ridged"),
    ("hair", "elvs_hazel_hair", "Long and wavy"),
    ("hair", "elvs_inverted_curly_bob", "Wispy bob"),
    ("hair", "elvs_island_princess_hair", "Very long, flower"),
    ("hair", "elvs_katherine_hair", "Fringe and long layers"),
    ("hair", "elvs_keylth_hair", "Long, side swept"),
    ("hair", "elvs_lady_hippy_hair", "Long, centre part"),
    ("hair", "elvs_lara_hair", "Long plait"),
    ("hair", "elvs_maxwell_hair", "Spiky"),
    ("hair", "elvs_micky_afro", "Afro puffs"),
    ("hair", "elvs_short_daisy_hair", "Shoulder length, side part"),
    ("hair", "elvs_that_80s_babe_hair", "Eighties"),
    ("hair", "elvs_wavy_bob", "Wavy bob"),
    ("hair", "culturalibre_hair_17", "Big waves"),
    ("hair", "culturalibre_hair_18", "Fringe and flip"),
    ("hair", "o4saken_chinesebob01", "Choppy bob"),
    ("top", "joepal_crude_t-shirt_female", "T-shirt"),
    ("top", "elvs_crude_t-shirt_male", "T-shirt, loose"),
    ("top", "toigo_basic_tucked_t-shirt", "T-shirt, tucked in"),
    ("top", "namuhekam_male_polo_shirt", "Polo shirt"),
    ("top", "toigo_bodice-style_top", "Bodice top"),
    ("top", "toigo_camisole_top", "Camisole"),
    ("top", "toigo_keyhole_tank_top", "Keyhole tank top"),
    ("top", "toigo_turtleneck_halter_top", "Halter top"),
    ("top", "toigo_fisherman_sweater", "Ribbed sweater"),
    ("top", "janexx_old_female_sweater", "Old sweater"),
    ("top", "mindfront_knitted_sweater_01", "Turtleneck sweater"),
    ("top", "mindfront_knitted_sweater_02", "Cable-knit sweater"),
    ("top", "mindfront_lusekofta", "Patterned cardigan"),
    ("top", "elvs_hooded_sweat_jacket1", "Hooded jacket"),
    ("top", "elvs_male_boho_top1", "Bohemian shirt"),
    ("top", "elvs_male_shirt_tie_tucked1", "Shirt and tie"),
    ("top", "elvs_male_shirt_untucked_bd1", "Shirt, untucked"),
    ("top", "punkduck_lace_up_blouse", "Lace-up blouse"),
    ("top", "punkduck_off-shoulder_long-sleeve_top", "Off-shoulder top"),
    ("bottom", "cortu_cargo_pants", "Cargo pants"),
    ("bottom", "cortu_jeans_shorts", "Denim shorts"),
    ("bottom", "toigo_harem_pants", "Harem pants"),
    ("bottom", "toigo_wool_pants", "Wool pants"),
    ("bottom", "toigo_long_full_skirt", "Long full skirt"),
    ("bottom", "toigo_skirt_with_lace_ruffle", "Skirt with lace"),
    ("bottom", "toigo_tiered_mini_skirt", "Tiered mini skirt"),
    ("bottom", "toigo_tiered_skirt", "Tiered skirt"),
    ("bottom", "punkduck_female_tight_jeans", "Tight jeans"),
    ("bottom", "punkduck_male_classic_jeans", "Classic jeans"),
    ("bottom", "elvs_jeans_bootcut", "Bootcut jeans"),
    ("bottom", "elvs_jeans_straight_leg", "Straight jeans"),
    ("bottom", "mindfront_female_trousers_1", "Embroidered jeans"),
    ("bottom", "mindfront_male_trousers_1", "Worn jeans"),
    ("bottom", "mindfront_male_trousers_2", "Trousers"),
    ("bottom", "elvs_male_trouser", "Dress trousers"),
    ("bottom", "elvs_male_trouser_with_chain", "Trousers with a chain"),
    ("bottom", "elvs_disco_pants_skinny", "Skinny pants"),
    ("bottom", "elvs_disco_pants_single_ruffles", "Disco pants"),
    ("bottom", "elvs_disco_pants_double_ruffles", "Disco pants, double ruffle"),
    ("bottom", "elvs_gored_elephant_pants", "Wide-leg pants"),
    ("whole", "female_casualsuit01", "Top and jeans"),
    ("whole", "female_casualsuit02", "Top and shorts"),
    ("whole", "female_elegantsuit01", "Evening dress"),
    ("whole", "female_sportsuit01", "Sports outfit"),
    ("whole", "male_casualsuit01", "Casual outfit 1"),
    ("whole", "male_casualsuit02", "Casual outfit 2"),
    ("whole", "male_casualsuit03", "Casual outfit 3"),
    ("whole", "male_casualsuit04", "Casual outfit 4"),
    ("whole", "male_casualsuit05", "Casual outfit 5"),
    ("whole", "male_casualsuit06", "Casual outfit 6"),
    ("whole", "male_elegantsuit01", "Formal suit"),
    ("whole", "male_worksuit01", "Work clothes"),
    ("whole", "aethelraed_flapper_dress", "Flapper dress"),
    ("whole", "mindfront_kimono", "Kimono"),
    ("whole", "toigo_bodice_dress_with_lace_ruffle_skirt", "Bodice dress"),
    ("whole", "toigo_camisole_dress_with_full_skirt", "Camisole dress"),
    ("whole", "toigo_cut_out_dress", "Cut-out dress"),
    ("whole", "toigo_dress_with_tiered_skirt", "Tiered dress"),
    ("whole", "toigo_halter_dress_knee_length", "Halter dress, knee"),
    ("whole", "toigo_halter_dress_midi", "Halter dress, midi"),
    ("whole", "toigo_halter_dress_with_fluted_skirt", "Halter gown"),
    ("whole", "toigo_keyhole_neck_dress", "Keyhole dress"),
    ("whole", "toigo_shift_dress", "Shift dress"),
    ("whole", "toigo_strapless_ruffle_top_dress", "Strapless dress"),
    ("whole", "toigo_female_double-breasted_suit", "Double-breasted suit, fitted"),
    ("whole", "toigo_female_suit", "Skirt suit"),
    ("whole", "toigo_female_suit_2", "Trouser suit, fitted"),
    ("whole", "toigo_male_double-breasted_suit", "Double-breasted suit"),
    ("whole", "toigo_male_suit_3", "Suit, pocket square"),
    ("whole", "toigo_male_suit_tie_and_jacket", "Suit and tie"),
    ("whole", "toigo_suit_with_dinner_jacket", "Dinner jacket"),
    ("whole", "toigo_suit_with_jacket_and_bowtie", "Suit and bow tie"),
    ("shoes", "shoes01", "Shoes 1"),
    ("shoes", "shoes02", "Shoes 2"),
    ("shoes", "shoes03", "Shoes 3"),
    ("shoes", "shoes04", "Shoes 4"),
    ("shoes", "shoes06", "Shoes 6"),
    ("shoes", "cortu_t-bar", "T-bar shoes"),
    ("shoes", "toigo_ballet_flats", "Ballet flats"),
    ("shoes", "toigo_ballet_flats_with_bows", "Ballet flats, bows"),
    ("shoes", "toigo_ballet_flats_with_flowers", "Ballet flats, flowers"),
    ("shoes", "toigo_mj_cloth_shoes", "Cloth shoes"),
    ("shoes", "toigo_ankle_boots_female", "Heeled ankle boots"),
    ("shoes", "toigo_ankle_boots_male", "Ankle boots"),
    ("shoes", "cortu_floppy_overknee_shoes", "Over-knee boots"),
    ("shoes", "culturalibre_hero_boots_1", "Hero boots, tall"),
    ("shoes", "culturalibre_hero_boots_2", "Hero boots 2"),
    ("shoes", "culturalibre_hero_boots_3", "Hero boots 3"),
    ("shoes", "culturalibre_hero_boots_4", "Hero boots 4"),
    ("shoes", "culturalibre_hero_boots_5", "Hero boots 5"),
    ("shoes", "culturalibre_heroine_boots_1", "Thigh boots"),
    ("shoes", "culturalibre_heroine_boots_2", "Heroine boots 2"),
    ("shoes", "culturalibre_heroine_boots_3", "Heroine boots 3"),
    ("shoes", "madmanny_tight_leather_boots", "Leather boots"),
    ("shoes", "mindfront_shoes_biker_boots_female", "Biker boots"),
    ("shoes", "mindfront_shoes_biker_boots_male", "Biker boots, wide"),
    ("shoes", "punkduck_female_half-boots", "Half boots"),
    ("shoes", "punkduck_female_knee_boots", "Knee boots"),
    ("shoes", "punkduck_medieval_boots", "Medieval boots"),
    ("shoes", "punkduck_riding_boots", "Riding boots"),
    ("shoes", "punkduck_winter_boots", "Winter boots"),
];

const MOST: usize = 28_000;

/// MakeHuman's own eyes.
const EYES: [(&str, &str); 9] =
    [("brown", "Brown"), ("brownlight", "Light brown"), ("green", "Green"), ("bluegreen", "Blue-green"), ("blue", "Blue"), ("lightblue", "Light blue"), ("deepblue", "Deep blue"), ("ice", "Pale grey"), ("grey", "Grey")];

fn list() -> Vec<(&'static str, String, String)> {
    let mut out: Vec<_> = EYES.iter().map(|(i, n)| ("eyes", i.to_string(), n.to_string())).collect();
    out.extend((1..=12).map(|i| ("brows", format!("eyebrow{i:03}"), format!("Brows {i}"))));
    out.extend((1..=4).map(|i| ("lashes", format!("eyelashes{i:02}"), format!("Lashes {i}"))));
    out.extend(LIST.iter().map(|(s, i, n)| (*s, i.to_string(), n.to_string())));
    out
}

/// Author, licence, page, and who it was made after.
struct From {
    author: String,
    licence: String,
    source: String,
    after: Option<String>,
}

/// The stricter of what the pack and the item's own file say; a panic for a licence that isn't
/// CC0 or CC BY.
fn from(id: &str, clo: &str, packs: &HashMap<String, Value>) -> From {
    let says = clo.lines().filter(|l| l.starts_with('#')).map(|l| l.trim_start_matches(['#', ' '])).find_map(|l| l.to_lowercase().starts_with("license").then(|| l[7..].trim_start_matches([':', ' ']).to_uppercase()));
    let free = clo.contains("explicitly released as CC0");
    let Some(p) = packs.get(id) else {
        assert!(free, "{id} doesn't say it is CC0");
        return From { author: "MakeHuman team".into(), licence: "CC0".into(), source: "https://static.makehumancommunity.org/assets/assetpacks/makehuman_system_assets.html".into(), after: None };
    };
    let text = |k: &str| p[k].as_str().unwrap_or_default().trim().to_string();
    let says = says.unwrap_or_else(|| if clo.to_uppercase().contains("CC0") { "CC0".into() } else { panic!("{id} doesn't say its licence") });
    let plain = |l: &str| l.replace(['-', '_', ' '], "");
    let kinds = [plain(&says), plain(&text("license").to_uppercase())];
    let licence = if kinds.iter().all(|k| k.starts_with("CC0")) {
        "CC0".to_string()
    } else {
        assert!(kinds.iter().all(|k| k.starts_with("CC0") || k.starts_with("CCBY")) && !kinds.iter().any(|k| k.contains("NC") || k.contains("ND") || k.contains("SA")), "{id}: {kinds:?}");
        let version = kinds.iter().find_map(|k| k.strip_prefix("CCBY").filter(|v| !v.is_empty()));
        format!("CC BY{}", version.map(|v| format!(" {v}")).unwrap_or_default())
    };
    let after = Some(text("original_author")).filter(|a| !a.is_empty()).map(|a| format!("{a} ({})", text("original_source")));
    From { author: text("author"), licence, source: text("source"), after }
}

/// The skin's positions with which way each faces, and those next to it.
struct Skin {
    at: Vec<usize>,
    out: Vec<Vec3>,
    near: Vec<Vec<usize>>,
}

fn skin(body: &Body) -> Skin {
    let p = &body.parts[0];
    let (mut out, mut near) = (vec![Vec3::ZERO; body.base.len()], vec![vec![]; body.base.len()]);
    for t in body.indices[p.start..p.start + p.len].as_chunks::<3>().0 {
        let t = t.map(|i| body.verts[i as usize] as usize);
        let x = (body.base[t[1]] - body.base[t[0]]).cross(body.base[t[2]] - body.base[t[0]]);
        for i in 0..3 {
            out[t[i]] += x;
            near[t[i]].extend([t[(i + 1) % 3], t[(i + 2) % 3]]);
        }
    }
    let at: Vec<usize> = (0..out.len()).filter(|v| out[*v].length() > 1e-9).collect();
    Skin { at, out: out.into_iter().map(|n| n.normalize_or_zero()).collect(), near }
}

/// Whether going `far` out from `o` along `d` meets one of `tris`. Cloth a little under the
/// skin counts.
fn covered(o: Vec3, d: Vec3, far: f32, tris: &[([Vec3; 3], Vec3, f32)]) -> bool {
    let (mid, reach) = (o + d * far * 0.5, far * 0.5 + 0.2);
    tris.iter().filter(|(_, c, r)| c.distance_squared(mid) < (reach + r).powi(2)).any(|([a, b, c], ..)| {
        let (e1, e2, s) = (b - a, c - a, o - a);
        let h = d.cross(e2);
        let det = e1.dot(h);
        if det.abs() < 1e-12 {
            return false;
        }
        let q = s.cross(e1);
        let (u, v, t) = (s.dot(h) / det, d.dot(q) / det, e2.dot(q) / det);
        u >= -1e-4 && v >= -1e-4 && u + v <= 1.0001 && t > -0.2 && t < far
    })
}

/// Which slot something belongs in, by the share of each part of the body it covers: not by
/// its name or tags, which are often wrong.
fn belongs(body: &Body, skin: &Skin, tris: &[([Vec3; 3], Vec3, f32)]) -> (&'static str, String) {
    let part = |bones: &[&str], far: f32| -> f32 {
        let of: Vec<usize> = skin
            .at
            .iter()
            .copied()
            .filter(|v| {
                let name = body.joints[body.bones[*v][0] as usize].name.trim_start_matches("mixamorig:");
                bones.contains(&name.trim_start_matches("Left").trim_start_matches("Right"))
            })
            .collect();
        let some: Vec<usize> = of.iter().copied().step_by((of.len() / 150).max(1)).collect();
        some.iter().filter(|v| covered(body.base[**v], skin.out[**v], far, tris)).count() as f32 / some.len() as f32
    };
    let (chest, hips) = (part(&["Spine1", "Spine2", "Shoulder"], 0.8), part(&["Hips"], 3.0));
    let (thigh, calf, foot) = (part(&["UpLeg"], 3.0), part(&["Leg"], 3.0), part(&["Foot", "ToeBase"], 0.8));
    let slot = match () {
        _ if chest >= 0.25 && thigh >= 0.25 => "whole",
        _ if chest >= 0.25 => "top",
        _ if hips >= 0.25 => "bottom",
        _ if foot >= 0.1 || calf >= 0.2 => "shoes",
        _ => "nothing",
    };
    (slot, format!("chest {chest:.2}, hips {hips:.2}, thighs {thigh:.2}, calves {calf:.2}, feet {foot:.2}"))
}

/// Texels nothing shows through take the shade round them, so no edge is darkened.
fn bleed(shade: &mut [f32], alpha: &[f32], n: usize) {
    if n < 2 {
        return;
    }
    let half = n / 2;
    let (mut s, mut a) = (vec![0.0; half * half], vec![0.0f32; half * half]);
    for y in 0..n {
        for x in 0..n {
            let (i, j) = (y * n + x, y / 2 * half + x / 2);
            s[j] += shade[i] * alpha[i];
            a[j] += alpha[i];
        }
    }
    for (s, a) in s.iter_mut().zip(&mut a) {
        if *a > 0.0 {
            *s /= *a;
        }
        *a = a.min(1.0);
    }
    bleed(&mut s, &a, half);
    for y in 0..n {
        for x in 0..n {
            let i = y * n + x;
            let k = (alpha[i] * 8.0).min(1.0);
            shade[i] = shade[i] * k + s[y / 2 * half + x / 2] * (1.0 - k);
        }
    }
}

/// The strands without the broad light and dark patches behind them, which any other colour
/// would make blotches of.
fn even(shade: &[f32], alpha: &[f32], n: usize) -> Vec<f32> {
    use image::imageops::{FilterType, resize};
    let pic = |f: &dyn Fn(usize) -> f32| image::ImageBuffer::<image::Luma<f32>, Vec<f32>>::from_fn(n as u32, n as u32, |x, y| image::Luma([f(y as usize * n + x as usize)]));
    let broad = |p| resize(&resize(&p, 48, 48, FilterType::Triangle), n as u32, n as u32, FilterType::CatmullRom).into_raw();
    let (sum, share) = (broad(pic(&|i| shade[i] * (alpha[i] + 1e-3))), broad(pic(&|i| alpha[i] + 1e-3)));
    let strand: Vec<f32> = (0..n * n).map(|i| (shade[i] / (sum[i] / share[i].max(1e-4)).max(0.02)).clamp(0.1, 6.0).ln()).collect();
    // A picture made for black hair has far more contrast than any lighter hair could.
    let solid: f32 = alpha.iter().sum();
    let mean = strand.iter().zip(alpha).map(|(s, a)| s * a).sum::<f32>() / solid;
    let spread = (strand.iter().zip(alpha).map(|(s, a)| (s - mean).powi(2) * a).sum::<f32>() / solid).sqrt();
    let k = (0.2 / spread).min(1.0);
    strand.iter().map(|s| ((s - mean) * k).clamp(-0.7, 0.5).exp()).collect()
}

/// To a whole part of `n`: nothing anyone sees (0.02 mm), and it packs far smaller.
fn round(x: f32, n: f32) -> f32 {
    (x * n).round() / n
}

/// Where each eye is on their picture, and how far it reaches from there.
const EYE_AT: [Vec2; 2] = [Vec2::new(0.2914, 0.7057), Vec2::new(0.7043, 0.2971)];
const EYE_WIDE: f32 = 0.29;

/// The eyeballs without the clear shell over them (what is under it is all there is to see),
/// each on its own half of a picture twice as wide as high.
fn eyeballs(obj: &mut obj::Obj) {
    let shell = |c: &(usize, usize)| obj.uv[c.1].x > 0.86 && obj.uv[c.1].y < 0.14;
    for faces in obj.groups.values_mut() {
        faces.retain(|f| !f.iter().all(shell));
    }
    for uv in &mut obj.uv {
        let p = Vec2::new(uv.x, 1.0 - uv.y);
        let i = (p.distance(EYE_AT[1]) < p.distance(EYE_AT[0])) as usize;
        let q = (p - EYE_AT[i]) / (2.0 * EYE_WIDE) + 0.5;
        *uv = Vec2::new((q.x + i as f32) / 2.0, 1.0 - q.y);
    }
}

struct Packed {
    about: Value,
    blob: Vec<u8>,
    said: String,
}

fn pack(slot: &str, id: &str, label: &str, dir: &Path, packs: &HashMap<String, Value>, skin: &Skin) -> Packed {
    let body = Body::get();
    let clothes = is_clothes(slot);
    let clo = std::fs::read_dir(dir).unwrap().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "mhclo")).unwrap_or_else(|| panic!("{id}: no .mhclo"));
    let text = String::from_utf8_lossy(&std::fs::read(clo).unwrap()).to_string();
    let word = |text: &str, k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix([' ', '\t']).map(|v| v.trim().to_string()));
    let material = dir.join(if slot == "eyes" { format!("../materials/{id}.mhmat") } else { word(&text, "material").unwrap_or_else(|| panic!("{id}: no material")) });
    let beside = material.parent().unwrap().to_path_buf();
    let material = String::from_utf8_lossy(&std::fs::read(material).unwrap()).to_string();
    let mut obj = read_obj(&dir.join(word(&text, "obj_file").unwrap()));
    if slot == "eyes" {
        eyeballs(&mut obj);
    }
    assert!(slot != "eyes" || material.contains("explicitly released as CC0"));
    let from = from(id, &text, packs);
    // Each vertex: three of the body's positions with shares, and how far off them.
    let (mut scale, mut rows, mut listing, mut gone, mut going) = (HashMap::new(), vec![], false, vec![], false);
    for l in text.lines().filter(|l| !l.starts_with('#')) {
        let w: Vec<&str> = l.split_whitespace().collect();
        match w.first() {
            Some(k) if k.ends_with("_scale") => {
                scale.insert(k.to_string(), (w[1].parse::<u32>().unwrap(), w[2].parse::<u32>().unwrap(), w[3].parse::<f32>().unwrap()));
            }
            Some(&"verts") => listing = true,
            Some(&"delete_verts") => (listing, going) = (false, true),
            Some(k) if listing && k.parse::<u16>().is_ok() => {
                let n: Vec<f32> = w.iter().map(|x| x.parse().unwrap()).collect();
                rows.push(if n.len() == 1 { ([n[0] as u16; 3], [1.0, 0.0, 0.0], [0.0; 3]) } else { ([n[0] as u16, n[1] as u16, n[2] as u16], [n[3], n[4], n[5]], [n[6], n[7], n[8]]) });
            }
            // Single ones, and runs: `12 - 20`.
            Some(_) if going => {
                let mut i = 0;
                while i < w.len() {
                    let Ok(a) = w[i].parse::<usize>() else { break };
                    let run = w.get(i + 1) == Some(&"-");
                    let b = if run { w[i + 2].parse().unwrap() } else { a };
                    gone.extend(a..=b);
                    i += if run { 3 } else { 1 };
                }
            }
            _ => {}
        }
    }
    assert_eq!(rows.len(), obj.pos.len(), "{id}");
    assert!(rows.iter().flat_map(|r| r.0).all(|v| (v as usize) < body.base.len() && body.weights[v as usize].element_sum() > 0.99), "{id}");
    let scale = ["x_scale", "y_scale", "z_scale"].map(|k| scale.get(k).copied().unwrap_or((0, 0, 0.0)));
    let (mut seen, mut corners, mut tris) = (HashMap::new(), vec![], vec![]);
    for f in obj.groups.values().flatten() {
        let ids: Vec<u16> = f
            .iter()
            .map(|c| {
                *seen.entry(*c).or_insert_with(|| {
                    corners.push(*c);
                    u16::try_from(corners.len() - 1).unwrap()
                })
            })
            .collect();
        (1..ids.len() - 1).for_each(|i| tris.extend([ids[0], ids[i], ids[i + 1]]));
    }
    assert!(tris.len() / 3 <= MOST, "{id}: {} triangles", tris.len() / 3);

    // On the body as it is: what it covers, and so where it belongs and what it hides.
    let mut hides: Vec<u16> = vec![];
    let mut nearest: Vec<[u16; 2]> = vec![];
    let mut said = String::new();
    if clothes {
        let size: Vec3 = std::array::from_fn(|k| if scale[k].2 == 0.0 { 1.0 } else { (body.base[scale[k].0 as usize][k] - body.base[scale[k].1 as usize][k]).abs() / scale[k].2 }).into();
        let at: Vec<Vec3> = rows.iter().map(|(v, w, d)| (0..3).map(|i| body.base[v[i] as usize] * w[i]).sum::<Vec3>() + Vec3::from_array(*d) * size).collect();
        let shape: Vec<_> = tris
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| {
                let t = t.map(|i| at[corners[i as usize].0]);
                let mid = (t[0] + t[1] + t[2]) / 3.0;
                (t, mid, t.iter().map(|p| p.distance(mid)).fold(0.0, f32::max))
            })
            .collect();
        let (is, why) = belongs(body, skin, &shape);
        assert_eq!(is, slot, "{id} covers: {why}");
        // Skin close under cloth, well away from its edges, is never seen. The file's own list
        // is better where it has one: it knows the loose parts.
        let mut under = vec![false; body.base.len()];
        skin.at.iter().for_each(|&v| under[v] = covered(body.base[v], skin.out[v], 0.45, &shape));
        for _ in 0..2 {
            let last = under.clone();
            skin.at.iter().for_each(|&v| under[v] = last[v] && skin.near[v].iter().all(|n| last[*n]));
        }
        gone.iter().for_each(|&v| if let Some(u) = under.get_mut(v) { *u = true });
        // Each vertex's nearest place on the skin, and how far that is: what clothes were fitted
        // to is often not the skin but MakeHuman's unseen stand-ins for tights and skirts.
        nearest = at
            .iter()
            .map(|p| {
                let (v, far) = skin.at.iter().map(|v| (*v, body.base[*v].distance_squared(*p))).min_by(|a, b| a.1.total_cmp(&b.1)).unwrap();
                [v as u16, (far.sqrt() * 1000.0).min(65535.0) as u16]
            })
            .collect();
        hides = skin.at.iter().filter(|v| under[**v]).map(|v| *v as u16).collect();
        said = format!("; {why}; hides {}", hides.len());
    }
    let mut raw: Vec<u8> = vec![];
    for (v, w, d) in &rows {
        v.iter().for_each(|x| raw.extend(x.to_le_bytes()));
        w.iter().chain(d).for_each(|x| raw.extend(round(*x, 4096.0).to_le_bytes()));
    }
    for c in &corners {
        raw.extend((c.0 as u16).to_le_bytes());
        [obj.uv[c.1].x, 1.0 - obj.uv[c.1].y].iter().for_each(|x| raw.extend(round(*x, 8192.0).to_le_bytes()));
    }
    tris.iter().chain(&hides).chain(nearest.as_flattened()).for_each(|x| raw.extend(x.to_le_bytes()));
    let mut z = flate2::write::ZlibEncoder::new(vec![], flate2::Compression::best());
    z.write_all(&raw).unwrap();
    let mut blob = z.finish().unwrap();
    let mesh = blob.len();

    let png = beside.join(word(&material, "diffuseTexture").unwrap_or_else(|| panic!("{id}: no picture")));
    let n = if slot == "shoes" || !(clothes || slot == "hair") { 512 } else { 1024 };
    let img = image::ImageReader::open(&png).unwrap().with_guessed_format().unwrap().decode().unwrap_or_else(|e| panic!("{}: {e}", png.display())).to_rgba32f();
    let img = if img.dimensions() == (n as u32, n as u32) { img } else { image::imageops::resize(&img, n as u32, n as u32, image::imageops::FilterType::Triangle) };
    let byte = |x: f32| (x.clamp(0.0, 1.0) * 255.0).round() as u8;
    let mut alpha: Vec<f32> = img.pixels().map(|p| p[3]).collect();
    // How light cloth mostly is, and how far from that it goes (a logarithm): what a colour
    // laid on it needs.
    let (mut mid, mut spread) = (0.0, 0.0);
    let (picture, solid) = if slot == "eyes" {
        // Each eye's square of the picture, side by side.
        let img = image::open(&png).unwrap().to_rgb8();
        let mut both = image::RgbImage::new(1024, 512);
        for (i, c) in EYE_AT.iter().enumerate() {
            let k = img.width() as f32;
            let (x, y, n) = (((c.x - EYE_WIDE) * k) as u32, ((c.y - EYE_WIDE) * k) as u32, (2.0 * EYE_WIDE * k) as u32);
            let mut one = image::imageops::crop_imm(&img, x, y, n, n).to_image();
            if id == "brown" {
                // It is nearer red: as light and dark as it was, in a brown people have.
                for (x, y, p) in one.enumerate_pixels_mut() {
                    let out = Vec2::new(x as f32, y as f32).distance(Vec2::splat(n as f32 / 2.0)) / n as f32;
                    let here = ((0.205 - out) / 0.02).clamp(0.0, 1.0);
                    let light = (p[0] as f32 + p[1] as f32 + p[2] as f32) / 84.0;
                    [62.0, 36.0, 20.0].iter().enumerate().for_each(|(c, k)| p[c] = (p[c] as f32 * (1.0 - here) + (k * light).min(255.0) * here) as u8);
                }
            }
            image::imageops::replace(&mut both, &image::imageops::resize(&one, 512, 512, image::imageops::FilterType::Lanczos3), i as i64 * 512, 0);
        }
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88).encode_image(&both).unwrap();
        (jpg, vec![])
    } else if clothes {
        // Where on the picture the cloth is.
        let mut used = vec![false; n * n];
        for t in tris.as_chunks::<3>().0 {
            let t = t.map(|i| {
                let uv = obj.uv[corners[i as usize].1];
                Vec2::new(uv.x, 1.0 - uv.y) * n as f32
            });
            let area = (t[1] - t[0]).perp_dot(t[2] - t[0]);
            let (lo, hi) = (t[0].min(t[1]).min(t[2]).floor(), t[0].max(t[1]).max(t[2]).ceil());
            if area.abs() < 1e-6 || (hi - lo).max_element() > 2.0 * n as f32 {
                continue;
            }
            for y in lo.y as i32..hi.y as i32 {
                for x in lo.x as i32..hi.x as i32 {
                    let p = Vec2::new(x as f32 + 0.5, y as f32 + 0.5);
                    if (0..3).all(|k| (t[(k + 1) % 3] - p).perp_dot(t[(k + 2) % 3] - p) / area > -0.01) {
                        used[y.rem_euclid(n as i32) as usize * n + x.rem_euclid(n as i32) as usize] = true;
                    }
                }
            }
        }
        let all = used.iter().filter(|u| **u).count().max(1);
        let clear = used.iter().zip(&alpha).filter(|(u, a)| **u && **a < 0.5).count() as f32 / all as f32;
        // A few clear texels are a seam drawn a little short, not lace.
        let lace = clear > 0.01;
        said += &format!("; {:.1}% clear", clear * 100.0);
        let opaque: Vec<f32> = used.iter().zip(&alpha).map(|(u, a)| if *u && *a > 0.3 { 1.0 } else { 0.0 }).collect();
        let mut light: Vec<f32> = (0..n * n).filter(|i| opaque[*i] > 0.0).map(|i| img.as_raw().as_chunks::<4>().0[i]).map(|p| (0.3 * p[0] + 0.59 * p[1] + 0.11 * p[2]).max(0.01)).collect();
        light.sort_by(f32::total_cmp);
        mid = light[light.len() / 2];
        spread = (light.iter().map(|l| (l / mid).ln().powi(2)).sum::<f32>() / light.len() as f32).sqrt();
        let channels = [0, 1, 2].map(|c| {
            let mut ch: Vec<f32> = img.pixels().map(|p| p[c]).collect();
            bleed(&mut ch, &opaque, n);
            ch
        });
        let px: Vec<u8> = (0..n * n).flat_map(|i| [0, 1, 2].map(|c| byte(channels[c][i]))).collect();
        let (mut jpg, mut solid) = (vec![], vec![]);
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 84).encode(&px, n as u32, n as u32, image::ExtendedColorType::Rgb8).unwrap();
        if lace {
            alpha.iter_mut().zip(&used).for_each(|(a, u)| *a = if *u { *a } else { 0.0 });
            let px: Vec<u8> = alpha.iter().map(|a| byte(*a)).collect();
            image::codecs::jpeg::JpegEncoder::new_with_quality(&mut solid, 84).encode(&px, n as u32, n as u32, image::ExtendedColorType::L8).unwrap();
        }
        (jpg, solid)
    } else {
        // The picture without its colour, so it can be given any: how light each texel is
        // beside the lighter ones, and under that how solid.
        let mut shade: Vec<f32> = img.pixels().map(|p| (p[0] + p[1] + p[2]) / 3.0).collect();
        bleed(&mut shade, &alpha, n);
        let shade = even(&shade, &alpha, n);
        let mut solid: Vec<f32> = shade.iter().zip(&alpha).filter(|x| *x.1 > 0.5).map(|x| *x.0).collect();
        solid.sort_by(f32::total_cmp);
        let light = solid[solid.len() * 9 / 10].max(1e-3);
        let px: Vec<u8> = shade.iter().map(|s| byte(s / light / wundur_human::wear::LIGHTEST)).chain(alpha.iter().map(|a| byte(*a))).collect();
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 88).encode(&px, n as u32, n as u32 * 2, image::ExtendedColorType::L8).unwrap();
        (jpg, vec![])
    };
    // Folds and weave, as the light catches them, where its author made them.
    let bumps = word(&material, "normalmapTexture").filter(|_| clothes).map_or(vec![], |f| {
        let img = image::ImageReader::open(beside.join(&f)).unwrap().with_guessed_format().unwrap().decode().unwrap_or_else(|e| panic!("{id} {f}: {e}")).to_rgb8();
        let img = image::imageops::resize(&img, 512, 512, image::imageops::FilterType::Triangle);
        let mut jpg = vec![];
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 85).encode_image(&img).unwrap();
        jpg
    });
    said += &format!("; light {:.2} spread {spread:.2}; bumps {}", mid, bumps.len());
    let said = format!("{slot} {id} ({}, {}): {} triangles, mesh {mesh}, picture {}{said}", from.author, from.licence, tris.len() / 3, picture.len() + solid.len());
    let about = json!({ "slot": slot, "id": id, "name": label, "author": from.author, "licence": from.licence, "source": from.source, "after": from.after, "scale": scale,
        "places": rows.len(), "verts": corners.len(), "indices": tris.len(), "mesh": mesh, "picture": picture.len(), "solid": solid.len(), "hides": hides.len(), "bumps": bumps.len(), "mid": round(mid, 1000.0), "spread": round(spread, 1000.0) });
    blob.extend(picture);
    blob.extend(solid);
    blob.extend(bumps);
    Packed { about, blob, said }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (data, from, out) = (Path::new(&args[1]), Path::new(&args[2]), Path::new(&args[3]));
    let folders = |p: &Path| std::fs::read_dir(p).into_iter().flatten().flatten().map(|f| f.path()).filter(|p| p.is_dir()).collect::<Vec<_>>();
    // Every item's folder, by id, and what the packs say about theirs.
    let (mut dirs, mut packs) = (HashMap::new(), HashMap::new());
    for root in folders(from).into_iter().chain([data.to_path_buf()]) {
        for kind in ["hair", "eyebrows", "eyelashes", "clothes"] {
            folders(&root.join(kind)).into_iter().for_each(|d| drop(dirs.insert(d.file_name().unwrap().to_string_lossy().to_string(), d)));
        }
        for f in std::fs::read_dir(root.join("packs")).into_iter().flatten().flatten().filter(|_| root != data) {
            let about: HashMap<String, Value> = serde_json::from_slice(&std::fs::read(f.path()).unwrap()).unwrap();
            packs.extend(about);
        }
    }
    EYES.iter().for_each(|(id, _)| drop(dirs.insert(id.to_string(), data.join("eyes/high-poly"))));
    let skin = skin(Body::get());
    let list = list();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let done: Vec<std::sync::OnceLock<Packed>> = list.iter().map(|_| Default::default()).collect();
    std::thread::scope(|s| {
        for _ in 0..8 {
            s.spawn(|| {
                while let Some((i, (slot, id, label))) = Some(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).and_then(|i| Some((i, list.get(i)?))) {
                    let dir = dirs.get(id).unwrap_or_else(|| panic!("{id} isn't in the packs"));
                    done[i].set(pack(slot, id, label, dir, &packs, &skin)).ok();
                }
            });
        }
    });
    let done: Vec<Packed> = done.into_iter().map(|d| d.into_inner().unwrap()).collect();
    done.iter().for_each(|d| println!("{}", d.said));
    let h = serde_json::to_vec(&done.iter().map(|d| &d.about).collect::<Vec<_>>()).unwrap();
    let mut all = (h.len() as u32).to_le_bytes().to_vec();
    all.extend(h);
    done.iter().for_each(|d| all.extend(&d.blob));
    println!("{} items, {} bytes", done.len(), all.len());
    std::fs::write(out.join("wear.bin"), all).unwrap();
}
