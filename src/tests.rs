use crate::{race::*, storage};
use std::path::Path;
#[test]
fn historical_results() {
    for (file, order) in [
        ("distance-4-coureurs", [1, 3, 0, 2]),
        ("poursuite-3-eliminations", [1, 2, 0, 3]),
    ] {
        let r = storage::replay(Path::new(&format!("tests/fixtures/course-{file}.json"))).unwrap();
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.order(), order);
        if r.cfg.mode == Mode::Distance {
            assert_eq!(r.ms, 8250)
        } else {
            assert_eq!(r.riders.iter().filter(|x| x.eliminated > 0).count(), 3)
        }
    }
}
#[test]
fn independent_of_frame_rate() {
    for mode in [Mode::Temps, Mode::Distance, Mode::Poursuite] {
        let run = |stride: usize| {
            let mut r = Race::new(Config {
                mode,
                active: [true; 4],
                ..Default::default()
            });
            let mut sim = Simulation::default();
            for ms in (0..310_000).step_by(stride) {
                sim.until(&mut r, ms);
                if r.over() {
                    break;
                }
            }
            assert_eq!(r.phase, Phase::Finished);
            (r.ms, r.order())
        };
        assert_eq!(run(7), run(117))
    }
}
#[test]
fn penalty_and_time_ranking() {
    let mut r = Race::new(Config {
        policy: Policy::Penalite,
        mode: Mode::Temps,
        duration: 10,
        ..Default::default()
    });
    r.feed(Event::FalseStart(0));
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([100, 90, 0, 0], 10000));
    assert_eq!(r.order(), [1, 0]);
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.cfg.commands(), "x\nt60\ng\n");
    r.cfg.mode = Mode::Poursuite;
    r.cfg.gap = 10;
    assert!(r.cfg.validate().is_err())
}
#[test]
fn finish_needs_correlated_ticks() {
    let mut r = Race::new(Config {
        active: [true, false, false, false],
        distance: 50,
        ..Default::default()
    });
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([1; 4], 100));
    r.feed(Event::Finish(0, 200));
    assert!(!r.over());
    r.feed(Event::Progress([r.cfg.ticks(50.) - 1; 4], 5000));
    r.feed(Event::Finish(0, 5050));
    assert_eq!(r.phase, Phase::Finished);
    assert_eq!(r.riders[0].finished, 5000);
}
#[test]
fn rejects_bad_samples_and_freezes_finished_lanes() {
    let mut r = Race::new(Config {
        distance: 50,
        ..Default::default()
    });
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([1, 0, 0, 0], 20));
    r.feed(Event::Progress([0, 100, 0, 0], 30));
    r.feed(Event::Progress([0; 4], 15));
    assert_eq!(r.riders[0].ticks, 1);
    assert_eq!(r.riders[1].rejected, 2);
    assert_eq!(r.ms, 30);
    r.feed(Event::Progress([140, 128, 0, 0], 5000));
    r.feed(Event::Progress([160, 139, 0, 0], 6000));
    assert_eq!(r.riders[0].ticks, 140);
    assert_eq!(r.order(), [0, 1]);
    assert!(r.over());
}

#[test]
fn photo_finish_only_applies_to_distance() {
    let mut r = Race::new(Config {
        distance: 50,
        ..Default::default()
    });
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([139, 139, 0, 0], 5000));
    assert!(r.photo(0) && r.photo(1));
    assert_eq!(r.progress(), 1.);
    assert_eq!(r.order(), [0, 1]);
    let mut timed = Race::new(Config {
        mode: Mode::Temps,
        duration: 10,
        ..Default::default()
    });
    timed.feed(Event::Countdown(0));
    timed.feed(Event::Progress([200, 200, 0, 0], 10000));
    assert!(!timed.photo(0));
}

#[test]
fn restart_and_penalty_are_enforced() {
    let cfg = Config {
        policy: Policy::Relance,
        distance: 50,
        ..Default::default()
    };
    let mut r = Race::new(cfg.clone());
    r.feed(Event::Countdown(3));
    r.feed(Event::FalseStart(3));
    assert_eq!(r.phase, Phase::Countdown(3));
    r.feed(Event::FalseStart(0));
    r.feed(Event::Countdown(0));
    assert_eq!(r.phase, Phase::Aborted);
    let mut r = Race::new(Config {
        policy: Policy::Penalite,
        ..cfg
    });
    assert_eq!(r.cfg.commands(), format!("d\nl{}\ng\n", r.cfg.ticks(60.)));
    r.feed(Event::Countdown(1));
    r.feed(Event::FalseStart(0));
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([139, 139, 0, 0], 5000));
    assert!(!r.over());
    assert_eq!(r.riders[1].finished, 5000);
    r.feed(Event::Progress([167, 169, 0, 0], 6000));
    assert_eq!(r.order(), [1, 0]);
    assert_eq!(r.phase, Phase::Finished);
}

