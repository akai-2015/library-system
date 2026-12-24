// 图书馆借阅系统 · Rust 单机版
// 界面 egui / 数据 rusqlite（内置 SQLite）/ 打包为单文件 exe
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod db;
mod ui;
mod update;

use db::Db;
use eframe::egui::{self, Color32};
use std::path::PathBuf;
use std::sync::Arc;

// 配色：中性墨绿体系，与前一版保持一致
pub const BG: Color32 = Color32::from_rgb(244, 246, 247);
pub const PANEL: Color32 = Color32::from_rgb(255, 255, 255);
pub const LINE: Color32 = Color32::from_rgb(227, 232, 230);
pub const INK: Color32 = Color32::from_rgb(23, 34, 31);
pub const INK2: Color32 = Color32::from_rgb(74, 90, 86);
pub const INK3: Color32 = Color32::from_rgb(124, 139, 135);
pub const BRAND: Color32 = Color32::from_rgb(15, 92, 83);
pub const BRAND_INK: Color32 = Color32::from_rgb(11, 71, 64);
pub const BRAND_SOFT: Color32 = Color32::from_rgb(232, 241, 239);
pub const OK: Color32 = Color32::from_rgb(31, 122, 77);
pub const DANGER: Color32 = Color32::from_rgb(168, 50, 43);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum View {
    Dashboard,
    Books,
    Readers,
    Desk,
    Records,
    Rules,
}

pub struct BookForm {
    pub id: Option<String>,
    pub title: String,
    pub author: String,
    pub isbn: String,
    pub cat: String,
    pub total: String,
    pub err: String,
}

pub struct ReaderForm {
    pub id: Option<String>,
    pub name: String,
    pub no: String,
    pub kind: String,
    pub phone: String,
    pub active: bool,
    pub err: String,
}

pub enum Dialog {
    Book(BookForm),
    Reader(ReaderForm),
}

pub struct App {
    pub db: Db,
    pub view: View,
    pub dialog: Option<Dialog>,
    pub confirm_reset: bool,
    pub toast: Option<(String, bool)>,
    pub book_q: String,
    pub reader_q: String,
    pub rec_q: String,
    pub rec_only_active: bool,
    pub sel_book: Option<String>,
    pub sel_reader: Option<String>,
    pub sel_loan: Option<String>,
    pub desk_reader: Option<String>,
    pub desk_book: Option<String>,
    pub out_dir: PathBuf,
    pub shot_path: Option<PathBuf>,
    pub shot_frames: u32,
    pub upd: UpdState,
}

// ---- 自动升级
pub enum UpdMsg {
    Checked(Result<Option<update::Release>, String>),
    Applied(Result<(), String>),
}

pub struct UpdState {
    pub checking: bool,
    pub cand: Option<update::Release>,
    pub err: Option<String>,
    pub busy: bool,
    pub prompt: bool,
    pub manual: bool,
    pub tx: std::sync::mpsc::Sender<UpdMsg>,
    pub rx: std::sync::mpsc::Receiver<UpdMsg>,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        install_fonts(&cc.egui_ctx);
        install_style(&cc.egui_ctx);

        let dir = base_dir();
        let db_path = dir.join("library.db");
        let db = Db::open(&db_path)
            .unwrap_or_else(|e| panic!("数据库打开失败：{}（{}）", db_path.display(), e));

