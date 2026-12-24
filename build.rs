// 把图标与版本信息嵌入 exe。
// 资源优先级：app.ico → app.ico.b64 → 程序化生成（保证 CI 无二进制资源时 exe 也有图标）
use std::io::Write;
use std::path::{Path, PathBuf};

fn decode_b64(from: &str, to: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(format!("{from}.b64")) else {
        return false;
    };
    let cleaned: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    use base64::Engine;
    match base64::engine::general_purpose::STANDARD.decode(cleaned) {
        Ok(bytes) => std::fs::write(to, bytes).is_ok(),
        Err(_) => false,
    }
}

fn in_round_rect(x: i32, y: i32, n: i32, r: i32) -> bool {
    let (x1, y1) = (n - 1, n - 1);
    let cx = x.clamp(r, x1 - r);
    let cy = y.clamp(r, y1 - r);
    let dx = (x - cx) as f32;
    let dy = (y - cy) as f32;
    dx * dx + dy * dy <= (r * r) as f32
}

/// 画"深墨绿圆角方块 + 白色摊开的书"，返回 RGBA 像素
fn draw_icon_rgba(n: i32) -> Vec<u8> {
    let r = (n as f32 * 0.2) as i32;
    let mut px = vec![0u8; (n * n * 4) as usize];
    let top = n / 4;
    let bot = n * 3 / 4;
    let lip = n / 5;
    for y in 0..n {
        for x in 0..n {
            let i = ((y * n + x) * 4) as usize;
            let mut c = [0u8, 0, 0, 0];
            if in_round_rect(x, y, n, r) {
                c = [15, 92, 83, 255];
                if (top..bot).contains(&y) {
                    let left = (lip..n / 2 - n / 16).contains(&x);
                    let right = (n / 2 + n / 16..n - lip).contains(&x);
                    if left || right {
                        c = [246, 249, 248, 255];
                        // 书页文字线
                        if (y - top) % (n / 9).max(3) == 0 && y > top + 2 {
                            c = [188, 208, 203, 255];
                        }
                    }
                }
                // 书脊
                if (bot..bot + n / 14).contains(&y) && (lip..n - lip).contains(&x) {
                    c = [232, 241, 239, 255];
                }
            }
            px[i..i + 4].copy_from_slice(&c);
        }
    }
    px
}

fn write_png(dst: &Path, n: i32, rgba: &[u8]) -> bool {
    let Ok(file) = std::fs::File::create(dst) else {
        return false;
    };
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), n as u32, n as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let Ok(mut w) = enc.write_header() else {
        return false;
    };
    w.write_image_data(rgba).is_ok()
}

fn downsample(rgba: &[u8], n: i32, m: i32) -> Vec<u8> {
    let mut out = vec![0u8; (m * m * 4) as usize];
    for y in 0..m {
        for x in 0..m {
            let sx = (x as i64 * n as i64 / m as i64).clamp(0, n as i64 - 1) as i32;
            let sy = (y as i64 * n as i64 / m as i64).clamp(0, n as i64 - 1) as i32;
            let si = ((sy * n + sx) * 4) as usize;
            let di = ((y * m + x) * 4) as usize;
            out[di..di + 4].copy_from_slice(&rgba[si..si + 4]);
        }
    }
    out
}

/// 多尺寸 BMP 版 ICO（兼容性最好）
fn write_ico(dst: &Path, sizes: &[i32], base: &[u8], base_n: i32) -> bool {
    let mut images: Vec<(i32, Vec<u8>)> = Vec::new();
    for &s in sizes {
        let px = if s == base_n {
            base.to_vec()
        } else {
            downsample(base, base_n, s)
        };
        let mut bmp = Vec::new();
        // BITMAPINFOHEADER：高度写两倍（XOR + AND 掩码）
        bmp.extend_from_slice(&40u32.to_le_bytes());
        bmp.extend_from_slice(&s.to_le_bytes());
        bmp.extend_from_slice(&(s * 2).to_le_bytes());
        bmp.extend_from_slice(&1u16.to_le_bytes());
        bmp.extend_from_slice(&32u16.to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&((s * s * 4) as u32).to_le_bytes());
        for _ in 0..4 {
            bmp.extend_from_slice(&0u32.to_le_bytes());
        }
        // 像素自下而上，BGRA
        for y in (0..s).rev() {
            for x in 0..s {
                let i = ((y * s + x) * 4) as usize;
                bmp.extend_from_slice(&[px[i + 2], px[i + 1], px[i], px[i + 3]]);
            }
        }
        // AND 掩码（每行 4 字节对齐，全 0 即可，透明由 alpha 决定）
        let row = ((s as usize + 31) / 32) * 4;
        bmp.extend(std::iter::repeat(0u8).take(row * s as usize));
        images.push((s, bmp));
    }

    let Ok(mut f) = std::fs::File::create(dst) else {
        return false;
    };
    let mut h: Vec<u8> = vec![0, 0, 1, 0];
    h.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (s, data) in &images {
        h.push(*s as u8);
        h.push(*s as u8);
        h.push(0);
        h.push(0);
        h.extend_from_slice(&1u16.to_le_bytes());
        h.extend_from_slice(&32u16.to_le_bytes());
        h.extend_from_slice(&(data.len() as u32).to_le_bytes());
        h.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        h.extend_from_slice(data);
    }
    f.write_all(&h).is_ok()
}

fn main() {
    for f in ["app.ico", "app.ico.b64", "icon.png", "icon.png.b64"] {
        println!("cargo:rerun-if-changed={f}");
    }
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let png_out = out_dir.join("icon.png");

    // 运行时窗口图标
    if std::fs::copy("icon.png", &png_out).is_err() && !decode_b64("icon.png", &png_out) {
        let px = draw_icon_rgba(128);
        write_png(&png_out, 128, &px);
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // 资源图标
    let ico = out_dir.join("app.ico");
    let mut ok = std::fs::copy("app.ico", &ico).is_ok() || decode_b64("app.ico", &ico);
    if !ok {
        let base = draw_icon_rgba(128);
        ok = write_ico(&ico, &[16, 32, 48, 128], &base, 128);
    }
    if !ok {
        println!("cargo:warning=图标资源不可用，exe 不带内嵌图标");
        return;
    }

    let mut res = winres::WindowsResource::new();
    res.set_icon(ico.to_str().expect("ico path"));
    res.set("FileDescription", "图书馆借阅系统");
    res.set("ProductName", "图书馆借阅系统");
    res.set("OriginalFilename", "图书馆借阅系统.exe");
    res.set("LegalCopyright", "");
    if let Err(e) = res.compile() {
        println!("cargo:warning=图标资源编译跳过：{}", e);
    }
}
