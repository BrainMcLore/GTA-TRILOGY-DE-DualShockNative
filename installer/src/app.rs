//! egui-based installer window.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::{
    self, Align, Color32, CornerRadius, FontFamily, FontId, Frame, Layout, Margin, RichText,
    Stroke, Ui, Vec2,
};

use crate::core::{self, DllState, Event, GameDef, GameStatus, PakState, Payload, GAMES};
use crate::i18n::{event_text, strings, Lang};
use crate::payload;

const BG_TOP: Color32 = Color32::from_rgb(10, 14, 25);
const BG_BOTTOM: Color32 = Color32::from_rgb(19, 25, 43);
const CARD_BG: Color32 = Color32::from_rgb(20, 27, 45);
const CARD_BORDER: Color32 = Color32::from_rgb(40, 52, 78);
const TEXT_MAIN: Color32 = Color32::from_rgb(236, 241, 250);
const TEXT_MUTED: Color32 = Color32::from_rgb(142, 156, 184);
const GREEN: Color32 = Color32::from_rgb(94, 214, 150);
const RED: Color32 = Color32::from_rgb(255, 118, 130);
const AMBER: Color32 = Color32::from_rgb(255, 196, 92);
const BLUE: Color32 = Color32::from_rgb(108, 170, 255);

#[derive(Clone, Copy, PartialEq, Eq)]
enum LogKind {
    Info,
    Ok,
    Warn,
    Err,
}

struct LogEntry {
    kind: LogKind,
    text: String,
}

struct Slot {
    win64: Option<PathBuf>,
    status: Option<GameStatus>,
}

pub struct InstallerApp {
    lang: Lang,
    slots: [Slot; 3],
    log: Vec<LogEntry>,
    confirm_remove_all: bool,
}

fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

fn lighten(c: Color32, amount: f32) -> Color32 {
    let f = |v: u8| (v as f32 + (255.0 - v as f32) * amount).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn darken(c: Color32, amount: f32) -> Color32 {
    let f = |v: u8| (v as f32 * (1.0 - amount)).round() as u8;
    Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
}

fn with_alpha(c: Color32, alpha: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), (alpha.clamp(0.0, 1.0) * 255.0) as u8)
}

fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let fonts_dir = format!(
        "{}\\Fonts",
        std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".to_owned())
    );
    let mut regular_ok = false;
    if let Ok(bytes) = std::fs::read(format!("{fonts_dir}\\segoeui.ttf")) {
        fonts.font_data.insert(
            "segoe_ui".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [FontFamily::Proportional, FontFamily::Monospace] {
            if let Some(list) = fonts.families.get_mut(&family) {
                list.insert(0, "segoe_ui".to_owned());
            }
        }
        regular_ok = true;
    }
    let mut bold_list = Vec::new();
    if let Ok(bytes) = std::fs::read(format!("{fonts_dir}\\segoeuib.ttf")) {
        fonts.font_data.insert(
            "segoe_ui_bold".to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        bold_list.push("segoe_ui_bold".to_owned());
    }
    if bold_list.is_empty() && regular_ok {
        bold_list.push("segoe_ui".to_owned());
    }
    if let Some(prop) = fonts.families.get(&FontFamily::Proportional) {
        for name in prop {
            if !bold_list.contains(name) {
                bold_list.push(name.clone());
            }
        }
    }
    fonts
        .families
        .insert(FontFamily::Name("bold".into()), bold_list);
    ctx.set_fonts(fonts);
}

fn setup_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_TOP;
    visuals.window_fill = CARD_BG;
    visuals.extreme_bg_color = Color32::from_rgb(12, 17, 30);
    visuals.override_text_color = Some(TEXT_MAIN);
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, CARD_BORDER);
    visuals.selection.bg_fill = Color32::from_rgb(56, 80, 128);
    visuals.selection.stroke = Stroke::new(1.0_f32, TEXT_MAIN);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(10.0, 8.0);
    style.spacing.button_padding = Vec2::new(14.0, 8.0);
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(15.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(15.0, FontFamily::Proportional),
    );
    ctx.set_style(style);
}

