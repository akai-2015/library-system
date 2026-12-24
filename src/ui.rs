// 界面层：左侧导航 + 顶部标题栏 + 六个视图 + 表单弹窗。
use crate::db::{self, money, Loan};
use crate::*;
use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Frame, Layout, Margin, RichText, Sense,
    Stroke, Ui, Vec2,
};
use egui_extras::{Column, TableBuilder};

pub enum Act {
    AddBook,
    EditBook(String),
    DelBook(String),
    AddReader,
    EditReader(String),
    DelReader(String),
    Borrow,
    Renew(String),
    ReturnBook(String),
    Export,
    Backup,
    ResetAsk,
    ResetDo,
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _f: &mut eframe::Frame) {
        self.poll_update(ctx);
        self.nav_panel(ctx);
        self.header_panel(ctx);
        egui::CentralPanel::default()
            .frame(Frame::new().fill(BG).inner_margin(Margin::same(20)))
            .show(ctx, |ui| match self.view {
                View::Dashboard => self.view_dashboard(ui),
                View::Books => self.view_books(ui),
                View::Readers => self.view_readers(ui),
                View::Desk => self.view_desk(ui),
                View::Records => self.view_records(ui),
                View::Rules => self.view_rules(ui),
            });
        self.dialogs(ctx);
        self.confirm_reset(ctx);
        self.update_dialog(ctx);
        self.toast_ui(ctx);
        self.shot_tick(ctx);
    }
}

// ---------------------------------------------------------------- 通用小件
pub fn card(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10.0)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

pub fn card_height(ui: &mut Ui, height: f32, add: impl FnOnce(&mut Ui)) {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, LINE))
        .corner_radius(10.0)
        .inner_margin(Margin::same(16))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.set_height(height);
            add(ui);
        });
}

fn card_title(ui: &mut Ui, title: &str, hint: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(title).size(18.0).strong().color(INK));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(hint).size(14.0).color(INK3));
        });
    });
    ui.add_space(6.0);
}

pub fn primary(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(16.0).color(Color32::WHITE))
            .fill(BRAND)
            .stroke(Stroke::NONE)
            .corner_radius(8.0)
            .min_size(Vec2::new(0.0, 38.0)),
    )
    .clicked()
}

pub fn ghost(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(16.0).color(INK2))
            .fill(PANEL)
            .stroke(Stroke::new(1.0, Color32::from_rgb(210, 218, 215)))
            .corner_radius(8.0)
            .min_size(Vec2::new(0.0, 38.0)),
    )
    .clicked()
}

pub fn danger(ui: &mut Ui, text: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(text).size(16.0).color(DANGER))
            .fill(PANEL)
            .stroke(Stroke::new(1.0, Color32::from_rgb(226, 190, 186)))
            .corner_radius(8.0)
            .min_size(Vec2::new(0.0, 38.0)),
    )
    .clicked()
}

fn kpi(ui: &mut Ui, width: f32, title: &str, value: &str, foot: &str, alert: bool) {
    let stroke = if alert {
        Stroke::new(1.0, Color32::from_rgb(236, 203, 199))
    } else {
        Stroke::new(1.0, LINE)
    };
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 116.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 10.0, PANEL);
    painter.rect_stroke(rect, 10.0, stroke, egui::StrokeKind::Inside);
    let x = rect.left() + 16.0;
    painter.text(
        egui::pos2(x, rect.top() + 16.0),
        Align2::LEFT_TOP,
        title,
        FontId::new(14.0, FontFamily::Proportional),
        INK3,
    );
    painter.text(
        egui::pos2(x, rect.top() + 38.0),
        Align2::LEFT_TOP,
        value,
        FontId::new(30.0, FontFamily::Proportional),
        if alert { DANGER } else { INK },
    );
    painter.text(
        egui::pos2(x, rect.bottom() - 16.0),
        Align2::LEFT_BOTTOM,
        foot,
        FontId::new(14.0, FontFamily::Proportional),
        INK3,
    );
}

fn bar_chart(ui: &mut Ui, items: &[(String, i64)], color: Color32, label_w: f32) {
    if items.is_empty() {
        ui.label(RichText::new("暂无借阅数据").size(14.0).color(INK3));
        return;
    }
    let row_h = 32.0;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), items.len() as f32 * row_h),
        Sense::hover(),
    );
    let p = ui.painter_at(rect);
    let num_w = 36.0;
    let x0 = rect.left() + label_w;
    let x1 = (rect.right() - num_w).max(x0 + 40.0);
    let max = items.iter().map(|i| i.1).max().unwrap_or(1).max(1) as f32;
    for (i, (label, v)) in items.iter().enumerate() {
        let y = rect.top() + i as f32 * row_h;
        let cy = y + row_h / 2.0;
        p.text(
            egui::pos2(rect.left(), cy),
            Align2::LEFT_CENTER,
            clip_text(&p, label, 15.0, label_w - 8.0),
            FontId::new(15.0, FontFamily::Proportional),
            INK2,
        );
        let track = egui::Rect::from_min_max(egui::pos2(x0, cy - 5.0), egui::pos2(x1, cy + 5.0));
        p.rect_filled(track, 4.0, Color32::from_rgb(238, 241, 240));
        let w = (track.width() * (*v as f32) / max).max(5.0);
        p.rect_filled(
            egui::Rect::from_min_size(track.min, Vec2::new(w, track.height())),
            4.0,
            color,
        );
        p.text(
            egui::pos2(rect.right(), cy),
            Align2::RIGHT_CENTER,
            v.to_string(),
            FontId::new(15.0, FontFamily::Proportional),
            INK3,
        );
    }
}

