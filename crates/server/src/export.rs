//! Ausgabe als XLSX, CSV und JSON. Zugangsdaten und Konto sind nie enthalten.
use nodus_core::{kind_name, Entity, Inventory, SOURCES};
use nodus_store::{date, BackupJob, Change, Page};
use rust_xlsxwriter::{Format, FormatAlign, Workbook, XlsxError};
use std::io::{Cursor, Write};

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    Number(f64),
    Empty,
}

impl From<&str> for Cell {
    fn from(s: &str) -> Self {
        if s.is_empty() { Cell::Empty } else { Cell::Text(s.into()) }
    }
}
impl From<String> for Cell {
    fn from(s: String) -> Self {
        s.as_str().into()
    }
}
impl From<Option<String>> for Cell {
    fn from(s: Option<String>) -> Self {
        s.map_or(Cell::Empty, Into::into)
    }
}
impl From<Option<&str>> for Cell {
    fn from(s: Option<&str>) -> Self {
        s.map_or(Cell::Empty, Into::into)
    }
}
impl From<i64> for Cell {
    fn from(n: i64) -> Self {
        Cell::Number(n as f64)
    }
}
impl From<Option<i64>> for Cell {
    fn from(n: Option<i64>) -> Self {
        n.map_or(Cell::Empty, Into::into)
    }
}

pub struct Sheet {
    pub name: &'static str,
    pub head: Vec<String>,
    pub rows: Vec<Vec<Cell>>,
}

fn time(ms: Option<i64>) -> Cell {
    ms.map(date::stamp).into()
}

/// Spalten des Inventars mit Anzeigename, eigene Felder als `feld-<Nummer>`.
pub const COLUMNS: [(&str, &str); 20] = [
    ("name", "Name"),
    ("kind", "Art"),
    ("ip", "Adressen"),
    ("vlan", "VLAN"),
    ("network", "Netz"),
    ("status", "Status"),
    ("source", "Quelle"),
    ("up", "Host oder Uplink"),
    ("category", "Kategorie"),
    ("location", "Standort"),
    ("mac", "MAC"),
    ("hostname", "Hostname"),
    ("detail", "Image oder Modell"),
    ("os", "System"),
    ("url", "Weboberfläche"),
    ("ports", "Ports"),
    ("netmode", "Netzmodus"),
    ("seen", "Zuletzt gesehen"),
    ("tags", "Schlagwörter"),
    ("description", "Beschreibung"),
];

/// Alle Spalten in fester Reihenfolge.
pub fn all_columns(inv: &Inventory) -> Vec<String> {
    COLUMNS.iter().map(|c| c.0.to_string()).chain(inv.fields.iter().map(|f| format!("feld-{}", f.id))).collect()
}

fn title(inv: &Inventory, col: &str) -> Option<String> {
    COLUMNS.iter().find(|c| c.0 == col).map(|c| c.1.to_string()).or_else(|| field(inv, col).map(|f| f.name.clone()))
}

fn field<'a>(inv: &'a Inventory, col: &str) -> Option<&'a nodus_core::CustomField> {
    let id: i64 = col.strip_prefix("feld-")?.parse().ok()?;
    inv.fields.iter().find(|f| f.id == id)
}

/// Verschiedene Werte in der Reihenfolge ihres Auftretens.
fn join(it: impl Iterator<Item = String>) -> Cell {
    let mut v: Vec<String> = vec![];
    for x in it {
        if !v.contains(&x) {
            v.push(x);
        }
    }
    v.join(", ").into()
}