fn soft_glow(ui: &Ui, center: egui::Pos2, radius: f32, color: Color32, strength: f32) {
    let steps = 20u32;
    let per = (1.0 - (1.0 - strength).powf(1.0 / steps as f32)) * 255.0;
    let alpha = (per.round() as u8).max(1);
    let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
    for i in (0..steps).rev() {
        let r = radius * (i as f32 + 1.0) / steps as f32;
        ui.painter().circle_filled(center, r, c);
    }
}

fn paint_background(ui: &Ui) {
    let rect = ui.max_rect();
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), BG_TOP);
    mesh.colored_vertex(rect.right_top(), BG_TOP);
    mesh.colored_vertex(rect.left_bottom(), BG_BOTTOM);
    mesh.colored_vertex(rect.right_bottom(), BG_BOTTOM);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(1, 3, 2);
    ui.painter().add(egui::Shape::mesh(mesh));

    // Soft coloured glows in the corners.
    soft_glow(
        ui,
        egui::pos2(rect.right() - 60.0, rect.top() + 10.0),
        280.0,
        Color32::from_rgb(255, 102, 171),
        0.11,
    );
    soft_glow(
        ui,
        egui::pos2(rect.left() + 30.0, rect.bottom() - 20.0),
        300.0,
        Color32::from_rgb(77, 182, 172),
        0.09,
    );
}

fn pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(9, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).color(fg).size(12.0).font(bold(12.0)));
        });
}

fn primary_button(ui: &mut Ui, text: &str, accent: Color32, min_width: f32) -> egui::Response {
    let hover = lighten(accent, 0.14);
    let active = darken(accent, 0.1);
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.hovered.bg_fill = hover;
        v.widgets.hovered.bg_stroke = Stroke::NONE;
        v.widgets.active.weak_bg_fill = active;
        v.widgets.active.bg_fill = active;
        v.widgets.active.bg_stroke = Stroke::NONE;
        ui.add(
            egui::Button::new(
                RichText::new(text)
                    .color(Color32::from_rgb(8, 12, 22))
                    .font(bold(15.0)),
            )
            .fill(accent)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(10))
            .min_size(Vec2::new(min_width, 40.0)),
        )
    })
    .inner
}

fn secondary_button(ui: &mut Ui, text: &str, min_width: f32) -> egui::Response {
    let base = Color32::from_rgb(27, 36, 58);
    let hover = Color32::from_rgb(38, 52, 84);
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.hovered.weak_bg_fill = hover;
        v.widgets.hovered.bg_fill = hover;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(86, 112, 164));
        v.widgets.active.weak_bg_fill = darken(hover, 0.1);
        v.widgets.active.bg_fill = darken(hover, 0.1);
        ui.add(
            egui::Button::new(RichText::new(text).color(TEXT_MAIN).font(bold(14.0)))
                .fill(base)
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(56, 72, 108)))
                .corner_radius(CornerRadius::same(10))
                .min_size(Vec2::new(min_width, 38.0)),
        )
    })
    .inner
}

fn danger_button(ui: &mut Ui, text: &str, min_width: f32, enabled: bool) -> egui::Response {
    let base = Color32::from_rgb(40, 24, 34);
    let hover = Color32::from_rgb(68, 30, 46);
    ui.add_enabled_ui(enabled, |ui| {
        ui.scope(|ui| {
            let v = ui.visuals_mut();
            v.widgets.hovered.weak_bg_fill = hover;
            v.widgets.hovered.bg_fill = hover;
            v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 130, 144));
            v.widgets.active.weak_bg_fill = darken(hover, 0.1);
            v.widgets.active.bg_fill = darken(hover, 0.1);
            ui.add(
                egui::Button::new(RichText::new(text).color(RED).font(bold(14.0)))
                    .fill(base)
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(104, 48, 62)))
                    .corner_radius(CornerRadius::same(10))
                    .min_size(Vec2::new(min_width, 38.0)),
            )
        })
        .inner
    })
    .inner
}

