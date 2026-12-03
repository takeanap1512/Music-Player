use reqwest::Client;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};
use std::f32::consts::PI;
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const EQ_BANDS: [f32; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

pub const EQ_LABELS: [&str; 10] = [
    "31", "62", "125", "250", "500", "1K", "2K", "4K", "8K", "16K",
];

pub const EQ_PRESETS: [(&str, [f32; 10]); 6] = [
    ("Flat", [0.0; 10]),
    ("Bass Boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0]),
    ("Vocal", [-2.0, -1.0, 0.0, 2.0, 4.0, 4.0, 3.0, 1.0, 0.0, -1.0]),
    ("Pop", [-1.0, 2.0, 4.0, 4.0, 2.0, 0.0, -1.0, -1.0, 2.0, 3.0]),
    ("Rock", [4.0, 3.0, 1.0, -1.0, -1.0, 1.0, 3.0, 4.0, 4.0, 4.0]),
    ("Electronic", [5.0, 4.0, 1.0, 0.0, -2.0, 2.0, 1.0, 2.0, 4.0, 5.0]),
];

pub struct AudioEngine {
    _stream: MixerDeviceSink,
    sink: Player,
    duration: Option<Duration>,
    eq_gains: Arc<Mutex<[f32; 10]>>,
}

impl AudioEngine {
    pub fn new(volume: u8, gains: [f32; 10], speed: f32) -> Result<Self, String> {
        let stream = DeviceSinkBuilder::open_default_sink()
            .map_err(|e| format!("Không mở được thiết bị âm thanh: {e}"))?;
        let sink = Player::connect_new(stream.mixer());
        sink.set_volume(volume as f32 / 100.0);
        sink.set_speed(speed.clamp(0.5, 2.0));
        Ok(Self {
            _stream: stream,
            sink,
            duration: None,
            eq_gains: Arc::new(Mutex::new(gains)),
        })
    }

    pub fn load_bytes(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        self.sink.stop();
        let cursor = Cursor::new(bytes);
        let source = Decoder::new(cursor).map_err(|e| format!("Không giải mã được âm thanh: {e}"))?;
        self.duration = source.total_duration();
        let eq = EqSource::new(source, Arc::clone(&self.eq_gains));
        self.sink.append(eq);
        self.sink.play();
        Ok(())
    }

    pub fn play(&self) {
        self.sink.play();
    }

    pub fn pause(&self) {
        self.sink.pause();
    }

    pub fn stop(&mut self) {
        self.sink.stop();
        self.duration = None;
    }

    pub fn set_volume(&self, volume: u8) {
        self.sink.set_volume((volume.min(100) as f32) / 100.0);
    }

    pub fn set_speed(&self, speed: f32) {
        self.sink.set_speed(speed.clamp(0.5, 2.0));
    }

    pub fn set_eq_gains(&self, gains: [f32; 10]) {
        if let Ok(mut g) = self.eq_gains.lock() {
            *g = gains;
        }
    }

    pub fn try_seek(&self, pos: Duration) -> Result<(), String> {
        self.sink
            .try_seek(pos)
            .map_err(|e| format!("Không tua được: {e:?}"))
    }

    pub fn position(&self) -> Duration {
        self.sink.get_pos()
    }

    pub fn total_duration(&self) -> Option<Duration> {
        self.duration
    }

    pub fn is_paused(&self) -> bool {
        self.sink.is_paused()
    }

    pub fn is_empty(&self) -> bool {
        self.sink.empty()
    }
}

#[derive(Clone, Copy, Default)]
struct BiquadState {
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

#[derive(Clone, Copy)]
struct BiquadCoeffs {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

impl BiquadCoeffs {
    fn peaking(freq: f32, sample_rate: f32, q: f32, db_gain: f32) -> Self {
        if db_gain.abs() < 0.05 || freq >= sample_rate * 0.49 {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            };
        }
        let a = 10.0_f32.powf(db_gain / 40.0);
        let w0 = 2.0 * PI * freq / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

struct EqSource<S> {
    inner: S,
    gains: Arc<Mutex<[f32; 10]>>,
    cached_gains: [f32; 10],
    coeffs: [BiquadCoeffs; 10],
    states: Vec<[BiquadState; 10]>,
    ch_idx: usize,
    channels: usize,
    sample_rate: f32,
}

impl<S: Source<Item = f32>> EqSource<S> {
    fn new(inner: S, gains: Arc<Mutex<[f32; 10]>>) -> Self {
        let channels = (inner.channels().get() as usize).max(1);
        let sample_rate = inner.sample_rate().get() as f32;
        let initial = gains.lock().map(|g| *g).unwrap_or([0.0; 10]);
        let coeffs = Self::compute_coeffs(initial, sample_rate);
        Self {
            inner,
            gains,
            cached_gains: initial,
            coeffs,
            states: vec![[BiquadState::default(); 10]; channels],
            ch_idx: 0,
            channels,
            sample_rate,
        }
    }

    fn compute_coeffs(gains: [f32; 10], sample_rate: f32) -> [BiquadCoeffs; 10] {
        std::array::from_fn(|i| BiquadCoeffs::peaking(EQ_BANDS[i], sample_rate, 1.41, gains[i]))
    }
}

impl<S: Source<Item = f32>> Iterator for EqSource<S> {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        let mut x = self.inner.next()?;
        if self.ch_idx == 0 {
            if let Ok(g) = self.gains.try_lock() {
                if *g != self.cached_gains {
                    self.cached_gains = *g;
                    self.coeffs = Self::compute_coeffs(*g, self.sample_rate);
                }
            }
        }

        let ch_states = &mut self.states[self.ch_idx];
        for (band, c) in self.coeffs.iter().enumerate() {
            if c.b0 != 1.0 || c.b1 != 0.0 || c.b2 != 0.0 {
                let st = &mut ch_states[band];
                let y = c.b0 * x + c.b1 * st.x1 + c.b2 * st.x2 - c.a1 * st.y1 - c.a2 * st.y2;
                st.x2 = st.x1;
                st.x1 = x;
                st.y2 = st.y1;
                st.y1 = y;
                x = y;
            }
        }

        self.ch_idx = (self.ch_idx + 1) % self.channels;
        Some(x.clamp(-1.0, 1.0))
    }
}

impl<S: Source<Item = f32>> Source for EqSource<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> std::num::NonZero<u16> {
        self.inner.channels()
    }
    fn sample_rate(&self) -> std::num::NonZero<u32> {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        for s in &mut self.states {
            *s = [BiquadState::default(); 10];
        }
        self.inner.try_seek(pos)
    }
}

/// Downloads a direct audio stream or concatenates HLS `.m3u8` segments into memory.
pub async fn fetch_audio_bytes(
    client: &Client,
    url: &str,
    is_hls: bool,
    user_agent: Option<&str>,
) -> Result<Vec<u8>, String> {
    if !is_hls {
        let mut req = client.get(url);
        if let Some(ua) = user_agent {
            req = req.header("User-Agent", ua);
        }
        let resp = req
            .send()
            .await
            .map_err(|e| format!("Lỗi tải luồng âm thanh: {e}"))?;
        if !resp.status().is_success() {
            return Err(format!("Máy chủ từ chối tải âm thanh (HTTP {})", resp.status()));
        }
        let bytes = resp
            .bytes()
            .await
            .map_err(|e| format!("Mất kết nối khi tải âm thanh: {e}"))?;
        return Ok(bytes.to_vec());
    }

    let m3u8 = client
        .get(url)
        .send()
        .await
        .map_err(|e| format!("Không tải được playlist HLS: {e}"))?
        .text()
        .await
        .map_err(|e| format!("Lỗi đọc playlist HLS: {e}"))?;

    let base = url::Url::parse(url).ok();
    let mut out = Vec::new();
    for line in m3u8.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let seg_url = if line.starts_with("http://") || line.starts_with("https://") {
            line.to_string()
        } else if let Some(ref b) = base {
            b.join(line).map(|u| u.to_string()).unwrap_or_else(|_| line.to_string())
        } else {
            continue;
        };
        let seg = client
            .get(&seg_url)
            .send()
            .await
            .map_err(|e| format!("Lỗi tải đoạn HLS: {e}"))?
            .bytes()
            .await
            .map_err(|e| format!("Lỗi đọc đoạn HLS: {e}"))?;
        out.extend_from_slice(&seg);
    }
    if out.is_empty() {
        return Err("Luồng HLS trống".into());
    }
    Ok(out)
}
