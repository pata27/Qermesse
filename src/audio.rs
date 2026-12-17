use rodio::{OutputStream, OutputStreamHandle, Source, source::SineWave};
use std::time::Duration;

pub struct Audio {
    _stream: OutputStream,
    handle: OutputStreamHandle,
}
impl Audio {
    pub fn open() -> Option<Self> {
        OutputStream::try_default()
            .ok()
            .map(|(_stream, handle)| Self { _stream, handle })
    }
    pub fn cue(&self, notes: &[f32]) {
        for (i, &freq) in notes.iter().enumerate() {
            let mut gain = 0.13;
            let tone = SineWave::new(freq)
                .take_duration(Duration::from_millis(220))
                .fade_in(Duration::from_millis(6))
                .amplify(0.13)
                .periodic_access(Duration::from_millis(8), move |s| {
                    gain *= 0.91;
                    s.set_factor(gain)
                })
                .delay(Duration::from_millis(i as u64 * 105));
            let _ = self.handle.play_raw(tone);
        }
    }
}