fn draw_logo(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(52.0), egui::Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(14), Color32::from_rgb(24, 32, 54));
    p.rect_stroke(
        rect,
        CornerRadius::same(14),
        Stroke::new(1.5_f32, Color32::from_rgb(78, 100, 148)),
        egui::StrokeKind::Inside,
    );
    let dots = [
        (0.62, 0.27, Color32::from_rgb(76, 217, 160)),
        (0.74, 0.40, Color32::from_rgb(255, 92, 108)),
        (0.50, 0.40, Color32::from_rgb(86, 156, 255)),
        (0.62, 0.53, Color32::from_rgb(255, 122, 182)),
    ];
    for (fx, fy, color) in dots {
        p.circle_filled(
            egui::pos2(
                rect.left() + rect.width() * fx,
                rect.top() + rect.height() * fy,
            ),
            4.2,
            color,
        );
    }
    p.circle_filled(
        egui::pos2(rect.left() + 15.0, rect.top() + 27.0),
        5.0,
        Color32::from_rgb(230, 238, 248),
    );
    p.circle_filled(
        egui::pos2(rect.left() + 27.0, rect.top() + 27.0),
        5.0,
        Color32::from_rgb(230, 238, 248),
    );
}

impl InstallerApp {
    pub fn new(cc: &eframe::CreationContext<'_>, lang: Lang) -> Self {
        setup_fonts(&cc.egui_ctx);
        setup_style(&cc.egui_ctx);
        let detected = core::detect_games();
        let payload = self_payload();
        let slots = std::array::from_fn(|i| Slot {
            status: detected[i]
                .as_deref()
                .and_then(|w| core::inspect(w, &payload)),
            win64: detected[i].clone(),
        });
        let mut app = Self {
            lang,
            slots,
            log: Vec::new(),
            confirm_remove_all: false,
        };
        let s = strings(lang);
        app.log(LogKind::Info, s.started.replace("{v}", payload::VERSION));
        let found = app.slots.iter().filter(|s| s.win64.is_some()).count();
        if found == 0 {
            app.log(LogKind::Warn, s.no_games_found.to_owned());
        } else {
            let mut lines = Vec::new();
            for (i, game) in GAMES.iter().enumerate() {
                if let Some(w) = app.slots[i].win64.clone() {
                    let installed = app.slots[i]
                        .status
                        .map(|st| st.is_installed())
                        .unwrap_or(false);
                    let state = if installed {
                        s.badge_installed
                    } else {
                        s.badge_not_installed
                    };
                    lines.push(format!("{}: {} — {}", game.title, w.display(), state));
                }
            }
            for line in lines {
                app.log(LogKind::Ok, line);
            }
        }
        app
    }

    fn log(&mut self, kind: LogKind, text: String) {
        self.log.push(LogEntry { kind, text });
        if self.log.len() > 200 {
            self.log.drain(0..self.log.len() - 200);
        }
    }

    fn refresh(&mut self, index: usize) {
        let payload = self_payload();
        self.slots[index].status = self.slots[index]
            .win64
            .as_deref()
            .and_then(|w| core::inspect(w, &payload));
    }

    fn log_events(&mut self, game: &GameDef, events: &[Event], prefix_ok: bool) {
        for ev in events {
            let kind = match ev {
                Event::ForeignDllKept | Event::NothingToRemove => LogKind::Warn,
                _ => {
                    if prefix_ok {
                        LogKind::Ok
                    } else {
                        LogKind::Info
                    }
                }
            };
            self.log(
                kind,
                format!("{}: {}", game.title, event_text(self.lang, ev)),
            );
        }
    }

    fn install(&mut self, index: usize) {
        let game = GAMES[index];
        let Some(win64) = self.slots[index].win64.clone() else {
            let s = strings(self.lang);
            self.log(LogKind::Warn, format!("{}: {}", game.title, s.path_missing));
            return;
        };
        if core::is_process_running(game.exe) {
            let s = strings(self.lang);
            let msg = s.game_running.replace("{exe}", game.exe);
            self.log(LogKind::Err, format!("{}: {msg}", game.title));
            return;
        }
        let payload = self_payload();
        match core::install_game(&game, &win64, &payload) {
            Ok(events) => {
                self.log(LogKind::Info, format!("— {} —", game.title));
                self.log_events(&game, &events, true);
            }
            Err(err) => self.log(LogKind::Err, format!("{}: {err}", game.title)),
        }
        self.refresh(index);
        self.confirm_remove_all = false;
    }

