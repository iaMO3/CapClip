use crate::media::{Frame, unique_output};
use anyhow::{Context, Result};
use image::{Rgba, RgbaImage};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DrawTool {
    Select,
    #[default]
    Pen,
    Arrow,
    Box,
    Highlight,
    Text,
    Number,
}
#[derive(Clone)]
pub struct Stroke {
    pub points: Vec<[f32; 2]>,
    pub color: [u8; 4],
    pub width: f32,
    pub tool: DrawTool,
    pub text: String,
}
impl Stroke {
    pub fn segments(&self, w: f32, h: f32) -> Vec<([f32; 2], [f32; 2])> {
        let scaled = |p: [f32; 2]| [p[0] * w, p[1] * h];
        let Some(&first) = self.points.first() else {
            return vec![];
        };
        let a = scaled(first);
        let b = scaled(*self.points.last().unwrap());
        match self.tool {
            DrawTool::Box => {
                let c = [b[0], a[1]];
                let d = [a[0], b[1]];
                vec![(a, c), (c, b), (b, d), (d, a)]
            }
            DrawTool::Arrow => {
                let dx = b[0] - a[0];
                let dy = b[1] - a[1];
                let length = dx.hypot(dy).max(1.);
                let ux = dx / length;
                let uy = dy / length;
                let head = (self.width * w / 650. * 4.).clamp(8., length * 0.45 + 8.);
                let c = [
                    b[0] - ux * head + uy * head * 0.5,
                    b[1] - uy * head - ux * head * 0.5,
                ];
                let d = [
                    b[0] - ux * head - uy * head * 0.5,
                    b[1] - uy * head + ux * head * 0.5,
                ];
                vec![(a, b), (c, b), (b, d)]
            }
            DrawTool::Pen | DrawTool::Highlight => {
                if self.points.len() == 1 {
                    vec![(a, a)]
                } else {
                    self.points
                        .windows(2)
                        .map(|p| (scaled(p[0]), scaled(p[1])))
                        .collect()
                }
            }
            _ => vec![],
        }
    }
}
#[derive(Clone)]
pub struct Mark {
    pub path: PathBuf,
    pub note: String,
    pub source_time: f64,
}
pub struct Annotation {
    pub frame: Frame,
    pub strokes: Vec<Stroke>,
    pub note: String,
    pub source_time: f64,
    pub color: [u8; 4],
    pub width: f32,
    pub tool: DrawTool,
    pub selected: Option<usize>,
    pub text: String,
    pub past: Vec<Vec<Stroke>>,
    pub future: Vec<Vec<Stroke>>,
    pub drag_last: Option<[f32; 2]>,
    pub resize: Option<([f32; 2], [f32; 2], Vec<[f32; 2]>)>,
}
impl Annotation {
    pub fn new(frame: Frame) -> Self {
        Self {
            frame,
            strokes: vec![],
            note: String::new(),
            source_time: 0.,
            color: [85, 138, 199, 255],
            width: 4.0,
            tool: DrawTool::Pen,
            selected: None,
            text: String::new(),
            past: vec![],
            future: vec![],
            drag_last: None,
            resize: None,
        }
    }
}
impl Annotation {
    pub fn remember(&mut self) {
        self.past.push(self.strokes.clone());
        self.future.clear();
    }
    pub fn undo(&mut self) {
        if let Some(strokes) = self.past.pop() {
            self.future
                .push(std::mem::replace(&mut self.strokes, strokes));
            self.selected = None;
        }
    }
    pub fn redo(&mut self) {
        if let Some(strokes) = self.future.pop() {
            self.past
                .push(std::mem::replace(&mut self.strokes, strokes));
            self.selected = None;
        }
    }
    pub fn select_at(&mut self, point: [f32; 2]) {
        self.selected = self
            .strokes
            .iter()
            .enumerate()
            .rev()
            .find(|(_, stroke)| {
                let (mut minx, mut miny, mut maxx, mut maxy) = (1.0_f32, 1.0_f32, 0.0_f32, 0.0_f32);
                for p in &stroke.points {
                    minx = minx.min(p[0]);
                    miny = miny.min(p[1]);
                    maxx = maxx.max(p[0]);
                    maxy = maxy.max(p[1]);
                }
                point[0] >= minx - 0.035
                    && point[0] <= maxx + 0.035
                    && point[1] >= miny - 0.035
                    && point[1] <= maxy + 0.035
            })
            .map(|(i, _)| i);
    }
    pub fn begin(&mut self, point: [f32; 2]) {
        if self.tool == DrawTool::Select {
            self.resize = None;
            let prior = self.selected;
            if let Some(index) = prior {
                let stroke = &self.strokes[index];
                if stroke.points.len() > 1 {
                    let mut low = [1.0_f32, 1.0_f32];
                    let mut high = [0.0_f32, 0.0_f32];
                    for p in &stroke.points {
                        for i in 0..2 {
                            low[i] = low[i].min(p[i]);
                            high[i] = high[i].max(p[i]);
                        }
                    }
                    for (handle, opposite) in [
                        (low, high),
                        (high, low),
                        ([low[0], high[1]], [high[0], low[1]]),
                        ([high[0], low[1]], [low[0], high[1]]),
                    ] {
                        if (point[0] - handle[0]).abs() < 0.025
                            && (point[1] - handle[1]).abs() < 0.025
                        {
                            self.resize = Some((handle, opposite, stroke.points.clone()));
                            break;
                        }
                    }
                }
            }
            if self.resize.is_none() {
                self.select_at(point);
            }
            if self.selected.is_some() {
                self.remember();
            }
            self.drag_last = Some(point);
            return;
        }
        self.remember();
        let mut color = self.color;
        let text = if self.tool == DrawTool::Number {
            (self
                .strokes
                .iter()
                .filter(|s| s.tool == DrawTool::Number)
                .count()
                + 1)
            .to_string()
        } else if self.tool == DrawTool::Text {
            self.text.clone()
        } else {
            String::new()
        };
        let width = if self.tool == DrawTool::Highlight {
            color[3] = 100;
            self.width * 3.0
        } else {
            self.width
        };
        self.strokes.push(Stroke {
            points: vec![point],
            color,
            width,
            tool: self.tool,
            text,
        });
        self.selected = Some(self.strokes.len() - 1);
        self.drag_last = Some(point);
    }
    pub fn drag(&mut self, point: [f32; 2]) {
        if let Some(i) = self.selected {
            if let Some(stroke) = self.strokes.get_mut(i) {
                if self.tool == DrawTool::Select {
                    if let Some((handle, opposite, original)) = &self.resize {
                        for (p, source) in stroke.points.iter_mut().zip(original) {
                            for i in 0..2 {
                                let span = handle[i] - opposite[i];
                                if span.abs() > 0.0001 {
                                    p[i] = (opposite[i]
                                        + (source[i] - opposite[i]) * (point[i] - opposite[i])
                                            / span)
                                        .clamp(0., 1.);
                                }
                            }
                        }
                    } else if let Some(last) = self.drag_last {
                        let delta = [point[0] - last[0], point[1] - last[1]];
                        for p in &mut stroke.points {
                            p[0] = (p[0] + delta[0]).clamp(0., 1.);
                            p[1] = (p[1] + delta[1]).clamp(0., 1.);
                        }
                    }
                } else if matches!(self.tool, DrawTool::Pen | DrawTool::Highlight) {
                    stroke.points.push(point);
                } else if matches!(self.tool, DrawTool::Arrow | DrawTool::Box) {
                    if stroke.points.len() == 1 {
                        stroke.points.push(point);
                    } else {
                        stroke.points[1] = point;
                    }
                }
            }
        }
        self.drag_last = Some(point);
    }
    pub fn save(&self, original: &Path) -> Result<Mark> {
        let mut image = RgbaImage::from_raw(
            self.frame.width,
            self.frame.height,
            self.frame.pixels.clone(),
        )
        .context("Invalid frame buffer")?;
        let w = image.width();
        let h = image.height();
        for stroke in &self.strokes {
            let radius = (stroke.width * w as f32 / 650.).max(1.) / 2.;
            if matches!(stroke.tool, DrawTool::Text | DrawTool::Number) {
                if let Some(p) = stroke.points.first() {
                    let size = (18. * w as f32 / 650.).max(12.) as i32;
                    let x = (p[0] * w as f32).round() as i32;
                    let y = (p[1] * h as f32).round() as i32;
                    if stroke.tool == DrawTool::Number {
                        dot(
                            &mut image,
                            x as f32 + size as f32 / 2.,
                            y as f32 + size as f32 / 2.,
                            size as f32 * 0.7,
                            stroke.color,
                        );
                    }
                    let color = if stroke.tool == DrawTool::Number {
                        [255, 255, 255, 255]
                    } else {
                        stroke.color
                    };
                    let text = render_text(&stroke.text, (w as i32 - x).max(size), size, color)?;
                    image::imageops::overlay(&mut image, &text, x as i64, y as i64);
                }
            } else if stroke.tool == DrawTool::Highlight {
                let mut layer = RgbaImage::new(w, h);
                let mut color = stroke.color;
                color[3] = 255;
                for (a, b) in stroke.segments(w as f32, h as f32) {
                    line(&mut layer, a, b, radius, color);
                }
                for pixel in layer.pixels_mut() {
                    if pixel.0[3] != 0 {
                        pixel.0[3] = stroke.color[3];
                    }
                }
                image::imageops::overlay(&mut image, &layer, 0, 0);
            } else {
                for (a, b) in stroke.segments(w as f32, h as f32) {
                    line(&mut image, a, b, radius, stroke.color);
                }
            }
        }
        let path = unique_output(original, "frame", "png");
        image.save(&path)?;
        if !self.note.trim().is_empty() {
            let mut note = path.clone();
            note.set_extension("txt");
            fs::write(note, &self.note)?;
        }
        let metadata = serde_json::json!({"note":self.note,"source_time":self.source_time});
        fs::write(
            path.with_extension("capclip.json"),
            serde_json::to_vec(&metadata)?,
        )?;
        Ok(Mark {
            path,
            note: self.note.clone(),
            source_time: self.source_time,
        })
    }
}
pub fn load_marks(source: &Path) -> Vec<Mark> {
    let stem = source.file_stem().unwrap_or_default().to_string_lossy();
    let prefix = format!("{stem}_frame");
    let mut marks = Vec::new();
    if let Some(dir) = source.parent() {
        if let Ok(entries) = fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                if !(name.starts_with(&prefix) && name.ends_with(".capclip.json")) {
                    continue;
                }
                let png =
                    path.with_file_name(name.trim_end_matches(".capclip.json").to_owned() + ".png");
                if !png.is_file() {
                    continue;
                }
                if let Ok(data) = fs::read(&path) {
                    if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&data) {
                        marks.push(Mark {
                            path: png,
                            note: value["note"].as_str().unwrap_or("").into(),
                            source_time: value["source_time"].as_f64().unwrap_or(0.),
                        });
                    }
                }
            }
        }
    }
    marks.sort_by(|a, b| a.source_time.total_cmp(&b.source_time));
    marks
}
pub fn save_pngs(marks: &[Mark], original: &Path) -> Result<PathBuf> {
    let dir = original.parent().unwrap_or(Path::new("."));
    let stem = original.file_stem().unwrap_or_default().to_string_lossy();
    let mut n = 1;
    let out = loop {
        let path = dir.join(if n == 1 {
            format!("{stem}_marked_frames")
        } else {
            format!("{stem}_marked_frames ({n})")
        });
        match fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    for (i, mark) in marks.iter().enumerate() {
        let path = out.join(format!("frame_{:03}.png", i + 1));
        fs::copy(&mark.path, &path)?;
        if !mark.note.is_empty() {
            fs::write(path.with_extension("txt"), &mark.note)?;
        }
    }
    Ok(out)
}
#[cfg(windows)]
pub fn recycle_mark(mark: &Mark) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    #[repr(C)]
    struct Operation {
        hwnd: *mut core::ffi::c_void,
        operation: u32,
        from: *const u16,
        to: *const u16,
        flags: u16,
        aborted: i32,
        mappings: *mut core::ffi::c_void,
        title: *const u16,
    }
    #[link(name = "shell32")]
    unsafe extern "system" {
        fn SHFileOperationW(operation: *mut Operation) -> i32;
    }
    let paths = [
        mark.path.clone(),
        mark.path.with_extension("txt"),
        mark.path.with_extension("capclip.json"),
    ];
    let mut list = Vec::<u16>::new();
    for path in paths.iter().filter(|p| p.exists()) {
        list.extend(path.as_os_str().encode_wide());
        list.push(0);
    }
    list.push(0);
    let mut operation = Operation {
        hwnd: std::ptr::null_mut(),
        operation: 3,
        from: list.as_ptr(),
        to: std::ptr::null(),
        flags: 0x40 | 0x10 | 0x04,
        aborted: 0,
        mappings: std::ptr::null_mut(),
        title: std::ptr::null(),
    };
    let code = unsafe { SHFileOperationW(&mut operation) };
    if code != 0 || operation.aborted != 0 {
        anyhow::bail!("Could not move the marked frame to the Recycle Bin.")
    }
    Ok(())
}
#[cfg(not(windows))]
pub fn recycle_mark(_mark: &Mark) -> Result<()> {
    anyhow::bail!("The Recycle Bin is unavailable.")
}
fn dot(im: &mut RgbaImage, x: f32, y: f32, r: f32, color: [u8; 4]) {
    let w = im.width() as i32;
    let h = im.height() as i32;
    for yy in ((y - r).floor() as i32).max(0)..=((y + r).ceil() as i32).min(h - 1) {
        for xx in ((x - r).floor() as i32).max(0)..=((x + r).ceil() as i32).min(w - 1) {
            if (xx as f32 - x).powi(2) + (yy as f32 - y).powi(2) <= r * r {
                let pixel = im.get_pixel_mut(xx as u32, yy as u32);
                let alpha = color[3] as u32;
                for i in 0..3 {
                    pixel.0[i] =
                        ((pixel.0[i] as u32 * (255 - alpha) + color[i] as u32 * alpha) / 255) as u8;
                }
                pixel.0[3] = 255;
            }
        }
    }
}
fn line(im: &mut RgbaImage, a: [f32; 2], b: [f32; 2], r: f32, color: [u8; 4]) {
    let dx = b[0] - a[0];
    let dy = b[1] - a[1];
    let steps = (dx.hypot(dy) * 1.5).ceil().max(1.) as usize;
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        dot(im, a[0] + dx * t, a[1] + dy * t, r, color);
    }
}

