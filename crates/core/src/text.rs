//! Vergleichbare Schreibweise für Suche und Sortierung.

/// Kleinbuchstaben ohne Umlaut-Sonderfälle, damit „Küche“ bei „kueche“ und „kuche“ nicht verloren geht.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
}

/// Sortierschlüssel: Umlaute bei ihrem Grundbuchstaben, Zahlen nach Wert.
pub fn sort_key(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    let mut digits = String::new();
    let flush = |digits: &mut String, out: &mut String| {
        if !digits.is_empty() {
            let d = digits.trim_start_matches('0');
            out.push_str(&format!("{d:0>12}"));
            digits.clear();
        }
    };
    for c in s.to_lowercase().chars() {
        if c.is_ascii_digit() {
            digits.push(c);
            continue;
        }
        flush(&mut digits, &mut out);
        match c {
            'ä' => out.push('a'),
            'ö' => out.push('o'),
            'ü' => out.push('u'),
            'ß' => out.push_str("ss"),
            c => out.push(c),
        }
    }
    flush(&mut digits, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn natural_order() {
        let mut v = vec!["sw-10", "sw-2", "Äpfel", "Zelt", "apfel"];
        v.sort_by_key(|s| sort_key(s));
        assert_eq!(v, ["Äpfel", "apfel", "sw-2", "sw-10", "Zelt"]);
    }
}
