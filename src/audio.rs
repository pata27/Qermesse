//! One stereo stream, with a shared sample clock for the two musical stems.
//! The audio callback never waits for the UI, allocates, or opens files.
use crate::race::{Phase, Policy, Race};
use rodio::{OutputStream, Source};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const RATE: u32 = 48_000;
type Clip = &'static [u8];
macro_rules! pcm {
    ($name:literal) => {
        include_bytes!(concat!("../audio/neon/", $name, ".pcm")).as_slice()
    };
}

const CIRCUIT: Clip = pcm!("circuit");
const PURSUIT: Clip = pcm!("pursuit");
const WHEEL: Clip = pcm!("wheel");
const STANDS: Clip = pcm!("stands");

fn read(clip: Clip, frame: usize) -> [f32; 2] {
    let i = frame * 4;
    let channel = |k: usize| i16::from_le_bytes([clip[k], clip[k + 1]]) as f32 / 32768.;
    [channel(i), channel(i + 2)]
}

#[derive(Default, Clone, Copy)]
struct State {
    phase: Option<Phase>,
    speed: [f32; 4],
    progress: f32,
    fault: bool,
    music: f32,
    effects: f32,
    click: u32,
}

impl State {
    fn scene(race: Option<&Race>, music: u8, effects: u8, click: u32) -> Self {
        let mut state = Self {
            music: music.min(100) as f32 * 0.01,
            effects: effects.min(100) as f32 * 0.01,
            click,
            ..Self::default()
        };
        if let Some(r) = race {
            state.phase = Some(r.phase);
            state.progress = r.progress();
            for i in r.cfg.lanes() {
                if r.phase == Phase::Racing && !r.riders[i].out() {
                    state.speed[i] = (r.display_speed(i) as f32 / 50.).clamp(0., 1.6);
                }
                state.fault |= r.cfg.policy != Policy::Ignorer && r.riders[i].jumped;
            }
        }
        state
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    clip: Clip,
    frame: usize,
    gain: f32,
}

#[derive(Default)]
struct Mixer {
    state: State,
    voices: [Voice; 8],
    beat: usize,
    crowd: usize,
    motor: [f64; 4],
    speed: [f32; 4],
    bed: f32,
    motif: f32,
    fans: f32,
    fx: f32,
    last_lap: bool,
    finished: usize,
}

impl Mixer {
    fn play(&mut self, clip: Clip, gain: f32) {
        if let Some(slot) = self.voices.iter_mut().find(|v| v.clip.is_empty()) {
            *slot = Voice {
                clip,
                frame: 0,
                gain,
            };
        }
    }

    fn set(&mut self, next: State) {
        if next.phase != self.state.phase {
            match next.phase {
                Some(Phase::Countdown(_)) => {
                    self.last_lap = false;
                    self.play(pcm!("tick"), 0.54);
                }
                Some(Phase::Racing) => {
                    self.last_lap = false;
                    self.beat = 0;
                    self.play(pcm!("start"), 0.72);
                }
                Some(Phase::Finished) => {
                    self.finished = 0;
                    self.crowd = 0;
                    self.play(pcm!("victory"), 0.88);
                }
                Some(Phase::Aborted) | None | Some(Phase::Waiting) => {
                    self.voices.fill(Voice::default());
                    self.last_lap = false;
                }
            }
        }
        if next.fault && !self.state.fault {
            self.play(pcm!("fault"), 0.66);
        }
        if next.phase == Some(Phase::Racing) && next.progress >= 0.9 && !self.last_lap {
            self.play(pcm!("bell"), 0.56);
            self.last_lap = true;
        }
        if next.click != self.state.click && next.phase.is_none() {
            self.play(pcm!("select"), 0.16);
        }
        self.state = next;
    }

