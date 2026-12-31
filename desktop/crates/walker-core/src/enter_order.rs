//! Row order of the Enter view and the checklist, matching the Timesheet system grid (BIZ-068).

use std::cmp::Ordering;

/// What the order of one resolved row depends on.
#[derive(Debug, Clone, Copy)]
pub struct OrderKey<'a> {
    /// The single-character Timesheet-system type: `C`hargeable, `N`on-chargeable, `A`bsence.
    pub code_type: Option<&'a str>,
    pub customer: Option<&'a str>,
    pub label: &'a str,
    pub activity: &'a str,
}

fn type_rank(code_type: Option<&str>) -> u8 {
    let first = code_type.and_then(|t| t.chars().next()).map(|c| c.to_ascii_uppercase());
    match first {
        Some('C') => 0,
        Some('N') => 1,
        Some('A') => 2,
        _ => 3,
    }
}

/// Raw, case-sensitive comparison by UTF-16 code units — what the Timesheet system's JavaScript
/// `>` does. No locale or accent folding.
fn raw_compare(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Order two rows: by type (C < N < A < other), then by customer when both rows have one, then by
/// code label, then by activity. Reference: `frontend/src/lib/checklist.ts::compareTimesheetOrder`.
pub fn compare_timesheet_order(a: &OrderKey<'_>, b: &OrderKey<'_>) -> Ordering {
    type_rank(a.code_type)
        .cmp(&type_rank(b.code_type))
        .then_with(|| match (a.customer, b.customer) {
            (Some(x), Some(y)) => raw_compare(x, y),
            _ => Ordering::Equal,
        })
        .then_with(|| raw_compare(a.label, b.label))
        .then_with(|| raw_compare(a.activity, b.activity))
}