fn clip_text(p: &egui::Painter, text: &str, size: f32, max_w: f32) -> String {
    let font = FontId::new(size, FontFamily::Proportional);
    if p.layout_no_wrap(text.to_owned(), font.clone(), INK2).size().x <= max_w {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut probe = out.clone();
        probe.push(ch);
        probe.push('…');
        if p.layout_no_wrap(probe, font.clone(), INK2).size().x > max_w {
            break;
        }
        out.push(ch);
    }
    out.push('…');
    out
}

fn table_head(ui: &mut Ui) {
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(2.0);
}

fn text_in(ui: &mut Ui, buf: &mut String, hint: &str, width: f32) {
    ui.add(
        egui::TextEdit::singleline(buf)
            .hint_text(RichText::new(hint).size(15.0).color(INK3))
            .font(FontId::new(16.0, FontFamily::Proportional))
            .desired_width(width)
            .margin(Margin::symmetric(10, 8)),
    );
}

// ---------------------------------------------------------------- 导航与标题
impl App {
    fn nav_panel(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("nav")
            .exact_width(232.0)
            .resizable(false)
            .frame(Frame::new().fill(PANEL))
            .show(ctx, |ui| {
                ui.add_space(20.0);
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    let (rect, _) = ui.allocate_exact_size(Vec2::splat(40.0), Sense::hover());
                    ui.painter().rect_filled(rect, 9.0, BRAND);
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        "图",
                        FontId::new(20.0, FontFamily::Proportional),
                        Color32::WHITE,
                    );
                    ui.add_space(8.0);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("图书馆借阅系统").size(17.0).strong().color(INK));
                        ui.label(
                            RichText::new("Library Circulation").size(12.5).color(INK3),
                        );
                    });
                });
                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                let items = [
                    (View::Dashboard, "概　览"),
                    (View::Books, "图书管理"),
                    (View::Readers, "读者管理"),
                    (View::Desk, "借　还　台"),
                    (View::Records, "借阅记录"),
                    (View::Rules, "规则说明"),
                ];
                for (v, label) in items {
                    let selected = self.view == v;
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width() - 20.0, 44.0),
                        Sense::click(),
                    );
                    let rect = rect.translate(Vec2::new(10.0, 0.0));
                    let p = ui.painter();
                    if selected {
                        p.rect_filled(rect, 8.0, BRAND_SOFT);
                    } else if resp.hovered() {
                        p.rect_filled(rect, 8.0, Color32::from_rgb(246, 248, 247));
                    }
                    p.text(
                        egui::pos2(rect.left() + 16.0, rect.center().y),
                        Align2::LEFT_CENTER,
                        label,
                        FontId::new(16.5, FontFamily::Proportional),
                        if selected { BRAND_INK } else { INK2 },
                    );
                    if resp.clicked() {
                        self.view = v;
                        self.sel_book = None;
                        self.sel_reader = None;
                        self.sel_loan = None;
                    }
                }

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(16.0);
                    let od = self.db.stats().overdue;
                    if od > 0 {
                        ui.horizontal(|ui| {
                            ui.add_space(18.0);
                            ui.label(
                                RichText::new(format!("● 有 {} 笔逾期待处理", od))
                                    .size(14.0)
                                    .color(DANGER),
                            );
                        });
                        ui.add_space(6.0);
                    }
                });
            });
    }

    fn header_panel(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("head")
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(22, 14)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        let (t, s) = match self.view {
                            View::Dashboard => ("概览", "馆藏、读者与借还的实时状态"),
                            View::Books => ("图书管理", "维护书目与馆藏册数"),
                            View::Readers => ("读者管理", "读者档案、状态与在借情况"),
                            View::Desk => ("借还台", "办理借出、归还与续借"),
                            View::Records => ("借阅记录", "全量借还流水"),
                            View::Rules => ("规则说明", "本系统的业务口径与数据位置"),
                        };
                        ui.label(RichText::new(t).size(24.0).strong().color(INK));
                        ui.label(RichText::new(s).size(14.0).color(INK3));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if danger(ui, "重置演示数据") {
                            self.confirm_reset = true;
                        }
                        if ghost(ui, "备份数据库") {
                            self.do_backup();
                        }
                        if ghost(ui, "导出借阅记录 CSV") {
                            self.do_export();
                        }
                        // 自动升级入口：有新版时高亮成「升级到 vX」
                        match self.upd.cand.clone() {
                            Some(rel) if !self.upd.busy => {
                                if primary(ui, &format!("升级到 v{}", rel.version)) {
                                    self.upd.prompt = true;
                                }
                            }
                            _ => {
                                let label = if self.upd.checking {
                                    "正在检查更新…"
                                } else {
                                    "检查更新"
                                };
                                if ghost(ui, label) {
                                    self.spawn_check(ctx, true);
                                }
                            }
                        }
                        ui.label(
                            RichText::new(format!("v{}", update::CURRENT))
                                .size(13.5)
                                .color(INK3),
                        );
                    });
                });
            });
        egui::TopBottomPanel::top("headline")
            .exact_height(1.0)
            .frame(Frame::new().fill(LINE))
            .show(ctx, |_ui| {});
    }

    // ------------------------------------------------------------ 概览
    fn view_dashboard(&mut self, ui: &mut Ui) {
        let st = self.db.stats();
        let gap = 14.0;
        let w = ((ui.available_width() - gap * 3.0) / 4.0).max(140.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            kpi(
                ui,
                w,
                "馆藏册数",
                &st.total_copies.to_string(),
                &format!("{} 个品种", st.kinds),
                false,
            );
            ui.add_space(gap);
            kpi(
                ui,
                w,
                "读者",
                &st.readers.to_string(),
                &format!("冻结 {} 人", st.frozen),
                false,
            );
            ui.add_space(gap);
            kpi(
                ui,
                w,
                "在借",
                &st.onloan.to_string(),
                &format!("今日借出 {} · 归还 {}", st.out_today, st.back_today),
                false,
            );
            ui.add_space(gap);
            kpi(
                ui,
                w,
                "逾期",
                &st.overdue.to_string(),
                &format!("累计罚金 {}", money(st.fines)),
                st.overdue > 0,
            );
        });

        ui.add_space(gap);
        let total_w = ui.available_width();
        let left_w = (total_w - gap) * 0.58;
        let right_w = total_w - gap - left_w;

        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.allocate_ui_with_layout(
                Vec2::new(left_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    let overdue: Vec<Loan> = self
                        .db
                        .loans(true)
                        .into_iter()
                        .filter(|l| l.is_overdue())
                        .collect();
                    card(ui, |ui| {
                        card_title(ui, "逾期提醒", "按应还日期升序");
                        if overdue.is_empty() {
                            ui.add_space(8.0);
                            ui.label(RichText::new("当前没有逾期记录").size(15.0).color(INK3));
                            ui.add_space(8.0);
                        } else {
                            TableBuilder::new(ui)
                            .id_salt("dash_overdue")
                                .striped(false)
                                .cell_layout(Layout::left_to_right(Align::Center))
                                .column(Column::initial(120.0).at_least(80.0))
                                .column(Column::initial(220.0).at_least(120.0))
                                .column(Column::initial(140.0).at_least(100.0))
                                .column(Column::initial(120.0).at_least(90.0))
                                .header(34.0, |mut h| {
                                    for t in ["读者", "图书", "应还日", "逾期"] {
                                        h.col(|ui| {
                                            ui.label(
                                                RichText::new(t).size(15.0).strong().color(INK2),
                                            );
                                        });
                                    }
                                })
                                .body(|body| {
                                    body.rows(36.0, overdue.len(), |mut row| {
                                        let l = &overdue[row.index()];
                                        row.col(|ui| {
                                            ui.label(
                                                RichText::new(&l.reader_name)
                                                    .size(15.5)
                                                    .color(DANGER),
                                            );
                                        });
                                        row.col(|ui| {
                                            ui.label(
                                                RichText::new(&l.book_title)
                                                    .size(15.5)
                                                    .color(DANGER),
                                            );
                                        });
                                        row.col(|ui| {
                                            ui.label(
                                                RichText::new(&l.due_at).size(15.5).color(DANGER),
                                            );
                                        });
                                        row.col(|ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "逾期 {} 天",
                                                    l.overdue_days()
                                                ))
                                                .size(15.5)
                                                .color(DANGER),
                                            );
                                        });
                                    });
                                });
                        }
                    });

                    ui.add_space(gap);
                    let recent = self.db.recent(6);
                    let tbl_h = 34.0 + 38.0 * recent.len() as f32;
                    card_height(ui, 44.0 + tbl_h, |ui| {
                        card_title(ui, "最近借还动态", "最新 6 条");
                        TableBuilder::new(ui)
                        .id_salt("dash_recent")
                            .striped(false)
                            .cell_layout(Layout::left_to_right(Align::Center))
                            .column(Column::initial(120.0).at_least(80.0))
                            .column(Column::initial(220.0).at_least(120.0))
                            .column(Column::initial(140.0).at_least(100.0))
                            .column(Column::initial(130.0).at_least(90.0))
                            .header(34.0, |mut h| {
                                for t in ["读者", "图书", "日期", "状态"] {
                                    h.col(|ui| {
                                        ui.label(
                                            RichText::new(t).size(15.0).strong().color(INK2),
                                        );
                                    });
                                }
                            })
                            .body(|body| {
                                body.rows(36.0, recent.len(), |mut row| {
                                    let l = &recent[row.index()];
                                    let (st_text, col) = match &l.return_at {
                                        Some(_) => ("已归还".to_string(), INK3),
                                        None if l.is_overdue() => (
                                            format!("逾期 {} 天", l.overdue_days()),
                                            DANGER,
                                        ),
                                        None => ("在借".to_string(), INK),
                                    };
                                    row.col(|ui| {
                                        ui.label(RichText::new(&l.reader_name).size(15.5).color(INK));
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(&l.book_title).size(15.5).color(INK));
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(&l.borrow_at).size(15.5).color(INK2));
                                    });
                                    row.col(|ui| {
                                        ui.label(RichText::new(st_text).size(15.5).color(col));
                                    });
                                });
                            });
                    });
                },
            );

            ui.add_space(gap);

            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    let dist = self.db.cat_dist();
                    card(ui, |ui| {
                        card_title(ui, "馆藏分类分布", "按册数");
                        bar_chart(ui, &dist, BRAND, 116.0);
                    });
                    ui.add_space(gap);
                    let hot = self.db.hot_books(5);
                    card(ui, |ui| {
                        card_title(ui, "借阅热度 Top 5", "按历史借出次数");
                        bar_chart(ui, &hot, Color32::from_rgb(127, 168, 161), 168.0);
                    });
                },
            );
        });
    }

    // ------------------------------------------------------------ 图书
    fn view_books(&mut self, ui: &mut Ui) {
        let books = self.db.books(&self.book_q);
        let mut act: Option<Act> = None;
        card_height(ui, ui.available_height() - 4.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("搜索").size(15.0).color(INK3));
                text_in(ui, &mut self.book_q, "书名 / 作者 / ISBN / 分类", 320.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, "＋ 新增图书") {
                        act = Some(Act::AddBook);
                    }
                    if let Some(id) = self.sel_book.clone() {
                        if danger(ui, "删除") {
                            act = Some(Act::DelBook(id.clone()));
                        }
                        if ghost(ui, "编辑") {
                            act = Some(Act::EditBook(id));
                        }
                    }
                    ui.label(
                        RichText::new(format!("共 {} 条", books.len()))
                            .size(14.0)
                            .color(INK3),
                    );
                });
            });
            table_head(ui);

            let sel = self.sel_book.clone();
            TableBuilder::new(ui)
            .id_salt("books")
                .striped(true)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::remainder().at_least(220.0))
                .column(Column::initial(160.0).at_least(90.0))
                .column(Column::initial(110.0).at_least(80.0))
                .column(Column::initial(90.0))
                .column(Column::initial(90.0))
                .column(Column::initial(90.0))
                .column(Column::initial(170.0).at_least(120.0))
                .header(34.0, |mut h| {
                    for t in ["书名", "作者", "分类", "馆藏", "在借", "可借", "ISBN"] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).size(15.0).strong().color(INK2));
                        });
                    }
                })
                .body(|body| {
                    body.rows(38.0, books.len(), |mut row| {
                        let b = &books[row.index()];
                        row.set_selected(sel.as_deref() == Some(b.id.as_str()));
                        row.col(|ui| {
                            ui.label(RichText::new(&b.title).size(16.0).color(INK));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&b.author).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&b.cat).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(b.total.to_string()).size(15.5).color(INK));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(b.out.to_string()).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            let c = if b.avail() > 0 { OK } else { DANGER };
                            ui.label(
                                RichText::new(b.avail().to_string()).size(15.5).color(c),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&b.isbn).size(15.0).color(INK3));
                        });
                        if row.response().clicked() {
                            act = Some(Act::EditBook(b.id.clone()));
                        }
                    });
                });
        });
        self.after(act);
    }

    // ------------------------------------------------------------ 读者
    fn view_readers(&mut self, ui: &mut Ui) {
        let readers = self.db.readers(&self.reader_q);
        let mut act: Option<Act> = None;
        card_height(ui, ui.available_height() - 4.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("搜索").size(15.0).color(INK3));
                text_in(ui, &mut self.reader_q, "姓名 / 证件号 / 类型 / 电话", 320.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if primary(ui, "＋ 新增读者") {
                        act = Some(Act::AddReader);
                    }
                    if let Some(id) = self.sel_reader.clone() {
                        if danger(ui, "删除") {
                            act = Some(Act::DelReader(id.clone()));
                        }
                        if ghost(ui, "编辑") {
                            act = Some(Act::EditReader(id));
                        }
                    }
                    ui.label(
                        RichText::new(format!("共 {} 人", readers.len()))
                            .size(14.0)
                            .color(INK3),
                    );
                });
            });
            table_head(ui);

            let sel = self.sel_reader.clone();
            TableBuilder::new(ui)
            .id_salt("readers")
                .striped(true)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(140.0).at_least(90.0))
                .column(Column::initial(170.0).at_least(120.0))
                .column(Column::initial(110.0))
                .column(Column::remainder().at_least(150.0))
                .column(Column::initial(120.0))
                .column(Column::initial(120.0))
                .header(34.0, |mut h| {
                    for t in ["姓名", "证件号", "类型", "电话", "状态", "在借"] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).size(15.0).strong().color(INK2));
                        });
                    }
                })
                .body(|body| {
                    body.rows(38.0, readers.len(), |mut row| {
                        let r = &readers[row.index()];
                        row.set_selected(sel.as_deref() == Some(r.id.as_str()));
                        row.col(|ui| {
                            ui.label(RichText::new(&r.name).size(16.0).color(INK));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.no).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.kind).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&r.phone).size(15.5).color(INK3));
                        });
                        row.col(|ui| {
                            if r.active {
                                ui.label(RichText::new("正常").size(15.5).color(OK));
                            } else {
                                ui.label(RichText::new("冻结").size(15.5).color(DANGER));
                            }
                        });
                        row.col(|ui| {
                            let c = if r.out > 0 { INK } else { INK3 };
                            ui.label(RichText::new(format!("{} 册", r.out)).size(15.5).color(c));
                        });
                        if row.response().clicked() {
                            act = Some(Act::EditReader(r.id.clone()));
                        }
                    });
                });
        });
        self.after(act);
    }

    // ------------------------------------------------------------ 借还台
    fn view_desk(&mut self, ui: &mut Ui) {
        let readers = self.db.readers("");
        let books = self.db.books("");
        let mut act: Option<Act> = None;

        card(ui, |ui| {
            card_title(
                ui,
                "办理借书",
                &format!(
                    "借期 {} 天 · 单人上限 {} 册 · 逾期 ¥{:.2}/天",
                    db::LOAN_DAYS, db::MAX_BORROW, db::FINE_PER_DAY
                ),
            );
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new("读者").size(14.0).color(INK3));
                    let cur = self
                        .desk_reader
                        .as_ref()
                        .and_then(|id| readers.iter().find(|r| &r.id == id))
                        .map(|r| format!("{}（{}）", r.name, r.no))
                        .unwrap_or_else(|| "请选择读者".to_string());
                    egui::ComboBox::from_id_salt("desk_reader")
                        .width(300.0)
                        .selected_text(RichText::new(cur).size(16.0))
                        .show_ui(ui, |ui| {
                            for r in &readers {
                                let text = format!("{}（{}）", r.name, r.no);
                                ui.selectable_value(
                                    &mut self.desk_reader,
                                    Some(r.id.clone()),
                                    RichText::new(text).size(16.0),
                                );
                            }
                        });
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.label(RichText::new("图书").size(14.0).color(INK3));
                    let cur = self
                        .desk_book
                        .as_ref()
                        .and_then(|id| books.iter().find(|b| &b.id == id))
                        .map(|b| format!("{}（可借 {}）", b.title, b.avail()))
                        .unwrap_or_else(|| "请选择图书".to_string());
                    egui::ComboBox::from_id_salt("desk_book")
                        .width(420.0)
                        .selected_text(RichText::new(cur).size(16.0))
                        .show_ui(ui, |ui| {
                            for b in &books {
                                let text = format!("{}（可借 {}）", b.title, b.avail());
                                ui.selectable_value(
                                    &mut self.desk_book,
                                    Some(b.id.clone()),
                                    RichText::new(text).size(16.0),
                                );
                            }
                        });
                });
                ui.add_space(12.0);
                ui.vertical(|ui| {
                    ui.add_space(20.0);
                    if primary(ui, "借出") {
                        act = Some(Act::Borrow);
                    }
                });
            });

            let hint = match (&self.desk_book, &self.desk_reader) {
                (Some(b), Some(r)) => match self.db.borrow_block(b, r) {
                    Some(msg) => RichText::new(format!("✕ {}", msg)).size(15.0).color(DANGER),
                    None => RichText::new("✓ 条件满足，可以借出").size(15.0).color(OK),
                },
                _ => RichText::new("选择读者与图书后，这里会提示能否借出")
                    .size(15.0)
                    .color(INK3),
            };
            ui.add_space(6.0);
            ui.label(hint);
        });

        ui.add_space(14.0);
        let active = self.db.loans(true);
        let mut act2: Option<Act> = None;
        card_height(ui, (ui.available_height() - 8.0).max(200.0), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("在借清单 · 共 {} 笔", active.len()))
                        .size(18.0)
                        .strong()
                        .color(INK),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(id) = self.sel_loan.clone() {
                        if primary(ui, "归还所选") {
                            act2 = Some(Act::ReturnBook(id.clone()));
                        }
                        if ghost(ui, "续借所选") {
                            act2 = Some(Act::Renew(id));
                        }
                    }
                    ui.label(
                        RichText::new("点选一行后可续借或归还")
                            .size(14.0)
                            .color(INK3),
                    );
                });
            });
            table_head(ui);
            let sel = self.sel_loan.clone();
            TableBuilder::new(ui)
            .id_salt("desk")
                .striped(true)
                .sense(Sense::click())
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(140.0).at_least(90.0))
                .column(Column::remainder().at_least(180.0))
                .column(Column::initial(140.0))
                .column(Column::initial(140.0))
                .column(Column::initial(150.0))
                .header(34.0, |mut h| {
                    for t in ["读者", "图书", "借出日", "应还日", "状态"] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).size(15.0).strong().color(INK2));
                        });
                    }
                })
                .body(|body| {
                    body.rows(38.0, active.len(), |mut row| {
                        let l = &active[row.index()];
                        row.set_selected(sel.as_deref() == Some(l.id.as_str()));
                        let od = l.is_overdue();
                        let main = if od { DANGER } else { INK };
                        row.col(|ui| {
                            ui.label(RichText::new(&l.reader_name).size(16.0).color(main));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&l.book_title).size(16.0).color(main));
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(&l.borrow_at).size(15.5).color(INK2),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&l.due_at).size(15.5).color(main));
                        });
                        row.col(|ui| {
                            if od {
                                ui.label(
                                    RichText::new(format!("逾期 {} 天", l.overdue_days()))
                                        .size(15.5)
                                        .color(DANGER),
                                );
                            } else {
                                let left = db::diff_days(&db::today(), &l.due_at).max(0);
                                ui.label(
                                    RichText::new(format!("剩余 {} 天", left))
                                        .size(15.5)
                                        .color(INK2),
                                );
                            }
                        });
                        if row.response().clicked() {
                            self.sel_loan = Some(l.id.clone());
                        }
                    });
                });
        });
        if let Some(a) = act2 {
            act = Some(a);
        }
        self.after(act);
    }

    // ------------------------------------------------------------ 借阅记录
    fn view_records(&mut self, ui: &mut Ui) {
        let all = self.db.loans(false);
        let q = self.rec_q.trim().to_string();
        let only_active = self.rec_only_active;
        let rows: Vec<Loan> = all
            .into_iter()
            .filter(|l| {
                (if only_active { l.return_at.is_none() } else { true })
                    && (q.is_empty()
                        || l.book_title.contains(&q)
                        || l.reader_name.contains(&q)
                        || l.id.contains(&q))
            })
            .collect();

        card_height(ui, ui.available_height() - 4.0, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new("状态").size(15.0).color(INK3));
                egui::ComboBox::from_id_salt("rec_state")
                    .width(120.0)
                    .selected_text(RichText::new(if only_active {
                        "仅在借"
                    } else {
                        "全部"
                    })
                    .size(16.0))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(
                            &mut self.rec_only_active,
                            false,
                            RichText::new("全部").size(16.0),
                        );
                        ui.selectable_value(
                            &mut self.rec_only_active,
                            true,
                            RichText::new("仅在借").size(16.0),
                        );
                    });
                ui.add_space(10.0);
                ui.label(RichText::new("搜索").size(15.0).color(INK3));
                text_in(ui, &mut self.rec_q, "读者 / 图书 / 记录号", 260.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(format!("共 {} 条 / 显示 {} 条", rows.len(), rows.len()))
                            .size(14.0)
                            .color(INK3),
                    );
                });
            });
            table_head(ui);
            TableBuilder::new(ui)
            .id_salt("records")
                .striped(true)
                .cell_layout(Layout::left_to_right(Align::Center))
                .column(Column::initial(120.0).at_least(80.0))
                .column(Column::remainder().at_least(180.0))
                .column(Column::initial(130.0))
                .column(Column::initial(130.0))
                .column(Column::initial(130.0))
                .column(Column::initial(150.0))
                .column(Column::initial(90.0))
                .header(34.0, |mut h| {
                    for t in ["读者", "图书", "借出日", "应还日", "归还日", "状态", "罚金"] {
                        h.col(|ui| {
                            ui.label(RichText::new(t).size(15.0).strong().color(INK2));
                        });
                    }
                })
                .body(|body| {
                    body.rows(38.0, rows.len(), |mut row| {
                        let l = &rows[row.index()];
                        let (state, col) = match &l.return_at {
                            Some(_) => ("已归还".to_string(), INK3),
                            None if l.is_overdue() => {
                                (format!("逾期 {} 天", l.overdue_days()), DANGER)
                            }
                            None => ("在借".to_string(), INK),
                        };
                        row.col(|ui| {
                            ui.label(RichText::new(&l.reader_name).size(15.5).color(INK));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&l.book_title).size(15.5).color(INK));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&l.borrow_at).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(&l.due_at).size(15.5).color(INK2));
                        });
                        row.col(|ui| {
                            ui.label(
                                RichText::new(l.return_at.clone().unwrap_or_else(|| "—".into()))
                                    .size(15.5)
                                    .color(INK2),
                            );
                        });
                        row.col(|ui| {
                            ui.label(RichText::new(state).size(15.5).color(col));
                        });
                        row.col(|ui| {
                            let c = if l.fine > 0.0 { DANGER } else { INK3 };
                            ui.label(
                                RichText::new(if l.fine > 0.0 {
                                    money(l.fine)
                                } else {
                                    "—".into()
                                })
                                .size(15.5)
                                .color(c),
                            );
                        });
                    });
                });
        });
    }

    // ------------------------------------------------------------ 规则说明
    fn view_rules(&mut self, ui: &mut Ui) {
        let total_w = ui.available_width();
        let gap = 14.0;
        let left_w = (total_w - gap) * 0.6;
        let right_w = total_w - gap - left_w;
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(Vec2::new(left_w, 0.0), Layout::top_down(Align::LEFT), |ui| {
                card(ui, |ui| {
                    card_title(ui, "业务口径", "写死在程序里，不靠人记");
                    let rows = [
                        ("借期", format!("{} 天，自借出当日起算", db::LOAN_DAYS)),
                        (
                            "单人上限",
                            format!("同时最多在借 {} 册", db::MAX_BORROW),
                        ),
                        (
                            "续借",
                            format!("每笔 1 次，+{} 天；已逾期不可续借", db::LOAN_DAYS),
                        ),
                        (
                            "逾期罚金",
                            format!("¥{:.2} 元/天/册，归还时按自然日结算", db::FINE_PER_DAY),
                        ),
                        (
                            "禁借拦截",
                            "读者冻结 / 有逾期未还 / 超上限 / 该书借空 / 同书未还重复借".into(),
                        ),
                        (
                            "删除保护",
                            "图书或读者存在未归还记录时不可删除".into(),
                        ),
                    ];
                    for (k, v) in rows {
                        ui.horizontal_top(|ui| {
                            ui.allocate_ui_with_layout(
                                Vec2::new(110.0, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.label(
                                        RichText::new(k).size(15.5).strong().color(INK),
                                    );
                                },
                            );
                            ui.label(RichText::new(v).size(15.5).color(INK2));
                        });
                        ui.add_space(8.0);
                    }
                });
            });
            ui.add_space(gap);
            ui.allocate_ui_with_layout(
                Vec2::new(right_w, 0.0),
                Layout::top_down(Align::LEFT),
                |ui| {
                    card(ui, |ui| {
                        card_title(ui, "数据与备份", "单机、离线");
                        ui.label(
                            RichText::new(format!(
                                "数据库：{}",
                                self.db.path.display()
                            ))
                            .size(15.0)
                            .color(INK2),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new("SQLite 单文件，随程序一起拷走即可换机；右上角可备份与导出 CSV。")
                                .size(15.0)
                                .color(INK3),
                        );
                    });
                    ui.add_space(gap);
                    card(ui, |ui| {
                        card_title(ui, "本版说明", "Rust 重写");
                        ui.label(
                            RichText::new(format!(
                                "版本：v{}（GitHub Releases 自动升级）\n\
                                 界面：egui（原生 GPU 绘制，随系统 DPI 自动缩放，不糊）\n\
                                 数据：rusqlite（内置 SQLite，无需安装服务）\n\
                                 打包：单文件 exe，双击即用\n\
                                 更新源：{}/{}",
                                update::CURRENT,
                                update::OWNER,
                                update::REPO
                            ))
                            .size(15.0)
                            .color(INK2),
                        );
                    });
                },
            );
        });
    }

    // ------------------------------------------------------------ 弹窗
    fn dialogs(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let mut save_book: Option<()> = None;
        let mut save_reader: Option<()> = None;

        if let Some(Dialog::Book(form)) = &mut self.dialog {
            let mut open = true;
            egui::Window::new(if form.id.is_some() { "编辑图书" } else { "新增图书" })
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(520.0)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    field(ui, "书名", &mut form.title, "必填");
                    field(ui, "作者", &mut form.author, "可留空");
                    field(ui, "分类", &mut form.cat, "如 文学 / 计算机");
                    field(ui, "ISBN", &mut form.isbn, "可留空");
                    field(ui, "馆藏册数", &mut form.total, "≥ 1");
                    if !form.err.is_empty() {
                        ui.label(RichText::new(&form.err).size(14.5).color(DANGER));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary(ui, "保存") {
                            save_book = Some(());
                        }
                        if ghost(ui, "取消") {
                            close = true;
                        }
                    });
                });
            if !open {
                close = true;
            }
        }

        if let Some(Dialog::Reader(form)) = &mut self.dialog {
            let mut open = true;
            egui::Window::new(if form.id.is_some() { "编辑读者" } else { "新增读者" })
                .open(&mut open)
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_width(520.0)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    field(ui, "姓名", &mut form.name, "必填");
                    field(ui, "证件号", &mut form.no, "唯一，必填");
                    field(ui, "类型", &mut form.kind, "学生 / 教师");
                    field(ui, "电话", &mut form.phone, "可留空");
                    let mut active = form.active;
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("状态").size(15.0).color(INK3));
                        ui.add_space(8.0);
                        ui.radio_value(&mut active, true, RichText::new("正常").size(16.0));
                        ui.radio_value(&mut active, false, RichText::new("冻结").size(16.0));
                    });
                    form.active = active;
                    if !form.err.is_empty() {
                        ui.label(RichText::new(&form.err).size(14.5).color(DANGER));
                    }
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if primary(ui, "保存") {
                            save_reader = Some(());
                        }
                        if ghost(ui, "取消") {
                            close = true;
                        }
                    });
                });
            if !open {
                close = true;
            }
        }

        if save_book.is_some() {
            self.save_book_form();
        }
        if save_reader.is_some() {
            self.save_reader_form();
        }
        if close {
            self.dialog = None;
        }
    }

    // ------------------------------------------------------------ 自动升级弹窗
    fn update_dialog(&mut self, ctx: &egui::Context) {
        if self.upd.busy {
            egui::Window::new("正在升级")
                .collapsible(false)
                .resizable(false)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(
                            RichText::new("正在下载升级包，完成后会自动重启…")
                                .size(15.5)
                                .color(INK2),
                        );
                    });
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("请勿手动关闭程序，下载期间图书馆数据不受影响。")
                            .size(14.0)
                            .color(INK3),
                    );
                });
            // 下载期间遮住底层，避免误操作
            egui::Area::new(egui::Id::new("upd_mask"))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ctx, |ui| {
                    let screen = ctx.screen_rect();
                    ui.painter()
                        .rect_filled(screen, 0.0, Color32::from_black_alpha(20));
                });
            return;
        }

        if !self.upd.prompt {
            return;
        }
        let Some(rel) = self.upd.cand.clone() else {
            self.upd.prompt = false;
            return;
        };

        let mut go = false;
        let mut later = false;
        egui::Window::new("发现新版本")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(460.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("可升级到").size(15.5).color(INK2));
                    ui.label(
                        RichText::new(format!("v{}", rel.version))
                            .size(20.0)
                            .strong()
                            .color(BRAND),
                    );
                    ui.label(
                        RichText::new(format!("（当前 v{}）", update::CURRENT))
                            .size(14.0)
                            .color(INK3),
                    );
                });
                ui.add_space(8.0);
                let notes = if rel.notes.trim().is_empty() {
                    "作者未填写更新说明。".to_string()
                } else {
                    rel.notes.trim().to_string()
                };
                egui::ScrollArea::vertical()
                    .max_height(220.0)
                    .id_salt("upd_notes")
                    .show(ui, |ui| {
                        ui.label(RichText::new(notes).size(15.0).color(INK2));
                    });
                ui.add_space(8.0);
                let mb = rel.size as f64 / 1024.0 / 1024.0;
                ui.label(
                    RichText::new(format!(
                        "安装包 {:.1} MB · 来源 {} / {} · 升级包下载完成后自动替换并重启，书目与借阅数据保留。",
                        mb,
                        update::OWNER,
                        update::REPO
                    ))
                    .size(13.5)
                    .color(INK3),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if primary(ui, "立即升级") {
                        go = true;
                    }
                    if ghost(ui, "稍后再说") {
                        later = true;
                    }
                    if ghost(ui, "查看发布页") {
                        ui.ctx()
                            .open_url(egui::OpenUrl::new_tab(rel.page.clone()));
                    }
                });
            });

        if go {
            self.spawn_apply(ctx);
        } else if later {
            self.upd.prompt = false;
        }
    }

    fn confirm_reset(&mut self, ctx: &egui::Context) {
        if !self.confirm_reset {
            return;
        }
        let mut go = false;
        let mut cancel = false;
        egui::Window::new("重置演示数据")
            .collapsible(false)
            .resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new("将清空现有全部图书、读者与借阅记录，恢复为初始演示数据。\n此操作不可撤销。")
                        .size(15.5)
                        .color(INK2),
                );
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    if danger(ui, "确认重置") {
                        go = true;
                    }
                    if ghost(ui, "取消") {
                        cancel = true;
                    }
                });
            });
        if go {
            match self.db.reset_demo() {
                Ok(_) => self.say("已重置为演示数据", false),
                Err(e) => self.say(&format!("重置失败：{}", e), true),
            }
            self.confirm_reset = false;
        }
        if cancel {
            self.confirm_reset = false;
        }
    }

    fn toast_ui(&mut self, ctx: &egui::Context) {
        let Some((msg, is_err)) = self.toast.clone() else {
            return;
        };
        let mut close = false;
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::RIGHT_BOTTOM, Vec2::new(-24.0, -24.0))
            .show(ctx, |ui| {
                Frame::new()
                    .fill(if is_err {
                        Color32::from_rgb(253, 240, 239)
                    } else {
                        Color32::from_rgb(236, 246, 241)
                    })
                    .stroke(Stroke::new(
                        1.0,
                        if is_err {
                            Color32::from_rgb(226, 190, 186)
                        } else {
                            Color32::from_rgb(186, 219, 205)
                        },
                    ))
                    .corner_radius(10.0)
                    .inner_margin(Margin::symmetric(16, 12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(&msg)
                                    .size(15.0)
                                    .color(if is_err { DANGER } else { OK }),
                            );
                            if ghost(ui, "知道了") {
                                close = true;
                            }
                        });
                    });
            });
        if close {
            self.toast = None;
        }
    }
}

