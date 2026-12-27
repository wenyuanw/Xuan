//! Opt-in, session-local assistance. A sweep owns a separate decoder and
//! discards the pixels after measuring each photo. Never modifies a Review.
mod eyes;
mod signal;
pub use eyes::Portrait;

use crate::{
    catalog::Catalog,
    decode::{Decoder, Level},
    metadata::Info,
    order::capture_seconds,
    task::Control,
};
use signal::Signature;
use std::{
    collections::HashMap,
    ops::Range,
    sync::atomic::{AtomicUsize, Ordering},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    All,
    Exif,
    Bursts,
    Similar,
    Copies,
    Eyes,
    Soft,
    Dark,
    Bright,
    Best,
    Burst(usize),
    Match(usize),
}
impl View {
    pub fn title(self) -> &'static str {
        match self {
            Self::All => "全部照片",
            Self::Exif => "参数筛选",
            Self::Bursts => "连拍组",
            Self::Similar => "相似组",
            Self::Copies => "相同预览",
            Self::Eyes => "疑似闭眼",
            Self::Soft => "疑似模糊",
            Self::Dark => "暗部偏多",
            Self::Bright => "高光偏多",
            Self::Best => "推荐照片",
            Self::Burst(_) => "连拍组内",
            Self::Match(_) => "相似组内",
        }
    }
    pub fn parent(self) -> Self {
        match self {
            Self::Burst(_) => Self::Bursts,
            Self::Match(_) => Self::Similar,
            _ => Self::All,
        }
    }
    pub fn inside_group(self) -> bool {
        matches!(self, Self::Burst(_) | Self::Match(_))
    }
    pub fn grouped(self) -> bool {
        matches!(self, Self::Bursts | Self::Similar)
    }
}

#[derive(Debug, Clone)]
pub struct Quality {
    pub portrait: Portrait,
    pub sharpness: Option<u8>,
    pub brightness: u8,
    /// Per mille of pixels clipped near each endpoint.
    pub shadows: u16,
    pub highlights: u16,
    pub histogram: [u8; 64],
}

impl Quality {
    pub fn dark(&self) -> bool {
        self.brightness < 44 || (self.shadows > 150 && self.brightness < 82) || self.shadows > 460
    }
    pub fn bright(&self) -> bool {
        self.brightness > 218
            || (self.highlights > 150 && self.brightness > 166)
            || self.highlights > 460
    }
    pub fn soft(&self) -> bool {
        self.sharpness.is_some_and(|s| s < 28)
    }
    pub fn score(&self) -> i32 {
        let detail = i32::from(self.sharpness.unwrap_or(0));
        let clipping = i32::from(self.shadows + self.highlights) / 16;
        detail * 2
            - clipping
            - if self.portrait.closed { 80 } else { 0 }
            - if self.dark() || self.bright() { 25 } else { 0 }
    }
}

#[derive(Debug)]
pub struct Group {
    pub ids: Vec<usize>,
    pub best: usize,
}
#[derive(Default)]
pub struct Report {
    pub photos: Vec<Option<Quality>>,
    pub eyes_available: bool,
    pub portraits: usize,
    pub bursts: Vec<Group>,
    pub similar: Vec<Group>,
    pub copies: Vec<bool>,
    burst_id: Vec<Option<usize>>,
    similar_id: Vec<Option<usize>>,
    pub elapsed: std::time::Duration,
}