#[test]
fn pursuit_caps_and_aborted_distance() {
    for (ms, ticks) in [(300_000, 20), (180_000, 14000)] {
        let mut r = Race::new(Config {
            mode: Mode::Poursuite,
            ..Default::default()
        });
        r.feed(Event::Countdown(0));
        r.feed(Event::Progress([ticks - 1, ticks, 0, 0], ms));
        assert_eq!(r.phase, Phase::Finished);
        assert_eq!(r.order(), [1, 0]);
        assert!(!r.reason.is_empty());
    }
    let mut r = Race::new(Config::default());
    r.feed(Event::Countdown(0));
    r.feed(Event::Progress([0; 4], 600000));
    assert_eq!(r.phase, Phase::Aborted);
}

#[test]
fn invalid_roster_or_firmware_argument_cannot_start() {
    let mut cfg = Config {
        active: [false; 4],
        ..Default::default()
    };
    assert!(cfg.validate().is_err());
    cfg.active[3] = true;
    assert!(cfg.validate().is_ok());
    cfg.roller = 1.;
    assert!(cfg.validate().is_err());
    cfg.mode = Mode::Poursuite;
    assert!(cfg.validate().is_err());
    cfg.active[2] = true;
    assert!(cfg.validate().is_ok());
}

#[test]
fn steady_speed_display_absorbs_whole_turn_steps() {
    // At 100 Hz a steady 40 km/h alternates between six and seven turns
    // per measurement window, or 38.8 and 45.2 km/h with the default roller.
    for dt in [10, 11] {
        let mut r = Race::new(Config::default());
        r.feed(Event::Countdown(0));
        let mut measured = (f64::MAX, 0_f64);
        let mut shown = (f64::MAX, 0_f64);
        let mut last_change = 0;
        for ms in (dt..=6000).step_by(dt as usize) {
            let ticks = r.cfg.ticks(40. * ms as f64 / 3600.);
            let before = r.display_speed(0);
            r.feed(Event::Progress([ticks, 0, 0, 0], ms));
            let speed = r.display_speed(0);
            if speed != before {
                assert!(ms - last_change >= 100);
                last_change = ms;
            }
            assert_eq!(r.display_speed(1), 0.);
            if ms >= 2000 {
                measured.0 = measured.0.min(r.riders[0].speed);
                measured.1 = measured.1.max(r.riders[0].speed);
                shown.0 = shown.0.min(speed);
                shown.1 = shown.1.max(speed);
            }
        }
        assert!(measured.1 - measured.0 > 5.);
        assert!(
            (shown.0 - 40.).abs() <= 0.3 && (shown.1 - 40.).abs() <= 0.3,
            "{dt} ms: {shown:?}"
        );
        assert!(shown.1 - shown.0 < 0.5);
        assert!(r.riders[0].peak >= measured.1);
    }
}

#[test]
fn display_tracks_a_sprint_then_returns_to_zero() {
    let mut r = Race::new(Config::default());
    r.feed(Event::Countdown(0));
    let mut metres = 0.;
    for ms in (10..=3500).step_by(10) {
        let kph = if ms <= 1500 {
            25.
        } else if ms <= 3000 {
            50.
        } else {
            0.
        };
        metres += kph / 360.;
        r.feed(Event::Progress([r.cfg.ticks(metres), 0, 0, 0], ms));
        let speed = r.display_speed(0);
        match ms {
            1500 => assert!((speed - 25.).abs() < 1.),
            1900 => assert!(speed > 35. && speed < 50.),
            2200 => assert!(speed > 47.),
            3500 => assert_eq!(speed, 0.),
            _ => (),
        }
    }
    assert_eq!(Race::new(r.cfg).display_speed(0), 0.);
}

#[test]
fn continuous_simulated_motion_between_ticks() {
    let mut r = Race::new(Config::default());
    let mut sim = Simulation::default();
    let mut previous = 0.;
    let mut substeps = 0;
    for frame in 0..180 {
        let t = 5000. + 1000. * frame as f64 / 60.;
        let ticks = r.riders[0].ticks;
        sim.until(&mut r, t as u32);
        let x = sim.position(0, t);
        if frame > 0 {
            let advance = x - previous;
            assert!((0.14..0.26).contains(&advance), "{frame} {advance}");
            if ticks == r.riders[0].ticks {
                substeps += 1;
            }
        }
        previous = x;
    }
    assert!(substeps > 30);
}
