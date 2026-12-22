use crate::{
    locale::{Lang, t},
    marks::{Annotation, DrawTool, Mark},
    media::{Engine, ExportEvent, Frame},
    model::{Edit, Media, Music, Project},
    preview::{FrameRequest, FrameResponse, PlaybackEvent, Playing},
};
use eframe::egui::{self, *};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::Duration,
};

const BLUE: Color32 = Color32::from_rgb(91, 156, 224);
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Theme {
    Light,
    #[default]
    Auto,
    Dark,
}
#[derive(Default, Serialize, Deserialize)]
struct Settings {
    theme: Theme,
    lang: Lang,
}
fn settings_path() -> PathBuf {
    std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("CapClip")
        .join("native-settings.json")
}
fn system_dark() -> bool {
    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        RegKey::predef(HKEY_CURRENT_USER)
            .open_subkey("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize")
            .and_then(|k| k.get_value::<u32, _>("AppsUseLightTheme"))
            .map_or(true, |v| v == 0)
    }
    #[cfg(not(windows))]
    {
        true
    }
}
fn texture(ctx: &Context, name: &str, frame: &Frame) -> TextureHandle {
    ctx.load_texture(
        name,
        ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.pixels,
        ),
        TextureOptions::LINEAR,
    )
}
fn time_str(s: f64) -> String {
    format!("{}:{:04.1}", (s.max(0.) / 60.) as u64, s.max(0.) % 60.)
}
enum Load {
    Open(Result<Media, String>),
    Wave(Vec<f32>),
    Thumbnails(Vec<Frame>),
    Silence(Result<Vec<(f64, f64)>, String>),
    Music(Vec<Result<Media, String>>),
    MarkFrame(Result<Frame, String>, f64),
}
#[derive(Clone, Copy, Default)]
enum KeyboardFocus {
    Start,
    End,
    #[default]
    Playhead,
}
#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Lane {
    #[default]
    Video,
    Audio,
    Music,
}
#[derive(Clone, Copy)]
enum RangeHandle {
    Start,
    End,
    Move,
}
enum Action {
    Play,
    Seek(f64),
    Trim(f64, f64),
    RangeDrag(f64, f64, bool, bool),
    TrimPiece(usize, bool, f64),
    Cut,
    Delete(bool),
    Undo,
    Redo,
    Save,
    Reset,
    Skip,
    Mark,
    Marked,
    Silence,
    Music,
    Zoom,
    Select(usize, bool, Lane),
    SelectRange(Vec<usize>, Lane),
    SelectMusic,
    MoveMusic(f64),
}