        let (tx, rx) = std::sync::mpsc::channel();
        let mut app = Self {
            db,
            view: match arg_value("--view").unwrap_or_default().as_str() {
                "books" => View::Books,
                "readers" => View::Readers,
                "desk" => View::Desk,
                "records" => View::Records,
                "rules" => View::Rules,
                _ => View::Dashboard,
            },
            dialog: None,
            confirm_reset: false,
            toast: None,
            book_q: String::new(),
            reader_q: String::new(),
            rec_q: String::new(),
            rec_only_active: false,
            sel_book: None,
            sel_reader: None,
            sel_loan: None,
            desk_reader: None,
            desk_book: None,
            out_dir: dir,
            shot_path: arg_value("--screenshot").map(PathBuf::from),
            shot_frames: 0,
            upd: UpdState {
                checking: false,
                cand: None,
                err: None,
                busy: false,
                prompt: false,
                manual: false,
                tx,
                rx,
            },
        };
        // 启动后自动查一次新版（静默，查到才提示）
        app.spawn_check(&cc.egui_ctx, false);
        app
    }

    // 后台查新版
    pub fn spawn_check(&mut self, ctx: &egui::Context, manual: bool) {
        if self.upd.checking || self.upd.busy {
            return;
        }
        self.upd.checking = true;
        self.upd.manual = manual;
        let tx = self.upd.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = update::check();
            let _ = tx.send(UpdMsg::Checked(r));
            ctx.request_repaint();
        });
    }

    // 后台下载并替换
    pub fn spawn_apply(&mut self, ctx: &egui::Context) {
        let Some(rel) = self.upd.cand.clone() else {
            return;
        };
        self.upd.busy = true;
        self.upd.prompt = false;
        let tx = self.upd.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let r = update::download_and_apply(&rel);
            let _ = tx.send(UpdMsg::Applied(r));
            ctx.request_repaint();
        });
    }

    // 每帧收后台结果
    pub fn poll_update(&mut self, ctx: &egui::Context) {
        while let Ok(msg) = self.upd.rx.try_recv() {
            match msg {
                UpdMsg::Checked(r) => {
                    self.upd.checking = false;
                    match r {
                        Ok(Some(rel)) => {
                            self.say(&format!("发现新版本 v{}", rel.version), false);
                            self.upd.cand = Some(rel);
                            self.upd.prompt = true;
                        }
                        Ok(None) => {
                            if self.upd.manual {
                                self.say(&format!("已是最新版本 v{}", update::CURRENT), false);
                            }
                        }
                        Err(e) => {
                            if self.upd.manual {
                                self.say(&format!("检查更新失败：{e}"), true);
                            }
                            self.upd.err = Some(e);
                        }
                    }
                    self.upd.manual = false;
                }
                UpdMsg::Applied(r) => match r {
                    Ok(()) => {
                        self.say("升级包已就绪，程序即将重启", false);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                    Err(e) => {
                        self.upd.busy = false;
                        self.say(&format!("升级失败：{e}"), true);
                    }
                },
            }
        }
    }

    // 内部验收用：--screenshot <png> 自动截一帧后退出
    pub fn shot_tick(&mut self, ctx: &egui::Context) {
        let Some(path) = self.shot_path.clone() else {
            return;
        };
        self.shot_frames += 1;
        if self.shot_frames == 6 {
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let shot = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(img) = shot {
            save_png(&path, &img);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        ctx.request_repaint();
    }

    pub fn say(&mut self, msg: &str, is_err: bool) {
        self.toast = Some((msg.to_string(), is_err));
    }

    pub fn do_export(&mut self) {
        let name = format!("借阅记录_{}.csv", db::today());
        let path = self.out_dir.join(name);
        match self.db.export_csv(&path) {
            Ok(n) => self.say(&format!("已导出 {} 行到 {}", n, path.display()), false),
            Err(e) => self.say(&format!("导出失败：{}", e), true),
        }
    }

    pub fn do_backup(&mut self) {
        let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
        let path = self.out_dir.join(format!("library_backup_{}.db", stamp));
        match self.db.backup(&path) {
            Ok(_) => self.say(&format!("已备份到 {}", path.display()), false),
            Err(e) => self.say(&format!("备份失败：{}", e), true),
        }
    }
}

fn base_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn install_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // 中文：优先微软雅黑（ttc 索引 0 = Regular），退到等线、黑体、宋体
    let candidates = [
        "C:\\Windows\\Fonts\\msyh.ttc",
        "C:\\Windows\\Fonts\\Deng.ttf",
        "C:\\Windows\\Fonts\\simhei.ttf",
        "C:\\Windows\\Fonts\\simsun.ttc",
    ];
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            let name = "cjk".to_string();
            fonts
                .font_data
                .insert(name.clone(), Arc::new(egui::FontData::from_owned(bytes)));
            fonts
                .families
                .entry(egui::FontFamily::Proportional)
                .or_default()
                .insert(0, name.clone());
            fonts
                .families
                .entry(egui::FontFamily::Monospace)
                .or_default()
                .push(name);
            break;
        }
    }
    ctx.set_fonts(fonts);
}

fn install_style(ctx: &egui::Context) {
    // 强制浅色主题，并把样式同时写入 dark/light 两套，避免主题切换后样式丢失
    ctx.set_theme(egui::ThemePreference::Light);
    use egui::{FontFamily::Proportional, FontId, TextStyle};

    let mut v = egui::Visuals::light();
    v.panel_fill = PANEL;
    v.window_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(250, 251, 251);
    v.faint_bg_color = Color32::from_rgb(248, 250, 249);
    v.override_text_color = Some(INK);
    v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, LINE);
    v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, INK2);
    v.widgets.inactive.bg_fill = Color32::from_rgb(252, 253, 253);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(252, 253, 253);
    v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_rgb(214, 222, 219));
    v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, INK2);
    v.widgets.hovered.bg_fill = BRAND_SOFT;
    v.widgets.hovered.weak_bg_fill = BRAND_SOFT;
    v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, BRAND);
    v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, BRAND_INK);
    v.widgets.active.bg_fill = BRAND_SOFT;
    v.widgets.active.weak_bg_fill = BRAND_SOFT;
    v.widgets.active.bg_stroke = egui::Stroke::new(1.0, BRAND);
    v.widgets.active.fg_stroke = egui::Stroke::new(1.0, BRAND_INK);
    v.selection.bg_fill = BRAND_SOFT;
    v.selection.stroke = egui::Stroke::new(1.0, BRAND_INK);
    v.window_stroke = egui::Stroke::new(1.0, LINE);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_black_alpha(28),
    };

    ctx.all_styles_mut(|style| {
        // 字号整体放大：正文 16.5pt，小字 14.5pt，标题 24pt；DPI 由 egui 原生换算，不会糊
        style.text_styles = [
            (TextStyle::Heading, FontId::new(24.0, Proportional)),
            (TextStyle::Body, FontId::new(16.5, Proportional)),
            (TextStyle::Button, FontId::new(16.0, Proportional)),
            (TextStyle::Small, FontId::new(14.5, Proportional)),
            (TextStyle::Monospace, FontId::new(15.0, Proportional)),
        ]
        .into();
        style.spacing.item_spacing = egui::vec2(10.0, 8.0);
        style.spacing.button_padding = egui::vec2(14.0, 9.0);
        style.spacing.interact_size.y = 38.0;
        style.spacing.combo_width = 120.0;
        style.visuals = v.clone();
    });
}
fn arg_value(key: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    let i = args.iter().position(|a| a == key)?;
    args.get(i + 1).cloned()
}

