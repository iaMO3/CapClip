use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Media {
    pub path: PathBuf,
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: f64,
    pub video: bool,
    pub audio: bool,
}
impl Media {
    pub fn name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    pub start: f64,
    pub end: f64,
    pub speed: f64,
    pub volume: f64,
    pub muted: bool,
    pub gap: bool,
    pub removed: bool,
}
impl Piece {
    pub fn new(start: f64, end: f64) -> Self {
        Self {
            start,
            end,
            speed: 1.0,
            volume: 1.0,
            muted: false,
            gap: false,
            removed: false,
        }
    }
    pub fn duration(&self) -> f64 {
        if self.removed {
            0.0
        } else {
            ((self.end - self.start) / self.speed).max(0.0)
        }
    }
    pub fn plain(&self) -> bool {
        !self.gap
            && !self.removed
            && !self.muted
            && (self.volume - 1.0).abs() < 0.001
            && (self.speed - 1.0).abs() < 0.001
    }
}
#[derive(Debug, Clone, PartialEq)]
pub struct Music {
    pub path: PathBuf,
    pub offset: f64,
    pub length: f64,
    pub volume: f64,
}
#[derive(Debug, Clone)]
pub struct Edit {
    pub range_start: f64,
    pub range_end: f64,
    pub pieces: Vec<Piece>,
    pub music: Vec<Music>,
    pub loop_music: bool,
    pub fade_in: bool,
    pub fade_out: bool,
    pub fast: bool,
    pub selection: Vec<usize>,
    pub cursor: f64,
}
impl Edit {
    pub fn new(duration: f64) -> Self {
        Self {
            range_start: 0.0,
            range_end: duration,
            pieces: vec![Piece::new(0.0, duration)],
            music: vec![],
            loop_music: false,
            fade_in: false,
            fade_out: false,
            fast: true,
            selection: vec![0],
            cursor: 0.0,
        }
    }
    pub fn duration(&self) -> f64 {
        self.pieces.iter().map(Piece::duration).sum()
    }
    pub fn locate(&self, time: f64) -> Option<(usize, f64)> {
        let mut at = 0.0;
        let mut last = None;
        for (i, p) in self.pieces.iter().enumerate().filter(|(_, p)| !p.removed) {
            let end = at + p.duration();
            if time < end {
                return Some((i, (time - at).clamp(0., p.duration())));
            }
            last = Some((i, p.duration()));
            at = end;
        }
        last
    }
    pub fn source_at(&self, time: f64) -> Option<(f64, bool)> {
        let (i, local) = self.locate(time)?;
        let p = &self.pieces[i];
        Some(((p.start + local * p.speed).min(p.end), p.gap))
    }
    pub fn time_for_source(&self, time: f64) -> f64 {
        let mut at = 0.0;
        for p in &self.pieces {
            if time >= p.start && time <= p.end {
                return if p.removed {
                    at
                } else {
                    at + (time - p.start) / p.speed
                };
            }
            at += p.duration();
        }
        if time <= self.range_start {
            0.0
        } else {
            self.duration()
        }
    }
    pub fn clamp_cursor(&mut self) {
        self.cursor = self.cursor.clamp(0.0, self.duration());
        self.selection.retain(|i| *i < self.pieces.len());
        if self.selection.is_empty() && !self.pieces.is_empty() {
            self.selection
                .push(self.locate(self.cursor).map_or(0, |v| v.0));
        }
    }
    pub fn trim(&mut self, start: f64, end: f64) {
        let previous_start = self.range_start;
        let previous_end = self.range_end;
        let old_time = self.source_at(self.cursor).map_or(start, |v| v.0);
        let mut pieces = Vec::new();
        if start < previous_start {
            pieces.push(Piece::new(start, end.min(previous_start)));
        }
        for piece in &self.pieces {
            let mut next = piece.clone();
            next.start = next.start.max(start);
            next.end = next.end.min(end);
            if next.end - next.start > 0.001 {
                pieces.push(next);
            }
        }
        if end > previous_end {
            pieces.push(Piece::new(start.max(previous_end), end));
        }
        if pieces.is_empty() || pieces.iter().all(|p| p.removed || p.gap) {
            pieces = vec![Piece::new(start, end)];
        }
        self.range_start = start;
        self.range_end = end;
        self.pieces = pieces;
        self.selection = vec![];
        self.cursor = self.time_for_source(old_time.clamp(start, end));
        self.clamp_cursor();
    }
    pub fn align_music(&mut self) {
        let mut next = self.music.first().map_or(0., |m| m.offset);
        for song in &mut self.music {
            song.offset = next;
            next += song.length;
        }
    }
    pub fn trim_piece(
        &mut self,
        index: usize,
        start_edge: bool,
        delta: f64,
        media_duration: f64,
    ) -> bool {
        let Some(piece) = self.pieces.get_mut(index) else {
            return false;
        };
        let shift = delta * piece.speed;
        let old = piece.clone();
        if start_edge {
            piece.start = (piece.start + shift).clamp(0., (piece.end - 0.025).max(0.));
        } else {
            piece.end = (piece.end + shift)
                .clamp((piece.start + 0.025).min(media_duration), media_duration);
        }
        let changed = *piece != old;
        if changed {
            self.clamp_cursor();
        }
        changed
    }
    pub fn split(&mut self) -> bool {
        let Some((i, local)) = self.locate(self.cursor) else {
            return false;
        };
        let p = self.pieces[i].clone();
        if local < 0.03 || p.duration() - local < 0.03 {
            return false;
        }
        let point = p.start + local * p.speed;
        let mut a = p.clone();
        a.end = point;
        let mut b = p;
        b.start = point;
        self.pieces.splice(i..=i, [a, b]);
        self.selection = vec![i + 1];
        true
    }
    pub fn delete(&mut self, close: bool) -> bool {
        let mut changed = false;
        for &i in &self.selection {
            if i >= self.pieces.len() {
                continue;
            }
            let kept = self.pieces.iter().filter(|p| !p.removed && !p.gap).count();
            let p = &mut self.pieces[i];
            if p.removed {
                p.removed = false;
                p.gap = false;
                changed = true;
            } else if p.gap {
                p.removed = true;
                p.gap = false;
                changed = true;
            } else if kept > 1 {
                p.removed = close;
                p.gap = !close;
                changed = true;
            }
        }
        self.clamp_cursor();
        changed
    }
    pub fn fast_eligible(&self) -> bool {
        let mut active = self.pieces.iter().filter(|p| !p.removed);
        active.next().is_some_and(Piece::plain)
            && active.next().is_none()
            && self.music.is_empty()
            && !self.fade_in
            && !self.fade_out
    }
    pub fn remove_silence(&mut self, intervals: &[(f64, f64)]) -> bool {
        let mut new = Vec::new();
        for p in &self.pieces {
            if p.gap || p.removed {
                new.push(p.clone());
                continue;
            }
            let mut cursor = p.start;
            for &(a, b) in intervals {
                let a = a.clamp(p.start, p.end);
                let b = b.clamp(p.start, p.end);
                if b <= cursor || b <= a {
                    continue;
                }
                if a > cursor + 0.015 {
                    let mut q = p.clone();
                    q.start = cursor;
                    q.end = a;
                    new.push(q);
                }
                let mut removed = p.clone();
                removed.start = cursor.max(a);
                removed.end = b;
                removed.removed = true;
                if removed.end > removed.start {
                    new.push(removed);
                }
                cursor = cursor.max(b);
            }
            if p.end > cursor + 0.015 {
                let mut q = p.clone();
                q.start = cursor;
                new.push(q);
            }
        }
        if new.is_empty() || new.iter().all(|p| p.removed || p.gap) || new == self.pieces {
            return false;
        }
        self.pieces = new;
        self.selection = vec![];
        self.clamp_cursor();
        true
    }
    pub fn tail(&self, cursor: f64) -> Vec<Piece> {
        let Some((i, offset)) = self.locate(cursor) else {
            return vec![];
        };
        let mut pieces = self.pieces[i..].to_vec();
        if let Some(p) = pieces.first_mut() {
            p.start = (p.start + offset * p.speed).min(p.end);
        }
        pieces.retain(|p| p.duration() > 0.001);
        pieces
    }
}

