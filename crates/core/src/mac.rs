//! MAC-Adressen: Schreibweise und Einordnung.

/// Einheitliche Schreibweise `00:00:5e:00:53:01`. Leere Eingabe ergibt `None`.
pub fn normalize(input: &str) -> Result<Option<String>, &'static str> {
    let t = input.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let hex: String = t.chars().filter(|c| !matches!(c, ':' | '-' | '.' | ' ')).collect();
    if hex.len() != 12 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err("Eine MAC-Adresse hat zwölf Hexadezimalziffern, zum Beispiel 00:00:5e:00:53:01.");
    }
    let hex = hex.to_ascii_lowercase();
    let parts: Vec<&str> = (0..6).map(|i| &hex[i * 2..i * 2 + 2]).collect();
    Ok(Some(parts.join(":")))
}

/// `virtual` (bekannte Virtualisierungspräfixe), `private` (lokal verwaltet) oder `global`.
pub fn class(mac: &str) -> &'static str {
    const VIRTUAL: [&str; 6] = ["02:42:", "52:54:00", "00:0c:29", "00:50:56", "08:00:27", "00:16:3e"];
    if VIRTUAL.iter().any(|p| mac.starts_with(p)) {
        return "virtual";
    }
    match u8::from_str_radix(mac.get(0..2).unwrap_or("00"), 16) {
        Ok(b) if b & 0b10 != 0 => "private",
        _ => "global",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spellings() {
        for s in ["00-00-5E-00-53-01", "0000.5e00.5301", "00005E005301", " 00:00:5e:00:53:01 "] {
            assert_eq!(normalize(s).unwrap().unwrap(), "00:00:5e:00:53:01");
        }
        assert_eq!(normalize("").unwrap(), None);
        assert!(normalize("00:00:5e:00:53").is_err());
        assert!(normalize("zz:00:5e:00:53:01").is_err());
    }

    #[test]
    fn classes() {
        assert_eq!(class("00:00:5e:00:53:01"), "global");
        assert_eq!(class("02:00:5e:00:53:01"), "private");
        assert_eq!(class("02:42:ac:11:00:02"), "virtual");
    }
}
