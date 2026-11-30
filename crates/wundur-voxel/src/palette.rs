//! A palette from a picture: its main colours, by k-means over a small copy of it, ignoring
//! transparent pixels and the plain background around the subject.

use image::GenericImageView;

/// Up to `k` colours (2 to 32), most common first, as RGB.
pub fn from_image(path: &std::path::Path, k: usize) -> Result<Vec<[u8; 3]>, String> {
    let img = image::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Nearest sampling, so edges don't invent blends of two colours.
    let (w0, h0) = img.dimensions();
    let scale = (96.0 / w0.max(h0) as f32).min(1.0);
    let (w, h) = (((w0 as f32 * scale) as u32).max(1), ((h0 as f32 * scale) as u32).max(1));
    let small = img.resize_exact(w, h, image::imageops::FilterType::Nearest);
    // The corner colour is taken as the background when the corners agree.
    let corners = [small.get_pixel(0, 0), small.get_pixel(w - 1, 0), small.get_pixel(0, h - 1), small.get_pixel(w - 1, h - 1)];
    let near = |a: [u8; 4], b: [u8; 4]| (0..3).map(|i| (a[i] as i32 - b[i] as i32).abs()).sum::<i32>() < 24;
    let bg = corners.iter().all(|c| near(c.0, corners[0].0)).then_some(corners[0].0);
    let pixels: Vec<[f32; 3]> = small
        .pixels()
        .map(|(_, _, p)| p.0)
        .filter(|p| p[3] > 128 && bg.is_none_or(|b| !near(*p, b)))
        .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
        .collect();
    if pixels.is_empty() {
        return Err("the picture has no colours apart from its background".into());
    }
    Ok(kmeans(&pixels, k.clamp(2, 32)))
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

/// Deterministic: starts from the first pixel and then the farthest pixel each time.
fn kmeans(px: &[[f32; 3]], k: usize) -> Vec<[u8; 3]> {
    let mut centres = vec![px[0]];
    while centres.len() < k {
        let far = px.iter().copied().max_by(|a, b| {
            let da = centres.iter().map(|c| dist(*a, *c)).fold(f32::MAX, f32::min);
            let db = centres.iter().map(|c| dist(*b, *c)).fold(f32::MAX, f32::min);
            da.total_cmp(&db)
        });
        match far {
            Some(f) if centres.iter().all(|c| dist(f, *c) > 100.0) => centres.push(f),
            _ => break,
        }
    }
    let mut counts = vec![0usize; centres.len()];
    for _ in 0..12 {
        let mut sums = vec![[0f32; 3]; centres.len()];
        counts.fill(0);
        for p in px {
            let i = (0..centres.len()).min_by(|&a, &b| dist(*p, centres[a]).total_cmp(&dist(*p, centres[b]))).unwrap_or(0);
            for c in 0..3 {
                sums[i][c] += p[c];
            }
            counts[i] += 1;
        }
        for (i, s) in sums.iter().enumerate() {
            if counts[i] > 0 {
                centres[i] = [s[0] / counts[i] as f32, s[1] / counts[i] as f32, s[2] / counts[i] as f32];
            }
        }
    }
    // Colours under 2% of the picture are specks and edges, not the palette.
    let floor = (px.len() / 50).max(1);
    let mut order: Vec<usize> = (0..centres.len()).filter(|&i| counts[i] >= floor).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(counts[i]));
    order.into_iter().map(|i| centres[i].map(|v| v.round().clamp(0.0, 255.0) as u8)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_main_colours_and_skips_the_background() {
        let mut img = image::RgbaImage::from_pixel(64, 64, image::Rgba([255, 255, 255, 255]));
        for y in 16..48 {
            for x in 16..48 {
                img.put_pixel(x, y, if x < 32 { image::Rgba([200, 30, 30, 255]) } else { image::Rgba([30, 30, 200, 255]) });
            }
        }
        let path = std::env::temp_dir().join(format!("wundur-voxel-pal-{}.png", std::process::id()));
        img.save(&path).unwrap();
        let pal = from_image(&path, 4).unwrap();
        let _ = std::fs::remove_file(&path);
        assert_eq!(pal.len(), 2, "{pal:?}");
        assert!(pal.iter().any(|c| c[0] > 150 && c[2] < 80));
        assert!(pal.iter().any(|c| c[2] > 150 && c[0] < 80));
    }
}
