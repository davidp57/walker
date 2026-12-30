//! Overlapping Entries on one day (BIZ-052, BIZ-072). Reference: `frontend/src/lib/overlaps.ts`.

use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
pub struct Interval {
    pub id: i64,
    pub start: i32,
    /// `None` for the running Entry, treated as an open end.
    pub end: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverlapInfo {
    pub partners: Vec<i64>,
    /// For the earlier side of a staggered overlap: the end it should be trimmed to.
    pub fix_end: Option<i32>,
}

/// Two Entries overlap when their `[start, end)` intervals strictly intersect.
pub fn detect_overlaps(entries: &[Interval]) -> HashMap<i64, OverlapInfo> {
    let open = |e: &Interval| e.end.map_or(i64::MAX, i64::from);
    let mut info: HashMap<i64, OverlapInfo> = entries.iter().map(|e| (e.id, OverlapInfo::default())).collect();
    for i in 0..entries.len() {
        for j in i + 1..entries.len() {
            let (a, b) =
                if entries[i].start <= entries[j].start { (entries[i], entries[j]) } else { (entries[j], entries[i]) };
            if i64::from(b.start) < open(&a) {
                info.entry(a.id).or_default().partners.push(b.id);
                info.entry(b.id).or_default().partners.push(a.id);
                if a.start < b.start && open(&a) <= open(&b) {
                    let slot = &mut info.entry(a.id).or_default().fix_end;
                    *slot = Some(slot.map_or(b.start, |cur| cur.min(b.start)));
                }
            }
        }
    }
    info
}
