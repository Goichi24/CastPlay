//! Procedural high-resolution mesh gradient wallpapers so `rust-glass` GPU refraction,
//! dispersion, and frosted blur have rich color and contrast to bend.

pub struct WallpaperPreset {
    pub name: &'static str,
    pub dark: bool,
    pub render: fn(u32, u32) -> Vec<u8>,
}

pub const WALLPAPERS: &[WallpaperPreset] = &[
    WallpaperPreset { name: "Sequoia Aurora", dark: true, render: render_aurora },
    WallpaperPreset { name: "Ocean Glass", dark: true, render: render_ocean },
    WallpaperPreset { name: "Sunset Silk", dark: false, render: render_sunset },
    WallpaperPreset { name: "Obsidian Studio", dark: true, render: render_obsidian },
];

struct Blob {
    x: f32,
    y: f32,
    radius: f32,
    color: [f32; 3],
    weight: f32,
}

fn render_mesh(width: u32, height: u32, base: [f32; 3], blobs: &[Blob]) -> Vec<u8> {
    let mut out = vec![0u8; (width * height * 4) as usize];
    let inv_w = 1.0 / width.max(1) as f32;
    let inv_h = 1.0 / height.max(1) as f32;

    for y in 0..height {
        let ny = y as f32 * inv_h;
        for x in 0..width {
            let nx = x as f32 * inv_w;

            let mut r = base[0];
            let mut g = base[1];
            let mut b = base[2];

            // Subtle diagonal sweep + soft radial color blobs
            let wave = ((nx * 4.5 + ny * 2.2).sin() * 0.5 + 0.5) * 0.04;
            r += wave * 0.6;
            g += wave * 0.8;
            b += wave * 1.1;

            for blob in blobs {
                let dx = nx - blob.x;
                let dy = (ny - blob.y) * (height as f32 / width as f32);
                let dist2 = (dx * dx + dy * dy) / (blob.radius * blob.radius);
                let falloff = (-dist2 * 2.1).exp() * blob.weight;
                r = r * (1.0 - falloff) + blob.color[0] * falloff;
                g = g * (1.0 - falloff) + blob.color[1] * falloff;
                b = b * (1.0 - falloff) + blob.color[2] * falloff;
            }

            let idx = ((y * width + x) * 4) as usize;
            out[idx] = (r.clamp(0.0, 1.0) * 255.0) as u8;
            out[idx + 1] = (g.clamp(0.0, 1.0) * 255.0) as u8;
            out[idx + 2] = (b.clamp(0.0, 1.0) * 255.0) as u8;
            out[idx + 3] = 255;
        }
    }
    out
}

fn render_aurora(w: u32, h: u32) -> Vec<u8> {
    render_mesh(
        w,
        h,
        [0.05, 0.07, 0.14],
        &[
            Blob { x: 0.18, y: 0.22, radius: 0.52, color: [0.14, 0.48, 0.96], weight: 0.85 },
            Blob { x: 0.82, y: 0.24, radius: 0.50, color: [0.58, 0.22, 0.92], weight: 0.78 },
            Blob { x: 0.56, y: 0.78, radius: 0.56, color: [0.06, 0.76, 0.72], weight: 0.72 },
            Blob { x: 0.15, y: 0.84, radius: 0.42, color: [0.95, 0.34, 0.58], weight: 0.52 },
        ],
    )
}

fn render_ocean(w: u32, h: u32) -> Vec<u8> {
    render_mesh(
        w,
        h,
        [0.03, 0.09, 0.17],
        &[
            Blob { x: 0.22, y: 0.18, radius: 0.55, color: [0.04, 0.68, 0.92], weight: 0.82 },
            Blob { x: 0.78, y: 0.68, radius: 0.60, color: [0.10, 0.36, 0.88], weight: 0.80 },
            Blob { x: 0.52, y: 0.40, radius: 0.44, color: [0.22, 0.88, 0.80], weight: 0.58 },
        ],
    )
}

fn render_sunset(w: u32, h: u32) -> Vec<u8> {
    render_mesh(
        w,
        h,
        [0.95, 0.91, 0.96],
        &[
            Blob { x: 0.20, y: 0.20, radius: 0.55, color: [1.00, 0.60, 0.42], weight: 0.75 },
            Blob { x: 0.82, y: 0.28, radius: 0.52, color: [0.78, 0.48, 0.98], weight: 0.70 },
            Blob { x: 0.45, y: 0.82, radius: 0.58, color: [0.36, 0.74, 1.00], weight: 0.65 },
            Blob { x: 0.85, y: 0.85, radius: 0.45, color: [1.00, 0.46, 0.68], weight: 0.60 },
        ],
    )
}

fn render_obsidian(w: u32, h: u32) -> Vec<u8> {
    render_mesh(
        w,
        h,
        [0.05, 0.06, 0.08],
        &[
            Blob { x: 0.28, y: 0.26, radius: 0.48, color: [0.20, 0.30, 0.52], weight: 0.65 },
            Blob { x: 0.76, y: 0.72, radius: 0.52, color: [0.34, 0.20, 0.48], weight: 0.58 },
            Blob { x: 0.68, y: 0.22, radius: 0.38, color: [0.14, 0.46, 0.44], weight: 0.42 },
        ],
    )
}