fn value(inv: &Inventory, e: &Entity, col: &str) -> Cell {
    let nets = || e.addresses().filter_map(|a| inv.network(a.network?));
    match col {
        "name" => e.name.as_str().into(),
        "kind" => kind_name(&e.kind).into(),
        "ip" => join(e.addresses().map(|a| a.ip.to_string())),
        "vlan" => {
            let mut v: Vec<i64> = nets().filter_map(|n| n.vlan).collect();
            v.dedup();
            if v.len() == 1 { v[0].into() } else { join(v.into_iter().map(|x| x.to_string())) }
        }
        "network" => join(nets().map(|n| n.name.clone())),
        "status" => e.status_name().into(),
        "source" => join(SOURCES.iter().filter(|s| e.sources.iter().any(|x| x == s.0)).map(|s| s.1.to_string())),
        "up" => crate::api::uplink(inv, e).into(),
        "category" => inv.category_name(e.category).into(),
        "location" => e.location.as_deref().into(),
        "mac" => join(e.interfaces.iter().filter_map(|i| i.mac.clone())),
        "hostname" => e.hostname.as_deref().into(),
        "detail" => e.image.clone().unwrap_or_else(|| [e.vendor.as_deref(), e.model.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ")).into(),
        "os" => e.os.as_deref().into(),
        "url" => e.url.as_deref().into(),
        "ports" => e.ports.as_deref().into(),
        "netmode" => e.netmode.as_deref().into(),
        "seen" => time(e.last_seen),
        "tags" => join(e.tags.iter().filter_map(|t| inv.tag_name(*t)).map(Into::into)),
        "description" => e.description.as_deref().into(),
        _ => match field(inv, col) {
            Some(f) => match e.custom.get(&f.id) {
                Some(v) if f.kind == "number" => v.replace(',', ".").parse().map_or_else(|_| v.as_str().into(), Cell::Number),
                v => v.map(String::as_str).into(),
            },
            None => Cell::Empty,
        },
    }
}

pub fn inventory(inv: &Inventory, list: &[&Entity], columns: &[String]) -> Sheet {
    let cols: Vec<(&str, String)> = columns.iter().filter_map(|c| Some((c.as_str(), title(inv, c)?))).collect();
    Sheet { name: "Inventar", head: cols.iter().map(|c| c.1.clone()).collect(), rows: list.iter().map(|e| cols.iter().map(|c| value(inv, e, c.0)).collect()).collect() }
}

fn head(h: &[&str]) -> Vec<String> {
    h.iter().map(|s| s.to_string()).collect()
}

/// Die gesamte Dokumentation, ein Blatt je Bereich.
pub fn everything(inv: &Inventory) -> Vec<Sheet> {
    let all: Vec<&Entity> = inv.entities.iter().collect();
    let mut out = vec![inventory(inv, &all, &all_columns(inv))];
    // Hersteller und Modell einzeln, dazu was sonst nur im Detail steht.
    out[0].head.extend(head(&["Hersteller", "Modell", "Läuft auf", "Angelegt", "Archiviert", "Nummer"]));
    for (row, e) in out[0].rows.iter_mut().zip(&all) {
        row.extend([
            e.vendor.as_deref().into(),
            e.model.as_deref().into(),
            e.host.and_then(|h| inv.entity(h)).map(|h| h.name.as_str()).into(),
            time(Some(e.created_at)),
            time(e.archived_at),
            e.id.into(),
        ]);
    }
    let mut ifs = vec![];
    for e in &all {
        for i in &e.interfaces {
            for a in if i.addresses.is_empty() { vec![None] } else { i.addresses.iter().map(Some).collect::<Vec<_>>() } {
                let net = a.and_then(|a| inv.network(a.network?));
                ifs.push(vec![
                    e.name.as_str().into(),
                    i.name.as_deref().into(),
                    match i.medium.as_str() {
                        "lan" => "LAN",
                        "wifi" => "WLAN",
                        "virtual" => "virtuell",
                        _ => "sonstige",
                    }
                    .into(),
                    i.mac.as_deref().into(),
                    a.map(|a| a.ip.to_string()).into(),
                    net.map(|n| n.name.as_str()).into(),
                    net.and_then(|n| n.vlan).into(),
                    a.map(|a| match a.assignment.as_str() {
                        "static" => "fest",
                        "dhcp" => "DHCP",
                        _ => "unbekannt",
                    })
                    .into(),
                    a.map(|a| match a.scope.as_str() {
                        "docker_internal" => "intern (Docker)",
                        "host_shared" => "Adresse des Hosts",
                        _ => "eigene Adresse",
                    })
                    .into(),
                    a.map(|a| match a.state.as_str() {
                        "observed" => "beobachtet",
                        "historical" => "zuletzt gesehen",
                        "configured" => "fest eingetragen",
                        _ => "dokumentiert",
                    })
                    .into(),
                    i.uplink.and_then(|u| inv.entity(u)).map(|u| u.name.as_str()).into(),
                    i.uplink_detail.as_deref().into(),
                    time(a.and_then(|a| a.last_seen)),
                    e.id.into(),
                ]);
            }
        }
    }
    out.push(Sheet { name: "Schnittstellen", head: head(&["Eintrag", "Name", "Art", "MAC", "Adresse", "Netz", "VLAN", "Zuweisung", "Geltung", "Stand", "Verbunden mit", "Port oder WLAN", "Zuletzt gesehen", "Nummer"]), rows: ifs });
    out.push(Sheet {
        name: "Netze",
        head: head(&["Name", "Präfix", "VLAN", "Gateway", "Zweck", "Umgebung"]),
        rows: inv.networks.iter().map(|n| vec![n.name.as_str().into(), n.cidr.to_string().into(), n.vlan.into(), n.gateway.map(|g| g.to_string()).into(), n.description.as_deref().into(), n.domain.as_str().into()]).collect(),
    });
    out.push(Sheet {
        name: "Bereiche",
        head: head(&["Netz", "Art", "Von", "Bis", "Bezeichnung"]),
        rows: inv
            .networks
            .iter()
            .flat_map(|n| n.ranges.iter().map(move |r| vec![n.name.as_str().into(), if r.kind == "dhcp" { "DHCP" } else { "reserviert" }.into(), r.from.to_string().into(), r.to.to_string().into(), r.label.as_deref().into()]))
            .collect(),
    });
    out
}

pub fn jobs(inv: &Inventory, list: &[BackupJob]) -> Sheet {
    let text = |j: &BackupJob, k: &str, seen: Option<&String>| j.manual.get(k).and_then(|v| v.as_str()).or(seen.map(String::as_str)).map(str::to_string);
    let days = |j: &BackupJob| {
        let own: Vec<u8> = j.manual.get("days").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
        let d = j.observed.as_ref().map_or(own, |o| o.days.clone());
        d.iter().filter_map(|d| ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"].get(*d as usize).copied()).collect::<Vec<_>>().join(", ")
    };
    Sheet {
        name: "Backup-Jobs",
        head: head(&["Name", "Quelle", "Inhalt", "Uhrzeit", "Tage", "Nächster Lauf", "Abstand", "Aufbewahrung", "Ziel", "Zweitkopie", "Letzter Lauf", "Ergebnis", "Dauer (s)", "Größe (Byte)", "Zuletzt zurückgespielt", "Dabei geprüft", "Notiz", "Sichert"]),
        rows: list
            .iter()
            .map(|j| {
                let o = j.observed.as_ref();
                let last = j.runs.first();
                vec![
                    j.name().into(),
                    j.integration.as_deref().unwrap_or("Manuell").into(),
                    text(j, "description", o.and_then(|o| o.description.as_ref())).into(),
                    text(j, "time", None).into(),
                    days(j).into(),
                    time(o.and_then(|o| o.next)),
                    o.and_then(|o| o.repeat.as_deref()).into(),
                    text(j, "keep", o.and_then(|o| o.keep.as_ref())).into(),
                    text(j, "target", o.and_then(|o| o.target.as_ref())).into(),
                    text(j, "copy", None).into(),
                    time(last.map(|r| r.at)),
                    last.map(|r| if r.ok { "in Ordnung".to_string() } else { r.message.clone().unwrap_or_else(|| "fehlgeschlagen".into()) }).into(),
                    last.and_then(|r| r.duration).into(),
                    o.and_then(|o| o.source_size).into(),
                    text(j, "restored", None).into(),
                    text(j, "restored_note", None).into(),
                    text(j, "note", None).into(),
                    j.entities.iter().filter_map(|id| inv.entity(*id)).map(|e| e.name.as_str()).collect::<Vec<_>>().join(", ").into(),
                ]
            })
            .collect(),
    }
}

/// Lange Seiten verteilen sich auf mehrere Zeilen, weil eine Zelle in Excel höchstens 32.767 Zeichen fasst.
pub fn pages(list: &[Page]) -> Sheet {
    let mut rows = vec![];
    for p in list {
        let chars: Vec<char> = p.body.chars().collect();
        let mut parts: Vec<String> = chars.chunks(16_000).map(|c| c.iter().collect()).collect();
        if parts.is_empty() {
            parts.push(String::new());
        }
        for (n, t) in parts.into_iter().enumerate() {
            rows.push(vec![p.title.as_str().into(), ((n + 1) as i64).into(), t.into(), time(Some(p.created_at)), time(Some(p.updated_at))]);
        }
    }
    Sheet { name: "Seiten", head: head(&["Titel", "Teil", "Text", "Angelegt", "Geändert"]), rows }
}

pub fn history(list: &[Change]) -> Sheet {
    let source = |s: &str| SOURCES.iter().find(|x| x.0 == s).map_or_else(|| s.to_string(), |x| x.1.to_string());
    Sheet {
        name: "Verlauf",
        head: head(&["Zeit", "Objekt", "Vorgang", "Feld", "Vorher", "Nachher", "Quelle"]),
        rows: list
            .iter()
            .map(|c| vec![time(Some(c.at)), c.subject.as_str().into(), c.kind.as_str().into(), c.field.as_deref().into(), c.old.as_deref().into(), c.new.as_deref().into(), source(&c.source).into()])
            .collect(),
    }
}

/// Nur Werte, nie Formeln. Texte bleiben Texte, auch wenn sie mit „=“ beginnen.
pub fn xlsx(sheets: &[Sheet]) -> Result<Vec<u8>, XlsxError> {
    // Grenzen von Excel.
    const MAX_CELL: usize = 32_000;
    let mut wb = Workbook::new();
    let bold = Format::new().set_bold();
    let text = Format::new().set_num_format("@").set_align(FormatAlign::Top);
    for s in sheets {
        let ws = wb.add_worksheet();
        ws.set_name(s.name)?;
        let mut width: Vec<usize> = s.head.iter().map(|h| h.chars().count()).collect();
        for (c, h) in s.head.iter().enumerate() {
            ws.write_string_with_format(0, c as u16, h, &bold)?;
        }
        for (r, row) in s.rows.iter().take(1_048_575).enumerate() {
            for (c, v) in row.iter().enumerate() {
                let (r, c16) = (r as u32 + 1, c as u16);
                match v {
                    Cell::Text(t) => {
                        let t: String = t.chars().take(MAX_CELL).collect();
                        width[c] = width[c].max(t.lines().map(|l| l.chars().count()).max().unwrap_or(0));
                        ws.write_string_with_format(r, c16, &t, &text)?;
                    }
                    Cell::Number(n) => {
                        ws.write_number(r, c16, *n)?;
                    }
                    Cell::Empty => {}
                }
            }
        }
        for (c, w) in width.iter().enumerate() {
            ws.set_column_width(c as u16, (*w).clamp(6, 60) as f64 + 2.0)?;
        }
        ws.set_freeze_panes(1, 0)?;
        if !s.rows.is_empty() && !s.head.is_empty() {
            ws.autofilter(0, 0, s.rows.len().min(1_048_575) as u32, s.head.len() as u16 - 1)?;
        }
    }
    wb.save_to_buffer()
}

/// Semikolon und UTF-8 mit Kennung, damit deutsche Tabellenprogramme die Datei ohne Nachfrage öffnen.
pub fn csv(s: &Sheet) -> String {
    let mut out = String::from("\u{feff}");
    let mut line = |cells: &mut dyn Iterator<Item = String>| {
        out.push_str(&cells.collect::<Vec<_>>().join(";"));
        out.push_str("\r\n");
    };
    line(&mut s.head.iter().map(|h| quote(h)));
    for r in &s.rows {
        line(&mut r.iter().map(|c| match c {
            Cell::Text(t) => quote(t),
            Cell::Number(n) => n.to_string().replace('.', ","),
            Cell::Empty => String::new(),
        }));
    }
    out
}

fn quote(s: &str) -> String {
    // Schutz vor Formeln, siehe docs/SECURITY.md.
    let risky = s.starts_with(['\t', '\r', '\n']) || s.trim_start().starts_with(['=', '+', '-', '@']);
    format!("\"{}{}\"", if risky { "'" } else { "" }, s.replace('"', "\"\""))
}

pub fn csv_zip(sheets: &[Sheet]) -> std::io::Result<Vec<u8>> {
    let mut z = zip::ZipWriter::new(Cursor::new(vec![]));
    let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for s in sheets {
        z.start_file(format!("{}.csv", s.name.to_lowercase()), opt)?;
        z.write_all(csv(s).as_bytes())?;
    }
    Ok(z.finish()?.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet() -> Sheet {
        Sheet { name: "Inventar", head: head(&["Name", "Zahl"]), rows: vec![vec!["=HYPERLINK(1)".into(), 5.into()], vec!["a;\"b\"\nc".into(), Cell::Empty], vec!["-1".into(), Cell::Number(1.5)], vec!["@x".into(), "+4".into()]] }
    }

    #[test]
    fn csv_is_quoted_and_safe() {
        assert_eq!(csv(&sheet()), "\u{feff}\"Name\";\"Zahl\"\r\n\"'=HYPERLINK(1)\";5\r\n\"a;\"\"b\"\"\nc\";\r\n\"'-1\";1,5\r\n\"'@x\";\"'+4\"\r\n");
    }

    #[test]
    fn files_are_readable() {
        let names = |b: Vec<u8>| {
            let z = zip::ZipArchive::new(Cursor::new(b)).unwrap();
            z.file_names().map(|n| n.unwrap().into_owned()).collect::<Vec<String>>()
        };
        assert_eq!(names(csv_zip(&[sheet()]).unwrap()), ["inventar.csv"]);
        let x = xlsx(&[sheet()]).unwrap();
        let mut z = zip::ZipArchive::new(Cursor::new(x)).unwrap();
        let mut s = String::new();
        std::io::Read::read_to_string(&mut z.by_name("xl/worksheets/sheet1.xml").unwrap(), &mut s).unwrap();
        assert!(!s.contains("<f>"), "keine Formeln");
    }
}