impl Report {
    pub fn analysed(&self) -> usize {
        self.photos.iter().flatten().count()
    }
    pub fn quality(&self, id: usize) -> Option<&Quality> {
        self.photos.get(id)?.as_ref()
    }
    pub fn group(&self, view: View) -> Option<&Group> {
        match view {
            View::Burst(i) => self.bursts.get(i),
            View::Match(i) => self.similar.get(i),
            _ => None,
        }
    }
    pub fn group_of(&self, id: usize, similar: bool) -> Option<View> {
        if similar {
            self.similar_id.get(id).copied().flatten().map(View::Match)
        } else {
            self.burst_id.get(id).copied().flatten().map(View::Burst)
        }
    }
    pub fn best(&self, group: &Group, bounds: &Range<usize>) -> Option<usize> {
        if bounds.contains(&group.best) {
            return Some(group.best);
        }
        winner(
            &self.photos,
            group.ids.iter().copied().filter(|i| bounds.contains(i)),
        )
    }
    pub fn preferred(&self, id: usize) -> bool {
        [false, true].into_iter().any(|sim| {
            self.group_of(id, sim)
                .and_then(|v| self.group(v))
                .is_some_and(|g| g.best == id)
        })
    }
    pub fn select(&self, view: View, bounds: Range<usize>) -> Vec<bool> {
        let mut mask = vec![false; self.photos.len()];
        if let Some(group) = self.group(view) {
            for &id in &group.ids {
                mask[id] = bounds.contains(&id);
            }
        } else if view.grouped() || view == View::Best {
            let groups = if view == View::Similar {
                &self.similar
            } else {
                &self.bursts
            };
            for group in groups {
                if group
                    .ids
                    .iter()
                    .filter(|id| bounds.contains(id))
                    .take(2)
                    .count()
                    > 1
                    && let Some(i) = self.best(group, &bounds)
                {
                    mask[i] = true
                }
            }
            if view == View::Best {
                for group in &self.similar {
                    if !group.ids.iter().any(|&i| mask[i])
                        && group
                            .ids
                            .iter()
                            .filter(|i| bounds.contains(i))
                            .take(2)
                            .count()
                            > 1
                        && let Some(i) = self.best(group, &bounds)
                    {
                        mask[i] = true;
                    }
                }
            }
        } else {
            for id in bounds {
                mask[id] = match view {
                    View::All => true,
                    View::Copies => self.copies[id],
                    View::Soft => self.quality(id).is_some_and(|q| q.soft()),
                    View::Eyes => self.quality(id).is_some_and(|q| q.portrait.closed),
                    View::Dark => self.quality(id).is_some_and(|q| q.dark()),
                    View::Bright => self.quality(id).is_some_and(|q| q.bright()),
                    _ => false,
                }
            }
        }
        mask
    }
}

fn winner(photos: &[Option<Quality>], ids: impl Iterator<Item = usize>) -> Option<usize> {
    ids.max_by_key(|&i| {
        (
            photos[i].as_ref().map_or(i32::MIN, Quality::score),
            std::cmp::Reverse(i),
        )
    })
}
fn groups(photos: &[Option<Quality>], sets: Vec<Vec<usize>>) -> (Vec<Group>, Vec<Option<usize>>) {
    let mut map = vec![None; photos.len()];
    let mut groups = Vec::new();
    for ids in sets.into_iter().filter(|g| g.len() > 1) {
        let best = winner(photos, ids.iter().copied()).unwrap();
        for &id in &ids {
            map[id] = Some(groups.len())
        }
        groups.push(Group { best, ids });
    }
    (groups, map)
}

// Link consecutive captures in the same camera clock. File modification
// dates and gaps between directories are never used as shutter evidence.
fn bursts(info: &[Info], folders: impl Iterator<Item = Range<usize>>) -> Vec<Vec<usize>> {
    let mut sets = Vec::new();
    for range in folders {
        let mut frames: Vec<_> = range
            .filter_map(|id| {
                let i = &info[id];
                let t = capture_seconds(&i.date)? * 1000 + i64::from(i.millis.unwrap_or(0));
                Some((i.camera.as_str(), t, id))
            })
            .collect();
        frames.sort_unstable();
        let mut start = 0;
        for i in 1..=frames.len() {
            let next = frames.get(i);
            let (camera, t, id) = frames[i - 1];
            if next.is_some_and(|&(name, ts, j)| {
                let fine = info[id].millis.is_some() && info[j].millis.is_some();
                name == camera && ts - t <= if fine { 750 } else { 1000 }
            }) {
                continue;
            }
            if i > start + 1 {
                sets.push(frames[start..i].iter().map(|s| s.2).collect())
            }
            start = i;
        }
    }
    sets
}

