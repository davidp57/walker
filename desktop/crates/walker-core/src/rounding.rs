//! Quarter-hour rounding for the Enter view (BIZ-063, ADR-0013). Display only; never stored.

const QUARTER: i32 = 15;

/// Round one day column's cell durations (minutes) to quarter-hours with error carry.
///
/// Walking the values in Enter-view order, keep the signed error `Σrounded − Σreal` and round each
/// value to the neighbouring quarter that brings that error closest to zero (ties round down). The
/// rounded total equals the real total rounded to the nearest quarter, and each cell drifts by less
/// than 15 minutes. Reference: `frontend/src/lib/rounding.ts`.
pub fn round_quarter_hour_carry(values: &[i32]) -> Vec<i32> {
    let mut error = 0;
    values
        .iter()
        .map(|&value| {
            let floor = value.div_euclid(QUARTER) * QUARTER;
            let ceil = if value.rem_euclid(QUARTER) == 0 { floor } else { floor + QUARTER };
            let rounded = if (error + floor - value).abs() <= (error + ceil - value).abs() { floor } else { ceil };
            error += rounded - value;
            rounded
        })
        .collect()
}
