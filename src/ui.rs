use crate::{App, Panel, race::*, storage};
use eframe::egui::{epaint::Vertex, *};
use std::sync::Arc;
const BG: Color32 = Color32::from_rgb(10, 13, 22);
const CARD: Color32 = Color32::from_rgb(26, 31, 44);
const LINE: Color32 = Color32::from_rgb(52, 59, 75);
const TEXT: Color32 = Color32::from_rgb(246, 248, 255);
const SOFT: Color32 = Color32::from_rgb(166, 177, 200);
const LIME: Color32 = Color32::from_rgb(200, 255, 86);
const WARN: Color32 = Color32::from_rgb(255, 168, 100);
fn color([r, g, b]: [u8; 3]) -> Color32 {
    Color32::from_rgb(r, g, b)
}
fn dark(a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(8, 11, 20, a)
}
pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    for (name, data) in [
        (
            "bold",
            include_bytes!("../art/fonts/DejaVuSans-Bold.ttf").as_slice(),
        ),
        (
            "speed",
            include_bytes!("../art/fonts/DejaVuSans-BoldOblique.ttf").as_slice(),
        ),
    ] {
        fonts
            .font_data
            .insert(name.into(), Arc::new(FontData::from_static(data)));
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.into()]);
    }
    ctx.set_fonts(fonts);
    let mut style = (*ctx.style()).clone();
    style.visuals = Visuals::dark();
    style.visuals.panel_fill = BG;
    style.visuals.window_fill = BG;
    style.visuals.override_text_color = Some(TEXT);
    style.visuals.selection.bg_fill = Color32::from_rgb(72, 92, 55);
    style.visuals.widgets.active.bg_fill = Color32::from_rgb(71, 92, 59);
    style.visuals.widgets.inactive.bg_fill = CARD;
    style.visuals.widgets.inactive.weak_bg_fill = CARD;
    style.visuals.widgets.hovered.bg_fill = LINE;
    style.visuals.widgets.hovered.weak_bg_fill = LINE;
    style.spacing.item_spacing = vec2(8., 9.);
    style.spacing.interact_size.y = 30.;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::proportional(15.));
    style
        .text_styles
        .insert(TextStyle::Button, FontId::proportional(15.));
    ctx.set_style(style)
}
fn font(size: f32, bold: bool) -> FontId {
    if bold {
        FontId::new(size, FontFamily::Name("bold".into()))
    } else {
        FontId::proportional(size)
    }
}
fn italic(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("speed".into()))
}
pub fn fullscreen(ctx: &Context) {
    if ctx.input(|i| i.key_pressed(Key::F11)) {
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(
            !ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)),
        ));
    }
}
fn gradient(p: &Painter, r: Rect, colors: [Color32; 4]) {
    let mut m = Mesh::default();
    for (pos, color) in [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
    .into_iter()
    .zip(colors)
    {
        m.vertices.push(Vertex {
            pos,
            uv: epaint::WHITE_UV,
            color,
        });
    }
    m.indices.extend_from_slice(&[0, 1, 2, 0, 2, 3]);
    p.add(m);
}
fn paint_text(p: &Painter, pos: Pos2, a: Align2, text: impl ToString, f: FontId, c: Color32) {
    p.text(pos, a, text, f, c);
}
fn time(ms: u32) -> String {
    format!(
        "{:02}:{:02}.{:02}",
        ms / 60000,
        ms / 1000 % 60,
        ms / 10 % 100
    )
}
struct Canvas {
    p: Painter,
    s: f32,
    rect: Rect,
    w: f32,
    h: f32,
}
impl Canvas {
    fn new(ctx: &Context) -> Self {
        let rect = ctx.screen_rect();
        let s = (rect.height() / 760.).min(rect.width() / 1220.);
        Self {
            p: ctx.layer_painter(LayerId::background()),
            s,
            rect,
            w: rect.width() / s,
            h: rect.height() / s,
        }
    }
    fn xy(&self, x: f32, y: f32) -> Pos2 {
        self.rect.min + vec2(x, y) * self.s
    }
    fn r(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.xy(x, y), vec2(w, h) * self.s)
    }
    fn label(&self, x: f32, y: f32, size: f32, text: impl ToString, c: Color32, bold: bool) {
        paint_text(
            &self.p,
            self.xy(x, y),
            Align2::LEFT_CENTER,
            text,
            font(size * self.s, bold),
            c,
        )
    }
    fn center(&self, r: Rect, size: f32, text: impl ToString, c: Color32) {
        paint_text(
            &self.p,
            r.center(),
            Align2::CENTER_CENTER,
            text,
            font(size * self.s, true),
            c,
        )
    }
    fn box_at(&self, r: Rect, radius: f32, c: Color32) {
        self.p.rect_filled(r, radius * self.s, c);
    }
    fn button(
        &self,
        ui: &mut Ui,
        r: Rect,
        text: &str,
        fill: Color32,
        ink: Color32,
        size: f32,
    ) -> bool {
        let response = ui
            .interact(r, ui.next_auto_id(), Sense::click())
            .on_hover_cursor(CursorIcon::PointingHand);
        ui.skip_ahead_auto_ids(1);
        let c = if response.is_pointer_button_down_on() {
            fill.gamma_multiply(0.82)
        } else if response.hovered() {
            fill.lerp_to_gamma(TEXT, 0.12)
        } else {
            fill
        };
        self.box_at(r, 10., c);
        self.center(r, size, text, ink);
        response.clicked()
    }
    fn brand(&self, x: f32, y: f32) {
        for j in 0..3 {
            let u = x + j as f32 * 10.;
            let h = [11., 18., 25.][j];
            self.p.add(Shape::convex_polygon(
                vec![
                    self.xy(u, y + 12.),
                    self.xy(u + 7., y + 12.),
                    self.xy(u + 7. + h * 0.43, y + 12. - h),
                    self.xy(u + h * 0.43, y + 12. - h),
                ],
                LIME,
                Stroke::NONE,
            ));
        }
        paint_text(
            &self.p,
            self.xy(x + 45., y),
            Align2::LEFT_CENTER,
            "QERMESSE",
            italic(23. * self.s),
            TEXT,
        )
    }
    fn tag(&self, r: Rect, label: &str, c: Color32) {
        self.box_at(r, 20., dark(200));
        self.p
            .circle_filled(r.left_center() + vec2(17. * self.s, 0.), 4. * self.s, c);
        paint_text(
            &self.p,
            r.center() + vec2(7. * self.s, 0.),
            Align2::CENTER_CENTER,
            label,
            font(13. * self.s, true),
            TEXT,
        )
    }
    fn hud(&self, r: &Race) {
        let n = r.cfg.lanes().count();
        let card = (self.w - 80. - (n.saturating_sub(1)) as f32 * 12.) / n.max(1) as f32;
        let width = card.min(362.);
        let left = (self.w - (width + 12.) * n as f32 + 12.) * 0.5;
        let order = r.order();
        for (index, i) in r.cfg.lanes().enumerate() {
            let rider = r.riders[i];
            let x = left + (width + 12.) * index as f32;
            let y = self.h - 125.;
            let team = if rider.eliminated > 0 {
                SOFT
            } else {
                color(r.cfg.colors[i])
            };
            let b = self.r(x, y, width, 99.);
            self.box_at(b, 14., dark(227));
            self.box_at(self.r(x + 16., y + 15., 29., 25.), 6., team);
            self.center(self.r(x + 16., y + 15., 29., 25.), 14., i + 1, BG);
            let name = r.cfg.name(i);
            let clipped = self.p.with_clip_rect(self.r(x + 54., y, width - 112., 48.));
            paint_text(
                &clipped,
                self.xy(x + 56., y + 27.),
                Align2::LEFT_CENTER,
                name,
                font(17. * self.s, true),
                TEXT,
            );
            let rank = order.iter().position(|&id| id == i).unwrap() + 1;
            if r.ms > 0 {
                self.label(
                    x + width - 43.,
                    y + 26.,
                    15.,
                    format!("#{rank}"),
                    team,
                    true,
                );
            }
            let value = if rider.eliminated > 0 {
                "Éliminé".into()
            } else if rider.finished > 0 && r.cfg.mode == Mode::Distance {
                time(rider.finished)
            } else {
                format!("{:.1}", r.display_speed(i))
            };
            self.label(
                x + 16.,
                y + 66.,
                if rider.out() { 22. } else { 30. },
                value,
                TEXT,
                true,
            );
            if !rider.out() {
                self.label(x + 102., y + 71., 14., "km/h", SOFT, false);
            }
            paint_text(
                &self.p,
                self.xy(x + width - 17., y + 68.),
                Align2::RIGHT_CENTER,
                format!("{:.1} m", rider.distance.max(0.)),
                font(17. * self.s, true),
                team,
            );
            let progress = if rider.finished > 0 {
                1.
            } else if r.cfg.mode == Mode::Distance {
                (rider.distance / r.cfg.distance as f64).clamp(0., 1.) as f32
            } else {
                r.progress()
            };
            self.box_at(self.r(x + 15., y + 89., width - 30., 3.), 2., LINE);
            self.box_at(
                self.r(x + 15., y + 89., (width - 30.) * progress, 3.),
                2.,
                team,
            );
        }
    }
}
impl App {
    pub fn interface(&mut self, ctx: &Context) {
        fullscreen(ctx);
        let typing = ctx.wants_keyboard_input();
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.panel != Panel::Race {
                self.panel = Panel::Race;
                self.save_settings();
            } else if self.demo || self.race.as_ref().is_some_and(Race::over) {
                self.reset()
            } else if self.race.is_some() {
                self.confirm = !self.confirm
            }
        }
        if !typing && ctx.input(|i| i.key_pressed(Key::Space)) && self.panel == Panel::Race {
            if self.race.is_none() {
                self.launch(false)
            } else if self.race.as_ref().is_some_and(Race::over) {
                self.reset()
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F2)) {
            self.public = !self.public;
        }
        if self.race.is_some() && !self.public {
            self.spectacle(ctx, true);
            return;
        }
        let c = Canvas::new(ctx);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let stacked = c.h > 1040. && !self.public;
            if !self.public {
                let mut view = self.view();
                view.stacked = stacked;
                let rect = if stacked {
                    c.box_at(c.rect, 0., BG);
                    c.r(0., 0., c.w, c.h - 323.)
                } else {
                    c.rect
                };
                self.renderer.paint(&c.p, rect, view);
            } else {
                c.box_at(c.rect, 0., BG);
            }
            if self.race.is_some() {
                self.operator_live(ui, &c);
                return;
            }
            gradient(
                &c.p,
                c.r(0., 0., c.w, 151.),
                [dark(181), dark(165), dark(0), dark(0)],
            );
            if stacked {
                gradient(
                    &c.p,
                    c.r(0., c.h - 500., c.w, 177.),
                    [dark(0), dark(0), BG, BG],
                );
            } else {
                gradient(
                    &c.p,
                    c.r(0., 0., c.w * 0.58, c.h),
                    [dark(255), dark(0), dark(0), dark(255)],
                );
                gradient(
                    &c.p,
                    c.r(0., 0., c.w * 0.46, c.h),
                    [dark(245), dark(0), dark(0), dark(245)],
                );
            }
            c.brand(44., 46.);
            let source = if self.hardware {
                if self.firmware.is_empty() {
                    "Hors ligne"
                } else {
                    "Boîtier prêt"
                }
            } else {
                "Simulateur"
            };
            let dot = if self.hardware && self.firmware.is_empty() {
                WARN
            } else {
                LIME
            };
            c.tag(c.r(c.w - 585., 26., 134., 40.), source, dot);
            if c.button(
                ui,
                c.r(c.w - 441., 26., 147., 40.),
                if self.public {
                    "Fermer le public"
                } else {
                    "Écran public  ↗"
                },
                dark(220),
                TEXT,
                13.,
            ) {
                self.public = !self.public;
            }
            if c.button(
                ui,
                c.r(c.w - 284., 26., 120., 40.),
                "Historique",
                dark(220),
                TEXT,
                13.,
            ) {
                self.panel = Panel::History;
            }
            if c.button(
                ui,
                c.r(c.w - 154., 26., 112., 40.),
                "Réglages",
                dark(220),
                TEXT,
                13.,
            ) || ui
                .interact(
                    c.r(c.w - 585., 26., 134., 40.),
                    Id::new("source"),
                    Sense::click(),
                )
                .clicked()
            {
                self.panel = Panel::Settings;
                self.ports = serialport::available_ports()
                    .unwrap_or_default()
                    .into_iter()
                    .map(|p| p.port_name)
                    .collect();
            }
            if self.panel != Panel::Race {
                self.drawer(ui, &c);
                return;
            }
            self.setup(ui, &c);
            if self.public {
                c.center(
                    c.r(500., c.h * 0.5 - 40., c.w - 500., 45.),
                    27.,
                    "Écran public ouvert",
                    TEXT,
                );
                c.center(
                    c.r(500., c.h * 0.5 + 5., c.w - 500., 35.),
                    15.,
                    "F11 sur le projecteur pour passer en plein écran",
                    SOFT,
                );
            }
        });
    }
    fn setup(&mut self, ui: &mut Ui, c: &Canvas) {
        let stacked = c.h > 1040. && !self.public;
        let x = if stacked { 142. } else { 44. };
        let w = 404.;
        let y = if stacked {
            c.h - 493.
        } else {
            (c.h - 760.) * 0.5
        };
        c.label(x, y + 128., 34., "Nouvelle course", TEXT, true);
        c.label(x, y + 181., 14., "FORMAT", SOFT, true);
        c.box_at(c.r(x, y + 201., w, 50.), 12., dark(220));
        let cfg = &mut self.settings.cfg;
        for (k, (mode, title)) in [
            (Mode::Distance, "Distance"),
            (Mode::Temps, "Temps"),
            (Mode::Poursuite, "Poursuite"),
        ]
        .into_iter()
        .enumerate()
        {
            let sel = cfg.mode == mode;
            if c.button(
                ui,
                c.r(x + 4. + 132. * k as f32, y + 205., 132., 42.),
                title,
                if sel { LINE } else { dark(0) },
                if sel { TEXT } else { SOFT },
                15.,
            ) {
                cfg.mode = mode;
            }
        }
        let (goal, min, max, step, suffix) = match cfg.mode {
            Mode::Distance => (&mut cfg.distance, 50, 5000, 50, " m"),
            Mode::Temps => (&mut cfg.duration, 10, 3600, 10, " s"),
            Mode::Poursuite => (&mut cfg.gap, 10, 500, 5, " m d’écart"),
        };
        let row = c.r(x, y + 263., w, 58.);
        c.box_at(row, 11., CARD);
        if c.button(ui, c.r(x + 7., y + 270., 46., 44.), "−", LINE, TEXT, 23.) {
            *goal = goal.saturating_sub(step).max(min);
        }
        if c.button(
            ui,
            c.r(x + w - 53., y + 270., 46., 44.),
            "+",
            LINE,
            TEXT,
            23.,
        ) {
            *goal = goal.saturating_add(step).min(max);
        }
        ui.scope(|ui| {
            ui.style_mut().visuals.widgets.inactive.weak_bg_fill = CARD;
            ui.style_mut()
                .text_styles
                .insert(TextStyle::Button, font(c.s * 20., true));
            ui.put(
                c.r(x + 57., y + 271., w - 114., 42.),
                DragValue::new(goal)
                    .speed(1.)
                    .range(min..=max)
                    .suffix(suffix)
                    .custom_formatter(|n, _| format!("{n:.0}"))
                    .update_while_editing(false),
            );
        });
        let (x, y) = if stacked {
            (c.w - 142. - w, y - 181.)
        } else {
            (x, y)
        };
        c.label(x, y + 362., 14., "COUREURS", SOFT, true);
        paint_text(
            &c.p,
            c.xy(x + w, y + 362.),
            Align2::RIGHT_CENTER,
            format!("{} / 4", cfg.lanes().count()),
            font(14. * c.s, true),
            SOFT,
        );
        for i in 0..4 {
            let top = y + 384. + 53. * i as f32;
            let on = cfg.active[i];
            let tc = color(cfg.colors[i]);
            c.box_at(c.r(x, top, w, 46.), 10., if on { CARD } else { dark(140) });
            let id = c.r(x + 9., top + 8., 31., 30.);
            c.box_at(id, 7., if on { tc } else { LINE });
            c.center(id, 15., i + 1, if on { BG } else { SOFT });
            if on {
                ui.put(
                    c.r(x + 52., top + 5., w - 130., 36.),
                    TextEdit::singleline(&mut cfg.names[i])
                        .font(font(17. * c.s, true))
                        .char_limit(20)
                        .hint_text(format!("Piste {}", i + 1))
                        .margin(0)
                        .frame(false)
                        .vertical_align(Align::Center),
                );
            } else {
                c.label(x + 53., top + 23., 16., cfg.name(i), SOFT, false);
            }
            let toggle = c.r(x + w - 55., top + 12., 40., 22.);
            c.box_at(toggle, 12., if on { LIME } else { LINE });
            c.p.circle_filled(
                toggle.center() + vec2(if on { 9. } else { -9. }, 0.) * c.s,
                8. * c.s,
                if on { BG } else { SOFT },
            );
            let hit = if on {
                c.r(x + w - 70., top, 70., 46.)
            } else {
                c.r(x, top, w, 46.)
            };
            if ui
                .interact(hit, Id::new(("toggle", i)), Sense::click())
                .on_hover_cursor(CursorIcon::PointingHand)
                .clicked()
            {
                cfg.active[i] = !on;
            }
        }
        let (x, y) = if stacked { (142., c.h - 760.) } else { (x, y) };
        let issue = self.ready().err();
        if let Some(msg) =
            issue.or_else(|| (!self.notice.is_empty()).then_some(self.notice.as_str()))
        {
            c.label(x, y + 608., 14., msg, WARN, false);
        }
        let go = c.r(x, y + 628., w, 60.);
        if c.button(
            ui,
            go,
            "Lancer la course",
            if issue.is_some() { LINE } else { LIME },
            if issue.is_some() { SOFT } else { BG },
            19.,
        ) && issue.is_none()
        {
            self.launch(false);
        }
        let ink = if issue.is_some() { SOFT } else { BG };
        let tip = go.right_center() - vec2(24. * c.s, 0.);
        c.p.add(Shape::convex_polygon(
            vec![tip + vec2(-13., -8.) * c.s, tip + vec2(-13., 8.) * c.s, tip],
            ink,
            Stroke::NONE,
        ));
        if c.button(
            ui,
            c.r(x, y + 698., w, 41.),
            "Voir une démonstration",
            dark(0),
            SOFT,
            14.,
        ) {
            self.launch(true);
        }
    }
    fn drawer(&mut self, ui: &mut Ui, c: &Canvas) {
        c.box_at(c.rect, 0., dark(205));
        let width = (c.rect.width() - 64.).min(760.);
        let rect = Rect::from_center_size(
            c.rect.center(),
            vec2(width, (c.rect.height() - 64.).min(710.)),
        );
        c.box_at(rect, 18., BG);
        ui.scope_builder(UiBuilder::new().max_rect(rect.shrink(27.)), |ui| {
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(if self.panel == Panel::Settings {
                        "Réglages"
                    } else {
                        "Courses de la soirée"
                    })
                    .font(font(25., true)),
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("  Terminé  ").clicked() {
                        self.panel = Panel::Race;
                        self.save_settings();
                    }
                });
            });
            ui.separator();
            ScrollArea::vertical()
                .id_salt("options")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if self.panel == Panel::History {
                        self.history_panel(ui);
                    } else {
                        self.hardware_panel(ui);
                        self.preferences_panel(ui);
                    }
                });
        });
    }
    fn section(ui: &mut Ui, name: &str) {
        ui.add_space(6.);
        ui.label(RichText::new(name).color(LIME).font(font(16., true)));
    }
    fn history_panel(&self, ui: &mut Ui) {
        if self.history.is_empty() {
            ui.label("Aucune course enregistrée depuis 5 h.");
        }
        for s in &self.history {
            let text = format!(
                "{}    {:?}  ·  {}    /    {}    {}",
                s.started.format("%H:%M:%S"),
                s.cfg.mode,
                s.cfg.goal(),
                s.source,
                if s.phase == Phase::Aborted {
                    "Interrompue"
                } else {
                    ""
                }
            );
            ui.collapsing(RichText::new(text).font(font(15., true)), |ui| {
                for (i, &id) in s.order.iter().enumerate() {
                    let r = s.riders[id];
                    ui.colored_label(
                        color(s.cfg.colors[id]),
                        format!(
                            "{}.  {}   {}   ·   {:.1} m   ·   {}   ·   pointe {:.1} km/h   {}",
                            i + 1,
                            s.cfg.name(id),
                            s.cfg.bib[id],
                            r.distance,
                            time(r.time(s.ms)),
                            r.peak,
                            if r.eliminated > 0 { "Éliminé" } else { "" }
                        ),
                    );
                }
                if !s.reason.is_empty() {
                    ui.label(&s.reason);
                }
            });
        }
        ui.separator();
        ui.label(format!(
            "Fichiers JSON et CSV dans {}",
            storage::root().display()
        ));
    }
    fn hardware_panel(&mut self, ui: &mut Ui) {
        Self::section(ui, "Source des mesures");
        ui.horizontal(|ui| {
            if ui.selectable_label(!self.hardware, "Simulateur").clicked() {
                self.hardware = false;
                self.link = None;
                self.firmware.clear();
                self.notice.clear();
            }
            if ui.selectable_label(self.hardware, "Boîtier USB").clicked() {
                self.hardware = true;
            }
            if !self.firmware.is_empty() {
                ui.colored_label(LIME, &self.firmware);
            }
        });
        if self.hardware {
            ui.horizontal_wrapped(|ui| {
                let previous = self.settings.port.clone();
                ComboBox::from_id_salt("ports")
                    .selected_text("Ports détectés")
                    .show_ui(ui, |ui| {
                        for port in &self.ports {
                            ui.selectable_value(&mut self.settings.port, port.clone(), port);
                        }
                    });
                ui.add(
                    TextEdit::singleline(&mut self.settings.port)
                        .desired_width(200.)
                        .hint_text("Port série"),
                );
                if previous != self.settings.port {
                    self.link = None;
                    self.firmware.clear();
                    self.notice.clear();
                }
                if ui
                    .add_enabled(
                        !self.settings.port.trim().is_empty(),
                        Button::new("Connecter"),
                    )
                    .clicked()
                {
                    self.connect(false);
                }
                if self.link.is_some() && self.firmware.is_empty() {
                    ui.spinner();
                }
            });
            if !self.notice.is_empty() {
                ui.colored_label(WARN, &self.notice);
            }
        }
        ui.horizontal(|ui| {
            ui.label("Diamètre du rouleau");
            ui.add(
                DragValue::new(&mut self.settings.cfg.roller)
                    .range(1.0..=1000.)
                    .speed(0.1)
                    .suffix(" mm"),
            );
        });
    }
    fn preferences_panel(&mut self, ui: &mut Ui) {
        Self::section(ui, "Arbitrage");
        let cfg = &mut self.settings.cfg;
        ui.horizontal_wrapped(|ui| {
            ui.label("Faux départ");
            for (name, policy) in [
                ("Ignorer", Policy::Ignorer),
                ("Avertir", Policy::Avertissement),
                ("Relancer", Policy::Relance),
                ("Pénaliser", Policy::Penalite),
            ] {
                ui.selectable_value(&mut cfg.policy, policy, name);
            }
            if cfg.policy == Policy::Penalite {
                ui.add(DragValue::new(&mut cfg.penalty).range(1..=500).suffix(" m"));
            }
        });
        ui.horizontal(|ui| {
            ui.label("Plafond de poursuite");
            ui.add(DragValue::new(&mut cfg.cap).range(10..=3600).suffix(" s"));
        });
        Self::section(ui, "Image et son");
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Automatique", "Éco", "Équilibré", "Élevé"]
                .into_iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.settings.quality, i, t);
            }
            ui.checkbox(&mut self.settings.audio, "Son");
            ui.checkbox(&mut self.settings.hud_fps, "Afficher les FPS");
        });
        ui.add_enabled_ui(self.settings.audio, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    Slider::new(&mut self.settings.music, 0..=100)
                        .suffix(" %")
                        .text("Musique"),
                );
                ui.add(
                    Slider::new(&mut self.settings.effects, 0..=100)
                        .suffix(" %")
                        .text("Ambiance et signaux"),
                );
            });
        });
        Self::section(ui, "Pistes et dossards");
        for (i, &default) in COLORS.iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(format!("Piste {}", i + 1));
                ui.color_edit_button_srgb(&mut cfg.colors[i]);
                ui.add(
                    TextEdit::singleline(&mut cfg.bib[i])
                        .desired_width(168.)
                        .hint_text("Dossard facultatif")
                        .char_limit(16),
                );
                if ui.small_button("Couleur par défaut").clicked() {
                    cfg.colors[i] = default;
                }
            });
        }
        if cfg
            .lanes()
            .any(|i| cfg.lanes().any(|j| j < i && cfg.colors[i] == cfg.colors[j]))
        {
            ui.colored_label(WARN, "Deux pistes ont la même couleur.");
        }
        ui.separator();
        ui.label("Espace   Départ     ·     Échap   Arrêt     ·     F2   Écran public     ·     F11   Plein écran");
    }
    fn operator_live(&mut self, ui: &mut Ui, c: &Canvas) {
        let Some(r) = &self.race else { return };
        c.brand(44., 46.);
        c.label(
            48.,
            144.,
            34.,
            format!("{:?}  /  {}", r.cfg.mode, r.cfg.goal()),
            TEXT,
            true,
        );
        c.label(48., 194., 24., time(r.ms), LIME, true);
        for (index, i) in r.order().into_iter().enumerate() {
            let rider = r.riders[i];
            let y = 277. + index as f32 * 78.;
            c.box_at(c.r(44., y - 33., c.w - 88., 67.), 12., CARD);
            c.label(
                61.,
                y,
                21.,
                format!("{}   {}", i + 1, r.cfg.name(i)),
                color(r.cfg.colors[i]),
                true,
            );
            c.label(
                490.,
                y,
                20.,
                format!("{:.1} m", rider.distance.max(0.)),
                TEXT,
                true,
            );
            c.label(
                676.,
                y,
                20.,
                format!("{:.1} km/h", r.display_speed(i)),
                TEXT,
                true,
            );
            c.label(
                868.,
                y,
                17.,
                format!("{} tours   ·   {} rejets", rider.ticks, rider.rejected),
                SOFT,
                false,
            );
        }
        let status = match r.phase {
            Phase::Finished => "Arrivée",
            Phase::Aborted => &r.reason,
            Phase::Waiting => "En attente du boîtier",
            Phase::Countdown(_) => "Décompte",
            Phase::Racing => "En course",
        };
        c.label(48., 595., 20., status, TEXT, true);
        if !self.notice.is_empty() {
            c.label(48., 645., 16., &self.notice, WARN, false);
        }
        self.controls(ui, c);
    }
    fn controls(&mut self, ui: &mut Ui, c: &Canvas) {
        let finished = self.race.as_ref().is_some_and(Race::over);
        if self.demo || finished {
            if c.button(
                ui,
                c.r(c.w - 253., 26., 215., 45.),
                if self.demo {
                    "Quitter la démo"
                } else {
                    "Nouvelle course"
                },
                LIME,
                BG,
                16.,
            ) {
                self.reset();
            }
        } else if self.confirm {
            if c.button(
                ui,
                c.r(c.w - 336., 26., 132., 44.),
                "Continuer",
                CARD,
                TEXT,
                15.,
            ) {
                self.confirm = false
            }
            if c.button(
                ui,
                c.r(c.w - 194., 26., 156., 44.),
                "Arrêter",
                WARN,
                BG,
                15.,
            ) {
                self.stop("Arrêt opérateur");
            }
        } else if c.button(
            ui,
            c.r(c.w - 168., 26., 130., 42.),
            "Arrêter",
            dark(210),
            TEXT,
            14.,
        ) {
            self.confirm = true;
        }
    }
    pub fn spectacle(&mut self, ctx: &Context, operator: bool) {
        let c = Canvas::new(ctx);
        CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
            let mut view = self.view();
            if !operator && self.race.is_none() {
                view.lobby = false;
            }
            self.renderer.paint(&c.p, c.rect, view);
            gradient(
                &c.p,
                c.r(0., 0., c.w, 151.),
                [dark(224), dark(206), dark(0), dark(0)],
            );
            c.brand(40., 44.);
            let Some(r) = &self.race else {
                gradient(
                    &c.p,
                    c.r(0., c.h - 215., c.w, 215.),
                    [dark(0), dark(0), dark(230), dark(230)],
                );
                c.center(c.r(0., c.h - 113., c.w, 60.), 36., "Prochaine course", TEXT);
                c.center(
                    c.r(0., c.h - 59., c.w, 36.),
                    20.,
                    format!(
                        "{:?}  ·  {}",
                        self.settings.cfg.mode,
                        self.settings.cfg.goal()
                    ),
                    LIME,
                );
                return;
            };
            let mid = c.w * 0.5;
            let source = if self.demo {
                "DÉMO"
            } else if self.hardware {
                "EN DIRECT"
            } else {
                "SIMULATION"
            };
            c.label(
                44.,
                85.,
                13.,
                format!("{}    /    {:?}  ·  {}", source, r.cfg.mode, r.cfg.goal()),
                LIME,
                true,
            );
            if self.settings.hud_fps || self.bench_frames.is_some() {
                c.label(
                    44.,
                    111.,
                    13.,
                    format!("{:.0} FPS   ·   Niveau {}", self.fps, view.level),
                    SOFT,
                    true,
                );
            }
            let main = match r.cfg.mode {
                Mode::Distance => time(r.ms),
                Mode::Temps => time((r.cfg.duration * 1000).saturating_sub(r.ms)),
                Mode::Poursuite => format!("{:.1} m", r.spread()),
            };
            let sub = match r.cfg.mode {
                Mode::Distance if r.phase == Phase::Finished => "Tous arrivés".into(),
                Mode::Distance if r.progress() >= 1. => "Premier arrivé".into(),
                Mode::Distance => format!(
                    "{} m restants",
                    ((1. - r.progress()) * r.cfg.distance as f32).ceil() as u32
                ),
                Mode::Temps => "Temps restant".into(),
                Mode::Poursuite => format!(
                    "Écart  /  décision dans {} s",
                    r.cfg.cap.saturating_sub(r.ms / 1000)
                ),
            };
            c.box_at(c.r(mid - 151., 19., 302., 94.), 16., dark(218));
            c.center(c.r(mid - 150., 22., 300., 52.), 34., main, TEXT);
            c.center(c.r(mid - 150., 72., 300., 26.), 14., sub, SOFT);
            c.box_at(c.r(mid - 123., 103., 246., 3.), 2., LINE);
            c.box_at(c.r(mid - 123., 103., 246. * r.progress(), 3.), 2., LIME);
            c.hud(r);
            let banner = if operator && !self.notice.is_empty() {
                self.notice.clone()
            } else if r.cfg.policy != Policy::Ignorer
                && r.ms < 4200
                && let Some(i) = r.cfg.lanes().find(|&i| r.riders[i].jumped)
            {
                format!("Faux départ · {}", r.cfg.name(i))
            } else if operator
                && r.ms > 10000
                && !r.over()
                && let Some(i) = r.cfg.lanes().find(|&i| r.riders[i].ticks == 0)
            {
                format!("Piste {} sans signal", i + 1)
            } else {
                String::new()
            };
            if !banner.is_empty() {
                c.box_at(c.r(mid - 315., 128., 630., 37.), 10., dark(230));
                c.center(c.r(mid - 315., 128., 630., 37.), 15., banner, WARN);
            }
            match r.phase {
                Phase::Waiting | Phase::Countdown(_) | Phase::Racing if r.ms < 680 => {
                    let (label, size) = match r.phase {
                        Phase::Waiting => ("En place".into(), 37.),
                        Phase::Countdown(n) => (n.to_string(), 139.),
                        _ => ("GO !".into(), 102.),
                    };
                    let center = c.rect.center();
                    c.p.circle_filled(center, 118. * c.s, dark(168));
                    c.p.circle_stroke(center, 118. * c.s, Stroke::new(4. * c.s, LIME));
                    paint_text(
                        &c.p,
                        center,
                        Align2::CENTER_CENTER,
                        label,
                        italic(size * c.s),
                        TEXT,
                    );
                }
                Phase::Finished | Phase::Aborted => {
                    let ranking = r.order();
                    let top = c.h * 0.5 - 183.;
                    if r.phase == Phase::Finished
                        && let Some(end) = self.ended
                    {
                        let t = end.elapsed().as_secs_f32();
                        for i in 0..110 {
                            let a = i as f32 * 2.39996;
                            let x = c.w * (a * 0.163).fract() + 42. * (a + t * 2.).sin();
                            let y = t * (134. + 67. * a.cos()) - ((a * 0.49).fract() * 540.);
                            if (0.0..c.h).contains(&y) {
                                let pos = c.xy(x, y);
                                c.p.line_segment(
                                    [
                                        pos,
                                        pos + vec2((a + t * 4.).sin(), (a + t * 5.).cos())
                                            * c.s
                                            * 9.,
                                    ],
                                    Stroke::new(c.s * 4., color(COLORS[i % 4])),
                                );
                            }
                        }
                    }
                    c.box_at(c.r(mid - 305., top, 610., 352.), 22., dark(238));
                    let title = if r.phase == Phase::Aborted {
                        "Course interrompue"
                    } else if r.photo(ranking[0]) {
                        "Photo-finish"
                    } else {
                        "Arrivée"
                    };
                    c.center(c.r(mid - 280., top + 15., 560., 55.), 35., title, LIME);
                    for (place, i) in ranking.into_iter().enumerate() {
                        let rider = r.riders[i];
                        let y = top + 99. + place as f32 * 53.;
                        let rank = if r.phase == Phase::Aborted {
                            "–".into()
                        } else {
                            format!("{:02}", place + 1)
                        };
                        c.label(mid - 265., y, 21., rank, SOFT, true);
                        let clip = c.p.with_clip_rect(c.r(mid - 208., y - 22., 319., 44.));
                        paint_text(
                            &clip,
                            c.xy(mid - 208., y),
                            Align2::LEFT_CENTER,
                            r.cfg.name(i),
                            font(22. * c.s, true),
                            color(r.cfg.colors[i]),
                        );
                        let score = if r.cfg.mode == Mode::Distance && rider.finished > 0 {
                            time(rider.finished)
                        } else {
                            format!("{:.1} m", rider.distance.max(0.))
                        };
                        paint_text(
                            &c.p,
                            c.xy(mid + 264., y),
                            Align2::RIGHT_CENTER,
                            score,
                            font(21. * c.s, true),
                            TEXT,
                        );
                    }
                    c.center(c.r(mid - 290., top + 300., 580., 35.), 15., &r.reason, SOFT);
                }
                _ => (),
            }
            if operator {
                self.controls(ui, &c);
            }
        });
    }
}
