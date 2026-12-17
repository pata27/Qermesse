//! Race decisions use firmware timestamps only. The renderer never advances the clock.
use serde::{Deserialize, Serialize};
use std::array;

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Distance,
    Temps,
    Poursuite,
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Policy {
    Ignorer,
    Avertissement,
    Relance,
    Penalite,
}

pub const COLORS: [[u8; 3]; 4] = [[0, 229, 255], [255, 46, 136], [255, 179, 0], [0, 230, 118]];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub mode: Mode,
    pub active: [bool; 4],
    pub names: [String; 4],
    pub bib: [String; 4],
    pub colors: [[u8; 3]; 4],
    pub distance: u32,
    pub duration: u32,
    pub gap: u32,
    pub cap: u32,
    pub roller: f64,
    pub policy: Policy,
    pub penalty: u32,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            mode: Mode::Distance,
            active: [true, true, false, false],
            names: array::from_fn(|i| format!("Piste {}", i + 1)),
            bib: Default::default(),
            colors: COLORS,
            distance: 500,
            duration: 60,
            gap: 50,
            cap: 300,
            roller: 114.3,
            policy: Policy::Avertissement,
            penalty: 10,
        }
    }
}
impl Config {
    pub fn lanes(&self) -> impl Iterator<Item = usize> + '_ {
        (0..4).filter(|&i| self.active[i])
    }
    pub fn name(&self, i: usize) -> String {
        if self.names[i].trim().is_empty() {
            format!("Piste {}", i + 1)
        } else {
            self.names[i].trim().to_owned()
        }
    }
    pub fn unit(&self) -> f64 {
        self.roller * std::f64::consts::PI / 1000.
    }
    pub fn ticks(&self, m: f64) -> u32 {
        (m / self.unit()).floor() as u32
    }
    pub fn goal(&self) -> String {
        match self.mode {
            Mode::Distance => format!("{} m", self.distance),
            Mode::Temps => format!("{} s", self.duration),
            Mode::Poursuite => format!("{} m d’écart", self.gap),
        }
    }
    pub fn validate(&self) -> Result<(), &'static str> {
        if self.lanes().count() == 0 {
            return Err("Activez au moins une piste.");
        }
        if !(1.0..=1000.).contains(&self.roller) {
            return Err("Diamètre de rouleau invalide.");
        }
        if self.policy == Policy::Penalite && !(1..=500).contains(&self.penalty) {
            return Err("Pénalité invalide.");
        }
        match self.mode {
            Mode::Distance
                if !(50..=5000).contains(&self.distance)
                    || !(1..=32767).contains(&self.firmware_target()) =>
            {
                Err("Distance incompatible avec le rouleau.")
            }
            Mode::Temps if !(10..=3600).contains(&self.duration) => {
                Err("Durée attendue entre 10 et 3 600 s.")
            }
            Mode::Poursuite if self.lanes().count() < 2 => {
                Err("Activez deux pistes pour la poursuite.")
            }
            Mode::Poursuite
                if !(10..=500).contains(&self.gap) || !(10..=3600).contains(&self.cap) =>
            {
                Err("Écart ou plafond invalide.")
            }
            Mode::Poursuite if self.policy == Policy::Penalite && self.penalty >= self.gap => {
                Err("La pénalité doit être inférieure à l’écart.")
            }
            _ => Ok(()),
        }
    }
    // The box freezes counters at its target. Allow room for a possible penalty.
    fn firmware_target(&self) -> u32 {
        self.ticks(
            self.distance as f64
                + if self.policy == Policy::Penalite {
                    self.penalty as f64
                } else {
                    0.
                },
        )
    }
    pub fn commands(&self) -> String {
        if self.mode == Mode::Distance {
            format!("d\nl{}\ng\n", self.firmware_target())
        } else {
            "x\nt60\ng\n".into()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Event {
    Countdown(u8),
    FalseStart(usize),
    Progress([u32; 4], u32),
    Finish(usize, u32),
}

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Phase {
    Waiting,
    Countdown(u8),
    Racing,
    Finished,
    Aborted,
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Rider {
    pub ticks: u32,
    pub distance: f64,
    pub speed: f64,
    pub peak: f64,
    pub finished: u32,
    pub eliminated: u32,
    pub jumped: bool,
    pub rejected: u32,
}
impl Rider {
    pub fn time(&self, now: u32) -> u32 {
        self.finished
            .max(self.eliminated)
            .max(if self.out() { 0 } else { now })
    }
    pub fn out(&self) -> bool {
        self.finished != 0 || self.eliminated != 0
    }
}
#[derive(Default, Clone, Copy)]
struct Speed {
    window: [f64; 20],
    cursor: usize,
    count: usize,
    sum: f64,
    display: SpeedDisplay,
}
impl Speed {
    fn add(&mut self, v: f64, dt: u32, rider: &mut Rider) {
        self.sum += v - self.window[self.cursor];
        self.window[self.cursor] = v;
        self.cursor = (self.cursor + 1) % 20;
        self.count = (self.count + 1).min(20);
        rider.speed = (self.sum / self.count as f64).max(0.);
        if self.count == 20 {
            rider.peak = rider.peak.max(rider.speed);
        }
        // Fill missing samples with zero at the start to avoid a first-tick spike.
        self.display
            .update((self.sum / self.window.len() as f64).max(0.), dt, v > 0.);
    }
}

/// Display only. The official peak, ranking and saved readings use the original window.
#[derive(Default, Clone, Copy)]
struct SpeedDisplay {
    low_pass: f64,
    trend: f64,
    smooth: f64,
    shown: f64,
    since_refresh: u32,
    since_tick: u32,
}

impl SpeedDisplay {
    fn update(&mut self, speed: f64, dt: u32, moving: bool) {
        self.since_tick = if moving {
            0
        } else {
            self.since_tick.saturating_add(dt)
        };
        if self.since_tick >= 500 {
            *self = Self::default();
            return;
        }
        // Two passes suppress the ripple from whole roller turns. Use the
        // sensor clock so both windows agree even when frames are dropped.
        let alpha = |tau_ms: f64| 1. - (-(dt as f64) / tau_ms).exp();
        let a = alpha(100.);
        self.low_pass += a * (speed - self.low_pass);
        self.trend += a * (self.low_pass - self.trend);
        let delta = self.trend - self.smooth;
        self.smooth += alpha(if delta.abs() > 1.5 { 50. } else { 300. }) * delta;

        // Hold the last digit near a rounding boundary and cap changes at 10 Hz.
        self.since_refresh = self.since_refresh.saturating_add(dt);
        if self.since_refresh >= 100 && (self.smooth - self.shown).abs() >= 0.25 {
            self.shown = (self.smooth * 10.).round() / 10.;
            self.since_refresh = 0;
        }
    }
}

pub struct Race {
    pub cfg: Config,
    pub phase: Phase,
    pub riders: [Rider; 4],
    pub ms: u32,
    pub reason: String,
    pub events: Vec<Event>,
    speeds: [Speed; 4],
}
impl Race {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg,
            phase: Phase::Waiting,
            riders: Default::default(),
            ms: 0,
            reason: String::new(),
            events: vec![],
            speeds: Default::default(),
        }
    }
    pub fn over(&self) -> bool {
        matches!(self.phase, Phase::Aborted | Phase::Finished)
    }
    pub fn display_speed(&self, lane: usize) -> f64 {
        self.speeds[lane].display.shown
    }
    pub fn abort(&mut self, reason: &str) {
        self.phase = Phase::Aborted;
        self.reason = reason.into();
    }
    pub fn order(&self) -> Vec<usize> {
        let mut ids: Vec<_> = self.cfg.lanes().collect();
        ids.sort_by(|&a, &b| {
            let (x, y) = (self.riders[a], self.riders[b]);
            if self.cfg.mode == Mode::Distance && (x.finished != 0 || y.finished != 0) {
                return (x.finished == 0, x.finished, a).cmp(&(y.finished == 0, y.finished, b));
            }
            (x.eliminated != 0)
                .cmp(&(y.eliminated != 0))
                .then(y.eliminated.cmp(&x.eliminated))
                .then(y.distance.total_cmp(&x.distance))
                .then_with(|| {
                    if self.cfg.mode == Mode::Temps {
                        y.peak.total_cmp(&x.peak)
                    } else {
                        a.cmp(&b)
                    }
                })
        });
        ids
    }
    pub fn photo(&self, i: usize) -> bool {
        let t = self.riders[i].finished;
        self.cfg.mode == Mode::Distance
            && t > 0
            && self
                .cfg
                .lanes()
                .any(|j| j != i && t == self.riders[j].finished)
    }
    pub fn spread(&self) -> f64 {
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for i in self.cfg.lanes().filter(|&i| self.riders[i].eliminated == 0) {
            let d = self.riders[i].distance;
            min = min.min(d);
            max = max.max(d);
        }
        (max - min).max(0.)
    }
    pub fn progress(&self) -> f32 {
        if self.phase == Phase::Finished
            || (self.cfg.mode == Mode::Distance && self.riders.iter().any(|r| r.finished > 0))
        {
            return 1.;
        }
        let lead = self.riders.iter().map(|r| r.distance).fold(0., f64::max);
        (match self.cfg.mode {
            Mode::Distance => lead / self.cfg.distance as f64,
            Mode::Temps => self.ms as f64 / (1000. * self.cfg.duration as f64),
            Mode::Poursuite => self.spread() / self.cfg.gap as f64,
        })
        .clamp(0., 1.) as f32
    }
    fn penalty(&self, i: usize) -> f64 {
        if self.cfg.policy == Policy::Penalite && self.riders[i].jumped {
            self.cfg.penalty as f64
        } else {
            0.
        }
    }
    fn target(&self, i: usize) -> u32 {
        self.cfg.ticks(self.cfg.distance as f64 + self.penalty(i))
    }
    pub fn feed(&mut self, e: Event) {
        if self.over() {
            return;
        }
        self.events.push(e);
        match e {
            Event::Countdown(n) if self.phase != Phase::Racing && n <= 3 => {
                self.phase = if n == 0 {
                    Phase::Racing
                } else {
                    Phase::Countdown(n)
                };
            }
            Event::FalseStart(i) if i < 4 && self.cfg.active[i] && self.phase != Phase::Racing => {
                self.riders[i].jumped = true;
                if self.cfg.policy == Policy::Relance {
                    self.abort(&format!("Faux départ · piste {}", i + 1))
                }
            }
            Event::Progress(ticks, ms) if self.phase == Phase::Racing => {
                let dt = ms.saturating_sub(self.ms);
                let unit = self.cfg.unit();
                let limit = ((dt as f64 / (30. * unit)).ceil() as u32).saturating_add(1);
                for i in self.cfg.lanes() {
                    let penalty = self.penalty(i);
                    let r = &mut self.riders[i];
                    if r.out() {
                        continue;
                    }
                    if ms == 0 || ms < self.ms || ticks[i] < r.ticks || ticks[i] - r.ticks > limit {
                        r.rejected += 1;
                        continue;
                    }
                    if dt > 0 {
                        self.speeds[i].add(
                            (ticks[i] - r.ticks) as f64 * unit * 3600. / dt as f64,
                            dt,
                            r,
                        );
                    }
                    r.ticks = ticks[i];
                    r.distance = r.ticks as f64 * unit - penalty;
                }
                if ms >= self.ms && ms > 0 {
                    self.ms = ms;
                    self.evaluate();
                }
            }
            Event::Finish(i, _)
                if i < 4
                    && self.ms > 0
                    && self.cfg.mode == Mode::Distance
                    && self.cfg.active[i]
                    && !self.riders[i].out() =>
            {
                let target = self.target(i);
                if target == self.cfg.firmware_target()
                    && (1..=8).contains(&target.saturating_sub(self.riders[i].ticks))
                {
                    self.riders[i].ticks = target;
                    self.riders[i].distance = target as f64 * self.cfg.unit() - self.penalty(i);
                    self.evaluate();
                }
            }
            _ => (),
        }
    }
    fn evaluate(&mut self) {
        match self.cfg.mode {
            Mode::Distance => {
                for i in self.cfg.lanes() {
                    if !self.riders[i].out() && self.riders[i].ticks >= self.target(i) {
                        self.riders[i].finished = self.ms;
                    }
                }
                if self.cfg.lanes().all(|i| self.riders[i].out()) {
                    self.phase = Phase::Finished
                } else if self.ms >= 600_000 {
                    self.abort("Limite de 10 minutes")
                }
            }
            Mode::Temps if self.ms >= self.cfg.duration * 1000 => {
                for i in self.cfg.lanes() {
                    self.riders[i].finished = self.ms;
                }
                self.phase = Phase::Finished;
            }
            Mode::Poursuite => {
                let mut live = self.cfg.lanes().filter(|&i| !self.riders[i].out());
                let Some(first) = live.next() else { return };
                let (mut front, mut back, mut count) = (first, first, 1);
                for i in live {
                    count += 1;
                    if self.riders[i].distance > self.riders[front].distance {
                        front = i;
                    }
                    if self.riders[i].distance <= self.riders[back].distance {
                        back = i;
                    }
                }
                if self.ms >= self.cfg.cap * 1000 || self.riders[front].distance >= 5000. {
                    self.reason = "Plafond de poursuite atteint".into();
                    self.phase = Phase::Finished;
                } else if count > 1
                    && self.riders[front].distance - self.riders[back].distance
                        >= self.cfg.gap as f64
                {
                    self.riders[back].eliminated = self.ms;
                    if count == 2 {
                        self.riders[front].finished = self.ms;
                        self.phase = Phase::Finished;
                    }
                }
            }
            _ => (),
        }
    }
}

/// Generate absolute readings at 100 Hz, independent of render frequency.
#[derive(Default)]
pub struct Simulation {
    pub step: u32,
    pub(crate) metres: [f64; 4],
    pub(crate) previous: [f64; 4],
    pub seed: usize,
}
impl Simulation {
    /// Interpolate between the last two samples for drawing only. The serial
    /// protocol and the timekeeper still count whole roller revolutions.
    pub fn position(&self, lane: usize, elapsed_ms: f64) -> f32 {
        let start = self.step.saturating_sub(10) as f64;
        let t = ((elapsed_ms - start) / 10.).clamp(0., 1.);
        (self.previous[lane] + (self.metres[lane] - self.previous[lane]) * t) as f32
    }

    pub fn until(&mut self, race: &mut Race, ms: u32) {
        while self.step <= ms && !race.over() {
            if self.step <= 3000 && self.step.is_multiple_of(1000) {
                race.feed(Event::Countdown(3 - (self.step / 1000) as u8));
            } else if self.step > 3000 {
                self.previous = self.metres;
                let t = (self.step - 3000) as f64 / 1000.;
                for (i, m) in self.metres.iter_mut().enumerate() {
                    let k = ((i + self.seed) % 4) as f64;
                    let v = 12.4 - k * 0.52
                        + 1.6 * (t * 0.65 + 2.3 * k).sin()
                        + 0.75 * (t * 1.4 - k).cos();
                    *m += v * (1. - (-t * 1.85).exp()) * 0.01;
                }
                race.feed(Event::Progress(
                    self.metres.map(|m| race.cfg.ticks(m)),
                    self.step - 3000,
                ));
            }
            self.step += 10;
        }
    }
}
