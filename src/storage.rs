use crate::race::*;
use chrono::{DateTime, Local, Timelike};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
};

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub cfg: Config,
    pub port: String,
    pub audio: bool,
    pub music: u8,
    pub effects: u8,
    pub quality: usize,
    pub hud_fps: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            cfg: Config::default(),
            port: String::new(),
            audio: true,
            music: 65,
            effects: 85,
            quality: 0,
            hud_fps: false,
        }
    }
}
pub fn root() -> PathBuf {
    std::env::var_os("QERMESSE_DATA")
        .map(PathBuf::from)
        .or_else(|| {
            directories::ProjectDirs::from("", "", "Qermesse")
                .map(|p| p.data_local_dir().join("rust"))
        })
        .unwrap_or_else(|| PathBuf::from("qermesse-data"))
}
fn day(time: DateTime<Local>) -> String {
    let date = time.date_naive();
    (if time.hour() < 5 {
        date.pred_opt().unwrap_or(date)
    } else {
        date
    })
    .format("%Y_%m_%d")
    .to_string()
}
fn write_json(path: &Path, obj: &impl Serialize) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension("tmp");
    let mut out = BufWriter::new(fs::File::create(&temp)?);
    serde_json::to_writer(&mut out, obj)?;
    out.flush()?;
    drop(out);
    fs::rename(temp, path)
}
impl Settings {
    pub fn load() -> io::Result<Self> {
        match fs::read(root().join("settings.json")) {
            Ok(b) => Ok(serde_json::from_slice(&b)?),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self) -> io::Result<()> {
        write_json(&root().join("settings.json"), self)
    }
}
#[derive(Serialize, Deserialize)]
pub struct Summary {
    pub started: DateTime<Local>,
    pub cfg: Config,
    pub riders: [Rider; 4],
    pub order: Vec<usize>,
    pub ms: u32,
    pub phase: Phase,
    pub reason: String,
    pub source: String,
}
#[derive(Serialize, Deserialize)]
struct Trace<T> {
    summary: Summary,
    events: T,
}
pub fn history() -> Vec<Summary> {
    let mut history = vec![];
    if let Ok(files) = fs::read_dir(root().join("races").join(day(Local::now()))) {
        for file in files.flatten() {
            if file.path().extension().is_some_and(|s| s == "json")
                && let Ok(input) = fs::File::open(file.path())
                && let Ok(t) = serde_json::from_reader::<_, Trace<serde::de::IgnoredAny>>(
                    io::BufReader::new(input),
                )
                && t.summary.cfg.validate().is_ok()
                && t.summary.order.iter().all(|&i| i < 4)
            {
                history.push(t.summary);
            }
        }
    }
    history.sort_by_key(|s| std::cmp::Reverse(s.started));
    history
}
fn quote(s: &str) -> String {
    let prefix = if s.trim_start().starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!(
        "\"{prefix}{}\"",
        s.replace('"', "\"\"").replace(['\r', '\n'], " ")
    )
}
pub fn record(r: &Race, started: DateTime<Local>, source: String) -> io::Result<Summary> {
    record_at(&root(), r, started, source)
}
fn record_at(
    root: &Path,
    r: &Race,
    started: DateTime<Local>,
    source: String,
) -> io::Result<Summary> {
    let date = day(started);
    let path = root
        .join("races")
        .join(&date)
        .join(format!("{}.json", started.format("%Y%m%d-%H%M%S-%f")));
    let mut riders = r.riders;
    for rider in &mut riders {
        rider.distance = rider.distance.max(0.);
    }
    let summary = Summary {
        started,
        cfg: r.cfg.clone(),
        riders,
        order: r.order(),
        ms: r.ms,
        phase: r.phase,
        reason: r.reason.clone(),
        source,
    };
    let trace = Trace {
        summary,
        events: &r.events,
    };
    write_json(&path, &trace)?;
    let dir = root.join("logs");
    fs::create_dir_all(&dir)?;
    let mut out = BufWriter::new(
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(dir.join(format!("{date}_QermesseRaceLog.csv")))?,
    );
    if out.get_ref().metadata()?.len() == 0 {
        writeln!(
            out,
            "timestamp_iso,event,mode,rider,dossard,distance_m,temps_ms,vitesse_moy_kph,vitesse_max_kph,rang,note,source"
        )?;
    }
    for (place, &i) in trace.summary.order.iter().enumerate() {
        let rider = riders[i];
        let t = rider.time(r.ms);
        let event = if r.phase == Phase::Aborted {
            "RACE_ABORTED"
        } else {
            "RACE_FINISH"
        };
        let mut note = r.reason.clone();
        if rider.jumped {
            note.push_str(" faux départ");
        }
        if r.photo(i) {
            note.push_str(" photo-finish");
        }
        if rider.eliminated > 0 {
            note.push_str(" élimination");
        }
        writeln!(
            out,
            "{},{event},{:?},{},{},{:.3},{t},{:.2},{:.2},{},{},{}",
            started.to_rfc3339(),
            r.cfg.mode,
            quote(&r.cfg.name(i)),
            quote(&r.cfg.bib[i]),
            rider.distance,
            rider.distance * 3600. / t.max(1) as f64,
            rider.peak,
            place + 1,
            quote(note.trim()),
            quote(&trace.summary.source)
        )?;
    }
    out.flush()?;
    Ok(trace.summary)
}

pub fn replay(path: &Path) -> Result<Race, Box<dyn std::error::Error>> {
    let bytes = fs::read(path)?;
    if let Ok(trace) = serde_json::from_slice::<Trace<Vec<Event>>>(&bytes) {
        let s = trace.summary;
        s.cfg.validate()?;
        let mut r = Race::new(s.cfg);
        for event in trace.events {
            r.feed(event);
        }
        if s.phase == Phase::Aborted {
            r.abort(&s.reason);
        }
        let mismatch = r.cfg.lanes().any(|i| {
            let (a, b) = (r.riders[i], s.riders[i]);
            a.ticks != b.ticks
                || a.finished != b.finished
                || a.eliminated != b.eliminated
                || a.jumped != b.jumped
                || a.rejected != b.rejected
                || (a.distance.max(0.) - b.distance).abs() > 1e-6
                || (a.peak - b.peak).abs() > 1e-6
        });
        if mismatch || r.phase != s.phase || r.ms != s.ms || r.order() != s.order {
            return Err("Résultat divergent".into());
        }
        return Ok(r);
    }
    // Previous qermesse-race/1 files store absolute samples and finishes separately.
    let v: serde_json::Value = serde_json::from_slice(&bytes)?;
    let c = &v["config"];
    let mut cfg = Config {
        mode: serde_json::from_value(c["mode"].clone())?,
        roller: c["roller_mm"].as_f64().ok_or("rouleau")?,
        active: [false; 4],
        ..Default::default()
    };
    for (k, n) in [
        ("distance_m", &mut cfg.distance),
        ("gap_m", &mut cfg.gap),
        ("duration_s", &mut cfg.duration),
        ("pursuit_time_cap_s", &mut cfg.cap),
        ("false_start_penalty_m", &mut cfg.penalty),
    ] {
        if let Some(value) = c[k].as_f64() {
            *n = value as u32;
        }
    }
    if c["false_start_policy"] == "penalite" || c["false_start_policy"] == 3 {
        cfg.policy = Policy::Penalite;
    }
    for i in serde_json::from_value::<Vec<usize>>(c["active_riders"].clone())? {
        *cfg.active.get_mut(i).ok_or("piste")? = true;
    }
    cfg.validate()?;
    let mut race = Race::new(cfg);
    for i in 0..4 {
        if v["result"]["false_started"][i] == true {
            race.feed(Event::FalseStart(i));
        }
    }
    race.feed(Event::Countdown(0));
    let finishes: Vec<(usize, u32)> =
        serde_json::from_value(v["hardware_finishes"].clone()).unwrap_or_default();
    let mut finishes = finishes.into_iter().peekable();
    for [a, b, c, d, t] in serde_json::from_value::<Vec<[u32; 5]>>(v["samples"].clone())? {
        while let Some((i, ms)) = finishes.next_if(|&(_, ms)| ms < t) {
            race.feed(Event::Finish(i, ms))
        }
        race.feed(Event::Progress([a, b, c, d], t))
    }
    for (i, t) in finishes {
        race.feed(Event::Finish(i, t))
    }
    if v["result"]["interrupted"] == true && !race.over() {
        race.abort("Interruption")
    }
    if !race.over() || serde_json::to_value(race.order())? != v["result"]["ranking"] {
        return Err(format!(
            "Classement divergent {:?} {:?} {:?}",
            race.phase,
            race.order(),
            race.riders
        )
        .into());
    }
    Ok(race)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    #[test]
    fn overnight_event_and_round_trip() {
        let start = Local.with_ymd_and_hms(2026, 1, 2, 0, 10, 0).unwrap();
        assert_eq!(day(start), "2026_01_01");
        assert_eq!(day(start.with_hour(5).unwrap()), "2026_01_02");
        let dir = std::env::temp_dir().join(format!(
            "qermesse-test-{}-{}",
            std::process::id(),
            Local::now().timestamp_nanos_opt().unwrap()
        ));
        let mut r = Race::new(Config {
            distance: 50,
            ..Default::default()
        });
        r.cfg.names[0] = "=nom, \"A\"".into();
        Simulation::default().until(&mut r, 20000);
        record_at(&dir, &r, start, "Simulation".into()).unwrap();
        let log = dir.join("logs/2026_01_01_QermesseRaceLog.csv");
        let csv = fs::read_to_string(log).unwrap();
        assert!(csv.contains("\"'=nom, \"\"A\"\"\""));
        assert_eq!(csv.lines().count(), 3);
        let file = fs::read_dir(dir.join("races/2026_01_01"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        assert_eq!(replay(&file).unwrap().order(), r.order());
        let mut trace: serde_json::Value =
            serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
        trace["summary"]["riders"][0]["distance"] = serde_json::json!(10000);
        write_json(&file, &trace).unwrap();
        assert!(replay(&file).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}
