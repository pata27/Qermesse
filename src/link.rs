//! Only this worker touches the serial port. No I/O on the UI or GL threads.
use crate::race::Event;
use std::{
    io::ErrorKind,
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

#[derive(Debug, PartialEq)]
pub enum Message {
    Ready(String),
    Data(Event),
    Failure(String),
    Unknown,
}

fn number(s: &str) -> Option<u32> {
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}
fn parse(s: &str) -> Option<Message> {
    let (key, val) = s.split_once(':')?;
    let event = match key {
        "V" if val.starts_with("SS_v") && val.len() > 4 => return Some(Message::Ready(val.into())),
        "R" => {
            let mut fields = val.split(',');
            let mut ticks = [0; 4];
            for n in &mut ticks {
                *n = number(fields.next()?)?
            }
            let ms = number(fields.next()?)?;
            if fields.next().is_some() {
                return None;
            }
            Event::Progress(ticks, ms)
        }
        "FS" => Event::FalseStart(number(val).filter(|&n| n < 4)? as usize),
        "CD" => Event::Countdown(number(val).filter(|&n| n <= 3)? as u8),
        "0F" | "1F" | "2F" | "3F" => {
            Event::Finish((key.as_bytes()[0] - b'0') as usize, number(val)?)
        }
        "ERROR" => return Some(Message::Failure(s.into())),
        _ => return None,
    };
    Some(Message::Data(event))
}
pub struct Link {
    pub rx: Receiver<Message>,
    tx: Sender<String>,
    worker: Option<thread::JoinHandle<()>>,
}
impl Link {
    pub fn open(path: String, resume: bool) -> Self {
        let (to_ui, rx) = mpsc::channel();
        let (tx, commands) = mpsc::channel();
        let worker = thread::spawn(move || {
            if let Err(e) = read_port(&path, resume, &to_ui, commands) {
                let _ = to_ui.send(Message::Failure(e));
            }
        });
        Self {
            rx,
            tx,
            worker: Some(worker),
        }
    }
    pub fn send(&self, s: &str) {
        let _ = self.tx.send(s.into());
    }
}
impl Drop for Link {
    fn drop(&mut self) {
        self.send("");
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}
fn read_port(
    path: &str,
    resume: bool,
    output: &Sender<Message>,
    commands: Receiver<String>,
) -> Result<(), String> {
    let mut port = serialport::new(path, 115200)
        .timeout(Duration::from_millis(10))
        .open()
        .map_err(|e| e.to_string())?;
    let mut line = Vec::with_capacity(128);
    let mut buffer = [0; 512];
    let mut attempts = 0;
    let mut next = Instant::now();
    let mut ready = false;
    loop {
        for cmd in commands.try_iter() {
            if cmd.is_empty() {
                return Ok(());
            }
            if ready {
                port.write_all(cmd.as_bytes()).map_err(|e| e.to_string())?;
            }
        }
        if !ready && Instant::now() >= next {
            if attempts == 3 {
                return Err("Le boîtier ne répond pas.".into());
            }
            port.write_all(if resume { b"v\n" } else { b"s\nv\n" })
                .map_err(|e| e.to_string())?;
            attempts += 1;
            next = Instant::now() + Duration::from_secs(2);
        }
        let count = match port.read(&mut buffer) {
            Err(e) if matches!(e.kind(), ErrorKind::TimedOut | ErrorKind::Interrupted) => continue,
            Err(e) => return Err(e.to_string()),
            Ok(0) => return Err("Boîtier débranché".into()),
            Ok(n) => n,
        };
        for &b in &buffer[..count] {
            if b == b'\n' {
                if line.len() <= 128 {
                    let msg = std::str::from_utf8(&line)
                        .ok()
                        .and_then(|s| parse(s.trim_end_matches('\r')))
                        .unwrap_or(Message::Unknown);
                    if matches!(msg, Message::Ready(_)) {
                        ready = true;
                    }
                    if ready && output.send(msg).is_err() {
                        return Ok(());
                    }
                }
                line.clear();
            } else if line.len() <= 128 {
                line.push(b)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_frames() {
        assert_eq!(
            parse("R:1,20,3,4,50"),
            Some(Message::Data(Event::Progress([1, 20, 3, 4], 50)))
        );
        assert_eq!(parse("2F:54"), Some(Message::Data(Event::Finish(2, 54))));
        for bad in [
            "R:1,2,3,4",
            "FS:4",
            "R:1,2,3,4,5,6",
            "3F:-1",
            "CD:4",
            "V:unknown",
            "FS:+1",
            "R:1,2,3,4,4294967296",
        ] {
            assert_eq!(parse(bad), None);
        }
    }
    #[test]
    #[ignore = "requires ss_emu on QERMESSE_PORT"]
    fn race_over_serial() {
        use crate::race::*;
        let link = Link::open(std::env::var("QERMESSE_PORT").unwrap(), false);
        let mut race = Race::new(Config {
            distance: 50,
            ..Default::default()
        });
        let start = Instant::now();
        while !race.over() && start.elapsed().as_secs() < 20 {
            match link.rx.recv_timeout(Duration::from_secs(7)).unwrap() {
                Message::Ready(_) => link.send(&race.cfg.commands()),
                Message::Data(e) => race.feed(e),
                Message::Failure(s) => panic!("{s}"),
                _ => (),
            }
        }
        link.send("s\n");
        assert_eq!(race.phase, Phase::Finished);
        assert!(race.cfg.lanes().all(|i| race.riders[i].finished > 0));
    }
}
