use std::fs;
use std::path::PathBuf;

fn render_vi_icon_rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut rgba = vec![0u8; (size * size * 4) as usize];
    let r = s * 0.22;
    let cx = s / 2.0;
    let cy = s / 2.0;

    let mut set_px = |x: i32, y: i32, cr: u8, cg: u8, cb: u8, ca: u8| {
        if x < 0 || y < 0 || x >= size as i32 || y >= size as i32 {
            return;
        }
        let idx = ((y as u32 * size + x as u32) * 4) as usize;
        let a = ca as f32 / 255.0;
        let inv = 1.0 - a;
        rgba[idx] = (cr as f32 * a + rgba[idx] as f32 * inv).round() as u8;
        rgba[idx + 1] = (cg as f32 * a + rgba[idx + 1] as f32 * inv).round() as u8;
        rgba[idx + 2] = (cb as f32 * a + rgba[idx + 2] as f32 * inv).round() as u8;
        rgba[idx + 3] = (ca as f32 + rgba[idx + 3] as f32 * inv).min(255.0).round() as u8;
    };

    for y in 0..size {
        for x in 0..size {
            let hw = s / 2.0 - s * 0.04 - r;
            let hh = s / 2.0 - s * 0.04 - r;
            let dx = ((x as f32 + 0.5 - cx).abs() - hw).max(0.0);
            let dy = ((y as f32 + 0.5 - cy).abs() - hh).max(0.0);
            let d = dx.hypot(dy) - r;
            if d <= 0.5 {
                let alpha = if d < -0.5 {
                    255
                } else {
                    ((0.5 - d) * 255.0).round() as u8
                };
                let t = (x as f32 + y as f32) / (2.0 * s);
                if d > -s * 0.08 {
                    let cr = (255.0 * (1.0 - t * 0.45)).round() as u8;
                    let cg = (46.0 + t * 180.0).round() as u8;
                    let cb = (147.0 + t * 108.0).min(255.0).round() as u8;
                    set_px(x as i32, y as i32, cr, cg, cb, alpha);
                } else {
                    set_px(
                        x as i32,
                        y as i32,
                        (18.0 + t * 14.0) as u8,
                        (14.0 + t * 12.0) as u8,
                        (34.0 + t * 20.0) as u8,
                        alpha,
                    );
                }
            }
        }
    }

    let mut draw_seg = |x1: f32, y1: f32, x2: f32, y2: f32, thick: f32| {
        let min_x = (x1.min(x2) - thick - 1.0).floor() as i32;
        let max_x = (x1.max(x2) + thick + 1.0).ceil() as i32;
        let min_y = (y1.min(y2) - thick - 1.0).floor() as i32;
        let max_y = (y1.max(y2) + thick + 1.0).ceil() as i32;
        let vx = x2 - x1;
        let vy = y2 - y1;
        let l2 = (vx * vx + vy * vy).max(1.0);
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let proj = (((x as f32 - x1) * vx + (y as f32 - y1) * vy) / l2).clamp(0.0, 1.0);
                let px = x1 + proj * vx;
                let py = y1 + proj * vy;
                let dist = (x as f32 - px).hypot(y as f32 - py) - thick;
                if dist <= 0.5 {
                    let a = if dist < -0.5 {
                        255
                    } else {
                        ((0.5 - dist) * 255.0).round() as u8
                    };
                    let t = (x as f32 + y as f32) / (2.0 * s);
                    let cg = (46.0 + t * 155.0).clamp(0.0, 255.0) as u8;
                    let cb = (147.0 * (1.0 - t) + 255.0 * t).clamp(0.0, 255.0) as u8;
                    set_px(x, y, 255, cg, cb, a);
                }
            }
        }
    };

    let th = s * 0.068;
    draw_seg(s * 0.24, s * 0.28, s * 0.41, s * 0.72, th);
    draw_seg(s * 0.41, s * 0.72, s * 0.58, s * 0.28, th);
    draw_seg(s * 0.73, s * 0.28, s * 0.73, s * 0.72, th);

    rgba
}

/// Gera um arquivo .ico BMP 32-bit BGRA (suportado nativamente por todas as versões do Windows e rc.exe)
fn build_ico_bytes(sizes: &[u32]) -> Vec<u8> {
    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for &sz in sizes {
        let rgba = render_vi_icon_rgba(sz);
        let mut bmp = Vec::new();
        // BITMAPINFOHEADER (40 bytes)
        bmp.extend_from_slice(&40u32.to_le_bytes()); // biSize
        bmp.extend_from_slice(&(sz as i32).to_le_bytes()); // biWidth
        bmp.extend_from_slice(&((sz * 2) as i32).to_le_bytes()); // biHeight (XOR + AND)
        bmp.extend_from_slice(&1u16.to_le_bytes()); // biPlanes
        bmp.extend_from_slice(&32u16.to_le_bytes()); // biBitCount
        bmp.extend_from_slice(&0u32.to_le_bytes()); // biCompression (BI_RGB)
        bmp.extend_from_slice(&((sz * sz * 4) as u32).to_le_bytes()); // biSizeImage
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0i32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());

        // Pixels bottom-up em BGRA
        for y in (0..sz).rev() {
            for x in 0..sz {
                let i = ((y * sz + x) * 4) as usize;
                bmp.push(rgba[i + 2]); // B
                bmp.push(rgba[i + 1]); // G
                bmp.push(rgba[i]);     // R
                bmp.push(rgba[i + 3]); // A
            }
        }
        // AND mask (padded to 4-byte rows)
        let row_bytes = ((sz + 31) / 32) * 4;
        bmp.extend(std::iter::repeat(0u8).take((row_bytes * sz) as usize));
        images.push((sz, bmp));
    }

    let mut ico = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(images.len() as u16).to_le_bytes());

    let mut offset = (6 + images.len() * 16) as u32;
    for (sz, data) in &images {
        ico.push(if *sz >= 256 { 0 } else { *sz as u8 });
        ico.push(if *sz >= 256 { 0 } else { *sz as u8 });
        ico.push(0);
        ico.push(0);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in images {
        ico.extend_from_slice(&data);
    }
    ico
}

fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
        let ico_path = out_dir.join("app.ico");
        let ico_bytes = build_ico_bytes(&[16, 32, 48, 64]);
        fs::write(&ico_path, ico_bytes).expect("failed to write generated app.ico");

        let mut res = winresource::WindowsResource::new();
        res.set_icon(&ico_path.to_string_lossy());
        res.set("ProductName", "GTA VI SaveSwitcher");
        res.set("FileDescription", "GTA VI SaveSwitcher - Gerenciador Nativo de Saves");
        res.compile().expect("failed to compile Windows resource");
    }
}
