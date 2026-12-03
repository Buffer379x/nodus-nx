/// Warum eine Abfrage nicht geklappt hat, mit Hinweis was zu tun ist.
#[derive(Clone, Debug, PartialEq)]
pub enum Diagnosis {
    Url(String),
    Dns,
    Blocked(String),
    Unreachable,
    Timeout,
    Untrusted { fingerprint: String },
    PinChanged { fingerprint: String },
    Tls(String),
    Unauthorized,
    Forbidden,
    NotFound,
    RateLimited,
    Server(u16),
    Status(u16),
    Redirect(String),
    NotJson,
    TooLarge,
    Incomplete(String),
    Format(String),
    Query(String),
    /// Eine Anfrage, die nicht auf der Liste steht. Das ist ein Programmfehler.
    NotAllowed,
    Unsupported,
    /// Zugang fehlt oder lässt sich nicht entschlüsseln.
    NoSecret,
}

impl Diagnosis {
    pub fn code(&self) -> &'static str {
        use Diagnosis::*;
        match self {
            Url(_) => "url",
            Dns => "dns",
            Blocked(_) => "blocked",
            Unreachable => "unreachable",
            Timeout => "timeout",
            Untrusted { .. } => "untrusted",
            PinChanged { .. } => "pin_changed",
            Tls(_) => "tls",
            Unauthorized => "unauthorized",
            Forbidden => "forbidden",
            NotFound => "not_found",
            RateLimited => "rate_limited",
            Server(_) => "server",
            Status(_) => "status",
            Redirect(_) => "redirect",
            NotJson => "not_json",
            TooLarge => "too_large",
            Incomplete(_) => "incomplete",
            Format(_) => "format",
            Query(_) => "query",
            NotAllowed => "not_allowed",
            Unsupported => "unsupported",
            NoSecret => "secret",
        }
    }

    pub fn text(&self) -> String {
        use Diagnosis::*;
        match self {
            Url(s) => s.clone(),
            Dns => "Der Name lässt sich nicht auflösen. Adresse prüfen oder die IP-Adresse eintragen.".into(),
            Blocked(ip) => format!("{ip} ist kein erlaubtes Ziel. Erlaubt sind private Adressen, weitere Netze über NODUS_ALLOWED_TARGETS."),
            Unreachable => "Keine Verbindung. Läuft das System, stimmt der Port, und darf der Container es erreichen? Container mit eigener Adresse (macvlan) erreichen ihren eigenen Host meist nicht.".into(),
            Timeout => "Keine Antwort innerhalb der Zeitgrenze.".into(),
            Untrusted { .. } => "Das Zertifikat ist nicht von einer bekannten Stelle. Bitte den Fingerabdruck vergleichen und hinterlegen.".into(),
            PinChanged { .. } => "Der Fingerabdruck des Zertifikats hat sich geändert, etwa nach einem Update. Der Abgleich pausiert, bis der neue Fingerabdruck bestätigt ist.".into(),
            Tls(e) => format!("Die verschlüsselte Verbindung kam nicht zustande ({e}). Spricht die Gegenstelle HTTPS auf diesem Port?"),
            Unauthorized => "Der Zugang wurde abgelehnt. Key oder Passwort prüfen. Nächster Versuch in 60 Minuten.".into(),
            Forbidden => "Der Zugang hat nicht die nötigen Rechte.".into(),
            NotFound => "Unter dieser Adresse gibt es die Schnittstelle nicht. Adresse und Version prüfen.".into(),
            RateLimited => "Die Gegenstelle begrenzt die Anfragen.".into(),
            Server(s) => format!("Die Gegenstelle meldet einen Fehler ({s})."),
            Status(s) => format!("Unerwartete Antwort ({s})."),
            Redirect(to) => format!("Die Adresse leitet weiter nach {to}. Weiterleitungen werden nicht verfolgt, bitte diese Adresse direkt eintragen."),
            NotJson => "Die Antwort ist kein JSON. Vermutlich antwortet eine Anmeldeseite oder ein Proxy.".into(),
            TooLarge => "Die Antwort ist größer als 20 MB und wurde verworfen.".into(),
            Incomplete(what) => format!("Unvollständig gelesen: {what}. Vorhandene Daten bleiben unverändert."),
            Format(what) => format!("Die Antwort hat nicht die erwartete Form: {what}."),
            Query(what) => format!("Die Abfrage wurde abgelehnt: {what}"),
            NotAllowed => "Diese Anfrage ist nicht vorgesehen.".into(),
            Unsupported => "Diese Art von System wird nicht unterstützt.".into(),
            NoSecret => "Der Zugang fehlt oder lässt sich mit dem vorhandenen Schlüssel nicht öffnen. Bitte erneut eintragen.".into(),
        }
    }

    /// Anmeldung gescheitert: nicht weiter versuchen, sonst wird das Konto gesperrt.
    pub fn is_auth(&self) -> bool {
        matches!(self, Diagnosis::Unauthorized | Diagnosis::Forbidden)
    }
    /// Braucht eine Entscheidung, Wiederholen hilft nicht.
    pub fn pauses(&self) -> bool {
        matches!(self, Diagnosis::Untrusted { .. } | Diagnosis::PinChanged { .. } | Diagnosis::NoSecret)
    }
    pub fn fingerprint(&self) -> Option<&str> {
        match self {
            Diagnosis::Untrusted { fingerprint } | Diagnosis::PinChanged { fingerprint } => Some(fingerprint),
            _ => None,
        }
    }
}