fn save_png(path: &std::path::Path, img: &egui::ColorImage) {
    let (w, h) = (img.size[0] as u32, img.size[1] as u32);
    let mut buf: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
    for px in &img.pixels {
        buf.extend_from_slice(&[px.r(), px.g(), px.b(), px.a()]);
    }
    if let Ok(file) = std::fs::File::create(path) {
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut wr) = enc.write_header() {
            let _ = wr.write_image_data(&buf);
        }
    }
}

fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!(concat!(env!("OUT_DIR"), "/icon.png"));
    let decoder = png::Decoder::new(std::io::Cursor::new(&bytes[..]));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let rgba = buf[..info.buffer_size()].to_vec();
    Some(egui::IconData {
        rgba: rgba.into(),
        width: info.width,
        height: info.height,
    })
}

fn run_selftest(out: &str) -> i32 {
    let dir = std::env::temp_dir();
    let (ok, json) = db::selftest(&dir);
    if let Err(e) = std::fs::write(out, json) {
        eprintln!("写入自检结果失败：{}", e);
        return 2;
    }
    if ok { 0 } else { 1 }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--selftest") {
        let out = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| base_dir().join("selftest.json").display().to_string());
        std::process::exit(run_selftest(&out));
    }

    if let Some(i) = args.iter().position(|a| a == "--check-update") {
        // 验收用：查一次新版，把结果写成 JSON（不启界面）
        let out = args
            .get(i + 1)
            .cloned()
            .unwrap_or_else(|| base_dir().join("update-check.json").display().to_string());
        let (ok, json) = match update::check() {
            Ok(Some(r)) => (
                true,
                format!(
                    "{{\n  \"ok\": true,\n  \"has_update\": true,\n  \"current\": \"{}\",\n  \"latest\": \"{}\",\n  \"tag\": \"{}\",\n  \"size\": {},\n  \"url\": \"{}\",\n  \"page\": \"{}\",\n  \"notes\": {}\n}}",
                    update::CURRENT,
                    r.version,
                    r.tag,
                    r.size,
                    r.url,
                    r.page,
                    serde_json::to_string(&r.notes).unwrap_or_else(|_| "\"\"".into())
                ),
            ),
            Ok(None) => (
                true,
                format!(
                    "{{\n  \"ok\": true,\n  \"has_update\": false,\n  \"current\": \"{}\"\n}}",
                    update::CURRENT
                ),
            ),
            Err(e) => (
                false,
                format!(
                    "{{\n  \"ok\": false,\n  \"current\": \"{}\",\n  \"error\": {}\n}}",
                    update::CURRENT,
                    serde_json::to_string(&e).unwrap_or_else(|_| "\"\"".into())
                ),
            ),
        };
        let _ = std::fs::write(&out, json);
        std::process::exit(if ok { 0 } else { 1 });
    }

    if args.iter().any(|a| a == "--apply-update") {
        // 验收/脚本用：查新版并直接下载替换，成功则退出等待重启
        let code = match update::check() {
            Ok(Some(r)) => match update::download_and_apply(&r) {
                Ok(()) => 0,
                Err(e) => {
                    eprintln!("{e}");
                    1
                }
            },
            Ok(None) => 0,
            Err(e) => {
                eprintln!("{e}");
                2
            }
        };
        std::process::exit(code);
    }

    let mut options = eframe::NativeOptions::default();
    options.viewport = egui::ViewportBuilder::default()
        .with_title("图书馆借阅系统")
        .with_inner_size([1520.0, 980.0])
        .with_min_inner_size([1180.0, 820.0]);
    if let Some(icon) = load_icon() {
        options.viewport = options.viewport.with_icon(icon);
    }

    eframe::run_native(
        "图书馆借阅系统",
        options,
        Box::new(|cc| Ok(Box::new(App::new(cc)))),
    )
}