    fn uninstall(&mut self, index: usize) {
        let game = GAMES[index];
        let Some(win64) = self.slots[index].win64.clone() else {
            let s = strings(self.lang);
            self.log(LogKind::Warn, format!("{}: {}", game.title, s.path_missing));
            return;
        };
        if core::is_process_running(game.exe) {
            let s = strings(self.lang);
            let msg = s.game_running.replace("{exe}", game.exe);
            self.log(LogKind::Err, format!("{}: {msg}", game.title));
            return;
        }
        let payload = self_payload();
        match core::uninstall_game(&game, &win64, &payload) {
            Ok(events) => {
                self.log(LogKind::Info, format!("— {} —", game.title));
                self.log_events(&game, &events, false);
            }
            Err(err) => self.log(LogKind::Err, format!("{}: {err}", game.title)),
        }
        self.refresh(index);
        self.confirm_remove_all = false;
    }

    fn install_all(&mut self) {
        for i in 0..3 {
            if self.slots[i].win64.is_some() {
                self.install(i);
            }
        }
        let s = strings(self.lang);
        self.log(LogKind::Ok, s.install_all_done.to_owned());
    }

    fn uninstall_all(&mut self) {
        for i in 0..3 {
            if self.slots[i].win64.is_some() {
                self.uninstall(i);
            }
        }
        let s = strings(self.lang);
        self.log(LogKind::Ok, s.remove_all_done.to_owned());
        self.confirm_remove_all = false;
    }

    fn browse(&mut self, index: usize) {
        let game = GAMES[index];
        let s = strings(self.lang);
        let mut dialog = rfd::FileDialog::new().set_title(s.browse_title);
        if let Some(current) = &self.slots[index].win64 {
            if let Some(parent) = current
                .parent()
                .and_then(|p| p.parent())
                .and_then(|p| p.parent())
            {
                if parent.is_dir() {
                    dialog = dialog.set_directory(parent);
                }
            }
        }
        let Some(folder) = dialog.pick_folder() else {
            return;
        };
        match core::resolve_manual(&folder, &game) {
            Some(win64) => {
                self.slots[index].win64 = Some(win64.clone());
                self.refresh(index);
                let s = strings(self.lang);
                self.log(
                    LogKind::Ok,
                    s.browse_done
                        .replace("{game}", game.title)
                        .replace("{path}", &win64.display().to_string()),
                );
            }
            None => {
                let text = s.browse_bad_folder.replace("{exe}", game.exe);
                self.log(LogKind::Err, format!("{}: {text}", game.title));
            }
        }
    }

