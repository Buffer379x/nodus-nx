//! Welcher Wert gilt: manuell vor Quelle, Quellen nach Rang je Feld.
use serde::Serialize;

/// Felder eines Eintrags, die von Hand gesetzt werden können.
pub const FIELDS: [&str; 25] = [
    "name", "kind", "hostname", "category", "host", "vendor", "model", "os", "location", "description", "url", "image", "netmode", "ports",
    "bay", "disk_media", "disk_size", "disk_rpm", "disk_cache", "disk_interface", "disk_serial", "disk_firmware", "disk_fw_update", "disk_made", "disk_bought",
];

/// Rang der Quellen, höchster zuerst. Siehe docs/DATA_MODEL.md.
pub fn rank(field: &str) -> &'static [&'static str] {
    match field {
        "name" => &["unraid", "docker", "unifi"],
        "hostname" => &["unraid", "docker", "unifi"],
        "image" | "ports" | "netmode" | "host" => &["unraid", "docker"],
        "model" | "vendor" => &["unifi", "unraid", "docker"],
        _ => &["unraid", "docker", "unifi"],
    }
}

#[derive(Serialize, Debug, PartialEq)]
pub struct Effective<'a> {
    pub value: &'a str,
    pub from: &'a str,
}

/// `values` enthält je Quelle (`manual`, `unraid`, …) höchstens einen Wert.
pub fn effective<'a>(field: &str, values: &[(&'a str, &'a str)]) -> Option<Effective<'a>> {
    let pick = |s: &str| values.iter().find(|v| v.0 == s && !v.1.is_empty()).map(|v| Effective { value: v.1, from: v.0 });
    pick("manual").or_else(|| rank(field).iter().find_map(|s| pick(s)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_wins() {
        let v = [("unifi", "a"), ("unraid", "b"), ("docker", "c"), ("manual", "d")];
        assert_eq!(effective("name", &v).unwrap().value, "d");
        assert_eq!(effective("name", &v[..3]).unwrap(), Effective { value: "b", from: "unraid" });
        assert_eq!(effective("model", &v[..3]).unwrap().from, "unifi");
        assert_eq!(effective("image", &v[..1]), None);
    }

    #[test]
    fn empty_is_no_value() {
        assert_eq!(effective("name", &[("manual", ""), ("unifi", "x")]).unwrap().from, "unifi");
        assert_eq!(effective("name", &[]), None);
    }
}
