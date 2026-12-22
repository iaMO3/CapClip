use crate::model::{Edit, Media};
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::Sender,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
pub struct Engine {
    ffmpeg: PathBuf,
    ffprobe: PathBuf,
}
#[derive(Clone)]
pub struct Frame {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}
#[derive(Debug)]
pub enum ExportEvent {
    Progress(f32),
    Done(PathBuf),
    Failed(String),
}
impl Frame {
    pub fn from_image(img: image::DynamicImage) -> Self {
        let rgba = img.to_rgba8();
        Self {
            width: rgba.width(),
            height: rgba.height(),
            pixels: rgba.into_raw(),
        }
    }
    pub fn black(w: u32, h: u32) -> Self {
        let mut pixels = vec![0; w as usize * h as usize * 4];
        for px in pixels.chunks_exact_mut(4) {
            px[3] = 255;
        }
        Self {
            width: w,
            height: h,
            pixels,
        }
    }
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64().or_else(|| v.as_str()?.parse().ok())
}
fn ratio(s: &str) -> Option<f64> {
    let (a, b) = s.split_once('/')?;
    let n: f64 = a.parse().ok()?;
    let d: f64 = b.parse().ok()?;
    (d > 0.0).then_some(n / d)
}
fn nonce() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn command(exe: &Path) -> Command {
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x08000000);
    }
    c
}
impl Engine {
    pub fn discover() -> Self {
        let base = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let bin = base.join("engines").join("ffmpeg").join("bin");
        let find = |name: &str| {
            let bundled = bin.join(format!("{name}.exe"));
            if bundled.is_file() {
                bundled
            } else {
                PathBuf::from(format!("{name}.exe"))
            }
        };
        Self {
            ffmpeg: find("ffmpeg"),
            ffprobe: find("ffprobe"),
        }
    }
    pub fn probe(&self, path: &Path) -> Result<Media> {
        let out = command(&self.ffprobe)
            .args([
                "-v",
                "error",
                "-show_format",
                "-show_streams",
                "-of",
                "json",
            ])
            .arg(path)
            .output()
            .context("FFprobe could not start. Reinstall CapClip to restore the media engine.")?;
        if !out.status.success() {
            bail!(
                "Could not open media: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        let json: Value = serde_json::from_slice(&out.stdout)?;
        let streams = json["streams"].as_array().context("No media streams")?;
        let video = streams
            .iter()
            .find(|s| s["codec_type"] == "video" && s["disposition"]["attached_pic"] != 1);
        let audio = streams.iter().any(|s| s["codec_type"] == "audio");
        let duration = number(&json["format"]["duration"])
            .or_else(|| {
                streams
                    .iter()
                    .filter_map(|s| number(&s["duration"]))
                    .reduce(f64::max)
            })
            .filter(|d| d.is_finite() && *d > 0.0)
            .context("Media has no readable duration")?;
        if video.is_none() && !audio {
            bail!("No supported video or audio stream found.");
        }
        Ok(Media {
            path: path.to_path_buf(),
            duration,
            width: video
                .and_then(|v| v["width"].as_u64())
                .unwrap_or(640)
                .clamp(2, 8192) as u32,
            height: video
                .and_then(|v| v["height"].as_u64())
                .unwrap_or(360)
                .clamp(2, 8192) as u32,
            fps: video
                .and_then(|v| v["avg_frame_rate"].as_str().and_then(ratio))
                .unwrap_or(30.0)
                .clamp(1., 60.),
            video: video.is_some(),
            audio,
        })
    }
    pub fn frame(&self, media: &Media, time: f64, max_width: u32) -> Result<Frame> {
        if !media.video {
            return Ok(Frame::black(640, 360));
        }
        let at = time.clamp(0.0, (media.duration - 1.0 / media.fps).max(0.));
        let scale = format!("scale=min({max_width}\\,iw):-2");
        let output = command(&self.ffmpeg)
            .args(["-nostdin", "-v", "error", "-ss", &format!("{at:.4}"), "-i"])
            .arg(&media.path)
            .args([
                "-map",
                "0:v:0",
                "-frames:v",
                "1",
                "-vf",
                &scale,
                "-f",
                "image2pipe",
                "-vcodec",
                "mjpeg",
                "pipe:1",
            ])
            .output()?;
        if !output.status.success() || output.stdout.is_empty() {
            bail!("Could not read frame");
        }
        Ok(Frame::from_image(image::load_from_memory(&output.stdout)?))
    }
    pub fn annotation_frame(&self, media: &Media, time: f64) -> Result<Frame> {
        if !media.video {
            return Ok(Frame::black(640, 360));
        }
        let at = time.clamp(0., (media.duration - 1.0 / media.fps).max(0.));
        let output = command(&self.ffmpeg)
            .args(["-nostdin", "-v", "error", "-ss", &format!("{at:.5}"), "-i"])
            .arg(&media.path)
            .args([
                "-map",
                "0:v:0",
                "-frames:v",
                "1",
                "-f",
                "image2pipe",
                "-vcodec",
                "png",
                "pipe:1",
            ])
            .output()?;
        if !output.status.success() || output.stdout.is_empty() {
            bail!("Could not read the full-resolution frame")
        }
        Ok(Frame::from_image(image::load_from_memory(&output.stdout)?))
    }
    pub fn previews(&self, media: &Media) -> Vec<Frame> {
        if !media.video {
            return vec![];
        }
        (0..16)
            .filter_map(|i| {
                self.frame(media, (i as f64 + 0.35) * media.duration / 16., 152)
                    .ok()
            })
            .collect()
    }
    pub fn waveform(&self, media: &Media) -> Result<Vec<f32>> {
        if !media.audio {
            return Ok(vec![]);
        }
        let mut child = command(&self.ffmpeg)
            .args(["-nostdin", "-v", "error", "-i"])
            .arg(&media.path)
            .args([
                "-map", "0:a:0", "-ac", "1", "-ar", "2000", "-f", "s16le", "pipe:1",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let mut stdout = BufReader::new(child.stdout.take().context("audio pipe")?);
        let mut bins = vec![0f32; 900];
        let total = (media.duration * 2000.0).max(1.0);
        let mut index = 0usize;
        let mut bytes = [0u8; 8192];
        loop {
            let n = stdout.read(&mut bytes)?;
            if n == 0 {
                break;
            }
            for chunk in bytes[..n].chunks_exact(2) {
                let sample = i16::from_le_bytes([chunk[0], chunk[1]]) as f32 / 32768.0;
                let bin = ((index as f64 / total) * bins.len() as f64) as usize;
                if bin >= bins.len() {
                    break;
                }
                bins[bin] = bins[bin].max(sample.abs());
                index += 1;
            }
        }
        let _status = child.wait()?;
        let peak = bins.iter().copied().fold(0., f32::max).max(0.02);
        for v in &mut bins {
            *v = (*v / peak).sqrt();
        }
        Ok(bins)
    }
    pub fn detect_silence(&self, media: &Media) -> Result<Vec<(f64, f64)>> {
        if !media.audio {
            return Ok(vec![]);
        }
        let out = command(&self.ffmpeg)
            .args(["-nostdin", "-hide_banner", "-i"])
            .arg(&media.path)
            .args([
                "-vn",
                "-af",
                "silencedetect=noise=-40dB:d=0.4",
                "-f",
                "null",
                "-",
            ])
            .output()?;
        let mut intervals = vec![];
        let mut start = None;
        for line in String::from_utf8_lossy(&out.stderr).lines() {
            if let Some(part) = line.split("silence_start:").nth(1) {
                start = part
                    .split_whitespace()
                    .next()
                    .and_then(|v| v.parse::<f64>().ok());
            }
            if let Some(part) = line.split("silence_end:").nth(1) {
                if let (Some(a), Some(b)) = (
                    start.take(),
                    part.split_whitespace()
                        .next()
                        .and_then(|v| v.parse::<f64>().ok()),
                ) {
                    intervals.push((a, b));
                }
            }
        }
        if let Some(a) = start {
            intervals.push((a, media.duration));
        }
        Ok(intervals)
    }
    pub fn preview_video(
        &self,
        media: &Media,
        edit: &Edit,
        cursor: f64,
        fps: f64,
    ) -> Result<(Child, u32, u32)> {
        let (w, h) = preview_size(media);
        let mut tail = edit.clone();
        tail.pieces = edit.tail(cursor);
        if tail.pieces.is_empty() {
            bail!("Nothing to play")
        };
        tail.fade_in = edit.fade_in && cursor < 0.05;
        let graph = graph_for(media, &tail, true, false, w, h, fps);
        let mut cmd = self.base(media, &tail, false);
        cmd.args([
            "-filter_complex_threads",
            "2",
            "-filter_complex",
            &graph,
            "-map",
            "[vout]",
            "-an",
            "-pix_fmt",
            "rgba",
            "-f",
            "rawvideo",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        Ok((cmd.spawn()?, w, h))
    }
    pub fn preview_audio(&self, media: &Media, edit: &Edit, cursor: f64) -> Result<Child> {
        let graph = graph_for(media, edit, false, true, 2, 2, 30.);
        let mut cmd = self.base(media, edit, true);
        cmd.args([
            "-filter_complex_threads",
            "2",
            "-filter_complex",
            &graph,
            "-map",
            "[aout]",
            "-ss",
            &format!("{cursor:.4}"),
            "-ac",
            "2",
            "-ar",
            "48000",
            "-f",
            "f32le",
            "pipe:1",
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
        Ok(cmd.spawn()?)
    }
    fn base(&self, media: &Media, edit: &Edit, audio: bool) -> Command {
        let mut cmd = command(&self.ffmpeg);
        cmd.args(["-nostdin", "-hide_banner", "-v", "error", "-i"])
            .arg(&media.path);
        if audio {
            for music in &edit.music {
                cmd.arg("-i").arg(&music.path);
            }
        }
        cmd
    }
    pub fn export(&self, media: Media, edit: Edit, send: Sender<ExportEvent>) {
        let this = self.clone();
        std::thread::spawn(move || {
            let result = this.export_inner(&media, &edit, &send);
            let _ = send.send(match result {
                Ok(path) => ExportEvent::Done(path),
                Err(e) => ExportEvent::Failed(e.to_string()),
            });
        });
    }
    fn export_inner(
        &self,
        media: &Media,
        edit: &Edit,
        send: &Sender<ExportEvent>,
    ) -> Result<PathBuf> {
        if edit.pieces.is_empty() || edit.duration() < 0.03 {
            bail!("No clip to export");
        }
        let fast = edit.fast && edit.fast_eligible();
        if fast {
            let p = edit
                .pieces
                .iter()
                .find(|p| !p.removed)
                .context("No active piece")?;
            let ext = media
                .path
                .extension()
                .and_then(|v| v.to_str())
                .unwrap_or(if media.video { "mp4" } else { "m4a" });
            let target = unique_output(&media.path, "clip", ext);
            let temp = temporary_for(&target);
            let mut cmd = command(&self.ffmpeg);
            cmd.args([
                "-nostdin",
                "-hide_banner",
                "-v",
                "error",
                "-ss",
                &sec(p.start),
                "-i",
            ])
            .arg(&media.path)
            .args([
                "-t",
                &sec(p.end - p.start),
                "-map",
                "0:v?",
                "-map",
                "0:a?",
                "-c",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "-progress",
                "pipe:1",
                "-nostats",
                "-y",
            ])
            .arg(&temp);
            if run_progress(cmd, edit.duration(), send).is_ok() {
                fs::rename(&temp, &target)?;
                return Ok(target);
            }
            let _ = fs::remove_file(&temp);
        }
        let target = unique_output(&media.path, "clip", if media.video { "mp4" } else { "m4a" });
        let temp = temporary_for(&target);
        let graph = graph_for(
            media,
            edit,
            media.video,
            true,
            even(media.width),
            even(media.height),
            media.fps,
        );
        let mut cmd = self.base(media, edit, true);
        cmd.args(["-filter_complex_threads", "4", "-filter_complex", &graph]);
        if media.video {
            cmd.args([
                "-map", "[vout]", "-c:v", "libx264", "-preset", "fast", "-crf", "20", "-pix_fmt",
                "yuv420p",
            ]);
        }
        cmd.args([
            "-map",
            "[aout]",
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
            "-progress",
            "pipe:1",
            "-nostats",
            "-y",
        ])
        .arg(&temp);
        if let Err(e) = run_progress(cmd, edit.duration(), send) {
            let _ = fs::remove_file(&temp);
            return Err(e);
        }
        fs::rename(&temp, &target)?;
        Ok(target)
    }
}
fn run_progress(mut cmd: Command, total: f64, send: &Sender<ExportEvent>) -> Result<()> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .context("Could not start FFmpeg")?;
    let err = child.stderr.take().context("FFmpeg stderr missing")?;
    let error_reader = std::thread::spawn(move || {
        let mut error = String::new();
        let _ = BufReader::new(err).read_to_string(&mut error);
        error
    });
    for line in BufReader::new(child.stdout.take().context("FFmpeg stdout missing")?)
        .lines()
        .map_while(|line| line.ok())
    {
        if let Some(n) = line
            .strip_prefix("out_time_us=")
            .and_then(|s| s.parse::<f64>().ok())
        {
            let progress = (n / 1_000_000.0 / total).clamp(0.0, 1.0) as f32;
            let _ = send.send(ExportEvent::Progress(progress));
        }
    }
    let exit = child.wait()?;
    let error = error_reader.join().unwrap_or_default();
    if !exit.success() {
        bail!("FFmpeg export failed: {}", error.trim());
    }
    Ok(())
}
pub fn unique_output(source: &Path, suffix: &str, ext: &str) -> PathBuf {
    let dir = source.parent().unwrap_or_else(|| Path::new("."));
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let mut path = dir.join(format!("{stem}_{suffix}.{ext}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{stem}_{suffix} ({n}).{ext}"));
        n += 1;
    }
    path
}
fn temporary_for(target: &Path) -> PathBuf {
    let ext = target.extension().and_then(|v| v.to_str()).unwrap_or("mp4");
    target.parent().unwrap_or(Path::new(".")).join(format!(
        ".capclip-{}-{}.{}",
        std::process::id(),
        nonce(),
        ext
    ))
}
fn even(n: u32) -> u32 {
    (n / 2 * 2).max(2)
}
fn preview_size(media: &Media) -> (u32, u32) {
    let ratio = (768.0 / media.width as f64)
        .min(432.0 / media.height as f64)
        .min(1.0);
    (
        even((media.width as f64 * ratio) as u32),
        even((media.height as f64 * ratio) as u32),
    )
}
fn sec(n: f64) -> String {
    format!("{:.6}", n.max(0.))
}
fn tempo(speed: f64) -> String {
    let mut remaining = speed;
    let mut args = vec![];
    while remaining < 0.5 {
        args.push("atempo=0.5".into());
        remaining /= 0.5;
    }
    while remaining > 2.0 {
        args.push("atempo=2".into());
        remaining /= 2.0;
    }
    args.push(format!("atempo={remaining:.6}"));
    args.join(",")
}
fn graph_for(
    media: &Media,
    edit: &Edit,
    video: bool,
    audio: bool,
    width: u32,
    height: u32,
    fps: f64,
) -> String {
    let mut graph = vec![];
    let total = edit.duration();
    let f = sec(fps);
    for (i, p) in edit.pieces.iter().filter(|p| !p.removed).enumerate() {
        let len = sec(p.duration());
        if video {
            if p.gap {
                graph.push(format!(
                    "color=c=black:s={width}x{height}:r={f}:d={len},format=yuv420p,setsar=1[v{i}]"
                ));
            } else {
                graph.push(format!("[0:v:0]trim=start={}:end={},setpts=(PTS-STARTPTS)/{},scale={width}:{height}:force_original_aspect_ratio=decrease,pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1,fps={f},format=yuv420p[v{i}]",sec(p.start),sec(p.end),sec(p.speed)));
            }
        }
        if audio {
            if p.gap || !media.audio || p.muted {
                graph.push(format!(
                    "anullsrc=r=48000:cl=stereo,atrim=duration={len},asetpts=PTS-STARTPTS[a{i}]"
                ));
            } else {
                graph.push(format!("[0:a:0]atrim=start={}:end={},asetpts=PTS-STARTPTS,aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,{},volume={:.4},apad,atrim=duration={len}[a{i}]",sec(p.start),sec(p.end),tempo(p.speed),p.volume));
            }
        }
    }
    let n = edit.pieces.iter().filter(|p| !p.removed).count();
    let fade = total.min(1.0);
    let out = sec((total - fade).max(0.0));
    if video {
        let labels = (0..n).map(|i| format!("[v{i}]")).collect::<String>();
        graph.push(format!("{labels}concat=n={n}:v=1:a=0[vjoined]"));
        let mut fx = vec![];
        if edit.fade_in {
            fx.push(format!("fade=t=in:st=0:d={}", sec(fade)));
        }
        if edit.fade_out {
            fx.push(format!("fade=t=out:st={out}:d={}", sec(fade)));
        }
        if fx.is_empty() {
            fx.push("null".into());
        }
        graph.push(format!("[vjoined]{}[vout]", fx.join(",")));
    }
    if audio {
        let labels = (0..n).map(|i| format!("[a{i}]")).collect::<String>();
        graph.push(format!("{labels}concat=n={n}:v=0:a=1[ajoined]"));
        let mut mix = vec!["[ajoined]".to_string()];
        if let Some(first) = edit.music.first() {
            let playlist_length = edit.music.iter().map(|song| song.length).sum::<f64>();
            if first.offset < total && playlist_length > 0.0 {
                let mut labels = Vec::new();
                for (i, song) in edit.music.iter().enumerate().filter(|(_, s)| s.length > 0.) {
                    graph.push(format!("[{}:a:0]atrim=duration={},asetpts=PTS-STARTPTS,aresample=48000,aformat=sample_fmts=fltp:channel_layouts=stereo,volume={:.4}[m{i}]",i+1,sec(song.length),song.volume));
                    labels.push(format!("[m{i}]"));
                }
                graph.push(format!(
                    "{}concat=n={}:v=0:a=1[music]",
                    labels.join(""),
                    labels.len()
                ));
                let delay = (first.offset.max(0.) * 1000.).round() as u64;
                let mut effects = vec![];
                if edit.loop_music && playlist_length < total - first.offset {
                    let samples = (playlist_length * 48000.)
                        .round()
                        .clamp(1., i32::MAX as f64) as i64;
                    effects.push(format!("aloop=loop=-1:size={samples}"));
                }
                effects.push(format!("adelay={delay}:all=1"));
                effects.push("apad".into());
                effects.push(format!("atrim=duration={}", sec(total)));
                graph.push(format!("[music]{}[musicout]", effects.join(",")));
                mix.push("[musicout]".into());
            }
        }
        let first = if mix.len() > 1 {
            graph.push(format!(
                "{}amix=inputs={}:duration=first:normalize=0[amixed]",
                mix.join(""),
                mix.len()
            ));
            "[amixed]"
        } else {
            "[ajoined]"
        };
        let mut fx = vec![];
        if edit.fade_in {
            fx.push(format!("afade=t=in:st=0:d={}", sec(fade)));
        }
        if edit.fade_out {
            fx.push(format!("afade=t=out:st={out}:d={}", sec(fade)));
        }
        fx.push(format!("atrim=duration={}", sec(total)));
        graph.push(format!("{first}{}[aout]", fx.join(",")));
    }
    graph.join(";")
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::marks::{Annotation, save_pdf};
    use crate::model::{Music, Project};
    #[test]
    fn media_pipeline_smoke() -> Result<()> {
        let Some(sample) = std::env::var_os("CAPCLIP_TEST_MEDIA") else {
            return Ok(());
        };
        let engine_dir = PathBuf::from(
            std::env::var_os("CAPCLIP_TEST_ENGINE").context("Set CAPCLIP_TEST_ENGINE")?,
        );
        let engine = Engine {
            ffmpeg: engine_dir.join("ffmpeg.exe"),
            ffprobe: engine_dir.join("ffprobe.exe"),
        };
        let work = std::env::temp_dir().join(format!("capclip-test-{}", nonce()));
        fs::create_dir_all(&work)?;
        let source = work.join("sample.mp4");
        fs::copy(sample, &source)?;
        let media = engine.probe(&source)?;
        assert!(media.video && media.duration > 3.0);
        let frame = engine.frame(&media, 0.5, 480)?;
        assert!(
            frame.width > 0
                && frame.pixels.len() == frame.width as usize * frame.height as usize * 4
        );
        if media.audio {
            assert!(!engine.waveform(&media)?.is_empty());
        }
        let mut p = Project::new(media.clone());
        p.edit.trim(0.0, 2.5);
        let (tx, _rx) = std::sync::mpsc::channel();
        let fast = engine.export_inner(&media, &p.edit, &tx)?;
        assert!(engine.probe(&fast)?.duration > 1.0);
        p.edit.fast = false;
        p.edit.cursor = 1.0;
        assert!(p.split());
        p.edit.pieces[1].speed = 1.5;
        p.edit.pieces[0].volume = 0.5;
        p.edit.fade_out = true;
        p.edit.loop_music = true;
        if media.audio {
            p.edit.music.push(Music {
                path: source.clone(),
                offset: 0.2,
                length: 1.1,
                volume: 0.2,
            });
        }
        let precise = engine.export_inner(&media, &p.edit, &tx)?;
        let output = engine.probe(&precise)?;
        assert!((output.duration - p.edit.duration()).abs() < 0.35);
        let (mut preview, w, h) = engine.preview_video(&media, &p.edit, 0.2, 24.)?;
        let mut bytes = vec![0u8; w as usize * h as usize * 4];
        preview.stdout.take().unwrap().read_exact(&mut bytes)?;
        let _ = preview.kill();
        let _ = preview.wait();
        assert!(bytes.chunks_exact(4).all(|v| v[3] == 255));
        let mut annotation = Annotation::new(frame);
        annotation.note = "CapClip · Français · العربية · Español".into();
        annotation.source_time = 0.5;
        annotation.tool = crate::marks::DrawTool::Arrow;
        annotation.begin([0.2, 0.2]);
        annotation.drag([0.6, 0.5]);
        annotation.tool = crate::marks::DrawTool::Text;
        annotation.text = "Éditer · العربية".into();
        annotation.begin([0.25, 0.6]);
        let mark = annotation.save(&source)?;
        let pdf = save_pdf(&[mark.clone()], &source)?;
        let loaded = crate::marks::load_marks(&source);
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].note, mark.note);
        assert_eq!(loaded[0].source_time, 0.5);
        let pngs = crate::marks::save_pngs(&loaded, &source)?;
        assert!(pngs.join("frame_001.png").is_file());
        assert!(fs::read(pdf)?.starts_with(b"%PDF"));
        fs::remove_dir_all(work)?;
        Ok(())
    }
    #[test]
    fn audio_only_and_silence_smoke() -> Result<()> {
        let Some(dir) = std::env::var_os("CAPCLIP_TEST_ENGINE") else {
            return Ok(());
        };
        let engine_dir = PathBuf::from(dir);
        let engine = Engine {
            ffmpeg: engine_dir.join("ffmpeg.exe"),
            ffprobe: engine_dir.join("ffprobe.exe"),
        };
        let work = std::env::temp_dir().join(format!("capclip-audio-test-{}", nonce()));
        fs::create_dir_all(&work)?;
        let source = work.join("sample.wav");
        let result = command(&engine.ffmpeg)
            .args([
                "-nostdin",
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440:duration=1",
                "-f",
                "lavfi",
                "-i",
                "anullsrc=r=44100:cl=mono:d=1",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=660:duration=1",
                "-filter_complex",
                "[0:a][1:a][2:a]concat=n=3:v=0:a=1[a]",
                "-map",
                "[a]",
                "-y",
            ])
            .arg(&source)
            .status()?;
        assert!(result.success());
        let media = engine.probe(&source)?;
        assert!(media.audio && !media.video);
        let silent = engine.detect_silence(&media)?;
        assert_eq!(silent.len(), 1);
        let mut project = Project::new(media.clone());
        assert!(project.silence(&silent));
        assert!((project.edit.duration() - 2.0).abs() < 0.05);
        project.edit.fast = false;
        let (tx, _rx) = std::sync::mpsc::channel();
        let clip = engine.export_inner(&media, &project.edit, &tx)?;
        let output = engine.probe(&clip)?;
        assert!(output.audio && !output.video);
        assert!((output.duration - 2.0).abs() < 0.1);
        fs::remove_dir_all(work)?;
        Ok(())
    }
}