pub struct CapClip {
    settings: Settings,
    dark: bool,
    engine: Engine,
    project: Option<Project>,
    queue: std::collections::VecDeque<PathBuf>,
    batch_total: usize,
    batch_done: usize,
    batch_saved: usize,
    batch_skipped: usize,
    batch_summary: bool,
    icon: TextureHandle,
    video: Option<TextureHandle>,
    current_frame: Option<Frame>,
    thumbnails: Vec<TextureHandle>,
    wave: Vec<f32>,
    worker: Sender<FrameRequest>,
    frames: Receiver<FrameResponse>,
    frame_id: u64,
    pending: bool,
    player: Option<Playing>,
    load_tx: Sender<(u64, Load)>,
    load_rx: Receiver<(u64, Load)>,
    generation: u64,
    loading: bool,
    export: Option<Receiver<ExportEvent>>,
    progress: f32,
    status: String,
    error: bool,
    annotation: Option<Annotation>,
    marks: Vec<Mark>,
    show_marks: bool,
    marking: bool,
    show_music: bool,
    snap: bool,
    zoom: f32,
    selection_anchor: Option<(f64, f64, RangeHandle, f64)>,
    range_original: Option<Edit>,
    keyboard_focus: KeyboardFocus,
    edge_drag: Option<(usize, bool, f64)>,
    lane: Lane,
    drag_range: Option<(f64, Lane)>,
    music_drag: Option<(f64, f64)>,
    music_pending: bool,
    silence_pending: bool,
}
impl CapClip {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let ctx = &cc.egui_ctx;
        let settings: Settings = std::fs::read(settings_path())
            .ok()
            .and_then(|v| serde_json::from_slice(&v).ok())
            .unwrap_or_default();
        let dark = match settings.theme {
            Theme::Light => false,
            Theme::Dark => true,
            Theme::Auto => system_dark(),
        };
        let mut fonts = FontDefinitions::default();
        for name in ["tahoma.ttf", "segoeui.ttf"] {
            if let Some(root) = std::env::var_os("WINDIR") {
                if let Ok(data) = std::fs::read(PathBuf::from(root).join("Fonts").join(name)) {
                    fonts
                        .font_data
                        .insert(name.into(), std::sync::Arc::new(FontData::from_owned(data)));
                    for family in [FontFamily::Proportional, FontFamily::Monospace] {
                        fonts.families.entry(family).or_default().push(name.into());
                    }
                }
            }
        }
        ctx.set_fonts(fonts);
        let icon = Frame::from_image(
            image::load_from_memory(include_bytes!("../assets/capclip.png")).unwrap(),
        );
        let engine = Engine::discover();
        let (worker, frames) = crate::preview::frame_worker(engine.clone());
        let (load_tx, load_rx) = mpsc::channel();
        let mut s = Self {
            settings,
            dark,
            engine,
            project: None,
            queue: std::collections::VecDeque::new(),
            batch_total: 1,
            batch_done: 0,
            batch_saved: 0,
            batch_skipped: 0,
            batch_summary: false,
            icon: texture(ctx, "app icon", &icon),
            video: None,
            current_frame: None,
            thumbnails: vec![],
            wave: vec![],
            worker,
            frames,
            frame_id: 0,
            pending: false,
            player: None,
            load_tx,
            load_rx,
            generation: 0,
            loading: false,
            export: None,
            progress: 0.,
            status: String::new(),
            error: false,
            annotation: None,
            marks: vec![],
            show_marks: false,
            marking: false,
            show_music: false,
            snap: true,
            zoom: 1.,
            selection_anchor: None,
            range_original: None,
            keyboard_focus: KeyboardFocus::Start,
            edge_drag: None,
            lane: Lane::Video,
            drag_range: None,
            music_drag: None,
            music_pending: false,
            silence_pending: false,
        };
        s.style(ctx);
        let paths = std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .collect::<Vec<_>>();
        if !paths.is_empty() {
            s.begin_files(paths, ctx);
        }
        s
    }
    fn style(&self, ctx: &Context) {
        let mut style = if self.dark {
            Style {
                visuals: Visuals::dark(),
                ..Style::default()
            }
        } else {
            Style {
                visuals: Visuals::light(),
                ..Style::default()
            }
        };
        style.visuals.panel_fill = if self.dark {
            Color32::from_rgb(17, 22, 28)
        } else {
            Color32::from_rgb(239, 243, 248)
        };
        style.visuals.window_fill = if self.dark {
            Color32::from_rgb(24, 33, 45)
        } else {
            Color32::WHITE
        };
        style.visuals.widgets.inactive.bg_fill = if self.dark {
            Color32::from_rgb(33, 46, 64)
        } else {
            Color32::from_rgb(222, 233, 247)
        };
        style.visuals.widgets.inactive.weak_bg_fill = style.visuals.widgets.inactive.bg_fill;
        style.visuals.widgets.hovered.bg_fill = BLUE.gamma_multiply(0.55);
        style.visuals.widgets.hovered.weak_bg_fill = style.visuals.widgets.hovered.bg_fill;
        let foreground = if self.dark {
            Color32::from_rgb(223, 234, 247)
        } else {
            Color32::from_rgb(20, 41, 62)
        };
        style.visuals.override_text_color = Some(foreground);
        style.visuals.widgets.inactive.fg_stroke.color = foreground;
        style.visuals.widgets.inactive.corner_radius = CornerRadius::same(7);
        style.visuals.widgets.hovered.corner_radius = CornerRadius::same(7);
        style.visuals.widgets.active.corner_radius = CornerRadius::same(7);
        style.visuals.widgets.hovered.fg_stroke.color = foreground;
        style.visuals.selection.bg_fill = BLUE.gamma_multiply(0.6);
        style.spacing.item_spacing = vec2(8., 8.);
        style.spacing.button_padding = vec2(11., 7.);
        ctx.set_style(style);
    }
    fn label(&self, key: &str) -> &'static str {
        t(self.settings.lang, key)
    }
    fn persist(&self) {
        let p = settings_path();
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(bytes) = serde_json::to_vec_pretty(&self.settings) {
            let _ = std::fs::write(p, bytes);
        }
    }
    fn notify(&mut self, text: String, error: bool) {
        self.status = text;
        self.error = error;
    }
    fn stop(&mut self) {
        self.player.take();
    }
    fn seek_frame(&mut self) {
        if let Some(p) = &self.project {
            self.frame_id += 1;
            if let Some((time, gap)) = p.edit.source_at(p.edit.cursor) {
                self.pending = self
                    .worker
                    .send(FrameRequest {
                        id: self.frame_id,
                        media: p.media.clone(),
                        time,
                        gap,
                    })
                    .is_ok();
            }
        }
    }
    fn begin_files(&mut self, paths: Vec<PathBuf>, ctx: &Context) {
        self.queue = paths.into_iter().collect();
        self.batch_total = self.queue.len().max(1);
        self.batch_done = 0;
        self.batch_saved = 0;
        self.batch_skipped = 0;
        self.batch_summary = false;
        if let Some(path) = self.queue.pop_front() {
            self.open(path, ctx);
        }
    }
    fn next_file(&mut self, ctx: &Context) -> bool {
        if let Some(path) = self.queue.pop_front() {
            self.batch_done += 1;
            self.open(path, ctx);
            true
        } else {
            false
        }
    }
    fn finish_batch(&mut self, ctx: &Context) {
        self.stop();
        self.project = None;
        self.status.clear();
        self.batch_summary = true;
        self.video = None;
        self.loading = false;
        self.frame_id += 1;
        self.pending = false;
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(720., 495.)));
    }
    fn open(&mut self, path: PathBuf, ctx: &Context) {
        self.stop();
        self.generation += 1;
        self.loading = true;
        self.project = None;
        self.video = None;
        self.current_frame = None;
        self.thumbnails.clear();
        self.wave.clear();
        self.marks.clear();
        self.show_marks = false;
        self.marking = false;
        self.lane = Lane::Video;
        self.annotation = None;
        self.show_music = false;
        self.silence_pending = false;
        self.music_pending = false;
        self.status.clear();
        self.pending = false;
        self.frame_id += 1;
        let generation = self.generation;
        let tx = self.load_tx.clone();
        let engine = self.engine.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let result = engine.probe(&path).map_err(|e| e.to_string());
            let media = result.as_ref().ok().cloned();
            let _ = tx.send((generation, Load::Open(result)));
            repaint.request_repaint();
            if let Some(media) = media {
                let wave_engine = engine.clone();
                let wm = media.clone();
                let wt = tx.clone();
                let wr = repaint.clone();
                std::thread::spawn(move || {
                    if let Ok(wave) = wave_engine.waveform(&wm) {
                        let _ = wt.send((generation, Load::Wave(wave)));
                        wr.request_repaint();
                    }
                });
                let thumbnails = engine.previews(&media);
                let _ = tx.send((generation, Load::Thumbnails(thumbnails)));
                repaint.request_repaint();
            }
        });
    }
    fn set_frame(&mut self, ctx: &Context, frame: Frame) {
        let image = ColorImage::from_rgba_unmultiplied(
            [frame.width as usize, frame.height as usize],
            &frame.pixels,
        );
        if let Some(tex) = &mut self.video {
            tex.set(image, TextureOptions::LINEAR);
        } else {
            self.video = Some(ctx.load_texture("preview", image, TextureOptions::LINEAR));
        }
        self.current_frame = Some(frame);
    }
    fn poll(&mut self, ctx: &Context) {
        while let Ok((generation, event)) = self.load_rx.try_recv() {
            if generation != self.generation {
                continue;
            }
            match event {
                Load::Open(Ok(media)) => {
                    self.loading = false;
                    self.marks = crate::marks::load_marks(&media.path);
                    self.project = Some(Project::new(media));
                    self.seek_frame();
                    ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(1216., 856.)));
                }
                Load::Open(Err(e)) => {
                    self.loading = false;
                    self.notify(e, true);
                }
                Load::Wave(w) => self.wave = w,
                Load::Thumbnails(frames) => {
                    self.thumbnails = frames
                        .iter()
                        .enumerate()
                        .map(|(i, f)| texture(ctx, &format!("thumb{i}"), f))
                        .collect()
                }
                Load::Silence(result) => {
                    self.silence_pending = false;
                    match result {
                        Ok(intervals) => {
                            self.stop();
                            if let Some(p) = &mut self.project {
                                p.silence(&intervals);
                            }
                            self.seek_frame();
                        }
                        Err(e) => self.notify(e, true),
                    }
                }
                Load::MarkFrame(result, time) => {
                    self.marking = false;
                    match result {
                        Ok(frame) => {
                            let mut annotation = Annotation::new(frame);
                            annotation.source_time = time;
                            self.annotation = Some(annotation);
                        }
                        Err(e) => self.notify(e, true),
                    }
                }
                Load::Music(results) => {
                    self.music_pending = false;
                    let mut songs = vec![];
                    let mut error = None;
                    for result in results {
                        match result {
                            Ok(media) if media.audio => songs.push(Music {
                                path: media.path,
                                offset: 0.,
                                length: media.duration,
                                volume: 0.4,
                            }),
                            Ok(_) => error = Some("The selected file has no audio track.".into()),
                            Err(e) => error = Some(e),
                        }
                    }
                    if let Some(p) = &mut self.project {
                        if !songs.is_empty() {
                            p.remember();
                            let volume = p.edit.music.first().map_or(0.4, |s| s.volume);
                            for song in &mut songs {
                                song.volume = volume;
                            }
                            p.edit.music.extend(songs);
                            p.edit.align_music();
                            self.lane = Lane::Music;
                        }
                    }
                    if let Some(e) = error {
                        self.notify(e, true);
                    }
                }
            }
        }
        while let Ok(response) = self.frames.try_recv() {
            if response.id == self.frame_id {
                self.pending = false;
                if self.player.is_none() {
                    match response.result {
                        Ok(frame) => self.set_frame(ctx, frame),
                        Err(e) => self.notify(e, true),
                    }
                }
            }
        }
        let events: Vec<_> = self
            .player
            .as_ref()
            .map(|p| p.rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                PlaybackEvent::Frame(frame, time) => {
                    if let Some(p) = &mut self.project {
                        p.edit.cursor = time.min(p.edit.duration());
                    }
                    self.set_frame(ctx, frame);
                }
                PlaybackEvent::Tick(time) => {
                    if let Some(p) = &mut self.project {
                        p.edit.cursor = time.min(p.edit.duration());
                    }
                }
                PlaybackEvent::End => {
                    self.stop();
                    if let Some(p) = &mut self.project {
                        p.edit.cursor = p.edit.duration();
                    }
                    self.seek_frame();
                }
                PlaybackEvent::Error(e) => {
                    self.stop();
                    self.notify(e, true);
                }
            }
        }
        let events: Vec<_> = self
            .export
            .as_ref()
            .map(|rx| rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                ExportEvent::Progress(p) => self.progress = p,
                ExportEvent::Done(path) => {
                    self.export = None;
                    self.batch_saved += 1;
                    if !self.next_file(ctx) && self.batch_total > 1 {
                        self.finish_batch(ctx);
                    }
                    self.notify(
                        format!("{} · {}", self.label("saved"), path.display()),
                        false,
                    );
                }
                ExportEvent::Failed(e) => {
                    self.export = None;
                    self.notify(e, true);
                }
            }
        }
        if self.pending
            || self.player.is_some()
            || self.loading
            || self.export.is_some()
            || self.music_pending
            || self.silence_pending
            || self.marking
        {
            ctx.request_repaint_after(Duration::from_millis(30));
        }
    }
    fn pick(&mut self, ctx: &Context) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "Video & audio",
                &[
                    "mp4", "mov", "mkv", "avi", "webm", "m4v", "wmv", "mp3", "wav", "m4a", "flac",
                    "ogg", "aac", "opus", "ts",
                ],
            )
            .pick_files()
        {
            self.begin_files(paths, ctx);
        }
    }
    fn pick_music(&mut self) {
        if self.music_pending {
            return;
        }
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter(
                "Video & audio",
                &[
                    "mp3", "wav", "m4a", "flac", "ogg", "aac", "mp4", "mov", "mkv", "webm",
                ],
            )
            .pick_files()
        {
            let engine = self.engine.clone();
            let tx = self.load_tx.clone();
            let generation = self.generation;
            self.music_pending = true;
            std::thread::spawn(move || {
                let results = paths
                    .iter()
                    .map(|path| engine.probe(path).map_err(|e| e.to_string()))
                    .collect();
                let _ = tx.send((generation, Load::Music(results)));
            });
        }
    }
    fn action(&mut self, a: Action, ctx: &Context) {
        match a {
            Action::Skip => {
                if self.export.is_none() {
                    if !self.next_file(ctx) {
                        self.action(Action::Reset, ctx);
                    }
                }
                return;
            }
            Action::Reset => {
                self.stop();
                self.queue.clear();
                self.batch_total = 1;
                self.batch_done = 0;
                self.batch_saved = 0;
                self.batch_skipped = 0;
                self.batch_summary = false;
                self.generation += 1;
                self.frame_id += 1;
                self.project = None;
                self.video = None;
                self.status.clear();
                self.loading = false;
                self.pending = false;
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(vec2(720., 495.)));
                return;
            }
            Action::Play => {
                if self.player.is_some() {
                    self.stop();
                } else if let Some(p) = &mut self.project {
                    if p.edit.cursor >= p.edit.duration() - 0.025 {
                        p.edit.cursor = 0.;
                    }
                    self.player = Some(crate::preview::play(
                        self.engine.clone(),
                        p.media.clone(),
                        p.edit.clone(),
                        p.edit.cursor,
                    ));
                }
                return;
            }
            Action::Mark => {
                self.stop();
                if !self.marking {
                    if let Some(p) = &self.project {
                        if p.media.video {
                            let time = match self.keyboard_focus {
                                KeyboardFocus::Start => p.edit.range_start,
                                KeyboardFocus::End => p.edit.range_end,
                                KeyboardFocus::Playhead => p
                                    .edit
                                    .source_at(p.edit.cursor)
                                    .map_or(p.edit.range_start, |v| v.0),
                            };
                            let engine = self.engine.clone();
                            let media = p.media.clone();
                            let tx = self.load_tx.clone();
                            let generation = self.generation;
                            self.marking = true;
                            std::thread::spawn(move || {
                                let _ = tx.send((
                                    generation,
                                    Load::MarkFrame(
                                        engine
                                            .annotation_frame(&media, time)
                                            .map_err(|e| e.to_string()),
                                        time,
                                    ),
                                ));
                            });
                        }
                    }
                }
                return;
            }
            Action::Marked => {
                self.show_marks = !self.show_marks;
                self.show_music = false;
                return;
            }
            Action::Music => {
                self.stop();
                if self
                    .project
                    .as_ref()
                    .is_some_and(|p| !p.edit.music.is_empty())
                {
                    self.show_music = !self.show_music;
                } else {
                    self.pick_music();
                }
                return;
            }
            Action::Silence => {
                if !self.silence_pending {
                    if let Some(p) = &self.project {
                        self.silence_pending = true;
                        let media = p.media.clone();
                        let engine = self.engine.clone();
                        let tx = self.load_tx.clone();
                        let generation = self.generation;
                        std::thread::spawn(move || {
                            let _ = tx.send((
                                generation,
                                Load::Silence(
                                    engine.detect_silence(&media).map_err(|e| e.to_string()),
                                ),
                            ));
                        });
                    }
                }
                return;
            }
            Action::Save => {
                if self.export.is_none() {
                    if let Some(p) = &self.project {
                        let (tx, rx) = mpsc::channel();
                        self.progress = 0.;
                        self.status.clear();
                        self.engine.export(p.media.clone(), p.edit.clone(), tx);
                        self.export = Some(rx);
                    }
                }
                return;
            }
            Action::Zoom => {
                self.zoom = if self.zoom >= 4. { 1. } else { self.zoom * 2. };
                return;
            }
            _ => {}
        }
        self.stop();
        if let Some(p) = &mut self.project {
            match a {
                Action::Seek(time) => p.edit.cursor = time.clamp(0., p.edit.duration()),
                Action::Trim(start, end) => {
                    let start = start.clamp(0., p.media.duration);
                    let end = end.clamp(start, p.media.duration);
                    if end - start >= 0.02 {
                        p.remember();
                        p.edit.trim(start, end);
                        match self.keyboard_focus {
                            KeyboardFocus::Start => p.edit.cursor = 0.,
                            KeyboardFocus::End => p.edit.cursor = p.edit.duration(),
                            KeyboardFocus::Playhead => {}
                        }
                    }
                }
                Action::RangeDrag(start, end, move_all, finish) => {
                    let original = self
                        .range_original
                        .get_or_insert_with(|| p.edit.clone())
                        .clone();
                    let mut edit = original.clone();
                    if move_all {
                        let delta = start - original.range_start;
                        edit.range_start = start;
                        edit.range_end = end;
                        for piece in &mut edit.pieces {
                            piece.start += delta;
                            piece.end += delta;
                        }
                    } else {
                        edit.trim(start, end);
                    }
                    match self.keyboard_focus {
                        KeyboardFocus::Start => edit.cursor = 0.,
                        KeyboardFocus::End => edit.cursor = edit.duration(),
                        KeyboardFocus::Playhead => edit.clamp_cursor(),
                    }
                    p.edit = edit;
                    if finish {
                        if p.edit.pieces != original.pieces {
                            if p.past.len() >= 100 {
                                p.past.remove(0);
                            }
                            p.past.push(original);
                            p.future.clear();
                        }
                        self.range_original = None;
                    }
                }
                Action::TrimPiece(index, start_edge, delta) => {
                    let mut edit = p.edit.clone();
                    if edit.trim_piece(index, start_edge, delta, p.media.duration) {
                        p.remember();
                        p.edit = edit;
                    }
                }
                Action::Cut => {
                    p.split();
                }
                Action::Delete(close) => match self.lane {
                    Lane::Music => {
                        if !p.edit.music.is_empty() {
                            p.remember();
                            p.edit.music.clear();
                            self.lane = Lane::Video;
                        }
                    }
                    Lane::Audio => {
                        if let Some(first) =
                            p.edit.selection.first().and_then(|i| p.edit.pieces.get(*i))
                        {
                            let mute = !first.muted;
                            p.remember();
                            for &i in &p.edit.selection {
                                if let Some(piece) = p.edit.pieces.get_mut(i) {
                                    piece.muted = mute;
                                }
                            }
                        }
                    }
                    Lane::Video => {
                        p.delete(close);
                    }
                },
                Action::Undo => {
                    p.undo();
                }
                Action::Redo => {
                    p.redo();
                }
                Action::Select(i, multi, lane) => {
                    self.lane = lane;
                    if multi {
                        if let Some(at) = p.edit.selection.iter().position(|&v| v == i) {
                            p.edit.selection.remove(at);
                        } else {
                            p.edit.selection.push(i);
                        }
                    } else {
                        p.edit.selection = vec![i];
                    }
                }
                Action::SelectRange(indices, lane) => {
                    p.edit.selection = indices;
                    self.lane = lane;
                }
                Action::SelectMusic => {
                    self.lane = Lane::Music;
                }
                Action::MoveMusic(offset) => {
                    if !p.edit.music.is_empty() {
                        p.remember();
                        p.edit.music[0].offset = offset.clamp(0., p.edit.duration());
                        p.edit.align_music();
                        self.lane = Lane::Music;
                    }
                }
                _ => {}
            }
        }
        self.seek_frame();
    }
    fn header(&mut self, ui: &mut Ui, ctx: &Context) {
        let editing = self.project.is_some();
        let surface = if self.dark {
            Color32::from_rgb(27, 37, 47)
        } else {
            Color32::WHITE
        };
        let outline = if self.dark {
            Color32::from_rgb(53, 67, 81)
        } else {
            Color32::from_rgb(204, 215, 229)
        };
        let mut close = false;
        let mut open_file = false;
        let rtl = self.settings.lang == Lang::Ar;
        ui.with_layout(
            if rtl {
                Layout::right_to_left(Align::Min)
            } else {
                Layout::left_to_right(Align::Min)
            },
            |ui| {
                if let Some(project) = &self.project {
                    egui::Frame::new()
                        .fill(surface)
                        .stroke(Stroke::new(1.0_f32, outline))
                        .corner_radius(20)
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                icon_at(ui, 20., "cut", BLUE);
                                let response = ui.add(
                                    Label::new(
                                        RichText::new(if self.batch_total > 1 {
                                            format!(
                                                "{}  {}/{}",
                                                project.media.name(),
                                                self.batch_done + 1,
                                                self.batch_total
                                            )
                                        } else {
                                            project.media.name()
                                        })
                                        .size(13.)
                                        .strong(),
                                    )
                                    .truncate()
                                    .sense(Sense::click_and_drag()),
                                );
                                if response.drag_started() {
                                    ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                                }
                                if response.double_clicked() {
                                    open_file = true;
                                }
                                response.on_hover_text(project.media.path.display().to_string());
                            });
                        });
                } else {
                    let response = ui
                        .horizontal(|ui| {
                            ui.add(Image::new(&self.icon).fit_to_exact_size(vec2(50., 50.)));
                            ui.vertical(|ui| {
                                ui.heading(RichText::new("CapClip").size(28.).strong());
                                ui.label(RichText::new("by MO3").size(11.).color(BLUE));
                            });
                        })
                        .response
                        .interact(Sense::drag());
                    if response.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                    }
                }
                let before = self.settings.theme;
                let old_lang = self.settings.lang;
                ui.with_layout(
                    if rtl {
                        Layout::left_to_right(Align::Min)
                    } else {
                        Layout::right_to_left(Align::Min)
                    },
                    |ui| {
                        let controls = |ui: &mut Ui| {
                            ui.with_layout(
                                if rtl {
                                    Layout::right_to_left(Align::Center)
                                } else {
                                    Layout::left_to_right(Align::Center)
                                },
                                |ui| {
                                    let names = Lang::ALL.map(Lang::label);
                                    let shorts = Lang::ALL.map(Lang::short);
                                    segmented(
                                        ui,
                                        outline.gamma_multiply(0.7),
                                        &shorts,
                                        &names,
                                        Lang::ALL.iter().position(|&v| v == old_lang).unwrap_or(0),
                                        32.,
                                        |i| self.settings.lang = Lang::ALL[i],
                                    );
                                    let names = [
                                        self.label("light"),
                                        self.label("auto"),
                                        self.label("dark"),
                                    ];
                                    let choices = [Theme::Light, Theme::Auto, Theme::Dark];
                                    segmented(
                                        ui,
                                        outline.gamma_multiply(0.7),
                                        &["sun", "system", "moon"],
                                        &names,
                                        choices.iter().position(|&v| v == before).unwrap_or(1),
                                        32.,
                                        |i| self.settings.theme = choices[i],
                                    );
                                    let color = ui.visuals().text_color();
                                    if editing {
                                        if icon_button(
                                            ui,
                                            "maximize",
                                            color,
                                            self.label("maximize"),
                                        )
                                        .clicked()
                                        {
                                            let maximized = ctx
                                                .input(|i| i.viewport().maximized.unwrap_or(false));
                                            ctx.send_viewport_cmd(ViewportCommand::Maximized(
                                                !maximized,
                                            ));
                                        }
                                    } else if icon_button(
                                        ui,
                                        "minimize",
                                        color,
                                        self.label("minimize"),
                                    )
                                    .clicked()
                                    {
                                        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
                                    }
                                    if icon_button(ui, "close", color, self.label("close"))
                                        .clicked()
                                    {
                                        close = true;
                                    }
                                },
                            );
                        };
                        ui.allocate_ui_with_layout(
                            vec2(320., 0.),
                            Layout::top_down(Align::Min),
                            |ui| {
                                ui.set_width(320.);
                                egui::Frame::new()
                                    .fill(surface)
                                    .stroke(Stroke::new(1.0_f32, outline))
                                    .corner_radius(24)
                                    .inner_margin(3)
                                    .show(ui, controls);
                            },
                        );
                        let (drag, response) = ui.allocate_exact_size(
                            vec2(ui.available_width().max(0.), 28.),
                            Sense::drag(),
                        );
                        if response.drag_started() {
                            ctx.send_viewport_cmd(ViewportCommand::StartDrag);
                        }
                        if response.double_clicked() && editing {
                            let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                            ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized));
                        }
                        let _ = drag;
                    },
                );
                if before != self.settings.theme || old_lang != self.settings.lang {
                    self.persist();
                    self.dark = match self.settings.theme {
                        Theme::Light => false,
                        Theme::Dark => true,
                        Theme::Auto => system_dark(),
                    };
                    self.style(ctx);
                }
            },
        );
        if close && self.export.is_none() {
            if editing {
                self.action(Action::Reset, ctx);
            } else {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        if open_file && self.export.is_none() {
            self.pick(ctx);
        }
        ui.add_space(6.);
    }
    fn launcher(&mut self, ui: &mut Ui, ctx: &Context) {
        if self.batch_summary {
            ui.add_space(85.);
            ui.vertical_centered(|ui| {
                icon_at(ui, 58., "check", BLUE);
                ui.heading(self.label("saved"));
                ui.label(format!(
                    "{} {} · {} {}",
                    self.batch_saved,
                    self.label("saved"),
                    self.batch_skipped,
                    self.label("skip")
                ));
                if ui.button(self.label("new")).clicked() {
                    self.batch_summary = false;
                    self.pick(ctx);
                }
            });
            return;
        }
        let dark = self.dark;
        ui.add_space(8.);
        let fill = if dark {
            Color32::from_rgb(21, 35, 49)
        } else {
            Color32::from_rgb(247, 251, 255)
        };
        let outline = if dark {
            Color32::from_rgb(61, 82, 104)
        } else {
            Color32::from_rgb(190, 208, 229)
        };
        let frame = egui::Frame::new()
            .fill(fill)
            .stroke(Stroke::new(1.0_f32, outline))
            .corner_radius(19)
            .inner_margin(0);
        frame.show(ui, |ui| {
            let size = vec2(ui.available_width(), 320.);
            let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
            let painter = ui.painter_at(rect);
            let pen = Stroke::new(
                1.0_f32,
                if dark {
                    Color32::from_rgb(32, 53, 74)
                } else {
                    Color32::from_rgb(226, 236, 246)
                },
            );
            for i in 1..(rect.width() / 40.) as usize {
                let x = rect.left() + 40. * i as f32;
                painter.line_segment([pos2(x, rect.top() + 1.), pos2(x, rect.bottom() - 1.)], pen);
            }
            for i in 1..8 {
                let y = rect.top() + 40. * i as f32;
                painter.line_segment([pos2(rect.left() + 1., y), pos2(rect.right() - 1., y)], pen);
            }
            let corner = Stroke::new(2.0_f32, outline);
            for (pos, sx, sy) in [
                (rect.left_top(), 1., 1.),
                (rect.right_top(), -1., 1.),
                (rect.left_bottom(), 1., -1.),
                (rect.right_bottom(), -1., -1.),
            ] {
                let pos = pos + vec2(18. * sx, 18. * sy);
                painter.add(Shape::line(
                    vec![pos + vec2(25. * sx, 0.), pos, pos + vec2(0., 25. * sy)],
                    corner,
                ));
            }
            let center = pos2(rect.center().x, rect.top() + 96.);
            painter.circle_filled(
                center,
                73.,
                if dark {
                    Color32::from_rgb(26, 44, 61)
                } else {
                    Color32::from_rgb(232, 240, 249)
                },
            );
            let badge = Rect::from_center_size(center, vec2(76., 76.));
            painter.rect_filled(
                badge,
                23.,
                if dark {
                    Color32::from_rgb(34, 54, 76)
                } else {
                    Color32::from_rgb(222, 235, 249)
                },
            );
            painter.rect_stroke(
                badge,
                23.,
                Stroke::new(1.0_f32, outline),
                StrokeKind::Inside,
            );
            draw_icon(&painter, center, 36., "film", BLUE);
            painter.text(
                pos2(rect.center().x, rect.top() + 168.),
                Align2::CENTER_CENTER,
                self.label("drop"),
                FontId::proportional(25.),
                ui.visuals().text_color(),
            );
            painter.text(
                pos2(rect.center().x, rect.top() + 197.),
                Align2::CENTER_CENTER,
                "MP4 · MOV · MKV · WEBM · MP3 · WAV",
                FontId::proportional(12.),
                if dark {
                    Color32::from_rgb(180, 200, 219)
                } else {
                    Color32::from_rgb(82, 105, 131)
                },
            );
            if self.loading {
                painter.text(
                    pos2(rect.center().x, rect.top() + 244.),
                    Align2::CENTER_CENTER,
                    self.label("loading"),
                    FontId::proportional(14.),
                    BLUE,
                );
            } else {
                let button_rect = Rect::from_center_size(
                    pos2(rect.center().x, rect.top() + 239.),
                    vec2(195., 45.),
                );
                let response = ui.put(
                    button_rect,
                    Button::new(
                        RichText::new(self.label("open"))
                            .size(16.)
                            .color(Color32::from_rgb(12, 28, 47)),
                    )
                    .fill(BLUE)
                    .corner_radius(14),
                );
                if response.clicked() {
                    self.pick(ctx);
                }
            }
        });
        ui.add_space(18.);
        ui.horizontal(|ui| {
            icon_at(ui, 26., "check", BLUE);
            ui.label(RichText::new(self.label("local")).size(12.).color(if dark {
                Color32::from_rgb(176, 192, 207)
            } else {
                Color32::from_rgb(70, 97, 124)
            }));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                        .size(12.)
                        .color(BLUE),
                );
            });
        });
    }
    fn editor(&mut self, ui: &mut Ui, ctx: &Context) {
        let lang = self.settings.lang;
        let mut actions = Vec::new();
        let p = self.project.as_mut().unwrap();
        let duration = p.edit.duration().max(0.001);
        let media_duration = p.media.duration;
        let panel = if self.dark {
            Color32::from_rgb(22, 31, 44)
        } else {
            Color32::WHITE
        };
        let track = if self.dark {
            Color32::from_rgb(34, 46, 62)
        } else {
            Color32::from_rgb(219, 231, 246)
        };
        let available = ctx.content_rect().height();
        let preview_height = (available - 610.).clamp(100., 242.);
        let outline = if self.dark {
            Color32::from_rgb(54, 69, 82)
        } else {
            Color32::from_rgb(207, 216, 226)
        };
        let content_width = ui.available_width().min(980.);
        ui.vertical_centered(|ui| {
            if p.media.video {
                if let Some(tex) = &self.video {
                    let size = tex.size_vec2();
                    let scale = (preview_height / size.y)
                        .min(430. / size.x)
                        .min((ui.available_width() - 16.) / size.x);
                    ui.add(
                        Image::new(tex)
                            .fit_to_exact_size(size * scale)
                            .corner_radius(14),
                    );
                } else {
                    ui.allocate_space(vec2(ui.available_width(), preview_height));
                }
                ui.allocate_ui_with_layout(
                    vec2(if self.marks.is_empty() { 126. } else { 270. }, 0.),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        if ui
                            .add_enabled(
                                !self.marking,
                                Button::new(format!("{}  F", t(lang, "mark")))
                                    .stroke(Stroke::new(1.5_f32, BLUE))
                                    .corner_radius(18),
                            )
                            .clicked()
                        {
                            actions.push(Action::Mark);
                        }
                        if !self.marks.is_empty()
                            && ui
                                .add(
                                    Button::new(format!(
                                        "{}  ({})",
                                        t(lang, "markers"),
                                        self.marks.len()
                                    ))
                                    .corner_radius(18),
                                )
                                .clicked()
                        {
                            actions.push(Action::Marked);
                        }
                        if self.marking {
                            ui.spinner();
                        }
                    },
                );
            } else {
                let (rect, _) = ui.allocate_exact_size(
                    vec2(ui.available_width(), preview_height),
                    Sense::hover(),
                );
                ui.painter().rect_filled(rect, 12., panel);
                let area = rect.shrink(24.);
                if !self.wave.is_empty() {
                    draw_wave(ui.painter(), area, &self.wave, BLUE);
                } else {
                    ui.painter().text(
                        rect.center(),
                        Align2::CENTER_CENTER,
                        t(lang, "audio_only"),
                        FontId::proportional(20.),
                        BLUE,
                    );
                }
            }
        });
        ui.add_space(8.);
        ui.vertical_centered(|ui| {
            ui.allocate_ui_with_layout(
                vec2(content_width, 0.),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(content_width);
                    egui::Frame::new()
                        .fill(panel)
                        .stroke(Stroke::new(1.0_f32, outline))
                        .corner_radius(22)
                        .inner_margin(Margin::symmetric(16, 9))
                        .show(ui, |ui| {
                            ui.set_width(content_width - 34.);
                            ui.columns(3, |cols| {
                                if time_handle(
                                    &mut cols[0],
                                    t(lang, "start"),
                                    time_str(p.edit.range_start),
                                    "S",
                                    matches!(self.keyboard_focus, KeyboardFocus::Start),
                                    false,
                                )
                                .clicked()
                                {
                                    self.keyboard_focus = KeyboardFocus::Start;
                                    actions.push(Action::Seek(
                                        p.edit.time_for_source(p.edit.range_start),
                                    ));
                                }
                                cols[1].vertical_centered(|ui| {
                                    ui.label(t(lang, "length"));
                                    ui.label(
                                        RichText::new(time_str(duration))
                                            .strong()
                                            .color(BLUE)
                                            .size(18.),
                                    );
                                });
                                if time_handle(
                                    &mut cols[2],
                                    t(lang, "end"),
                                    time_str(p.edit.range_end),
                                    "E",
                                    matches!(self.keyboard_focus, KeyboardFocus::End),
                                    true,
                                )
                                .clicked()
                                {
                                    self.keyboard_focus = KeyboardFocus::End;
                                    actions.push(Action::Seek(
                                        p.edit.time_for_source(p.edit.range_end),
                                    ));
                                }
                            });
                            let width = ui.available_width().max(50.);
                            let (overview, response) =
                                ui.allocate_exact_size(vec2(width, 46.), Sense::click_and_drag());
                            let painter = ui.painter_at(overview);
                            painter.rect_filled(overview, 7., track);
                            for (i, tex) in self.thumbnails.iter().enumerate() {
                                let n = self.thumbnails.len() as f32;
                                let x = overview.left() + overview.width() * i as f32 / n;
                                let r = Rect::from_min_max(
                                    pos2(x, overview.top()),
                                    pos2(x + overview.width() / n, overview.bottom()),
                                );
                                painter.image(
                                    tex.id(),
                                    r,
                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                    Color32::WHITE,
                                );
                            }
                            if !self.wave.is_empty() {
                                let waveform = Rect::from_min_max(
                                    pos2(overview.left(), overview.center().y),
                                    overview.right_bottom(),
                                );
                                draw_wave(
                                    &painter,
                                    waveform,
                                    &self.wave,
                                    Color32::from_white_alpha(200),
                                );
                            }
                            let start_x = overview.left()
                                + overview.width() * (p.edit.range_start / media_duration) as f32;
                            let end_x = overview.left()
                                + overview.width() * (p.edit.range_end / media_duration) as f32;
                            painter.rect_filled(
                                Rect::from_min_max(
                                    overview.left_top(),
                                    pos2(start_x, overview.bottom()),
                                ),
                                3.,
                                if self.dark {
                                    Color32::from_black_alpha(145)
                                } else {
                                    Color32::from_white_alpha(165)
                                },
                            );
                            painter.rect_filled(
                                Rect::from_min_max(
                                    pos2(end_x, overview.top()),
                                    overview.right_bottom(),
                                ),
                                3.,
                                if self.dark {
                                    Color32::from_black_alpha(145)
                                } else {
                                    Color32::from_white_alpha(165)
                                },
                            );
                            for x in [start_x, end_x] {
                                painter.rect_filled(
                                    Rect::from_center_size(
                                        pos2(x, overview.center().y),
                                        vec2(11., 46.),
                                    ),
                                    4.,
                                    BLUE,
                                );
                                painter.line_segment(
                                    [
                                        pos2(x, overview.top() + 13.),
                                        pos2(x, overview.bottom() - 13.),
                                    ],
                                    Stroke::new(2.0_f32, Color32::WHITE),
                                );
                            }
                            if let Some((source, _)) = p.edit.source_at(p.edit.cursor) {
                                let x = overview.left()
                                    + overview.width() * (source / media_duration) as f32;
                                painter.line_segment(
                                    [pos2(x, overview.top()), pos2(x, overview.bottom())],
                                    Stroke::new(2.0_f32, Color32::WHITE),
                                );
                            }
                            if let Some(pos) = response.interact_pointer_pos() {
                                let at = ((pos.x - overview.left()) / overview.width())
                                    .clamp(0., 1.) as f64
                                    * media_duration;
                                if response.drag_started() {
                                    let origin =
                                        ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                                    let origin_time = ((origin.x - overview.left())
                                        / overview.width())
                                    .clamp(0., 1.)
                                        as f64
                                        * media_duration;
                                    let handle = if (origin.x - start_x).abs() < 16.
                                        || origin.x < start_x
                                    {
                                        RangeHandle::Start
                                    } else if (origin.x - end_x).abs() < 16. || origin.x > end_x {
                                        RangeHandle::End
                                    } else {
                                        RangeHandle::Move
                                    };
                                    self.keyboard_focus = match handle {
                                        RangeHandle::Start => KeyboardFocus::Start,
                                        RangeHandle::End => KeyboardFocus::End,
                                        RangeHandle::Move => KeyboardFocus::Playhead,
                                    };
                                    self.selection_anchor = Some((
                                        p.edit.range_start,
                                        p.edit.range_end,
                                        handle,
                                        origin_time,
                                    ));
                                }
                                if response.clicked() {
                                    self.keyboard_focus = KeyboardFocus::Playhead;
                                    actions.push(Action::Seek(p.edit.time_for_source(at)));
                                }
                                if response.dragged() || response.drag_stopped() {
                                    if let Some((a, b, handle, origin)) = self.selection_anchor {
                                        let minimum = 0.03_f64.min(media_duration / 2.);
                                        let at = if self.snap {
                                            (at * 10.).round() / 10.
                                        } else {
                                            at
                                        };
                                        let (start, end, move_all) = match handle {
                                            RangeHandle::Start => {
                                                (at.clamp(0., (b - minimum).max(0.)), b, false)
                                            }
                                            RangeHandle::End => (
                                                a,
                                                at.clamp(
                                                    (a + minimum).min(media_duration),
                                                    media_duration,
                                                ),
                                                false,
                                            ),
                                            RangeHandle::Move => {
                                                let start = (a + at - origin)
                                                    .clamp(0., (media_duration - (b - a)).max(0.));
                                                (start, start + (b - a), true)
                                            }
                                        };
                                        actions.push(Action::RangeDrag(
                                            start,
                                            end,
                                            move_all,
                                            response.drag_stopped(),
                                        ));
                                    }
                                    if response.drag_stopped() {
                                        self.selection_anchor = None;
                                    }
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(RichText::new("0:00.0").size(10.));
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(RichText::new(time_str(media_duration)).size(10.));
                                });
                            });
                            let timeline_width = width * self.zoom;
                            ScrollArea::horizontal()
                                .id_salt("timeline-scroll")
                                .show(ui, |ui| {
                                    let (rect, response) = ui.allocate_exact_size(
                                        vec2(timeline_width.max(width), 152.),
                                        Sense::click_and_drag(),
                                    );
                                    let painter = ui.painter_at(rect);
                                    let labels = 29.;
                                    let left = rect.left() + labels;
                                    let right = rect.right();
                                    let span = (right - left).max(1.);
                                    let mut at = 0.;
                                    for i in 0..=10 {
                                        let x = left + span * i as f32 / 10.;
                                        painter.line_segment(
                                            [pos2(x, rect.top() + 2.), pos2(x, rect.top() + 10.)],
                                            Stroke::new(1.0_f32, BLUE.gamma_multiply(0.6)),
                                        );
                                        painter.text(
                                            pos2(x, rect.top() + 12.),
                                            Align2::CENTER_TOP,
                                            time_str(duration * i as f64 / 10.),
                                            FontId::monospace(9.),
                                            ui.visuals().text_color(),
                                        );
                                    }
                                    for (i, name) in ["V1", "A1", "A2"].iter().enumerate() {
                                        let top = rect.top() + [20., 77., 117.][i];
                                        let height = [54., 37., 32.][i];
                                        painter.text(
                                            pos2(rect.left() + 3., top + height / 2.),
                                            Align2::LEFT_CENTER,
                                            *name,
                                            FontId::monospace(11.),
                                            ui.visuals().text_color(),
                                        );
                                        painter.rect_filled(
                                            Rect::from_min_max(
                                                pos2(left, top),
                                                pos2(right, top + height),
                                            ),
                                            4.,
                                            track,
                                        );
                                    }
                                    for (i, piece) in p.edit.pieces.iter().enumerate() {
                                        let x = left + span * (at / duration) as f32;
                                        let end = left
                                            + span * ((at + piece.duration()) / duration) as f32;
                                        at += piece.duration();
                                        let selected = p.edit.selection.contains(&i);
                                        let fill = if piece.gap || piece.removed {
                                            Color32::from_gray(85)
                                        } else {
                                            BLUE.gamma_multiply(if selected { 0.95 } else { 0.48 })
                                        };
                                        let top = rect.top() + 20.;
                                        let vr = Rect::from_min_max(
                                            pos2(x + 1., top),
                                            pos2(
                                                if piece.removed {
                                                    (x + 7.).min(right)
                                                } else {
                                                    (end - 1.).max(x + 1.)
                                                },
                                                top + 54.,
                                            ),
                                        );
                                        painter.rect_filled(vr, 4., fill);
                                        if !piece.gap
                                            && !self.thumbnails.is_empty()
                                            && p.media.video
                                        {
                                            let count = (vr.width() / 92.).ceil().max(1.) as usize;
                                            for n in 0..count {
                                                let source = piece.start
                                                    + (piece.end - piece.start) * (n as f64 + 0.5)
                                                        / count as f64;
                                                let i = ((source / media_duration)
                                                    * self.thumbnails.len() as f64)
                                                    .floor()
                                                    as usize;
                                                let tex = &self.thumbnails
                                                    [i.min(self.thumbnails.len() - 1)];
                                                let a = vr.left()
                                                    + vr.width() * n as f32 / count as f32;
                                                let b = vr.left()
                                                    + vr.width() * (n + 1) as f32 / count as f32;
                                                let tile = Rect::from_min_max(
                                                    pos2(a, vr.top()),
                                                    pos2(b, vr.bottom()),
                                                );
                                                painter.image(
                                                    tex.id(),
                                                    tile,
                                                    Rect::from_min_max(Pos2::ZERO, pos2(1., 1.)),
                                                    if selected {
                                                        Color32::WHITE
                                                    } else {
                                                        Color32::from_white_alpha(220)
                                                    },
                                                );
                                            }
                                        }
                                        if piece.gap || piece.removed {
                                            painter.line_segment(
                                                [vr.left_top(), vr.right_bottom()],
                                                Stroke::new(1.0_f32, Color32::GRAY),
                                            );
                                        }
                                        let ar = Rect::from_min_max(
                                            pos2(vr.left(), rect.top() + 77.),
                                            pos2(vr.right(), rect.top() + 114.),
                                        );
                                        painter.rect_filled(
                                            ar,
                                            4.,
                                            if piece.muted || piece.gap || piece.removed {
                                                Color32::DARK_GRAY
                                            } else {
                                                Color32::from_rgb(45, 111, 109)
                                            },
                                        );
                                        if !piece.muted
                                            && !piece.gap
                                            && !piece.removed
                                            && !self.wave.is_empty()
                                        {
                                            let a = (piece.start / media_duration
                                                * self.wave.len() as f64)
                                                as usize;
                                            let b = (piece.end / media_duration
                                                * self.wave.len() as f64)
                                                as usize;
                                            let slice = &self.wave
                                                [a.min(self.wave.len())..b.min(self.wave.len())];
                                            draw_wave(
                                                &painter,
                                                ar,
                                                slice,
                                                Color32::from_rgb(150, 221, 211),
                                            );
                                        }
                                        if selected {
                                            painter.rect_stroke(
                                                vr,
                                                4.,
                                                Stroke::new(1.5_f32, Color32::WHITE),
                                                StrokeKind::Inside,
                                            );
                                        }
                                    }
                                    if p.edit.music.is_empty() {
                                        painter.text(
                                            pos2(left + 8., rect.top() + 133.),
                                            Align2::LEFT_CENTER,
                                            t(lang, "music"),
                                            FontId::proportional(11.),
                                            ui.visuals().weak_text_color(),
                                        );
                                    }
                                    for music in &p.edit.music {
                                        let x = left
                                            + span * (music.offset / duration).clamp(0., 1.) as f32;
                                        let end = left
                                            + span
                                                * ((music.offset + music.length) / duration)
                                                    .clamp(0., 1.)
                                                    as f32;
                                        painter.rect_filled(
                                            Rect::from_min_max(
                                                pos2(x, rect.top() + 117.),
                                                pos2(end, rect.top() + 149.),
                                            ),
                                            4.,
                                            Color32::from_rgb(118, 85, 166),
                                        );
                                    }
                                    let x = left + span * (p.edit.cursor / duration) as f32;
                                    painter.line_segment(
                                        [pos2(x, rect.top() + 5.), pos2(x, rect.bottom())],
                                        Stroke::new(2.0_f32, BLUE),
                                    );
                                    if let Some(pos) = response.interact_pointer_pos() {
                                        let at =
                                            ((pos.x - left) / span).clamp(0., 1.) as f64 * duration;
                                        let y = pos.y - rect.top();
                                        let lane = if y >= 117. {
                                            Lane::Music
                                        } else if y >= 77. {
                                            Lane::Audio
                                        } else {
                                            Lane::Video
                                        };
                                        let on_track = y >= 20.;
                                        if response.drag_started() && on_track {
                                            let origin = ui
                                                .input(|i| i.pointer.press_origin())
                                                .unwrap_or(pos);
                                            let initial = ((origin.x - left) / span).clamp(0., 1.)
                                                as f64
                                                * duration;
                                            if lane == Lane::Music {
                                                if let Some(first) = p.edit.music.first() {
                                                    self.music_drag = Some((initial, first.offset));
                                                }
                                            } else {
                                                let mut boundary = 0.;
                                                if lane == Lane::Video {
                                                    for (i, piece) in
                                                        p.edit.pieces.iter().enumerate()
                                                    {
                                                        let start = left
                                                            + span * (boundary / duration) as f32;
                                                        boundary += piece.duration();
                                                        let end = left
                                                            + span * (boundary / duration) as f32;
                                                        if !piece.removed
                                                            && (origin.x - start).abs() < 6.
                                                        {
                                                            self.edge_drag =
                                                                Some((i, true, initial));
                                                            break;
                                                        }
                                                        if !piece.removed
                                                            && (origin.x - end).abs() < 6.
                                                        {
                                                            self.edge_drag =
                                                                Some((i, false, initial));
                                                            break;
                                                        }
                                                    }
                                                }
                                                if self.edge_drag.is_none() {
                                                    self.drag_range = Some((initial, lane));
                                                }
                                            }
                                        }
                                        if response.clicked() && on_track {
                                            self.keyboard_focus = KeyboardFocus::Playhead;
                                            if lane == Lane::Music {
                                                actions.push(Action::SelectMusic);
                                            } else {
                                                let mut boundary = 0.;
                                                let mut removed = None;
                                                for (i, piece) in p.edit.pieces.iter().enumerate() {
                                                    let x =
                                                        left + span * (boundary / duration) as f32;
                                                    if piece.removed && (pos.x - x).abs() < 8. {
                                                        removed = Some(i);
                                                        break;
                                                    }
                                                    boundary += piece.duration();
                                                }
                                                if let Some(i) = removed
                                                    .or_else(|| p.edit.locate(at).map(|v| v.0))
                                                {
                                                    actions.push(Action::Select(
                                                        i,
                                                        ui.input(|i| {
                                                            i.modifiers.ctrl || i.modifiers.shift
                                                        }),
                                                        lane,
                                                    ));
                                                }
                                            }
                                        }
                                        if response.drag_stopped() {
                                            if let Some((i, first, initial)) = self.edge_drag.take()
                                            {
                                                let delta = at - initial;
                                                let delta = if self.snap {
                                                    (delta * 10.).round() / 10.
                                                } else {
                                                    delta
                                                };
                                                actions.push(Action::TrimPiece(i, first, delta));
                                            } else if let Some((initial, offset)) =
                                                self.music_drag.take()
                                            {
                                                actions
                                                    .push(Action::MoveMusic(offset + at - initial));
                                            } else if let Some((initial, lane)) =
                                                self.drag_range.take()
                                            {
                                                let low = initial.min(at);
                                                let high = initial.max(at);
                                                let mut begin = 0.;
                                                let mut selected = Vec::new();
                                                for (i, piece) in p.edit.pieces.iter().enumerate() {
                                                    let end = begin + piece.duration();
                                                    if end >= low && begin <= high {
                                                        selected.push(i);
                                                    }
                                                    begin = end;
                                                }
                                                actions.push(Action::SelectRange(selected, lane));
                                            }
                                        }
                                        if response.clicked()
                                            || (response.dragged()
                                                && self.edge_drag.is_none()
                                                && self.drag_range.is_none()
                                                && self.music_drag.is_none())
                                        {
                                            actions.push(Action::Seek(at));
                                        }
                                    }
                                });
                        });
                },
            );
        });
        ui.add_space(7.);
        ui.vertical_centered(|ui| {
            let toolbar_width = ui
                .available_width()
                .min(if matches!(lang, Lang::Fr | Lang::Es) {
                    1060.
                } else {
                    935.
                });
            ui.allocate_ui_with_layout(
                vec2(toolbar_width, 0.),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_width(toolbar_width);
                    egui::Frame::new()
                        .fill(panel)
                        .stroke(Stroke::new(1.0_f32, outline))
                        .corner_radius(30)
                        .inner_margin(Margin::symmetric(9, 8))
                        .show(ui, |ui| {
                            ui.set_min_width(toolbar_width - 20.);
                            ui.spacing_mut().item_spacing = vec2(6., 5.);
                            ui.with_layout(
                                if lang == Lang::Ar {
                                    Layout::right_to_left(Align::Center).with_main_wrap(true)
                                } else {
                                    Layout::left_to_right(Align::Center).with_main_wrap(true)
                                },
                                |ui| {
                                    let color = ui.visuals().text_color();
                                    if icon_button(
                                        ui,
                                        if self.player.is_some() {
                                            "pause"
                                        } else {
                                            "play"
                                        },
                                        BLUE,
                                        t(
                                            lang,
                                            if self.player.is_some() {
                                                "pause"
                                            } else {
                                                "play"
                                            },
                                        ),
                                    )
                                    .clicked()
                                    {
                                        actions.push(Action::Play);
                                    }
                                    if ui
                                        .add(
                                            Button::new(
                                                RichText::new(time_str(p.edit.cursor))
                                                    .strong()
                                                    .color(BLUE),
                                            )
                                            .corner_radius(15),
                                        )
                                        .clicked()
                                    {
                                        self.keyboard_focus = KeyboardFocus::Playhead;
                                    }
                                    ui.separator();
                                    if tool_button(ui, "cut", t(lang, "cut"), color).clicked() {
                                        actions.push(Action::Cut);
                                    }
                                    if tool_button(ui, "delete", t(lang, "delete"), color)
                                        .on_hover_text(t(lang, "close_gap"))
                                        .clicked()
                                    {
                                        actions
                                            .push(Action::Delete(ui.input(|i| i.modifiers.shift)));
                                    }
                                    if icon_button(ui, "undo", color, t(lang, "undo")).clicked() {
                                        actions.push(Action::Undo);
                                    }
                                    if icon_button(ui, "redo", color, t(lang, "redo")).clicked() {
                                        actions.push(Action::Redo);
                                    }
                                    if icon_button(ui, "zoom", BLUE, t(lang, "zoom")).clicked() {
                                        actions.push(Action::Zoom);
                                    }
                                    if icon_button(
                                        ui,
                                        "magnet",
                                        if self.snap { BLUE } else { color },
                                        t(lang, "magnet"),
                                    )
                                    .clicked()
                                    {
                                        self.snap = !self.snap;
                                    }
                                    ui.separator();
                                    if self.lane == Lane::Music && !p.edit.music.is_empty() {
                                        let mut volume = p.edit.music[0].volume;
                                        let mut changed = false;
                                        if icon_button(ui, "speaker", color, t(lang, "mute"))
                                            .clicked()
                                        {
                                            volume = if volume == 0. { 0.4 } else { 0. };
                                            changed = true;
                                        }
                                        changed |= ui
                                            .add_sized(
                                                [96., 24.],
                                                Slider::new(&mut volume, 0.0..=2.0)
                                                    .show_value(false),
                                            )
                                            .changed();
                                        ui.label(
                                            RichText::new(format!("{:.0} %", volume * 100.))
                                                .size(12.),
                                        );
                                        let mut looping = p.edit.loop_music;
                                        changed |= ui
                                            .toggle_value(&mut looping, t(lang, "loop_music"))
                                            .changed();
                                        if changed {
                                            p.remember();
                                            for music in &mut p.edit.music {
                                                music.volume = volume;
                                            }
                                            p.edit.loop_music = looping;
                                        }
                                    } else if let Some(i) = p
                                        .edit
                                        .selection
                                        .first()
                                        .copied()
                                        .filter(|&i| i < p.edit.pieces.len())
                                    {
                                        let mut volume = p.edit.pieces[i].volume;
                                        let mut speed = p.edit.pieces[i].speed;
                                        let mut muted = p.edit.pieces[i].muted;
                                        let mut changed = false;
                                        if icon_button(
                                            ui,
                                            "speaker",
                                            if muted { BLUE } else { color },
                                            t(lang, "mute"),
                                        )
                                        .clicked()
                                        {
                                            muted = !muted;
                                            changed = true;
                                        }
                                        changed |= ui
                                            .add_sized(
                                                [96., 24.],
                                                Slider::new(&mut volume, 0.0..=2.0)
                                                    .show_value(false),
                                            )
                                            .changed();
                                        ui.label(
                                            RichText::new(format!("{:.0} %", volume * 100.))
                                                .size(12.),
                                        );
                                        let before = speed;
                                        ComboBox::from_id_salt("speed")
                                            .width(51.)
                                            .selected_text(format!("{speed}×"))
                                            .show_ui(ui, |ui| {
                                                for value in
                                                    [0.25, 0.5, 0.75, 1., 1.25, 1.5, 2., 3., 4.]
                                                {
                                                    ui.selectable_value(
                                                        &mut speed,
                                                        value,
                                                        format!("{value}×"),
                                                    );
                                                }
                                            });
                                        changed |= (before - speed).abs() > 0.0001;
                                        if changed {
                                            p.remember();
                                            for &i in &p.edit.selection {
                                                if let Some(piece) = p.edit.pieces.get_mut(i) {
                                                    piece.volume = volume;
                                                    piece.speed = speed;
                                                    piece.muted = muted;
                                                }
                                            }
                                            p.edit.clamp_cursor();
                                        }
                                    }
                                    ui.separator();
                                    if ui
                                        .add_enabled(
                                            !self.silence_pending,
                                            Button::new(t(lang, "silence")).corner_radius(20),
                                        )
                                        .clicked()
                                    {
                                        actions.push(Action::Silence);
                                    }
                                    if tool_button(ui, "music", t(lang, "music"), color).clicked() {
                                        actions.push(Action::Music);
                                    }
                                },
                            );
                        });
                },
            );
        });
        ui.add_space(6.);
        ui.vertical_centered(|ui| {
            let w = ui
                .available_width()
                .min(if matches!(lang, Lang::Fr | Lang::Es) {
                    820.
                } else {
                    700.
                });
            ui.allocate_ui_with_layout(vec2(w, 0.), Layout::top_down(Align::Min), |ui| {
                ui.set_width(w);
                egui::Frame::new()
                    .fill(panel)
                    .stroke(Stroke::new(1.0_f32, outline))
                    .corner_radius(26)
                    .inner_margin(Margin::symmetric(9, 5))
                    .show(ui, |ui| {
                        ui.set_min_width(w - 20.);
                        ui.spacing_mut().item_spacing = vec2(6., 5.);
                        ui.with_layout(
                            if lang == Lang::Ar {
                                Layout::right_to_left(Align::Center).with_main_wrap(true)
                            } else {
                                Layout::left_to_right(Align::Center).with_main_wrap(true)
                            },
                            |ui| {
                                for seconds in [15., 30., 60.] {
                                    if ui
                                        .add_enabled(
                                            media_duration > seconds,
                                            Button::new(format!("{seconds:.0} s"))
                                                .corner_radius(15),
                                        )
                                        .clicked()
                                    {
                                        let start =
                                            p.edit.source_at(p.edit.cursor).map_or(0., |v| v.0);
                                        actions.push(Action::Trim(
                                            start,
                                            (start + seconds).min(media_duration),
                                        ));
                                    }
                                }
                                ui.separator();
                                let mut fade_in = p.edit.fade_in;
                                let mut fade_out = p.edit.fade_out;
                                if ui.toggle_value(&mut fade_in, t(lang, "fade_in")).changed()
                                    | ui.toggle_value(&mut fade_out, t(lang, "fade_out"))
                                        .changed()
                                {
                                    p.remember();
                                    p.edit.fade_in = fade_in;
                                    p.edit.fade_out = fade_out;
                                }
                                ui.separator();
                                let eligible = p.edit.fast_eligible();
                                let fast = p.edit.fast && eligible;
                                let fast_label = if fast {
                                    if lang == Lang::En {
                                        "Fast, no re-encoding"
                                    } else {
                                        t(lang, "fast")
                                    }
                                } else {
                                    t(lang, "precise")
                                };
                                if ui
                                    .add_enabled(
                                        eligible,
                                        Button::new(fast_label).selected(fast).corner_radius(19),
                                    )
                                    .on_hover_text(t(
                                        lang,
                                        if fast {
                                            "export_fast_hint"
                                        } else {
                                            "export_precise_hint"
                                        },
                                    ))
                                    .clicked()
                                {
                                    p.remember();
                                    p.edit.fast = !p.edit.fast;
                                }
                                if self.batch_total > 1
                                    && self.export.is_none()
                                    && ui.button(t(lang, "skip")).clicked()
                                {
                                    actions.push(Action::Skip);
                                }
                                if self.export.is_some() {
                                    ui.add(
                                        ProgressBar::new(self.progress)
                                            .desired_width(145.)
                                            .text(t(lang, "exporting")),
                                    );
                                } else if ui
                                    .add_sized(
                                        [145., 35.],
                                        Button::new(
                                            RichText::new(format!("{}   Enter", t(lang, "save")))
                                                .strong()
                                                .color(Color32::from_rgb(12, 28, 47)),
                                        )
                                        .fill(BLUE)
                                        .corner_radius(20),
                                    )
                                    .clicked()
                                {
                                    actions.push(Action::Save);
                                }
                            },
                        );
                    });
            });
            ui.label(
                RichText::new(t(lang, "clip_controls"))
                    .size(11.)
                    .color(if self.dark {
                        Color32::from_rgb(151, 168, 185)
                    } else {
                        Color32::from_rgb(92, 111, 130)
                    }),
            );
        });
        if !ctx.wants_keyboard_input() && self.annotation.is_none() && !self.show_music {
            let pressed = |key| ctx.input(|i| i.key_pressed(key));
            if pressed(Key::Space) {
                actions.push(Action::Play);
            }
            if pressed(Key::C) {
                actions.push(Action::Cut);
            }
            if pressed(Key::Delete) {
                actions.push(Action::Delete(ctx.input(|i| i.modifiers.shift)));
            }
            if pressed(Key::Enter) {
                actions.push(Action::Save);
            }
            if pressed(Key::F) {
                actions.push(Action::Mark);
            }
            if pressed(Key::Z) {
                if ctx.input(|i| i.modifiers.ctrl) {
                    actions.push(Action::Undo);
                } else {
                    actions.push(Action::Zoom);
                }
            }
            if pressed(Key::Y) && ctx.input(|i| i.modifiers.ctrl) {
                actions.push(Action::Redo);
            }
            if pressed(Key::A) && ctx.input(|i| i.modifiers.ctrl) {
                p.edit.selection = (0..p.edit.pieces.len()).collect();
            }
            if pressed(Key::S) {
                self.keyboard_focus = KeyboardFocus::Start;
            }
            if pressed(Key::E) {
                self.keyboard_focus = KeyboardFocus::End;
            }
            if pressed(Key::P) {
                self.keyboard_focus = KeyboardFocus::Playhead;
            }
            if pressed(Key::Escape) && self.export.is_none() {
                actions.push(if self.player.is_some() {
                    Action::Play
                } else {
                    Action::Reset
                });
            }
            let step = if ctx.input(|i| i.modifiers.shift) {
                1.0
            } else {
                0.1
            };
            let delta = if pressed(Key::ArrowLeft) {
                -step
            } else if pressed(Key::ArrowRight) {
                step
            } else {
                0.0
            };
            if delta != 0.0 {
                match self.keyboard_focus {
                    KeyboardFocus::Start => actions.push(Action::Trim(
                        (p.edit.range_start + delta).clamp(0., (p.edit.range_end - 0.03).max(0.)),
                        p.edit.range_end,
                    )),
                    KeyboardFocus::End => actions.push(Action::Trim(
                        p.edit.range_start,
                        (p.edit.range_end + delta).clamp(
                            (p.edit.range_start + 0.03).min(media_duration),
                            media_duration,
                        ),
                    )),
                    KeyboardFocus::Playhead => actions.push(Action::Seek(p.edit.cursor + delta)),
                }
            }
        }
        for action in actions {
            self.action(action, ctx);
        }
    }
    fn dialogs(&mut self, ctx: &Context) {
        let lang = self.settings.lang;
        if self.show_music {
            let mut open = true;
            let mut add = false;
            Window::new(t(lang, "music"))
                .open(&mut open)
                .resizable(false)
                .default_width(400.)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    if let Some(p) = &mut self.project {
                        let original = p.edit.clone();
                        let total = p.edit.duration();
                        let mut changed = false;
                        let mut remove = None;
                        let mut reorder = None;
                        let count = p.edit.music.len();
                        if let Some(first) = p.edit.music.first_mut() {
                            ui.horizontal(|ui| {
                                changed |= ui
                                    .add(
                                        DragValue::new(&mut first.offset)
                                            .speed(0.1)
                                            .range(0.0..=total)
                                            .prefix(t(lang, "offset")),
                                    )
                                    .changed();
                                changed |= ui
                                    .checkbox(&mut p.edit.loop_music, t(lang, "loop_music"))
                                    .changed();
                            });
                            let mut volume = first.volume;
                            if ui
                                .add(Slider::new(&mut volume, 0.0..=2.0).text(t(lang, "volume")))
                                .changed()
                            {
                                changed = true;
                                for m in &mut p.edit.music {
                                    m.volume = volume;
                                }
                            }
                        }
                        ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                            for (i, song) in p.edit.music.iter().enumerate() {
                                ui.horizontal(|ui| {
                                    ui.label(format!("{}", i + 1));
                                    ui.vertical(|ui| {
                                        ui.label(
                                            song.path
                                                .file_name()
                                                .unwrap_or_default()
                                                .to_string_lossy(),
                                        );
                                        ui.label(
                                            RichText::new(time_str(song.length)).size(11.).weak(),
                                        );
                                    });
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if ui
                                            .small_button("×")
                                            .on_hover_text(t(lang, "remove_music"))
                                            .clicked()
                                        {
                                            remove = Some(i);
                                        }
                                        if ui.add_enabled(i + 1 < count, Button::new("↓")).clicked()
                                        {
                                            reorder = Some((i, i + 1));
                                        }
                                        if ui.add_enabled(i > 0, Button::new("↑")).clicked() {
                                            reorder = Some((i, i - 1));
                                        }
                                    });
                                });
                                ui.separator();
                            }
                        });
                        let offset = p.edit.music.first().map_or(0., |m| m.offset);
                        if let Some(i) = remove {
                            p.edit.music.remove(i);
                            changed = true;
                        }
                        if let Some((i, j)) = reorder {
                            p.edit.music.swap(i, j);
                            changed = true;
                        }
                        if changed {
                            if let Some(first) = p.edit.music.first_mut() {
                                if remove.is_some() || reorder.is_some() {
                                    first.offset = offset;
                                }
                            }
                            p.edit.align_music();
                            p.past.push(original);
                            p.future.clear();
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    !p.edit.music.is_empty(),
                                    Button::new(t(lang, "remove_music")),
                                )
                                .clicked()
                            {
                                p.remember();
                                p.edit.music.clear();
                                self.lane = Lane::Video;
                            }
                            add = ui
                                .add_enabled(!self.music_pending, Button::new(t(lang, "add_music")))
                                .clicked();
                            if self.music_pending {
                                ui.spinner();
                            }
                        });
                    }
                });
            self.show_music = open;
            if add {
                self.pick_music();
            }
        }
        if self.show_marks {
            let mut open = true;
            let mut select = None;
            let mut remove = None;
            let mut export = None;
            Window::new(t(lang, "markers"))
                .open(&mut open)
                .default_width(380.)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ScrollArea::vertical().max_height(280.).show(ui, |ui| {
                        for (i, mark) in self.marks.iter().enumerate() {
                            ui.horizontal(|ui| {
                                if let Ok(image) = image::open(&mark.path) {
                                    let frame = Frame::from_image(image.thumbnail(96, 54));
                                    let tex = texture(ctx, "marked image", &frame);
                                    ui.add(Image::new(&tex).fit_to_exact_size(vec2(72., 40.)));
                                }
                                ui.vertical(|ui| {
                                    if ui.button(time_str(mark.source_time)).clicked() {
                                        select = Some(mark.source_time);
                                    }
                                    ui.label(RichText::new(&mark.note).size(11.).weak());
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.small_button("×").clicked() {
                                        remove = Some(i);
                                    }
                                });
                            });
                            ui.separator();
                        }
                    });
                    ui.horizontal(|ui| {
                        if ui.button(t(lang, "export_pdf")).clicked() {
                            export = Some(true);
                        }
                        if ui.button(t(lang, "export_pngs")).clicked() {
                            export = Some(false);
                        }
                    });
                });
            if let Some(source) = select {
                if let Some(p) = &self.project {
                    self.action(Action::Seek(p.edit.time_for_source(source)), ctx);
                }
                open = false;
            }
            if let Some(i) = remove {
                match crate::marks::recycle_mark(&self.marks[i]) {
                    Ok(()) => {
                        self.marks.remove(i);
                        if self.marks.is_empty() {
                            open = false;
                        }
                    }
                    Err(e) => self.notify(e.to_string(), true),
                }
            }
            if let Some(pdf) = export {
                if let Some(p) = &self.project {
                    let result = if pdf {
                        crate::marks::save_pdf(&self.marks, &p.media.path)
                    } else {
                        crate::marks::save_pngs(&self.marks, &p.media.path)
                    };
                    match result {
                        Ok(path) => {
                            self.notify(path.display().to_string(), false);
                            open = false;
                        }
                        Err(e) => self.notify(e.to_string(), true),
                    }
                }
            }
            self.show_marks = open;
        }
        if let Some(annotation) = &mut self.annotation {
            let mut open = true;
            let mut save = false;
            Window::new(t(lang, "annotation"))
                .open(&mut open)
                .default_width(780.)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .resizable(true)
                .show(ctx, |ui| {
                    let tex = texture(ctx, "annotation", &annotation.frame);
                    let size = tex.size_vec2();
                    let scale = (ui.available_width() / size.x).min(350. / size.y).max(0.1);
                    let response = ui.add(
                        Image::new(&tex)
                            .fit_to_exact_size(size * scale)
                            .sense(Sense::click_and_drag()),
                    );
                    let rect = response.rect;
                    let painter = ui.painter_at(rect);
                    if let Some(pos) = response.interact_pointer_pos() {
                        let point = [
                            ((pos.x - rect.left()) / rect.width()).clamp(0., 1.),
                            ((pos.y - rect.top()) / rect.height()).clamp(0., 1.),
                        ];
                        if response.drag_started() || response.clicked() {
                            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
                            annotation.begin([
                                ((origin.x - rect.left()) / rect.width()).clamp(0., 1.),
                                ((origin.y - rect.top()) / rect.height()).clamp(0., 1.),
                            ]);
                        }
                        if response.dragged() {
                            annotation.drag(point);
                        }
                    }
                    if response.drag_stopped() {
                        annotation.drag_last = None;
                        annotation.resize = None;
                    }
                    for (i, stroke) in annotation.strokes.iter().enumerate() {
                        let color = Color32::from_rgba_unmultiplied(
                            stroke.color[0],
                            stroke.color[1],
                            stroke.color[2],
                            stroke.color[3],
                        );
                        if matches!(stroke.tool, DrawTool::Text | DrawTool::Number) {
                            if let Some(point) = stroke.points.first() {
                                let at = pos2(
                                    rect.left() + point[0] * rect.width(),
                                    rect.top() + point[1] * rect.height(),
                                );
                                if stroke.tool == DrawTool::Number {
                                    painter.circle_filled(at + vec2(9., 9.), 13., color);
                                }
                                painter.text(
                                    at,
                                    Align2::LEFT_TOP,
                                    &stroke.text,
                                    FontId::proportional(18.),
                                    if stroke.tool == DrawTool::Number {
                                        Color32::WHITE
                                    } else {
                                        color
                                    },
                                );
                            }
                        } else {
                            for (a, b) in stroke.segments(rect.width(), rect.height()) {
                                let a = rect.min + vec2(a[0], a[1]);
                                let b = rect.min + vec2(b[0], b[1]);
                                if a == b {
                                    painter.circle_filled(a, stroke.width / 2., color);
                                } else {
                                    painter.line_segment([a, b], Stroke::new(stroke.width, color));
                                }
                            }
                        }
                        if annotation.tool == DrawTool::Select && annotation.selected == Some(i) {
                            if let Some(first) = stroke.points.first() {
                                let mut bounds = Rect::from_min_size(
                                    rect.min
                                        + vec2(first[0] * rect.width(), first[1] * rect.height()),
                                    vec2(0., 0.),
                                );
                                for p in &stroke.points {
                                    bounds.extend_with(
                                        rect.min + vec2(p[0] * rect.width(), p[1] * rect.height()),
                                    );
                                }
                                painter.rect_stroke(
                                    bounds.expand(6.),
                                    3.,
                                    Stroke::new(1.0_f32, BLUE),
                                    StrokeKind::Outside,
                                );
                            }
                        }
                    }
                    ui.horizontal_wrapped(|ui| {
                        for (tool, key) in [
                            (DrawTool::Select, "select"),
                            (DrawTool::Pen, "brush"),
                            (DrawTool::Arrow, "arrow"),
                            (DrawTool::Box, "box"),
                            (DrawTool::Highlight, "highlight"),
                            (DrawTool::Text, "text"),
                            (DrawTool::Number, "number"),
                        ] {
                            if ui
                                .selectable_label(annotation.tool == tool, t(lang, key))
                                .clicked()
                            {
                                annotation.tool = tool;
                            }
                        }
                    });
                    if annotation.tool == DrawTool::Text {
                        ui.horizontal(|ui| {
                            ui.label(t(lang, "text"));
                            ui.text_edit_singleline(&mut annotation.text);
                        });
                    }
                    ui.horizontal_wrapped(|ui| {
                        ui.color_edit_button_srgba_unmultiplied(&mut annotation.color);
                        ui.add(
                            Slider::new(&mut annotation.width, 1.0..=16.0).text(t(lang, "brush")),
                        );
                        if ui.button(t(lang, "undo")).clicked() {
                            annotation.undo();
                        }
                        if ui.button(t(lang, "redo")).clicked() {
                            annotation.redo();
                        }
                        if ui
                            .add_enabled(
                                annotation.selected.is_some(),
                                Button::new(t(lang, "delete")),
                            )
                            .clicked()
                        {
                            if let Some(i) = annotation.selected.take() {
                                annotation.remember();
                                annotation.strokes.remove(i);
                            }
                        }
                        if ui.button(t(lang, "clear")).clicked() {
                            annotation.remember();
                            annotation.strokes.clear();
                            annotation.selected = None;
                        }
                    });
                    ui.label(t(lang, "note"));
                    ui.text_edit_multiline(&mut annotation.note);
                    save = ui.button(t(lang, "save_image")).clicked();
                });
            if save {
                if let Some(p) = &self.project {
                    match annotation.save(&p.media.path) {
                        Ok(mark) => {
                            self.status = mark.path.display().to_string();
                            self.error = false;
                            self.marks.push(mark);
                            self.marks
                                .sort_by(|a, b| a.source_time.total_cmp(&b.source_time));
                            open = false;
                        }
                        Err(e) => {
                            self.status = e.to_string();
                            self.error = true;
                        }
                    }
                }
            }
            if !open {
                self.annotation = None;
            }
        }
    }
}
fn time_handle(
    ui: &mut Ui,
    caption: &str,
    value: String,
    key: &str,
    active: bool,
    right: bool,
) -> Response {
    let (space, _) = ui.allocate_exact_size(vec2(ui.available_width(), 44.), Sense::hover());
    let r = if right {
        Rect::from_min_size(pos2(space.right() - 100., space.top()), vec2(100., 44.))
    } else {
        Rect::from_min_size(space.min, vec2(100., 44.))
    };
    let response = ui.interact(r, ui.id().with(key), Sense::click());
    if active || response.hovered() {
        ui.painter().rect_filled(r, 16., BLUE.gamma_multiply(0.28));
    }
    let color = ui.visuals().text_color();
    let x = if right {
        r.right() - 12.
    } else {
        r.left() + 10.
    };
    let align = if right {
        Align2::RIGHT_TOP
    } else {
        Align2::LEFT_TOP
    };
    ui.painter().text(
        pos2(x, r.top() + 5.),
        align,
        caption,
        FontId::proportional(12.),
        color,
    );
    ui.painter().text(
        pos2(x, r.top() + 21.),
        align,
        value,
        FontId::proportional(17.),
        color,
    );
    let key_rect = Rect::from_center_size(
        pos2(
            if right {
                r.left() + 18.
            } else {
                r.right() - 18.
            },
            r.center().y,
        ),
        vec2(18., 17.),
    );
    ui.painter()
        .rect_filled(key_rect, 4., BLUE.gamma_multiply(0.22));
    ui.painter().text(
        key_rect.center(),
        Align2::CENTER_CENTER,
        key,
        FontId::monospace(10.),
        color,
    );
    response
}
fn draw_icon(p: &Painter, c: Pos2, size: f32, name: &str, color: Color32) {
    let s = size / 16.;
    let pen = Stroke::new((1.5 * s).max(1.), color);
    let pt = |x: f32, y: f32| c + vec2(x * s, y * s);
    let line = |a: (f32, f32), b: (f32, f32)| p.line_segment([pt(a.0, a.1), pt(b.0, b.1)], pen);
    match name {
        "close" => {
            line((-4., -4.), (4., 4.));
            line((-4., 4.), (4., -4.));
        }
        "minimize" => {
            line((-5., 0.), (5., 0.));
        }
        "maximize" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(9. * s, 9. * s)),
                1.,
                pen,
                StrokeKind::Inside,
            );
        }
        "play" => {
            p.add(Shape::convex_polygon(
                vec![pt(-4., -6.), pt(6., 0.), pt(-4., 6.)],
                color,
                Stroke::NONE,
            ));
        }
        "pause" => {
            line((-2.5, -5.), (-2.5, 5.));
            line((2.5, -5.), (2.5, 5.));
        }
        "cut" => {
            p.circle_stroke(pt(-4., -4.), 2.2 * s, pen);
            p.circle_stroke(pt(-4., 4.), 2.2 * s, pen);
            line((-2., -2.), (6., 6.));
            line((-2., 2.), (6., -6.));
        }
        "delete" => {
            line((-5., -4.), (5., -4.));
            line((-2., -6.), (2., -6.));
            p.rect_filled(Rect::from_min_max(pt(-4., -2.), pt(4., 6.)), 1., color);
        }
        "undo" | "redo" => {
            let d = if name == "undo" { 1. } else { -1. };
            p.add(Shape::line(
                vec![
                    pt(-6. * d, -1.),
                    pt(0., -1.),
                    pt(4. * d, 1.),
                    pt(5. * d, 4.),
                ],
                pen,
            ));
            p.add(Shape::line(
                vec![pt(-3. * d, -4.), pt(-6. * d, -1.), pt(-3. * d, 2.)],
                pen,
            ));
        }
        "zoom" => {
            p.circle_stroke(pt(-2., -2.), 4. * s, pen);
            line((1., 1.), (6., 6.));
        }
        "magnet" => {
            p.add(Shape::line(
                vec![
                    pt(-5., -6.),
                    pt(-5., 1.),
                    pt(-3., 5.),
                    pt(3., 5.),
                    pt(5., 1.),
                    pt(5., -6.),
                ],
                pen,
            ));
            line((-5., -2.), (-2., -2.));
            line((2., -2.), (5., -2.));
        }
        "speaker" => {
            p.add(Shape::convex_polygon(
                vec![
                    pt(-6., -2.),
                    pt(-3., -2.),
                    pt(1., -5.),
                    pt(1., 5.),
                    pt(-3., 2.),
                    pt(-6., 2.),
                ],
                color,
                Stroke::NONE,
            ));
            p.add(Shape::line(vec![pt(3., -4.), pt(6., 0.), pt(3., 4.)], pen));
        }
        "music" => {
            p.circle_filled(pt(-3., 4.), 3. * s, color);
            line((-1., 4.), (-1., -6.));
            line((-1., -6.), (5., -4.));
            line((5., -4.), (5., -1.));
        }
        "check" => {
            p.add(Shape::line(
                vec![pt(-5., 0.), pt(-1., 4.), pt(5., -4.)],
                pen,
            ));
        }
        "film" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(15. * s, 13. * s)),
                2.,
                pen,
                StrokeKind::Inside,
            );
            for x in [-5.5, 5.5] {
                for y in [-4., 0., 4.] {
                    p.rect_filled(
                        Rect::from_center_size(pt(x, y), vec2(2. * s, 2. * s)),
                        0.,
                        color,
                    );
                }
            }
            p.add(Shape::convex_polygon(
                vec![pt(-2., -4.), pt(4., 0.), pt(-2., 4.)],
                color,
                Stroke::NONE,
            ));
        }
        _ => {
            p.circle_stroke(c, 4. * s, pen);
        }
    }
}
fn icon_at(ui: &mut Ui, size: f32, name: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    draw_icon(ui.painter(), rect.center(), size * 0.74, name, color);
}
fn icon_button(ui: &mut Ui, name: &str, color: Color32, tooltip: &str) -> Response {
    let (rect, response) = ui.allocate_exact_size(vec2(32., 32.), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 14., ui.visuals().widgets.hovered.weak_bg_fill);
    }
    draw_icon(ui.painter(), rect.center(), 14., name, color);
    response.on_hover_text(tooltip)
}
fn tool_button(ui: &mut Ui, name: &str, label: &str, color: Color32) -> Response {
    let text = ui
        .painter()
        .layout_no_wrap(label.to_owned(), FontId::proportional(13.), color);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 33., 32.), Sense::click());
    if response.hovered() {
        ui.painter()
            .rect_filled(rect, 14., ui.visuals().widgets.hovered.weak_bg_fill);
    }
    draw_icon(
        ui.painter(),
        pos2(rect.left() + 12., rect.center().y),
        13.,
        name,
        color,
    );
    ui.painter().galley(
        pos2(rect.left() + 24., rect.center().y - text.size().y / 2.),
        text,
        color,
    );
    response
}
fn segmented(
    ui: &mut Ui,
    fill: Color32,
    names: &[&str],
    tooltips: &[&str],
    selected: usize,
    width: f32,
    mut change: impl FnMut(usize),
) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(width * names.len() as f32, 32.),
        Sense::click_and_drag(),
    );
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 16., fill);
    let selected_rect = Rect::from_min_size(
        pos2(rect.left() + selected as f32 * width, rect.top()),
        vec2(width, 32.),
    )
    .shrink(3.);
    painter.rect_filled(selected_rect, 12., BLUE);
    for (i, name) in names.iter().enumerate() {
        let center = pos2(rect.left() + (i as f32 + 0.5) * width, rect.center().y);
        let color = if i == selected {
            Color32::from_rgb(11, 25, 41)
        } else {
            ui.visuals().text_color()
        };
        let pen = Stroke::new(1.5_f32, color);
        match *name {
            "sun" => {
                painter.circle_stroke(center, 4.1, pen);
                for n in 0..8 {
                    let angle = n as f32 * std::f32::consts::TAU / 8.;
                    let ray = vec2(angle.cos(), angle.sin());
                    painter.line_segment([center + ray * 6., center + ray * 8.5], pen);
                }
            }
            "system" => {
                painter.rect_stroke(
                    Rect::from_center_size(center - vec2(0., 2.), vec2(15., 10.)),
                    2.,
                    pen,
                    StrokeKind::Inside,
                );
                painter.line_segment([center + vec2(0., 3.), center + vec2(0., 6.)], pen);
                painter.line_segment([center + vec2(-4., 6.), center + vec2(4., 6.)], pen);
            }
            "moon" => {
                painter.circle_filled(center, 7., color);
                painter.circle_filled(
                    center + vec2(3., -3.),
                    6.,
                    if i == selected { BLUE } else { fill },
                );
            }
            _ => {
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    *name,
                    FontId::proportional(13.),
                    color,
                );
            }
        }
    }
    if let Some(pos) = response.interact_pointer_pos() {
        let i = (((pos.x - rect.left()) / width) as usize).min(names.len() - 1);
        if response.clicked() || response.dragged() {
            change(i);
        }
    }
    if let Some(pos) = response.hover_pos() {
        let i = (((pos.x - rect.left()) / width) as usize).min(names.len() - 1);
        response.on_hover_text(tooltips[i]);
    }
}
fn draw_wave(painter: &Painter, rect: Rect, data: &[f32], color: Color32) {
    if data.is_empty() || rect.width() < 1. {
        return;
    }
    let count = rect.width().ceil() as usize;
    for i in 0..count {
        let at = i * data.len() / count;
        let sample = data[at].clamp(0., 1.);
        let x = rect.left() + i as f32;
        let h = sample * rect.height() * 0.32;
        painter.line_segment(
            [pos2(x, rect.center().y - h), pos2(x, rect.center().y + h)],
            Stroke::new(1.0_f32, color),
        );
    }
}
impl eframe::App for CapClip {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        if self.settings.theme == Theme::Auto {
            ctx.request_repaint_after(Duration::from_secs(1));
            let dark = system_dark();
            if dark != self.dark {
                self.dark = dark;
                self.style(ctx);
            }
        }
        self.poll(ctx);
        let dropped = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .filter_map(|f| f.path.clone())
                .collect::<Vec<_>>()
        });
        if self.export.is_none() && !dropped.is_empty() {
            self.begin_files(dropped, ctx);
        }
        let margin = if self.project.is_some() { 15 } else { 24 };
        CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(ctx.style().visuals.panel_fill)
                    .inner_margin(margin),
            )
            .show(ctx, |ui| {
                self.header(ui, ctx);
                if !self.status.is_empty() {
                    ui.horizontal(|ui| {
                        let color = if self.error {
                            Color32::LIGHT_RED
                        } else {
                            Color32::from_rgb(69, 179, 134)
                        };
                        let (rect, _) = ui.allocate_exact_size(vec2(15., 15.), Sense::hover());
                        let c = rect.center();
                        let pen = Stroke::new(2.0_f32, color);
                        if self.error {
                            ui.painter()
                                .line_segment([c + vec2(-4., -4.), c + vec2(4., 4.)], pen);
                            ui.painter()
                                .line_segment([c + vec2(-4., 4.), c + vec2(4., -4.)], pen);
                        } else {
                            ui.painter().add(Shape::line(
                                vec![c + vec2(-5., 0.), c + vec2(-1., 4.), c + vec2(5., -4.)],
                                pen,
                            ));
                        }
                        ui.label(RichText::new(&self.status).color(color));
                    });
                }
                if self.project.is_some() {
                    ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| self.editor(ui, ctx));
                } else {
                    self.launcher(ui, ctx);
                }
            });
        if self.project.is_some() {
            Area::new(Id::new("resize grip"))
                .anchor(Align2::RIGHT_BOTTOM, Vec2::ZERO)
                .show(ctx, |ui| {
                    let (r, response) = ui.allocate_exact_size(vec2(22., 22.), Sense::drag());
                    for row in 0..3 {
                        for col in 0..=row {
                            ui.painter().circle_filled(
                                pos2(
                                    r.right() - 5. - col as f32 * 5.,
                                    r.top() + 7. + row as f32 * 5.,
                                ),
                                1.5,
                                ui.visuals().weak_text_color(),
                            );
                        }
                    }
                    if response.drag_started() {
                        ctx.send_viewport_cmd(ViewportCommand::BeginResize(
                            ResizeDirection::SouthEast,
                        ));
                    }
                });
        }
        self.dialogs(ctx);
    }
}