fn field(ui: &mut Ui, label: &str, buf: &mut String, hint: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(96.0, 0.0), Layout::top_down(Align::LEFT), |ui| {
            ui.label(RichText::new(label).size(15.0).color(INK3));
        });
        ui.add(
            egui::TextEdit::singleline(buf)
                .hint_text(RichText::new(hint).size(15.0).color(INK3))
                .font(FontId::new(16.0, FontFamily::Proportional))
                .desired_width(380.0)
                .margin(Margin::symmetric(10, 8)),
        );
    });
    ui.add_space(8.0);
}

// ---------------------------------------------------------------- 动作落地
impl App {
    fn after(&mut self, act: Option<Act>) {
        let Some(act) = act else { return };
        match act {
            Act::AddBook => {
                self.dialog = Some(Dialog::Book(BookForm {
                    id: None,
                    title: String::new(),
                    author: String::new(),
                    isbn: String::new(),
                    cat: "文学".into(),
                    total: "1".into(),
                    err: String::new(),
                }))
            }
            Act::EditBook(id) => {
                if let Some(b) = self.db.books("").into_iter().find(|b| b.id == id) {
                    self.sel_book = Some(id);
                    self.dialog = Some(Dialog::Book(BookForm {
                        id: Some(b.id),
                        title: b.title,
                        author: b.author,
                        isbn: b.isbn,
                        cat: b.cat,
                        total: b.total.to_string(),
                        err: String::new(),
                    }));
                }
            }
            Act::DelBook(id) => match self.db.delete_book(&id) {
                Ok(_) => {
                    self.sel_book = None;
                    self.say("已删除该书", false);
                }
                Err(e) => self.say(&e, true),
            },
            Act::AddReader => {
                self.dialog = Some(Dialog::Reader(ReaderForm {
                    id: None,
                    name: String::new(),
                    no: String::new(),
                    kind: "学生".into(),
                    phone: String::new(),
                    active: true,
                    err: String::new(),
                }))
            }
            Act::EditReader(id) => {
                if let Some(r) = self.db.readers("").into_iter().find(|r| r.id == id) {
                    self.sel_reader = Some(id);
                    self.dialog = Some(Dialog::Reader(ReaderForm {
                        id: Some(r.id),
                        name: r.name,
                        no: r.no,
                        kind: r.kind,
                        phone: r.phone,
                        active: r.active,
                        err: String::new(),
                    }));
                }
            }
            Act::DelReader(id) => match self.db.delete_reader(&id) {
                Ok(_) => {
                    self.sel_reader = None;
                    self.say("已删除该读者", false);
                }
                Err(e) => self.say(&e, true),
            },
            Act::Borrow => match (&self.desk_book.clone(), &self.desk_reader.clone()) {
                (Some(b), Some(r)) => match self.db.borrow(b, r) {
                    Ok(due) => self.say(&format!("借出成功，应还日期 {}", due), false),
                    Err(e) => self.say(&e, true),
                },
                _ => self.say("请先选择读者和图书", true),
            },
            Act::Renew(id) => match self.db.renew(&id) {
                Ok(due) => self.say(&format!("续借成功，应还日期 {}", due), false),
                Err(e) => self.say(&e, true),
            },
            Act::ReturnBook(id) => match self.db.return_loan(&id) {
                Ok((late, fine)) if late > 0 => self.say(
                    &format!("已归还，逾期 {} 天，罚金 {}", late, money(fine)),
                    false,
                ),
                Ok(_) => self.say("已归还", false),
                Err(e) => self.say(&e, true),
            },
            Act::ResetDo => {}
            _ => {}
        }
    }

    fn save_book_form(&mut self) {
        let Some(Dialog::Book(form)) = &mut self.dialog else {
            return;
        };
        let total: i64 = form.total.trim().parse().unwrap_or(0);
        let res = self.db.save_book(
            form.id.as_deref(),
            &form.title,
            &form.author,
            &form.isbn,
            &form.cat,
            total,
        );
        match res {
            Ok(_) => {
                self.dialog = None;
                self.say("已保存", false);
            }
            Err(e) => form.err = e,
        }
    }

    fn save_reader_form(&mut self) {
        let Some(Dialog::Reader(form)) = &mut self.dialog else {
            return;
        };
        let res = self.db.save_reader(
            form.id.as_deref(),
            &form.name,
            &form.no,
            &form.kind,
            &form.phone,
            form.active,
        );
        match res {
            Ok(_) => {
                self.dialog = None;
                self.say("已保存", false);
            }
            Err(e) => form.err = e,
        }
    }
}





