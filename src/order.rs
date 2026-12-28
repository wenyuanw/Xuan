//! Presentation order is independent of the immutable file/group IDs. The
//! default path never opens a photo just to populate a directory listing.
use crate::{
    catalog::{Catalog, Photo, natural_cmp},
    metadata::{Index, Info},
};
use serde::{Deserialize, Serialize};
use std::{cmp::Ordering, fs::File, io::Read};

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Folders,
    Name,
    Taken,
    Modified,
    Size,
    Rating,
}

impl Sort {
    pub fn label(self) -> &'static str {
        match self {
            Self::Folders => "文件夹顺序",
            Self::Name => "文件名",
            Self::Taken => "拍摄时间",
            Self::Modified => "修改时间",
            Self::Size => "文件大小",
            Self::Rating => "星级",
        }
    }
}

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Order {
    pub by: Sort,
    pub descending: bool,
}

impl Order {
    pub fn ids(self, catalog: &Catalog, info: &[Info], ratings: &[u8]) -> Vec<usize> {
        let mut ids: Vec<_> = (0..catalog.photos.len()).collect();
        let direction = |o: Ordering| if self.descending { o.reverse() } else { o };
        match self.by {
            Sort::Folders => {
                if self.descending {
                    ids.reverse();
                }
            }
            Sort::Name => {
                let keys: Vec<_> = catalog
                    .photos
                    .iter()
                    .map(|p| p.primary.name().to_lowercase())
                    .collect();
                ids.sort_by(|&a, &b| {
                    direction(natural_cmp(keys[a].as_bytes(), keys[b].as_bytes()))
                });
            }
            Sort::Rating => ids.sort_by(|&a, &b| direction(ratings[a].cmp(&ratings[b]))),
            Sort::Taken => {
                let keys: Vec<_> = info
                    .iter()
                    .map(|i| {
                        capture_seconds(&i.date).map(|seconds| (seconds, i.millis.unwrap_or(0)))
                    })
                    .collect();
                ids.sort_by(|&a, &b| {
                    match (
                        keys.get(a).copied().flatten(),
                        keys.get(b).copied().flatten(),
                    ) {
                        (Some(a), Some(b)) => direction(a.cmp(&b)),
                        (None, Some(_)) => Ordering::Greater,
                        (Some(_), None) => Ordering::Less,
                        _ => Ordering::Equal,
                    }
                });
            }
            Sort::Modified | Sort::Size => {
                let key = |i: usize| {
                    let p = &catalog.photos[i];
                    if self.by == Sort::Size {
                        p.files().map(|f| f.len).fold(0, u64::saturating_add)
                    } else {
                        p.primary.modified
                    }
                };
                ids.sort_by(|&a, &b| direction(key(a).cmp(&key(b))));
            }
        }
        ids
    }
}

/// Seconds in the camera's wall clock, without guessing a time zone. Used for
/// sorting captures and measuring intervals, never as a file identity.
pub fn capture_seconds(date: &str) -> Option<i64> {
    let d = date.as_bytes().get(..19)?;
    if !matches!(d[4], b':' | b'-')
        || d[7] != d[4]
        || !matches!(d[10], b' ' | b'T')
        || d[13] != b':'
        || d[16] != b':'
    {
        return None;
    }
    let number = |l, r| date.get(l..r)?.parse::<u32>().ok();
    let y = number(0, 4)?;
    let m = number(5, 7)?;
    let day = number(8, 10)?;
    let h = number(11, 13)?;
    let min = number(14, 16)?;
    let s = number(17, 19)?;
    let leap = y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    let month = [
        31,
        28 + u32::from(leap),
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if y == 0
        || !(1..=12).contains(&m)
        || day == 0
        || day > month[m as usize - 1]
        || h >= 24
        || min >= 60
        || s >= 60
    {
        return None;
    }
    let a = y - 1;
    let days =
        a * 365 + a / 4 - a / 100 + a / 400 + month[..m as usize - 1].iter().sum::<u32>() + day - 1;
    Some(i64::from(days) * 86400 + i64::from(h * 3600 + min * 60 + s))
}

pub fn read_info(photo: &Photo, buf: &mut Vec<u8>) -> Info {
    inspect(photo, buf).0
}

// A successful read with no EXIF is cacheable. A transient I/O failure,
// including a failed RAW read followed by a usable JPEG, must be retried.
pub(crate) fn inspect(photo: &Photo, buf: &mut Vec<u8>) -> (Info, bool) {
    let mut info = Info::default();
    let mut complete = true;
    for file in photo.files() {
        let Ok(f) = File::open(&file.path) else {
            complete = false;
            continue;
        };
        buf.clear();
        let bytes = file.len.min(65536);
        if f.take(bytes).read_to_end(buf).ok() != Some(bytes as usize) {
            complete = false;
            continue;
        }
        let header = Index::parse(buf, file.len).info;
        if capture_seconds(&header.date).is_some() {
            return (header, complete);
        }
        if info.camera.is_empty() {
            info = header
        }
    }
    (info, complete)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::{Asset, Kind};
    #[test]
    fn times_are_calendar_aware_and_missing_dates_sort_last() {
        let stamp = |d| capture_seconds(d).unwrap();
        assert_eq!(
            stamp("2024:03:01 00:00:00") - stamp("2024:02:29 23:59:59"),
            1
        );
        assert_eq!(
            stamp("2024:01:01 00:00:02") - stamp("2023:12:31 23:59:59"),
            3
        );
        for bad in [
            "----",
            "2023:02:29 10:11:12",
            "0000:00:00 00:00:00",
            "2024:02:29 23:60:00",
        ] {
            assert_eq!(capture_seconds(bad), None)
        }
        let photos = ["A10.JPG", "a2.jpg", "B1.jpg"]
            .into_iter()
            .enumerate()
            .map(|(i, path)| Photo {
                primary: Asset {
                    path: path.into(),
                    kind: Kind::Jpeg,
                    len: 5 - i as u64,
                    modified: i as u64,
                },
                jpeg: None,
            })
            .map(std::sync::Arc::new)
            .collect();
        let catalog = Catalog {
            photos,
            ..Default::default()
        };
        let dates = ["2023:10:01 09:10:11", "", "2024:10:01 09:10:11"].map(|date| Info {
            date: date.into(),
            ..Default::default()
        });
        let ids = |by, descending| Order { by, descending }.ids(&catalog, &dates, &[4, 5, 4]);
        assert_eq!(ids(Sort::Rating, true), [1, 0, 2]);
        assert_eq!(ids(Sort::Name, false), [1, 0, 2]);
        assert_eq!(ids(Sort::Taken, false), [0, 2, 1]);
        assert_eq!(ids(Sort::Taken, true), [2, 0, 1]);
        let same_second = [300, 4, 42].map(|ms| Info {
            date: "2025:07:08 09:10:11".into(),
            millis: Some(ms),
            ..Default::default()
        });
        assert_eq!(
            Order {
                by: Sort::Taken,
                descending: false
            }
            .ids(&catalog, &same_second, &[0; 3]),
            [1, 2, 0]
        );
        assert_eq!(ids(Sort::Size, false), [2, 1, 0]);
        assert_eq!(ids(Sort::Modified, true), [2, 1, 0]);
    }
}
