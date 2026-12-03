#[derive(Debug)]
pub enum Error {
    NotFound,
    /// Eingabe nicht annehmbar, Text ist für die Oberfläche bestimmt.
    Invalid { field: Option<&'static str>, message: String },
    Conflict(String),
    Migration(String),
    Db(sqlx::Error),
    Io(std::io::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub fn invalid(field: &'static str, message: impl Into<String>) -> Self {
        Error::Invalid { field: Some(field), message: message.into() }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::NotFound => f.write_str("Nicht gefunden."),
            Error::Invalid { message, .. } | Error::Conflict(message) => f.write_str(message),
            Error::Migration(m) => write!(f, "Migration fehlgeschlagen: {m}"),
            Error::Db(e) => write!(f, "Datenbankfehler: {e}"),
            Error::Io(e) => write!(f, "Dateifehler: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        match &e {
            sqlx::Error::RowNotFound => Error::NotFound,
            sqlx::Error::Database(d) if d.is_unique_violation() => Error::Conflict("Diesen Eintrag gibt es schon.".into()),
            _ => Error::Db(e),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

impl From<serde_json::Error> for Error {
    fn from(e: serde_json::Error) -> Self {
        Error::Invalid { field: None, message: e.to_string() }
    }
}