    fn header(&mut self, ui: &mut Ui) {
        let s = strings(self.lang);
        ui.horizontal(|ui| {
            draw_logo(ui);
            ui.add_space(4.0);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("DualShock Native")
                        .font(bold(30.0))
                        .color(TEXT_MAIN),
                );
                ui.add_space(-4.0);
                ui.label(RichText::new(s.subtitle).size(16.0).color(BLUE));
                ui.add_space(1.0);
                ui.label(RichText::new(s.tagline).size(12.5).color(TEXT_MUTED));
            });
            ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                // Language switch.
                ui.horizontal(|ui| {
                    let ru_selected = self.lang == Lang::Ru;
                    if lang_chip(ui, "RU", ru_selected) {
                        self.lang = Lang::Ru;
                    }
                    if lang_chip(ui, "EN", !ru_selected) {
                        self.lang = Lang::En;
                    }
                });
                ui.add_space(2.0);
                Frame::new()
                    .fill(Color32::from_rgb(24, 34, 58))
                    .corner_radius(CornerRadius::same(9))
                    .inner_margin(Margin::symmetric(10, 5))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(format!("v{}", payload::VERSION))
                                .font(bold(13.0))
                                .color(Color32::from_rgb(168, 194, 255)),
                        );
                    });
            });
        });
    }

    fn game_card(&mut self, ui: &mut Ui, index: usize) {
        let s = strings(self.lang);
        let game = GAMES[index];
        let accent = Color32::from_rgb(game.accent[0], game.accent[1], game.accent[2]);
        let win64 = self.slots[index].win64.clone();
        let status = self.slots[index].status;
        let border = if win64.is_some() {
            Color32::from_rgb(48, 62, 94)
        } else {
            Color32::from_rgb(58, 44, 62)
        };

        Frame::new()
            .fill(CARD_BG)
            .corner_radius(CornerRadius::same(18))
            .stroke(Stroke::new(1.0_f32, border))
            .inner_margin(Margin::symmetric(18, 14))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let controls_w = 384.0;
                    let total_w = ui.available_width();
                    let left_w = (total_w - controls_w).max(300.0);
                    ui.allocate_ui_with_layout(
                        Vec2::new(left_w, 76.0),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            let (badge_rect, _) =
                                ui.allocate_exact_size(Vec2::new(58.0, 58.0), egui::Sense::hover());
                            let p = ui.painter();
                            p.rect_filled(
                                badge_rect,
                                CornerRadius::same(15),
                                with_alpha(accent, 0.16),
                            );
                            p.rect_stroke(
                                badge_rect,
                                CornerRadius::same(15),
                                Stroke::new(1.5_f32, with_alpha(accent, 0.75)),
                                egui::StrokeKind::Inside,
                            );
                            p.text(
                                badge_rect.center(),
                                egui::Align2::CENTER_CENTER,
                                game.badge,
                                bold(21.0),
                                accent,
                            );

                            ui.add_space(6.0);
                            ui.vertical(|ui| {
                                let text_w = (left_w - 78.0).max(180.0);
                                ui.set_max_width(text_w);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(game.title).font(bold(18.5)).color(TEXT_MAIN),
                                    )
                                    .truncate(),
                                );
                                ui.add_space(1.0);
                                match &win64 {
                                    Some(path) => {
                                        let text = format!("{}  ·  {}", game.exe, path.display());
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(text).size(12.0).color(TEXT_MUTED),
                                            )
                                            .truncate(),
                                        )
                                        .on_hover_text(path.display().to_string());
                                    }
                                    None => {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(s.select_folder_hint)
                                                    .size(12.5)
                                                    .color(TEXT_MUTED),
                                            )
                                            .truncate(),
                                        );
                                    }
                                }
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    match &win64 {
                                        Some(_) => {
                                            pill(ui, s.badge_found, GREEN, with_alpha(GREEN, 0.13))
                                        }
                                        None => {
                                            pill(ui, s.badge_not_found, RED, with_alpha(RED, 0.13))
                                        }
                                    }
                                    if let Some(st) = status {
                                        let (text, fg) = if st.is_current() {
                                            (s.badge_installed, GREEN)
                                        } else if st.is_installed() {
                                            if st.dll == DllState::Foreign {
                                                (s.badge_partial, AMBER)
                                            } else {
                                                (s.badge_update, AMBER)
                                            }
                                        } else if st.dll == DllState::Foreign {
                                            (s.badge_foreign_vc, AMBER)
                                        } else if st.pak == PakState::Outdated
                                            || st.dll == DllState::OtherVersion
                                        {
                                            (s.badge_partial, AMBER)
                                        } else {
                                            (s.badge_not_installed, TEXT_MUTED)
                                        };
                                        pill(ui, text, fg, with_alpha(fg, 0.13));
                                    }
                                });
                            });
                        },
                    );

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let can_install = win64.is_some();
                        let installed = status.map(|st| st.is_installed()).unwrap_or(false);
                        ui.add_enabled_ui(can_install, |ui| {
                            let label = if installed {
                                s.btn_reinstall
                            } else {
                                s.btn_install
                            };
                            if primary_button(ui, label, accent, 148.0).clicked() {
                                self.install(index);
                            }
                            ui.add_space(2.0);
                            if danger_button(ui, s.btn_remove, 94.0, installed).clicked() {
                                self.uninstall(index);
                            }
                            ui.add_space(2.0);
                            if secondary_button(ui, s.btn_browse, 90.0).clicked() {
                                self.browse(index);
                            }
                        });
                    });
                });
            });
    }

    fn log_panel(&self, ui: &mut Ui) {
        let s = strings(self.lang);
        Frame::new()
            .fill(Color32::from_rgb(14, 19, 34))
            .corner_radius(CornerRadius::same(14))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(34, 44, 68)))
            .inner_margin(Margin::symmetric(16, 12))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(s.log_title.to_uppercase())
                        .font(bold(11.5))
                        .color(TEXT_MUTED),
                );
                ui.add_space(4.0);
                if self.log.is_empty() {
                    ui.label(RichText::new(s.log_empty).size(13.0).color(TEXT_MUTED));
                    return;
                }
                egui::ScrollArea::vertical()
                    .max_height(122.0)
                    .stick_to_bottom(true)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for entry in &self.log {
                            let color = match entry.kind {
                                LogKind::Info => Color32::from_rgb(160, 178, 212),
                                LogKind::Ok => GREEN,
                                LogKind::Warn => AMBER,
                                LogKind::Err => RED,
                            };
                            ui.horizontal(|ui| {
                                let (dot, _) =
                                    ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
                                ui.painter().circle_filled(dot.center(), 3.0, color);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&entry.text).size(13.0).color(color),
                                    )
                                    .wrap(),
                                );
                            });
                        }
                    });
            });
    }

    fn footer(&mut self, ui: &mut Ui) {
        let s = strings(self.lang);
        if self.confirm_remove_all {
            Frame::new()
                .fill(Color32::from_rgb(42, 24, 34))
                .corner_radius(CornerRadius::same(12))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(110, 52, 68)))
                .inner_margin(Margin::symmetric(14, 10))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(s.remove_all_confirm)
                                .size(14.0)
                                .color(TEXT_MAIN),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if danger_button(ui, s.yes, 130.0, true).clicked() {
                                self.uninstall_all();
                            }
                            if secondary_button(ui, s.no, 96.0).clicked() {
                                self.confirm_remove_all = false;
                            }
                        });
                    });
                });
            ui.add_space(4.0);
        }

        let any_found = self.slots.iter().any(|s| s.win64.is_some());
        let any_installed = self
            .slots
            .iter()
            .any(|s| s.status.map(|st| st.is_installed()).unwrap_or(false));
        ui.horizontal(|ui| {
            ui.add_enabled_ui(any_found, |ui| {
                if primary_button(
                    ui,
                    s.btn_install_all,
                    Color32::from_rgb(120, 170, 255),
                    240.0,
                )
                .clicked()
                {
                    self.install_all();
                }
                if danger_button(ui, s.btn_remove_all, 160.0, any_installed).clicked() {
                    self.confirm_remove_all = true;
                }
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let (note, color) = if payload::is_embedded() {
                    (s.footer_embedded, TEXT_MUTED)
                } else {
                    (s.footer_missing, RED)
                };
                ui.add(egui::Label::new(RichText::new(note).size(11.5).color(color)).truncate());
            });
        });
        ui.add_space(2.0);
        let version_line = s.version_fmt.replace("{v}", payload::VERSION);
        ui.label(
            RichText::new(version_line)
                .size(11.5)
                .color(Color32::from_rgb(104, 118, 148)),
        );
    }
}