#[cfg(windows)]
fn render_text(text: &str, width: i32, size: i32, color: [u8; 4]) -> Result<RgbaImage> {
    use std::{ffi::c_void, ptr};
    #[repr(C)]
    struct RectW {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[repr(C)]
    struct BitmapHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        depth: u16,
        compression: u32,
        image_size: u32,
        x: i32,
        y: i32,
        used: u32,
        important: u32,
    }
    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn CreateFontW(
            height: i32,
            width: i32,
            escape: i32,
            orientation: i32,
            weight: i32,
            italic: u32,
            underline: u32,
            strike: u32,
            charset: u32,
            out: u32,
            clip: u32,
            quality: u32,
            pitch: u32,
            face: *const u16,
        ) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, obj: *mut c_void) -> *mut c_void;
        fn DeleteObject(obj: *mut c_void) -> i32;
        fn CreateDIBSection(
            hdc: *mut c_void,
            header: *const BitmapHeader,
            usage: u32,
            bits: *mut *mut c_void,
            section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
        fn SetBkColor(hdc: *mut c_void, color: u32) -> u32;
        fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
        fn GdiFlush() -> i32;
    }
    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawTextW(
            hdc: *mut c_void,
            text: *const u16,
            count: i32,
            rect: *mut RectW,
            flags: u32,
        ) -> i32;
    }
    let width = width.clamp(1, 8192);
    let size = size.clamp(8, 200);
    let chars: Vec<u16> = text.encode_utf16().collect();
    if chars.is_empty() {
        return Ok(RgbaImage::new(width as u32, 1));
    }
    let face: Vec<u16> = "Segoe UI".encode_utf16().chain([0]).collect();
    unsafe {
        let dc = CreateCompatibleDC(ptr::null_mut());
        if dc.is_null() {
            anyhow::bail!("Could not start Windows text renderer.")
        }
        let font = CreateFontW(-size, 0, 0, 0, 500, 0, 0, 0, 1, 0, 0, 4, 0, face.as_ptr());
        if font.is_null() {
            DeleteDC(dc);
            anyhow::bail!("Could not open the system font.")
        }
        let old_font = SelectObject(dc, font);
        let mut rect = RectW {
            left: 0,
            top: 0,
            right: width,
            bottom: 0,
        };
        let flags = 0x10 | 0x800;
        DrawTextW(
            dc,
            chars.as_ptr(),
            chars.len() as i32,
            &mut rect,
            flags | 0x400,
        );
        let height = rect.bottom.max(size + 2).min(8192);
        let header = BitmapHeader {
            size: 40,
            width,
            height: -height,
            planes: 1,
            depth: 32,
            compression: 0,
            image_size: 0,
            x: 0,
            y: 0,
            used: 0,
            important: 0,
        };
        let mut bits = ptr::null_mut();
        let bitmap = CreateDIBSection(dc, &header, 0, &mut bits, ptr::null_mut(), 0);
        if bitmap.is_null() || bits.is_null() {
            SelectObject(dc, old_font);
            DeleteObject(font);
            DeleteDC(dc);
            anyhow::bail!("Could not render annotation text.")
        }
        let old_bitmap = SelectObject(dc, bitmap);
        let pixels = std::slice::from_raw_parts_mut(
            bits as *mut u8,
            (width as usize) * (height as usize) * 4,
        );
        pixels.fill(0);
        SetTextColor(dc, 0x00FFFFFF);
        SetBkColor(dc, 0);
        SetBkMode(dc, 1);
        let mut render_rect = RectW {
            left: 0,
            top: 0,
            right: width,
            bottom: height,
        };
        DrawTextW(
            dc,
            chars.as_ptr(),
            chars.len() as i32,
            &mut render_rect,
            flags,
        );
        GdiFlush();
        let mut out = RgbaImage::new(width as u32, height as u32);
        for (pixel, src) in out.pixels_mut().zip(pixels.chunks_exact(4)) {
            let mask = src[0].max(src[1]).max(src[2]) as u32;
            *pixel = Rgba([
                color[0],
                color[1],
                color[2],
                (mask * color[3] as u32 / 255) as u8,
            ]);
        }
        SelectObject(dc, old_bitmap);
        DeleteObject(bitmap);
        SelectObject(dc, old_font);
        DeleteObject(font);
        DeleteDC(dc);
        Ok(out)
    }
}
#[cfg(not(windows))]
fn render_text(_text: &str, _width: i32, _size: i32, _color: [u8; 4]) -> Result<RgbaImage> {
    anyhow::bail!("The Windows text renderer is unavailable.")
}
/// Writes marked images as one-page-per-frame PDF with each note below its frame.
pub fn save_pdf(marks: &[Mark], original: &Path) -> Result<PathBuf> {
    if marks.is_empty() {
        anyhow::bail!("No marked frames");
    }
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        vec![],
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec(),
    ];
    let mut kids = vec![];
    for mark in marks {
        let im = image::open(&mark.path)?.to_rgb8();
        let width = im.width();
        let height = im.height();
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 90).encode_image(&im)?;
        let image_id = objects.len() + 1;
        let image_obj = format!(
            "<< /Type /XObject /Subtype /Image /Width {width} /Height {height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            jpg.len()
        );
        let mut obj = image_obj.into_bytes();
        obj.extend(jpg);
        obj.extend(b"\nendstream");
        objects.push(obj);
        let page_width = 720f32;
        let image_height = page_width * height as f32 / width as f32;
        let note_text = format!("{}\n{}", format!("{:.1} s", mark.source_time), mark.note);
        let text = render_text(&note_text, 676, 16, [25, 36, 48, 255])?;
        let note_height = text.height() + 28;
        let mut note_image = RgbaImage::from_pixel(720, note_height, Rgba([255, 255, 255, 255]));
        image::imageops::overlay(&mut note_image, &text, 22, 14);
        let mut note_jpeg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut note_jpeg, 94)
            .encode_image(&image::DynamicImage::ImageRgba8(note_image).to_rgb8())?;
        let note_id = objects.len() + 1;
        let mut note_obj=format!("<< /Type /XObject /Subtype /Image /Width 720 /Height {note_height} /ColorSpace /DeviceRGB /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",note_jpeg.len()).into_bytes();
        note_obj.extend(note_jpeg);
        note_obj.extend(b"\nendstream");
        objects.push(note_obj);
        let page_height = image_height + note_height as f32;
        let content = format!(
            "q {page_width} 0 0 {image_height} 0 {note_height} cm /Im0 Do Q\nq {page_width} 0 0 {note_height} 0 0 cm /Note Do Q"
        );
        let content_id = objects.len() + 1;
        objects.push(
            format!(
                "<< /Length {} >>\nstream\n{content}\nendstream",
                content.len()
            )
            .into_bytes(),
        );
        let page_id = objects.len() + 1;
        objects.push(format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_width} {page_height}] /Resources << /XObject << /Im0 {image_id} 0 R /Note {note_id} 0 R >> >> /Contents {content_id} 0 R >>").into_bytes());
        kids.push(format!("{page_id} 0 R"));
    }
    objects[1] = format!(
        "<< /Type /Pages /Kids [{}] /Count {} >>",
        kids.join(" "),
        kids.len()
    )
    .into_bytes();
    let mut pdf = b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = vec![0usize];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend(obj);
        pdf.extend(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
    for offset in offsets.iter().skip(1) {
        pdf.extend(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );
    let output = unique_output(original, "marked_frames", "pdf");
    fs::write(&output, pdf)?;
    Ok(output)
}
