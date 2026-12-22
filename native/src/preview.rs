use crate::{
    media::{Engine, Frame},
    model::{Edit, Media},
};
use std::{
    io::Read,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender, TrySendError},
    },
    time::{Duration, Instant},
};

pub struct FrameRequest {
    pub id: u64,
    pub media: Media,
    pub time: f64,
    pub gap: bool,
}
pub struct FrameResponse {
    pub id: u64,
    pub result: Result<Frame, String>,
}
pub fn frame_worker(engine: Engine) -> (Sender<FrameRequest>, Receiver<FrameResponse>) {
    let (tx, rx) = mpsc::channel::<FrameRequest>();
    let (out, recv) = mpsc::channel();
    std::thread::spawn(move || {
        while let Ok(mut request) = rx.recv() {
            while let Ok(next) = rx.try_recv() {
                request = next;
            }
            let result = if request.gap || !request.media.video {
                Ok(Frame::black(640, 360))
            } else {
                engine
                    .frame(&request.media, request.time, 960)
                    .map_err(|e| e.to_string())
            };
            if out
                .send(FrameResponse {
                    id: request.id,
                    result,
                })
                .is_err()
            {
                break;
            }
        }
    });
    (tx, recv)
}
pub enum PlaybackEvent {
    Frame(Frame, f64),
    Tick(f64),
    End,
    Error(String),
}
pub struct Playing {
    pub rx: Receiver<PlaybackEvent>,
    cancel: Arc<AtomicBool>,
}
impl Playing {
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}
impl Drop for Playing {
    fn drop(&mut self) {
        self.stop();
    }
}

fn sleep_until(deadline: Instant, cancel: &AtomicBool) {
    while !cancel.load(Ordering::Relaxed) {
        let now = Instant::now();
        if now >= deadline {
            break;
        }
        std::thread::sleep((deadline - now).min(Duration::from_millis(10)));
    }
}

pub fn play(engine: Engine, media: Media, edit: Edit, start: f64) -> Playing {
    let (tx, rx) = mpsc::sync_channel(3);
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let audio_engine = engine.clone();
    let audio_media = media.clone();
    let audio_edit = edit.clone();
    let audio_stop = stop.clone();
    std::thread::spawn(move || {
        // The audio engine is independent of the UI and video pipe. Its queue is bounded to avoid runaway memory.
        if audio_media.audio || !audio_edit.music.is_empty() {
            let _ = play_audio(audio_engine, audio_media, audio_edit, start, audio_stop);
        }
    });
    std::thread::spawn(move || {
        let duration = edit.duration();
        let fps = 24.0;
        if media.video {
            let (mut child, w, h) = match engine.preview_video(&media, &edit, start, fps) {
                Ok(v) => v,
                Err(e) => {
                    let _ = tx.send(PlaybackEvent::Error(e.to_string()));
                    stop.store(true, Ordering::Relaxed);
                    return;
                }
            };
            let Some(mut pipe) = child.stdout.take() else {
                let _ = tx.send(PlaybackEvent::Error(
                    "Video preview pipe unavailable".into(),
                ));
                stop.store(true, Ordering::Relaxed);
                return;
            };
            let frame_len = w as usize * h as usize * 4;
            let mut index = 0usize;
            let mut base = None;
            while !stop.load(Ordering::Relaxed) {
                let mut pixels = vec![0u8; frame_len];
                if pipe.read_exact(&mut pixels).is_err() {
                    break;
                }
                let clock = *base.get_or_insert_with(Instant::now);
                let time = start + index as f64 / fps;
                if time > duration + 0.02 {
                    break;
                }
                sleep_until(clock + Duration::from_secs_f64(index as f64 / fps), &stop);
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                match tx.try_send(PlaybackEvent::Frame(
                    Frame {
                        width: w,
                        height: h,
                        pixels,
                    },
                    time,
                )) {
                    Ok(()) | Err(TrySendError::Full(_)) => {}
                    Err(TrySendError::Disconnected(_)) => break,
                }
                index += 1;
            }
            let _ = child.kill();
            let _ = child.wait();
            if index == 0 && !stop.load(Ordering::Relaxed) {
                let _ = tx.send(PlaybackEvent::Error(
                    "Could not decode the video preview".into(),
                ));
            }
        } else {
            let base = Instant::now();
            while !stop.load(Ordering::Relaxed) {
                let time = start + base.elapsed().as_secs_f64();
                if time >= duration {
                    break;
                }
                if matches!(
                    tx.try_send(PlaybackEvent::Tick(time)),
                    Err(TrySendError::Disconnected(_))
                ) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(33));
            }
        }
        if !stop.load(Ordering::Relaxed) {
            let _ = tx.send(PlaybackEvent::End);
        }
        stop.store(true, Ordering::Relaxed);
    });
    Playing { rx, cancel }
}
fn play_audio(
    engine: Engine,
    media: Media,
    edit: Edit,
    cursor: f64,
    cancel: Arc<AtomicBool>,
) -> anyhow::Result<()> {
    use rodio::{OutputStream, Sink, buffer::SamplesBuffer};
    let (_stream, handle) = OutputStream::try_default()?;
    let sink = Sink::try_new(&handle)?;
    let mut child = engine.preview_audio(&media, &edit, cursor)?;
    let Some(mut pipe) = child.stdout.take() else {
        return Ok(());
    };
    let mut bytes = vec![0u8; 48_000 * 2 * 4 / 5];
    while !cancel.load(Ordering::Relaxed) {
        while sink.len() > 3 && !cancel.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(15));
        }
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let mut n = 0;
        while n < bytes.len() {
            match pipe.read(&mut bytes[n..]) {
                Ok(0) => break,
                Ok(count) => n += count,
                Err(_) => break,
            }
        }
        if n < 8 {
            break;
        }
        let samples = bytes[..n - n % 8]
            .chunks_exact(4)
            .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
            .collect::<Vec<_>>();
        sink.append(SamplesBuffer::new(2, 48_000, samples));
        if n < bytes.len() {
            break;
        }
    }
    while !sink.empty() && !cancel.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(15));
    }
    sink.stop();
    let _ = child.kill();
    let _ = child.wait();
    Ok(())
}
