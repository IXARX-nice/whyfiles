//! Icone de whyfiles generee proceduralement : carre bleu arrondi + document blanc
//! avec un petit eclat (tri par IA). Aucune ressource externe, donc executable leger.

type Rgba = [u8; 4];

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn mix(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0.0, 1.0);
    [
        lerp(a[0] as f32, b[0] as f32, t) as u8,
        lerp(a[1] as f32, b[1] as f32, t) as u8,
        lerp(a[2] as f32, b[2] as f32, t) as u8,
        lerp(a[3] as f32, b[3] as f32, t) as u8,
    ]
}

fn inside_rounded(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> bool {
    let dx = (x - cx).abs() - (hw - r);
    let dy = (y - cy).abs() - (hh - r);
    if dx <= 0.0 && dy <= 0.0 {
        return true;
    }
    let dx = dx.max(0.0);
    let dy = dy.max(0.0);
    dx * dx + dy * dy <= r * r
}

fn point_in_poly(x: f32, y: f32, pts: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = pts.len() - 1;
    for i in 0..pts.len() {
        let (xi, yi) = pts[i];
        let (xj, yj) = pts[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn shade(x: f32, y: f32, size: usize) -> Rgba {
    const BG_TOP: Rgba = [58, 168, 248, 255];
    const BG_BOT: Rgba = [16, 92, 204, 255];
    const WHITE: Rgba = [248, 252, 255, 255];
    const PAPER: Rgba = [226, 240, 253, 255];
    const LINE: Rgba = [38, 132, 216, 255];
    const SPARK: Rgba = [150, 244, 255, 255];

    let s = size as f32;
    let (px, py) = (x / s, y / s);

    // Fond : carre arrondi bleu avec un leger degrade.
    if !inside_rounded(px, py, 0.5, 0.5, 0.485, 0.485, 0.22) {
        return [0, 0, 0, 0];
    }
    let mut col = mix(BG_TOP, BG_BOT, py * 0.95);

    // Ombre douce sous le document.
    let doc = [(0.27, 0.19), (0.60, 0.19), (0.735, 0.315), (0.735, 0.815), (0.27, 0.815)];
    if inside_rounded(px, py, 0.51, 0.51, 0.24, 0.32, 0.03) {
        col = mix(col, [6, 48, 108, 255], 0.30);
    }

    if point_in_poly(px, py, &doc) {
        col = WHITE;
        // Pli du coin superieur droit.
        if point_in_poly(px, py, &[(0.60, 0.19), (0.735, 0.315), (0.60, 0.315)]) {
            col = PAPER;
        }
        // Lignes de texte.
        for ly in [0.43f32, 0.535, 0.64] {
            let right = if (ly - 0.64).abs() < 0.01 { 0.56 } else { 0.655 };
            if inside_rounded(px, py, (0.345 + right) / 2.0, ly, (right - 0.345) / 2.0, 0.021, 0.02)
            {
                col = LINE;
            }
        }
    }

    // Petit eclat IA en bas a droite.
    if size >= 24 {
        let dx = (px - 0.795).abs();
        let dy = (py - 0.80).abs();
        let star = dx * 0.55 + dy * 0.20 < 0.075 || dx * 0.20 + dy * 0.55 < 0.075;
        let center = dx * dx + dy * dy < 0.0022;
        if star || center {
            col = mix(col, SPARK, 0.95);
        }
    }
    col
}

/// Rendu RGBA (lignes de haut en bas) pour l'icone de fenetre.
pub fn rgba(size: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            // 2x2 supersampling pour des bords propres.
            let mut acc = [0u32; 4];
            for sy in 0..2 {
                for sx in 0..2 {
                    let c = shade(
                        x as f32 + (sx as f32 + 0.5) / 2.0,
                        y as f32 + (sy as f32 + 0.5) / 2.0,
                        size,
                    );
                    for k in 0..4 {
                        acc[k] += c[k] as u32;
                    }
                }
            }
            for k in 0..4 {
                out.push((acc[k] / 4) as u8);
            }
        }
    }
    out
}

/// Fichier .ico multi-tailles (BMP 32 bits, compatible Windows 10).
pub fn ico_bytes() -> Vec<u8> {
    let sizes: [usize; 6] = [16, 24, 32, 48, 64, 128];
    let mut images: Vec<(usize, Vec<u8>)> = Vec::new();
    for s in sizes {
        let rgba = rgba(s);
        images.push((s, rgba));
    }

    let mut out = Vec::new();
    out.extend_from_slice(&[0u8, 0, 1, 0, images.len() as u8, 0]);
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, _) in &images {
        let dim = if *s >= 256 { 0u8 } else { *s as u8 };
        out.push(dim); // width
        out.push(dim); // height
        out.push(0); // palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bpp
        let mask_row = ((*s + 31) / 32 * 4) as u32;
        let img_size = 40 + (s * s * 4) as u32 + mask_row * *s as u32;
        out.extend_from_slice(&img_size.to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img_size;
    }

    for (s, rgba) in &images {
        let s = *s;
        out.extend_from_slice(&40u32.to_le_bytes()); // header size
        out.extend_from_slice(&(s as i32).to_le_bytes());
        out.extend_from_slice(&((s * 2) as i32).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&32u16.to_le_bytes());
        out.extend_from_slice(&0u32.to_le_bytes()); // compression
        out.extend_from_slice(&((s * s * 4) as u32).to_le_bytes());
        out.extend_from_slice(&[0u8; 16]);

        // Pixels BGRA, de bas en haut.
        for y in (0..s).rev() {
            for x in 0..s {
                let i = (y * s + x) * 4;
                out.push(rgba[i + 2]);
                out.push(rgba[i + 1]);
                out.push(rgba[i]);
                out.push(rgba[i + 3]);
            }
        }
        // Masque AND (tout opaque).
        let mask_row = ((s + 31) / 32 * 4) as usize;
        out.extend(std::iter::repeat(0u8).take(mask_row * s));
    }
    out
}

/// Icone eframe (RGBA non premultiplie).
pub fn window_icon() -> eframe::egui::IconData {
    let size = 64usize;
    eframe::egui::IconData {
        rgba: rgba(size),
        width: size as u32,
        height: size as u32,
    }
}