fn lang_chip(ui: &mut Ui, text: &str, selected: bool) -> bool {
    let (fill, fg, stroke) = if selected {
        (
            Color32::from_rgb(64, 96, 168),
            Color32::from_rgb(245, 248, 255),
            Stroke::new(1.0_f32, Color32::from_rgb(120, 160, 240)),
        )
    } else {
        (
            Color32::from_rgb(24, 32, 54),
            TEXT_MUTED,
            Stroke::new(1.0_f32, Color32::from_rgb(48, 62, 94)),
        )
    };
    ui.add(
        egui::Button::new(RichText::new(text).font(bold(12.0)).color(fg))
            .fill(fill)
            .stroke(stroke)
            .corner_radius(CornerRadius::same(8))
            .min_size(Vec2::new(38.0, 26.0)),
    )
    .clicked()
}

fn self_payload() -> Payload<'static> {
    Payload {
        dll: payload::DLL,
        ini: payload::INI,
        pak: payload::PAK,
    }
}

impl eframe::App for InstallerApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                paint_background(ui);
                Frame::NONE
                    .inner_margin(Margin::symmetric(26, 18))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        self.header(ui);
                        ui.add_space(10.0);
                        for i in 0..GAMES.len() {
                            self.game_card(ui, i);
                            ui.add_space(6.0);
                        }
                        ui.add_space(2.0);
                        self.log_panel(ui);
                        ui.add_space(8.0);
                        self.footer(ui);
                    });
            });
    }
}