pub struct Project {
    pub media: Media,
    pub edit: Edit,
    pub past: Vec<Edit>,
    pub future: Vec<Edit>,
}
impl Project {
    pub fn new(media: Media) -> Self {
        let edit = Edit::new(media.duration);
        Self {
            media,
            edit,
            past: vec![],
            future: vec![],
        }
    }
    pub fn remember(&mut self) {
        if self.past.len() >= 100 {
            self.past.remove(0);
        }
        self.past.push(self.edit.clone());
        self.future.clear();
    }
    pub fn undo(&mut self) -> bool {
        if let Some(previous) = self.past.pop() {
            self.future
                .push(std::mem::replace(&mut self.edit, previous));
            true
        } else {
            false
        }
    }
    pub fn redo(&mut self) -> bool {
        if let Some(next) = self.future.pop() {
            self.past.push(std::mem::replace(&mut self.edit, next));
            true
        } else {
            false
        }
    }
    pub fn split(&mut self) -> bool {
        let mut next = self.edit.clone();
        if next.split() {
            self.remember();
            self.edit = next;
            true
        } else {
            false
        }
    }
    pub fn delete(&mut self, close: bool) -> bool {
        let mut next = self.edit.clone();
        if next.delete(close) {
            self.remember();
            self.edit = next;
            true
        } else {
            false
        }
    }
    pub fn silence(&mut self, intervals: &[(f64, f64)]) -> bool {
        let mut next = self.edit.clone();
        if next.remove_silence(intervals) {
            self.remember();
            self.edit = next;
            true
        } else {
            false
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edits_map_source_time_and_split() {
        let mut e = Edit::new(12.);
        e.trim(2., 10.);
        e.cursor = 3.;
        assert!(e.split());
        assert_eq!(e.pieces.len(), 2);
        assert_eq!(e.source_at(3.5), Some((5.5, false)));
        e.selection = vec![0];
        assert!(e.delete(true));
        assert_eq!(e.duration(), 5.);
        assert_eq!(e.source_at(0.), Some((5., false)));
    }
    #[test]
    fn gaps_speed_and_silence() {
        let mut e = Edit::new(10.);
        e.cursor = 4.;
        assert!(e.split());
        e.selection = vec![0];
        assert!(e.delete(false));
        assert!(e.source_at(1.).unwrap().1);
        e.pieces[1].speed = 2.;
        assert_eq!(e.duration(), 7.);
        assert!(e.remove_silence(&[(6., 8.)]));
        assert_eq!(e.duration(), 6.);
    }
}
