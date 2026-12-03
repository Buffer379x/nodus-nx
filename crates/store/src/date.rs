//! Datum ohne Zeitzonen-Bibliothek (Howard Hinnant, civil_from_days).

/// Jahr, Monat, Tag, Stunde, Minute, Sekunde in UTC.
pub fn parts(ms: i64) -> (i64, i64, i64, i64, i64, i64) {
    let s = ms.div_euclid(1000);
    let (days, secs) = (s.div_euclid(86_400), s.rem_euclid(86_400));
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d, secs / 3600, secs / 60 % 60, secs % 60)
}

/// `2026-12-03 12:30:00Z`, in jeder Sprache eindeutig.
pub fn stamp(ms: i64) -> String {
    let (y, m, d, h, mi, s) = parts(ms);
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}Z")
}

/// Millisekunden seit 1970 aus `2026-12-03T12:30:00…`, Zeitzone `Z` oder `+01:00`. Ohne Angabe gilt UTC.
pub fn parse(t: &str) -> Option<i64> {
    let b = t.trim();
    let n = |a: usize, e: usize| b.get(a..e)?.parse::<i64>().ok();
    let (y, m, d) = (n(0, 4)?, n(5, 7)?, n(8, 10)?);
    if b.get(4..5)? != "-" || b.get(7..8)? != "-" || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let (h, mi, s) = if b.len() >= 19 { (n(11, 13)?, n(14, 16)?, n(17, 19)?) } else { (0, 0, 0) };
    let rest = b.get(19..).unwrap_or("").trim_start_matches(|c: char| c == '.' || c.is_ascii_digit());
    let off = match rest.chars().next() {
        Some(c @ ('+' | '-')) => {
            let v = rest[1..].replace(':', "");
            let o = v.get(0..2)?.parse::<i64>().ok()? * 60 + v.get(2..4).and_then(|x| x.parse::<i64>().ok()).unwrap_or(0);
            if c == '+' { o } else { -o }
        }
        _ => 0,
    };
    let yy = if m <= 2 { y - 1 } else { y };
    let era = yy.div_euclid(400);
    let yoe = yy.rem_euclid(400);
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some((days * 86_400 + h * 3600 + mi * 60 + s - off * 60) * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_and_back() {
        for ms in [0, 951_782_400_000, 1_709_164_800_000, 1_796_301_237_000, -86_400_000] {
            assert_eq!(parse(&stamp(ms).replace(' ', "T")), Some(ms), "{}", stamp(ms));
        }
        assert_eq!(parse("2026-12-03T13:00:00+01:00"), parse("2026-12-03T12:00:00Z"));
        assert_eq!(parse("2026-12-03T12:00:00.1234567Z"), parse("2026-12-03T12:00:00"));
        assert_eq!(parse("gestern"), None);
        assert_eq!(parse("2026-12-03"), Some(1_796_256_000_000));
    }
}
