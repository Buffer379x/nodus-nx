//! Zeitangaben fremder Systeme, ohne Zeitzonendatenbank.

/// Tage seit 1970-01-01 im gregorianischen Kalender.
pub fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// Millisekunden aus `2026-12-03T04:00:00Z`, `2026-12-03T04:00:00.123+01:00` oder `20261203T040000Z`. Ohne Zone gilt UTC. Das leere Datum von .NET ist keine Angabe.
pub fn parse(s: &str) -> Option<i64> {
    let s = s.trim();
    if !s.is_ascii() {
        return None;
    }
    let (date, rest) = s.split_once(['T', ' '])?;
    let date: String = date.chars().filter(|c| *c != '-').collect();
    let cut = rest.find(['Z', 'z', '+', '-']).unwrap_or(rest.len());
    let (clock, zone) = rest.split_at(cut);
    let clock: String = clock.split('.').next()?.chars().filter(|c| *c != ':').collect();
    if date.len() != 8 || !(clock.len() == 6 || clock.len() == 4) {
        return None;
    }
    let n = |t: &str| t.parse::<i64>().ok();
    let (y, m, d) = (n(&date[..4])?, n(&date[4..6])?, n(&date[6..])?);
    let (h, mi, sec) = (n(&clock[..2])?, n(&clock[2..4])?, if clock.len() == 6 { n(&clock[4..])? } else { 0 });
    if y < 1971 || !(1..=12).contains(&m) || !(1..=31).contains(&d) || h > 23 || mi > 59 || sec > 60 {
        return None;
    }
    let digits: String = zone.chars().filter(char::is_ascii_digit).collect();
    let offset = match zone.chars().next() {
        Some(c @ ('+' | '-')) if digits.len() == 4 => (n(&digits[..2])? * 60 + n(&digits[2..])?) * if c == '+' { 1 } else { -1 },
        None | Some('Z' | 'z') => 0,
        _ => return None,
    };
    Some((days(y, m, d) * 86_400 + h * 3600 + mi * 60 + sec - offset * 60) * 1000)
}

/// Sekunden aus `[-][d.]hh:mm:ss[.fff]`.
pub fn span(s: &str) -> Option<i64> {
    let (d, t) = match s.trim().split_once(':')? {
        (a, _) if a.contains('.') => s.trim().split_once('.')?,
        _ => ("0", s.trim()),
    };
    let p: Vec<i64> = t.split('.').next()?.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [h, m, s] = p[..] else { return None };
    Some(d.parse::<i64>().ok()? * 86_400 + h * 3600 + m * 60 + s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn instants() {
        assert_eq!(parse("1971-01-01T00:00:00Z"), Some(31_536_000_000));
        assert_eq!(parse("2026-12-03T04:00:00Z"), Some(1_796_270_400_000));
        for s in ["20261203T040000Z", "2026-12-03T05:00:00.1234567+01:00", "2026-12-03T02:00:00-02:00", "2026-12-03 04:00:00", "2026-12-03T04:00"] {
            assert_eq!(parse(s), Some(1_796_270_400_000), "{s}");
        }
        for s in ["", "gestern", "0001-01-01T00:00:00", "2026-13-01T00:00:00Z", "2026-12-03", "2026-12-03T99:00:00Z", "2026-12-03T04:00:00X", "２０２６-12-03T04:00:00Z"] {
            assert_eq!(parse(s), None, "{s}");
        }
        assert_eq!(days(2000, 2, 29) + 1, days(2000, 3, 1));
    }

    #[test]
    fn spans() {
        assert_eq!((span("00:22:13.5"), span("1.02:00:01"), span("02:00:01"), span("x")), (Some(1333), Some(93_601), Some(7201), None));
    }
}
