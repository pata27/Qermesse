#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod audio;
mod link;
mod race;
mod render;
mod storage;
#[cfg(test)]
mod tests;
mod ui;

use chrono::{DateTime, Local};
use eframe::egui;
use link::{Link, Message};
use race::*;
use std::time::{Duration, Instant};
use storage::{Settings, Summary};

#[derive(PartialEq, Clone, Copy)]
enum Panel {
    Race,
    Settings,
    History,
}
struct App {
    settings: Settings,
    panel: Panel,
    renderer: render::Renderer,
    race: Option<Race>,
    sim: Simulation,
    motion: [f32; 4],
    history: Vec<Summary>,
    demo: bool,
    demo_seed: usize,
    public: bool,
    confirm: bool,
    start: Instant,
    started: DateTime<Local>,
    boot: Instant,
    last: Instant,
    last_data: Instant,
    retried: bool,
    ended: Option<Instant>,
    notice: String,
    link: Option<Link>,
    hardware: bool,
    firmware: String,
    reconnect: Option<Instant>,
    ports: Vec<String>,
    audio: Option<audio::Audio>,
    fps: f32,
    sampled_frame: u32,
    sample: Instant,
    level: usize,
    slow: u32,
    fast: u32,
    bench_frames: Option<u32>,
}
impl App {
    fn new(ctx: &egui::Context, demo: bool, bench_frames: Option<u32>) -> Self {
        ui::install(ctx);
        let mut notice = String::new();
        let mut settings = Settings::load().unwrap_or_else(|e| {
            notice = format!("Réglages illisibles · {e}");
            Settings::default()
        });
        settings.quality = settings.quality.min(3);
        if bench_frames.is_some() {
            settings = Settings::default();
            settings.cfg.active = [true; 4];
            settings.quality = 3;
            settings.audio = false;
        }
        let now = Instant::now();
        let mut app = Self {
            settings,
            panel: Panel::Race,
            renderer: Default::default(),
            race: None,
            sim: Default::default(),
            motion: [0.; 4],
            history: storage::history(),
            demo: false,
            demo_seed: 0,
            public: false,
            confirm: false,
            start: now,
            started: Local::now(),
            boot: now,
            last: now,
            last_data: now,
            retried: false,
            ended: None,
            notice,
            link: None,
            hardware: false,
            firmware: String::new(),
            reconnect: None,
            ports: vec![],
            audio: None,
            fps: 0.,
            sampled_frame: 0,
            sample: now,
            level: 2,
            slow: 0,
            fast: 0,
            bench_frames,
        };
        if demo || bench_frames.is_some() {
            app.launch(true);
        }
        app
    }
    fn save_settings(&mut self) {
        if self.bench_frames.is_none()
            && let Err(e) = self.settings.save()
        {
            self.notice = format!("Échec de sauvegarde · {e}");
        }
    }
    fn connect(&mut self, resume: bool) {
        self.firmware.clear();
        self.reconnect = None;
        self.link = None;
        self.hardware = true;
        self.notice.clear();
        self.link = Some(Link::open(self.settings.port.trim().to_owned(), resume));
    }
    fn ready(&self) -> Result<(), &'static str> {
        self.settings.cfg.validate()?;
        if self.hardware && self.firmware.is_empty() {
            return Err("Connectez le boîtier avant le départ.");
        }
        Ok(())
    }
    fn launch(&mut self, demo: bool) {
        if self.race.is_some() {
            return;
        }
        let mut cfg = self.settings.cfg.clone();
        if demo {
            cfg.names = ["Jade", "Sacha", "Lou", "Noé"].map(str::to_owned);
            cfg.active = [true; 4];
            cfg.mode = Mode::Distance;
            cfg.distance = 250;
            if self.bench_frames.is_some() {
                cfg.distance = 5000;
            }
            if cfg.validate().is_err() {
                cfg.roller = 114.3;
            }
        } else if let Err(e) = self.ready() {
            self.notice = e.into();
            return;
        }
        self.demo = demo;
        self.confirm = false;
        self.notice.clear();
        if self.settings.audio && self.audio.is_none() {
            self.audio = audio::Audio::open();
            if self.audio.is_none() {
                self.notice = "Sortie audio indisponible".into();
            }
        }
        if self.hardware
            && !demo
            && let Some(link) = &self.link
        {
            link.send(&cfg.commands());
        }
        self.start = Instant::now();
        self.last_data = self.start;
        self.retried = false;
        self.started = Local::now();
        self.sim = Simulation {
            seed: self.demo_seed,
            ..Default::default()
        };
        self.motion = [0.; 4];
        self.ended = None;
        self.race = Some(Race::new(cfg));
        self.panel = Panel::Race;
    }
    fn reset(&mut self) {
        self.race = None;
        self.demo = false;
        self.ended = None;
        self.confirm = false;
        self.motion = [0.; 4];
    }
    fn stop(&mut self, reason: &str) {
        if self.demo {
            self.reset();
            return;
        }
        if let Some(r) = &mut self.race
            && !r.over()
        {
            r.abort(reason);
            self.finalize();
        }
        self.confirm = false;
    }
    fn finalize(&mut self) {
        if self.ended.is_some() {
            return;
        }
        self.ended = Some(Instant::now());
        self.confirm = false;
        if self.demo {
            return;
        }
        if self.hardware
            && let Some(link) = &self.link
        {
            link.send("s\n");
        }
        self.save_settings();
        if let Some(r) = &self.race
            && (r.ms > 0 || r.phase == Phase::Finished)
        {
            let label = if self.hardware {
                format!("Boîtier {}", self.firmware)
            } else {
                "Simulation".into()
            };
            match storage::record(r, self.started, label) {
                Ok(summary) => self.history.insert(0, summary),
                Err(e) => self.notice = format!("Échec de l’enregistrement · {e}"),
            }
        }
    }
    fn serial(&mut self, now: Instant) {
        let live = self.hardware && !self.demo && self.race.as_ref().is_some_and(|r| !r.over());
        if let Some(at) = self.reconnect
            && now >= at
        {
            if live {
                self.connect(true)
            } else {
                self.reconnect = None;
            }
        }
        let mut lost = None;
        if let Some(link) = &self.link {
            while let Ok(message) = link.rx.try_recv() {
                match message {
                    Message::Ready(s) => {
                        self.firmware = s;
                        self.notice.clear();
                    }
                    Message::Failure(s) => {
                        lost = Some(s);
                        break;
                    }
                    Message::Data(event) if live => {
                        if let Some(r) = &mut self.race {
                            if matches!(event, Event::Countdown(_) | Event::Progress(..)) {
                                self.retried = false;
                                self.last_data = now
                            }
                            r.feed(event);
                        }
                    }
                    _ => (),
                }
            }
        }
        if let Some(error) = lost {
            self.retried = true;
            self.firmware.clear();
            self.link = None;
            self.notice = format!("Liaison série · {error}");
            if live {
                self.reconnect = Some(now + Duration::from_millis(400));
            }
        }
        if live
            && let Some(r) = &mut self.race
            && !r.over()
        {
            let silence = now.duration_since(self.last_data).as_secs_f32();
            match r.phase {
                Phase::Waiting | Phase::Countdown(_) if silence > 2. => {
                    r.abort("Décompte interrompu · vérifiez le boîtier")
                }
                Phase::Racing if silence > 3.5 => r.abort("Liaison perdue"),
                Phase::Racing if silence > 0.5 => {
                    self.notice = "Signal interrompu · reconnexion…".into();
                    if silence > 1.5 && !self.retried && self.link.is_some() {
                        self.retried = true;
                        self.reconnect = Some(now);
                    }
                }
                Phase::Racing if self.notice.starts_with("Signal interrompu") => {
                    self.notice.clear()
                }
                _ => (),
            }
        }
    }
    fn tick(&mut self, ctx: &egui::Context) {
        let now = Instant::now();
        let dt = if self.bench_frames.is_some() {
            0.016
        } else {
            now.duration_since(self.last).as_secs_f32().min(0.25)
        };
        self.last = now;
        if self.sample.elapsed().as_secs_f32() >= 1. {
            let frame = self.renderer.frame_count();
            self.fps = frame.saturating_sub(self.sampled_frame) as f32
                / self.sample.elapsed().as_secs_f32();
            self.sampled_frame = frame;
            self.sample = now;
            if self.settings.quality == 0 && self.race.as_ref().is_some_and(|r| !r.over()) {
                self.slow = if self.fps < 53. { self.slow + 1 } else { 0 };
                self.fast = if self.fps > 59. { self.fast + 1 } else { 0 };
                if self.slow >= 2 {
                    self.level = self.level.saturating_sub(1).max(1);
                    self.slow = 0;
                }
                if self.fast >= 12 && self.level == 1 {
                    self.level = 2;
                    self.fast = 0;
                }
            }
        }
        let old = self
            .race
            .as_ref()
            .map(|r| (r.phase, r.progress(), r.riders.map(|x| x.jumped)));
        self.serial(now);
        if let Some(r) = &mut self.race {
            if self.demo || !self.hardware {
                let elapsed = if self.bench_frames.is_some() {
                    6000 + self.renderer.frame_count() * 16
                } else {
                    self.start.elapsed().as_millis() as u32
                };
                self.sim.until(r, elapsed);
            }
            for i in r.cfg.lanes() {
                let d = r.riders[i].distance as f32;
                self.motion[i] += (d - self.motion[i]) * (1. - (-dt * 12.).exp());
            }
            if self.settings.audio
                && let Some(audio) = &self.audio
                && let Some((phase, progress, jumps)) = old
            {
                if r.phase != phase {
                    match r.phase {
                        Phase::Countdown(_) => audio.cue(&[550.]),
                        Phase::Racing => audio.cue(&[880., 1320.]),
                        Phase::Finished => audio.cue(&[523., 659., 784., 1047.]),
                        _ => (),
                    }
                } else if progress < 0.9 && r.progress() >= 0.9 {
                    audio.cue(&[1175., 1175.]);
                } else if r.cfg.policy != Policy::Ignorer && r.riders.map(|x| x.jumped) != jumps {
                    audio.cue(&[330., 220.]);
                }
            }
            if r.over() {
                self.finalize();
            }
        }
        if self.demo && self.ended.is_some_and(|end| end.elapsed().as_secs() > 5) {
            self.reset();
            self.demo_seed = (self.demo_seed + 1) % 4;
            self.launch(true);
        }
        if self
            .bench_frames
            .is_some_and(|limit| self.renderer.frame_count() >= limit + 30)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
    fn view(&self) -> render::View {
        let cfg = self.race.as_ref().map_or(&self.settings.cfg, |r| &r.cfg);
        let level = if self.settings.quality == 0 {
            self.level
        } else {
            self.settings.quality
        };
        let time = if self.bench_frames.is_some() {
            self.renderer.frame_count() as f32 / 60.
        } else {
            self.boot.elapsed().as_secs_f32()
        };
        let mut view = render::View::from_race(cfg, self.race.as_ref(), self.motion, time, level);
        view.benchmark = self.bench_frames;
        view
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.tick(ctx);
        self.interface(ctx);
        if self.public {
            ctx.show_viewport_immediate(
                egui::ViewportId::from_hash_of("spectacle"),
                egui::ViewportBuilder::default()
                    .with_title("Qermesse · Écran public")
                    .with_inner_size([1280., 720.])
                    .with_min_inner_size([640., 360.]),
                |ctx, _| {
                    if ctx.input(|i| i.viewport().close_requested()) {
                        self.public = false;
                    }
                    ui::fullscreen(ctx);
                    self.spectacle(ctx, false);
                },
            );
        }
        if self.race.as_ref().is_some_and(|r| !r.over()) || self.bench_frames.is_some() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(Duration::from_millis(32));
        }
    }
    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.stop("Fermeture de l’application");
        self.save_settings();
        if let Some(g) = gl {
            self.renderer.destroy(g)
        }
    }
}