#[derive(Default)]
struct Similarity {
    sets: Vec<Vec<usize>>,
    leaders: Vec<Signature>,
    bins: HashMap<(usize, u8), Vec<usize>>,
    seen: Vec<usize>,
    exact: HashMap<u64, usize>,
}
impl Similarity {
    fn add(&mut self, id: usize, signature: Signature, copies: &mut [bool]) {
        if let Some(first) = self.exact.insert(signature.digest(), id) {
            copies[first] = true;
            copies[id] = true;
        }
        // Compare against stable group representatives, not chains of
        // neighbours where slow framing drift could merge an entire shoot.
        for band in signature.bands() {
            if let Some(bin) = self.bins.get(&band) {
                for &leader in bin.iter().rev().take(40) {
                    if self.seen[leader] == id {
                        continue;
                    }
                    self.seen[leader] = id;
                    if signature.matches(&self.leaders[leader]) {
                        self.sets[leader].push(id);
                        return;
                    }
                }
            }
        }
        for band in signature.bands() {
            self.bins.entry(band).or_default().push(self.sets.len());
        }
        self.leaders.push(signature);
        self.seen.push(id);
        self.sets.push(vec![id]);
    }
}

/// A single low-priority pipeline outside the display cache. If the user
/// moves, wait before decoding any more files and never start a RAW render
/// merely to rescue a missing thumbnail during a background sweep.
pub fn run(
    album: &Catalog,
    gate: &Control,
    done: &AtomicUsize,
) -> Result<(Report, Vec<Info>), String> {
    inspect(album, gate, done, true)
}
pub fn inspect(
    album: &Catalog,
    gate: &Control,
    done: &AtomicUsize,
    portraits: bool,
) -> Result<(Report, Vec<Info>), String> {
    let start = std::time::Instant::now();
    let mut decoder = Decoder::new().map_err(|_| "无法启动图像解码器")?;
    let mut detector = if portraits {
        eyes::Detector::new().ok()
    } else {
        None
    };
    let mut report = Report {
        eyes_available: detector.is_some(),
        copies: vec![false; album.photos.len()],
        ..Default::default()
    };
    let mut info = Vec::with_capacity(album.photos.len());
    let mut similar = Similarity::default();
    let mut header = Vec::new();
    for (id, p) in album.photos.iter().enumerate() {
        if !gate.ready() {
            return Err("已停止分析".into());
        }
        let frame = decoder.measurement(p, Level::GridFine, gate.cancellation());
        if let Ok(mut f) = frame {
            if !gate.ready() {
                return Err("已停止分析".into());
            }
            info.push(f.info.clone());
            signal::upright(&mut f);
            let (mut q, s) = signal::measure(&f);
            if let Some(net) = &mut detector
                && f.width.min(f.height) >= 96
            {
                if !gate.ready() {
                    return Err("已停止分析".into());
                }
                match net.assess(&f) {
                    Ok(p) => {
                        report.portraits += usize::from(p.assessed > 0);
                        q.portrait = p;
                    }
                    Err(_) => {
                        detector = None;
                        report.eyes_available = false;
                    }
                }
            }
            similar.add(id, s, &mut report.copies);
            report.photos.push(Some(q));
        } else {
            info.push(crate::order::read_info(p, &mut header));
            report.photos.push(None);
        }
        done.store(id + 1, Ordering::Relaxed);
    }
    let sets = bursts(&info, album.folders.iter().map(|f| f.range.clone()));
    (report.bursts, report.burst_id) = groups(&report.photos, sets);
    (report.similar, report.similar_id) = groups(&report.photos, similar.sets);
    report.elapsed = start.elapsed();
    Ok((report, info))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::{Frame, Source};
    fn image(pixel: impl Fn(i32, i32) -> u8) -> Frame {
        let mut pixels = Vec::new();
        for y in 0..240 {
            for x in 0..360 {
                let v = pixel(x, y);
                pixels.extend_from_slice(&[v, v, v, 255]);
            }
        }
        Frame {
            pixels,
            width: 360,
            height: 240,
            preview_size: (360, 240),
            info: Info::default(),
            source: Source::Native,
        }
    }
    fn sharp(x: i32, y: i32) -> u8 {
        if ((x / 20) + (y / 20)) % 2 == 0 {
            26
        } else {
            201
        }
    }
    #[test]
    fn focus_groups_exposure_and_textureless_previews() {
        let (clear, a) = signal::measure(&image(sharp));
        let (soft, _) = signal::measure(&image(|x, y| {
            let mut sum = 0;
            for dy in -5..=5 {
                for dx in -5..=5 {
                    sum += u32::from(sharp(x + dx, y + dy));
                }
            }
            (sum / 121) as u8
        }));
        assert!(
            clear.sharpness > soft.sharpness,
            "{:?} {:?}",
            clear.sharpness,
            soft.sharpness
        );
        assert!(soft.soft() && !clear.soft());
        let (flat, black) = signal::measure(&image(|_, _| 2));
        assert!(flat.dark() && !flat.soft() && !flat.bright());
        assert_eq!(flat.sharpness, None);
        let (white, _) = signal::measure(&image(|_, _| 253));
        assert!(white.bright() && !white.dark());
        let (_, b) = signal::measure(&image(|x, y| sharp(x, y) + 7));
        assert!(a.matches(&b));
        assert!(!a.matches(&black));
        assert_ne!(a.digest(), b.digest());
        let mut copies = vec![false; 4];
        let mut matcher = Similarity::default();
        for (id, s) in [a, b, black, signal::measure(&image(sharp)).1]
            .into_iter()
            .enumerate()
        {
            matcher.add(id, s, &mut copies)
        }
        assert_eq!(matcher.sets, [vec![0, 1, 3], vec![2]]);
        assert_eq!(copies, [true, false, false, true]);
        let photos = vec![Some(soft), Some(clear), Some(white), None];
        let (groups, index) = groups(&photos, matcher.sets);
        assert_eq!(groups[0].best, 1);
        assert_eq!(index, [Some(0), Some(0), None, Some(0)]);
    }

    #[test]
    fn consecutive_bursts_require_one_folder_one_camera_and_short_intervals() {
        let mut info = vec![
            Info {
                date: "2025:05:04 14:20:11".into(),
                camera: "a".into(),
                ..Default::default()
            };
            9
        ];
        info[0].millis = Some(990);
        info[1].millis = Some(100);
        info[2].millis = Some(80);
        info[3].date = "2025:05:04 14:20:12".into();
        info[3].millis = Some(90);
        info[4].camera = "b".into();
        info[7].date.clear();
        info[8].date.clear();
        assert_eq!(
            bursts(&info, [0..5, 5..9].into_iter()),
            [vec![2, 1], vec![0, 3], vec![5, 6]]
        );
    }

    #[test]
    fn warnings_influence_suggestions_only_for_confident_pairs() {
        let (base, _) = signal::measure(&image(sharp));
        let mut possible = base.clone();
        possible.portrait.closed = true;
        possible.portrait.assessed = 1;
        let report = Report {
            photos: vec![Some(base.clone()), Some(possible), None],
            ..Default::default()
        };
        assert_eq!(report.select(View::Eyes, 0..3), [false, true, false]);
        assert_eq!(winner(&report.photos, [1, 0].into_iter()), Some(0));
        assert_eq!(winner(&report.photos, [2, 0].into_iter()), Some(0));
    }
    #[test]
    fn rotation_is_physical_for_measurements() {
        for orientation in 1..=8 {
            let mut f = image(|x, y| (x / 2 + y / 4) as u8);
            f.info.orientation = orientation;
            let orig = f.pixels.clone();
            let (w, h) = f.oriented();
            signal::upright(&mut f);
            assert_eq!(f.oriented(), (w, h));
            f.info.orientation = match orientation {
                6 => 8,
                8 => 6,
                v => v,
            };
            signal::upright(&mut f);
            assert_eq!(f.pixels, orig);
        }
    }
}
