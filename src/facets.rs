//! On-demand shooting parameters. No per-file IO while the filter dialog
//! is being painted. Values within one field are alternatives; fields intersect.
use crate::{
    catalog::{Catalog, Photo, natural_cmp},
    metadata::Info,
    order::capture_seconds,
};
use std::{
    borrow::Cow,
    collections::{BTreeSet, HashMap},
    ops::Range,
};

pub const FIELDS: [&str; 8] = [
    "相机",
    "镜头",
    "焦距",
    "光圈",
    "快门",
    "ISO",
    "拍摄日期",
    "文件格式",
];
pub const PAGE: usize = 7;
const N: usize = FIELDS.len();

fn value<'a>(i: usize, p: &Photo, info: &'a Info) -> Cow<'a, str> {
    let v = match i {
        0 => &info.camera,
        1 => &info.lens,
        2 => &info.focal,
        3 => &info.aperture,
        4 => &info.shutter,
        5 => &info.iso,
        6 if capture_seconds(&info.date).is_some() => {
            return Cow::Owned(info.date[..10].replace(':', "-"));
        }
        7 => {
            let mut ext = p.primary.ext();
            if p.jpeg.is_some() {
                ext.push_str(" + JPG");
            }
            return Cow::Owned(ext);
        }
        _ => return Cow::Borrowed(""),
    };
    Cow::Borrowed(v.trim())
}

#[derive(Debug, Default, Clone)]
pub struct Query([BTreeSet<String>; N]);
impl Query {
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(BTreeSet::is_empty)
    }
    pub fn active_fields(&self) -> usize {
        self.0.iter().filter(|items| !items.is_empty()).count()
    }
    pub fn choices(&self, field: usize) -> &BTreeSet<String> {
        &self.0[field]
    }
    fn accepts_other(&self, field: usize, p: &Photo, info: &Info) -> bool {
        self.0.iter().enumerate().all(|(i, choices)| {
            i == field || choices.is_empty() || choices.contains(value(i, p, info).as_ref())
        })
    }
}

#[derive(Default)]
pub struct Panel {
    pub query: Query,
    pub field: usize,
    pub options: Vec<(String, usize)>,
    pub cursor: usize,
    pub matches: usize,
    mask: Vec<bool>,
}

impl Panel {
    pub fn page(&self) -> Range<usize> {
        let start = self.cursor / PAGE * PAGE;
        start..(start + PAGE).min(self.options.len())
    }

    pub fn step(&mut self, by: isize) {
        self.cursor = self
            .cursor
            .saturating_add_signed(by)
            .min(self.options.len().saturating_sub(1));
    }

    pub fn toggle(&mut self, row: usize) {
        let Some((label, _)) = self.options.get(row) else {
            return;
        };
        self.cursor = row;
        let set = &mut self.query.0[self.field];
        if !set.remove(label) {
            set.insert(label.clone());
        }
    }

    // Keep even zero-count choices in place when switching categories.
    // The same click target must never jump to another lens after a check.
    pub fn refresh(&mut self, album: &Catalog, shots: &[Info], bounds: Range<usize>) {
        self.refresh_if(album, shots, bounds, |_| true);
    }
    pub fn refresh_for(&mut self, album: &Catalog, shots: &[Info], review: &crate::review::Review) {
        self.refresh_if(album, shots, review.bounds(), |id| {
            review.parameter_candidate(id)
        });
    }
    fn refresh_if(
        &mut self,
        album: &Catalog,
        shots: &[Info],
        bounds: Range<usize>,
        eligible: impl Fn(usize) -> bool,
    ) {
        debug_assert_eq!(album.photos.len(), shots.len());
        let mut counts = HashMap::<Cow<'_, str>, usize>::new();
        let choices = self.query.choices(self.field);
        self.mask = vec![false; album.photos.len()];
        self.matches = 0;
        for id in bounds {
            let p = &album.photos[id];
            let info = &shots[id];
            let v = value(self.field, p, info);
            let candidate = eligible(id);
            let allowed = self.query.accepts_other(self.field, p, info);
            if allowed && (choices.is_empty() || choices.contains(v.as_ref())) {
                self.mask[id] = true;
                self.matches += usize::from(candidate);
            }
            *counts.entry(v).or_default() += usize::from(allowed && candidate);
        }
        self.options = counts
            .into_iter()
            .map(|(v, n)| (v.into_owned(), n))
            .collect();
        self.options.sort_by(|(a, _), (b, _)| {
            a.is_empty()
                .cmp(&b.is_empty())
                .then_with(|| natural_cmp(a.as_bytes(), b.as_bytes()))
                .then_with(|| a.cmp(b))
        });
        self.step(0);
    }