fn main() -> eframe::Result {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if let Some(p) = args.iter().position(|a| a == "--replay") {
        let Some(file) = args.get(p + 1) else {
            eprintln!("--replay fichier.json");
            std::process::exit(2)
        };
        match storage::replay(std::path::Path::new(file)) {
            Ok(r) => println!(
                "{:?} · {} ms · pistes {:?}",
                r.phase,
                r.ms,
                r.order().iter().map(|i| i + 1).collect::<Vec<_>>()
            ),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return Ok(());
    }
    let bench = args.iter().position(|a| a == "--bench").map(|i| {
        args.get(i + 1)
            .and_then(|v| v.to_str()?.parse::<u32>().ok())
            .unwrap_or(300)
            .clamp(1, 10000)
    });
    let demo = args.iter().any(|a| a == "--demo");
    eframe::run_native(
        "Qermesse",
        eframe::NativeOptions {
            vsync: bench.is_none(),
            viewport: egui::ViewportBuilder::default()
                .with_fullscreen(args.iter().any(|a| a == "--fullscreen"))
                .with_inner_size([1280., 760.])
                .with_min_inner_size([860., 560.]),
            ..Default::default()
        },
        Box::new(move |cc| {
            let mut app = App::new(&cc.egui_ctx, demo, bench);
            if bench.is_some() {
                app.settings.quality = if args.iter().any(|a| a == "--auto") {
                    0
                } else if args.iter().any(|a| a == "--eco") {
                    1
                } else if args.iter().any(|a| a == "--balanced") {
                    2
                } else {
                    3
                };
            }
            Ok(Box::new(app))
        }),
    )
}
