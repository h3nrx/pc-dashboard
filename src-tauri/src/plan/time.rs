// Dates as day numbers (days since 1970-01-01) and minutes of the day, in the PC's local time.
use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::SystemInformation::{GetLocalTime, GetSystemTime};
use windows::Win32::System::Time::{SystemTimeToTzSpecificLocalTime, TzSpecificLocalTimeToSystemTime};

pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let (m, d) = (m as i64, d as i64);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}
pub fn civil(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}
/// Monday = 0 … Sunday = 6
pub fn weekday(day: i64) -> u32 { ((day % 7 + 7 + 3) % 7) as u32 }
pub fn month_len(y: i64, m: u32) -> u32 {
    match m { 1 | 3 | 5 | 7 | 8 | 10 | 12 => 31, 4 | 6 | 9 | 11 => 30, _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 } }
}
/// "2026-11-29"
pub fn date_str(day: i64) -> String { let (y, m, d) = civil(day); format!("{y:04}-{m:02}-{d:02}") }
pub fn parse_date(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' { return None; }
    let (y, m, d) = (s[..4].parse::<i64>().ok()?, s[5..7].parse::<u32>().ok()?, s[8..].parse::<u32>().ok()?);
    if !(1..=12).contains(&m) || d == 0 || d > month_len(y, m) { return None; }
    Some(days_from_civil(y, m, d))
}
/// "08:30" -> 510
pub fn parse_time(s: &str) -> Option<i32> {
    let b = s.as_bytes();
    if b.len() != 5 || b[2] != b':' { return None; }
    let (h, m) = (s[..2].parse::<i32>().ok()?, s[3..].parse::<i32>().ok()?);
    (h < 24 && m < 60 && h >= 0 && m >= 0).then_some(h * 60 + m)
}
pub fn time_str(min: i32) -> String { format!("{:02}:{:02}", min / 60, min % 60) }

fn to_st(day: i64, min: i32) -> SYSTEMTIME {
    let (y, m, d) = civil(day);
    SYSTEMTIME { wYear: y as u16, wMonth: m as u16, wDayOfWeek: 0, wDay: d as u16, wHour: (min / 60) as u16, wMinute: (min % 60) as u16, wSecond: 0, wMilliseconds: 0 }
}
fn from_st(s: &SYSTEMTIME) -> (i64, i32) { (days_from_civil(s.wYear as i64, s.wMonth as u32, s.wDay as u32), s.wHour as i32 * 60 + s.wMinute as i32) }

/// local wall time now
pub fn now_local() -> (i64, i32) { from_st(&unsafe { GetLocalTime() }) }
pub fn now_utc() -> (i64, i32) { from_st(&unsafe { GetSystemTime() }) }
/// with the PC's time zone and its summer time rules for that date
pub fn utc_to_local(day: i64, min: i32) -> (i64, i32) {
    let u = to_st(day, min);
    let mut l = u;
    if unsafe { SystemTimeToTzSpecificLocalTime(None, &u, &mut l) }.is_ok() { from_st(&l) } else { (day, min) }
}
pub fn local_to_utc(day: i64, min: i32) -> (i64, i32) {
    let l = to_st(day, min);
    let mut u = l;
    if unsafe { TzSpecificLocalTimeToSystemTime(None, &l, &mut u) }.is_ok() { from_st(&u) } else { (day, min) }
}
/// "20261201T090000Z"
pub fn ics_utc(day: i64, min: i32) -> String {
    let (y, m, d) = civil(day);
    format!("{y:04}{m:02}{d:02}T{:02}{:02}00Z", min / 60, min % 60)
}
pub fn ics_date(day: i64) -> String { let (y, m, d) = civil(day); format!("{y:04}{m:02}{d:02}") }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dates() {
        for d in [-1000i64, 0, 1, 20_000, 20_786, 60_000] { let (y, m, dd) = civil(d); assert_eq!(days_from_civil(y, m, dd), d); }
        assert_eq!(date_str(parse_date("2026-12-01").unwrap()), "2026-12-01");
        assert_eq!(weekday(parse_date("2026-12-01").unwrap()), 1); // a Tuesday
        assert_eq!(parse_date("2026-02-29"), None);
        assert_eq!(parse_time("23:59"), Some(1439));
        assert_eq!(parse_time("24:00"), None);
    }
}