    fn frame(&mut self) -> [f32; 2] {
        let s = &self.state;
        let (bed, melody, fans) = match s.phase {
            None => (0.25, 0.12, 0.035),
            Some(Phase::Racing) => (0.82, 0.22 + 0.55 * s.progress, 0.09 + 0.35 * s.progress),
            Some(Phase::Finished) => {
                self.finished += 1;
                let decay = (1. - self.finished as f32 / (RATE * 5) as f32).max(0.);
                (0., 0., 0.92 * decay)
            }
            Some(Phase::Aborted) => (0., 0., 0.),
            _ => (0.06, 0., 0.05),
        };
        // One-pole ramps avoid gain discontinuities when switching scenes.
        self.bed += (bed * s.music - self.bed) * 0.00055;
        self.motif += (melody * s.music - self.motif) * 0.00025;
        self.fans += (fans - self.fans) * 0.00032;
        self.fx += (s.effects - self.fx) * 0.002;
        let rhythm = read(CIRCUIT, self.beat);
        let melody = read(PURSUIT, self.beat);
        self.beat = (self.beat + 1) % (CIRCUIT.len() / 4);
        let mut fx = read(STANDS, self.crowd).map(|v| v * self.fans);
        self.crowd = (self.crowd + 1) % (STANDS.len() / 4);
        for (i, speed) in self.speed.iter_mut().enumerate() {
            *speed += (s.speed[i] - *speed) * 0.00024;
            if *speed < 0.001 {
                continue;
            }
            let n = WHEEL.len() / 4;
            let pos = self.motor[i];
            let j = pos as usize;
            let a = read(WHEEL, j)[0];
            let b = read(WHEEL, (j + 1) % n)[0];
            let v = (a + (b - a) * pos.fract() as f32) * speed.min(1.) * 0.14;
            let pan = (i as f32 - 1.5) * 0.3;
            fx[0] += v * (1. - pan);
            fx[1] += v * (1. + pan);
            self.motor[i] = (pos + 0.31 + 0.82 * f64::from(*speed) + 0.012 * i as f64) % n as f64;
        }
        for voice in &mut self.voices {
            if voice.clip.is_empty() {
                continue;
            }
            let sample = read(voice.clip, voice.frame);
            fx[0] += sample[0] * voice.gain;
            fx[1] += sample[1] * voice.gain;
            voice.frame += 1;
            if voice.frame == voice.clip.len() / 4 {
                voice.clip = &[];
            }
        }
        std::array::from_fn(|i| {
            let value = rhythm[i] * self.bed + melody[i] * self.motif + fx[i] * self.fx;
            0.94 * (value * 1.22).tanh()
        })
    }
}

struct Stream {
    control: Arc<Mutex<State>>,
    mix: Mixer,
    right: Option<f32>,
    left_until_update: u8,
}

impl Iterator for Stream {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        if self.left_until_update == 0 {
            if let Ok(state) = self.control.try_lock() {
                self.mix.set(*state);
            }
            self.left_until_update = 128;
        }
        self.left_until_update -= 1;
        let [l, r] = self.mix.frame();
        self.right = Some(r);
        Some(l)
    }
}
impl Source for Stream {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> u16 {
        2
    }
    fn sample_rate(&self) -> u32 {
        RATE
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

pub struct Audio {
    _stream: OutputStream,
    control: Arc<Mutex<State>>,
}
impl Audio {
    pub fn open() -> Option<Self> {
        let (output, handle) = OutputStream::try_default().ok()?;
        let control = Arc::new(Mutex::new(State::default()));
        handle
            .play_raw(Stream {
                control: control.clone(),
                mix: Mixer::default(),
                right: None,
                left_until_update: 0,
            })
            .ok()?;
        Some(Self {
            _stream: output,
            control,
        })
    }
    pub fn update(&self, race: Option<&Race>, music: u8, effects: u8, clicked: bool) {
        if let Ok(mut state) = self.control.lock() {
            *state = State::scene(
                race,
                music,
                effects,
                state.click.wrapping_add(u32::from(clicked)),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::race::{Config, Simulation};

    #[test]
    fn music_loops_and_cues_are_independent() {
        assert_eq!(CIRCUIT.len(), PURSUIT.len());
        assert_eq!(CIRCUIT.len(), 16 * RATE as usize * 4);
        let mut mix = Mixer::default();
        mix.set(State {
            phase: Some(Phase::Countdown(3)),
            effects: 1.,
            ..Default::default()
        });
        for _ in 0..2000 {
            assert!(
                mix.frame()
                    .into_iter()
                    .all(|v| v.is_finite() && v.abs() < 0.95)
            );
        }
        mix.set(mix.state);
        assert_eq!(mix.voices[0].frame, 2000);
        mix.set(State {
            phase: Some(Phase::Racing),
            progress: 0.91,
            ..mix.state
        });
        assert!(mix.last_lap);
        mix.set(State {
            phase: Some(Phase::Aborted),
            ..mix.state
        });
        assert!(mix.voices.iter().all(|voice| voice.clip.is_empty()));
        for _ in 0..RATE {
            mix.frame();
        }
        assert!(mix.frame().into_iter().all(|v| v.abs() < 0.00001));
        let mut silent = Mixer::default();
        silent.set(State {
            phase: Some(Phase::Racing),
            speed: [1.; 4],
            ..Default::default()
        });
        for _ in 0..4800 {
            assert_eq!(silent.frame(), [0.; 2]);
        }
    }

    /// Offline render of the game mixer for the 20-second demonstration.
    #[test]
    #[ignore = "writes a stereo PCM file for the video editor"]
    fn export_demo_sound() {
        use std::io::{BufWriter, Write};
        let path = std::env::var("QERMESSE_MIX").expect("QERMESSE_MIX");
        let mut file = BufWriter::new(std::fs::File::create(path).unwrap());
        let mut race = Race::new(Config {
            distance: 50,
            active: [true; 4],
            ..Default::default()
        });
        let mut sim = Simulation::default();
        let mut mix = Mixer::default();
        let mut click = 0;
        for frame in 0..1200 {
            if [196, 232, 272, 298, 338, 388].contains(&frame) {
                click += 1;
            }
            let state = if frame < 150 {
                State {
                    phase: Some(Phase::Racing),
                    progress: 0.65,
                    speed: [0.9, 0.84, 0.79, 0.81],
                    music: 0.76,
                    effects: 0.8,
                    ..Default::default()
                }
            } else if frame < 390 {
                State::scene(None, 100, 85, click)
            } else {
                sim.until(&mut race, (frame - 390) * 1000 / 60);
                State::scene(Some(&race), 73, 84, click)
            };
            mix.set(state);
            if [134, 375, 1034].contains(&frame) {
                mix.play(pcm!("sweep"), 0.35);
            }
            if frame == 1050 {
                mix.play(pcm!("start"), 0.42);
            }
            for _ in 0..RATE / 60 {
                for sample in mix.frame() {
                    file.write_all(&sample.to_le_bytes()).unwrap();
                }
            }
        }
        file.flush().unwrap();
    }
}