    pub fn finish(self) -> (Query, Vec<bool>) {
        (self.query, self.mask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Asset, Kind};
    #[test]
    fn intersect_fields_union_choices_and_keep_unknowns_separate() {
        let primary = Asset {
            path: "sample.NEF".into(),
            kind: Kind::Camera,
            len: 1,
            modified: 1,
        };
        let album = Catalog {
            photos: (0..6)
                .map(|_| {
                    std::sync::Arc::new(Photo {
                        primary: primary.clone(),
                        jpeg: None,
                    })
                })
                .collect(),
            ..Default::default()
        };
        let info = [
            ("A", 100),
            ("B", 800),
            ("A", 800),
            ("A", 3200),
            ("A", 0),
            ("A", 800),
        ]
        .map(|(l, i)| Info {
            lens: l.into(),
            iso: if i == 0 {
                String::new()
            } else {
                format!("ISO {i}")
            },
            ..Default::default()
        });
        let mut p = Panel::default();
        let update = |p: &mut Panel| p.refresh(&album, &info, 0..5);
        p.field = 1;
        update(&mut p);
        p.toggle(0);
        p.field = 5;
        update(&mut p);
        assert_eq!(
            p.options,
            [
                ("ISO 100".into(), 1),
                ("ISO 800".into(), 1),
                ("ISO 3200".into(), 1),
                ("".into(), 1)
            ]
        );
        p.toggle(1);
        p.toggle(3);
        update(&mut p);
        assert_eq!(p.matches, 2);
        p.field = 1;
        update(&mut p);
        assert_eq!(p.options, [("A".into(), 2), ("B".into(), 1)]);
        use crate::review::{Filter, Mark, Review};
        let mut review = Review::new(vec![Mark::None; 6], 2);
        review.set_folder(Some((0, 0..5)));
        review.edit([(2, Mark::Pick, 5), (4, Mark::Reject, 2)]);
        review.set_filter(Filter::Picks);
        review.set_min_rating(4);
        p.refresh_for(&album, &info, &review);
        assert_eq!(p.matches, 1);
        let (query, mask) = p.finish();
        assert_eq!(mask, [false, false, true, false, true, false]);
        assert_eq!(query.active_fields(), 2);
        review.set_criteria(query.clone(), mask.clone());
        assert_eq!(
            (review.filter, review.min_rating, review.id()),
            (Filter::Picks, 4, Some(2))
        );
        assert_eq!(review.visible, [2]);
        review.set_min_rating(0);
        review.set_filter(Filter::All);
        assert_eq!(review.visible, [2, 4]);
        review.set_filter(Filter::Rejects);
        review.set_criteria(Query::default(), vec![]);
        assert_eq!(review.visible, [4]);
        assert_eq!(review.total(), 5);

        use crate::analysis::View;
        review.set_view(
            View::Match(0),
            vec![false, false, true, true, false, false],
            None,
        );
        review.set_criteria(query, mask);
        assert_eq!(review.visible, [2]);
        assert_eq!(review.view(), View::Match(0));
        assert!(review.keep_member(2).is_none());
        review.edit([(2, Mark::Reject, 3)]);
        review.clear_groups();
        assert_eq!(review.view(), View::Exif);
        assert_eq!(review.total(), 2);
        assert_eq!(review.visible, [2, 4]);
        assert!(review.undo());
        assert_eq!(review.visible, [2, 4]);
        assert_eq!(review.picks, 1);
        assert_eq!(review.rejects, 1);
    }
}
