//! Fachmodell ohne Ein- und Ausgabe.
pub mod filter;
pub mod ip;
pub mod mac;
pub mod matching;
pub mod model;
pub mod occupancy;
pub mod record;
pub mod resolve;
pub mod text;
pub mod time;
pub mod topology;

pub use ip::Cidr;
pub use model::*;
pub use record::*;
