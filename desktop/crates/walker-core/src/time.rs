//! Time input and display (reference: `frontend/src/lib/time.ts`).

/// Parse a military-time string into minutes since midnight: `"1345"` → 825, `"930"` → 570,
/// `"9"` → 540. Non-digits are ignored; hours clamp to 23 and minutes to 59. `None` when empty.
pub fn parse_military_clock(input: &str) -> Option<i32> {
    let digits: Vec<i32> = input.chars().filter_map(|c| c.to_digit(10).map(|d| d as i32)).collect();
    let (h, m) = match digits.len() {
        0 => return None,
        1 => (digits[0], 0),
        2 => (digits[0] * 10 + digits[1], 0),
        3 => (digits[0], digits[1] * 10 + digits[2]),
        _ => (digits[0] * 10 + digits[1], digits[2] * 10 + digits[3]),
    };
    Some(h.min(23) * 60 + m.min(59))
}

/// Parse a duration: `"1:30"`/`"130"` → 90, `"45"` → 45, `""` → 0.
pub fn parse_duration(input: &str) -> i32 {
    let s = input.trim();
    if let Some((a, b)) = s.split_once(':') {
        let num = |t: &str| t.trim().parse::<i32>().unwrap_or(0);
        return num(a) * 60 + num(b);
    }
    let d: Vec<i32> = s.chars().filter_map(|c| c.to_digit(10).map(|d| d as i32)).collect();
    let n = |range: &[i32]| range.iter().fold(0, |acc, v| acc * 10 + v);
    match d.len() {
        0 => 0,
        1 | 2 => n(&d),
        3 => n(&d[..1]) * 60 + n(&d[1..]),
        _ => n(&d[..2]) * 60 + n(&d[2..4]),
    }
}

/// Minutes → `"H:MM"` (real, unrounded).
pub fn format_duration(minutes: i32) -> String {
    format!("{}:{:02}", minutes / 60, (minutes % 60).abs())
}

/// Minutes → `"H:MM"`, or an empty string for zero (grid cells).
pub fn format_cell(minutes: i32) -> String {
    if minutes == 0 { String::new() } else { format_duration(minutes) }
}

/// Minutes since midnight → `"HH:MM"` (24 h), wrapping around the day.
pub fn format_clock(minutes: i32) -> String {
    let m = minutes.rem_euclid(1440);
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Minutes → `"2h 30m"` for prose.
pub fn format_hours_minutes(minutes: i32) -> String {
    let total = minutes.max(0);
    let (h, m) = (total / 60, total % 60);
    match (h, m) {
        (0, m) => format!("{m}m"),
        (h, 0) => format!("{h}h"),
        (h, m) => format!("{h}h {m}m"),
    }
}

/// Seconds → `"H:MM:SS"` for the running Timer.
pub fn format_stopwatch(seconds: i64) -> String {
    let s = seconds.max(0);
    format!("{}:{:02}:{:02}", s / 3600, (s % 3600) / 60, s % 60)
}
