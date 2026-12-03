use crate::Diagnosis;
use serde::Serialize;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ok,
    Info,
    Warn,
    Fail,
}

#[derive(Serialize, Clone, Debug)]
pub struct Point {
    pub id: &'static str,
    pub title: &'static str,
    pub state: State,
    pub text: String,
}

/// Ergebnis der Prüfung. Enthält nur Anzahlen, Versionen und Ja-Nein-Aussagen.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Report {
    pub points: Vec<Point>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnosis: Option<&'static str>,
    /// Nicht anerkanntes Zertifikat, zum Vergleichen.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fingerprint: Option<String>,
    pub version: Option<String>,
    pub ok: bool,
}

impl Report {
    pub fn add(&mut self, id: &'static str, title: &'static str, state: State, text: impl Into<String>) {
        self.points.push(Point { id, title, state, text: text.into() });
    }
    pub fn fail(&mut self, d: &Diagnosis) {
        self.diagnosis = Some(d.code());
        self.fingerprint = d.fingerprint().map(Into::into);
        self.add("connection", "Verbindung", State::Fail, d.text());
    }
    pub fn failed(d: &Diagnosis) -> Self {
        let mut r = Self::default();
        r.fail(d);
        r.finish()
    }
    /// Bestanden, wenn es keinen Fehler gab.
    pub fn finish(mut self) -> Self {
        self.ok = !self.points.is_empty() && self.points.iter().all(|p| p.state != State::Fail);
        self
    }
}
