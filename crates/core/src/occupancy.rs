//! Belegung eines Netzes, beim Anzeigen gerechnet.
use crate::{ip, Id, Inventory, Network};
use serde::Serialize;
use std::{collections::HashMap, net::IpAddr};

#[derive(Serialize, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Cell {
    Net,
    Gateway,
    Conflict,
    Observed,
    Documented,
    Archived,
    Reserved,
    Dhcp,
    /// Nicht beobachtet. Das heißt nie „frei“.
    Unknown,
}

/// Zustand einer Adresse im Netz.
pub fn cell(inv: &Inventory, net: &Network, addr: IpAddr) -> Cell {
    cells(inv, net)(addr)
}

/// Für viele Adressen eines Netzes.
pub fn cells<'a>(inv: &'a Inventory, net: &'a Network) -> impl Fn(IpAddr) -> Cell + 'a {
    let claims = claims(inv, net.id);
    move |addr| cell_with(inv, net, addr, &claims)
}

type Claims = HashMap<IpAddr, Vec<(bool, bool)>>; // (archiviert, beobachtet)

fn claims(inv: &Inventory, net: Id) -> Claims {
    let mut m: Claims = HashMap::new();
    for (e, _, a) in inv.members(net) {
        m.entry(a.ip).or_default().push((e.archived_at.is_some(), a.state == "observed"));
    }
    m
}

fn cell_with(inv: &Inventory, net: &Network, addr: IpAddr, claims: &Claims) -> Cell {
    if inv.conflicts().iter().any(|c| c.network == net.id && c.ip == addr && c.is_error()) {
        return Cell::Conflict;
    }
    if net.gateway == Some(addr) {
        return Cell::Gateway;
    }
    if let Some(c) = claims.get(&addr) {
        return if c.iter().all(|x| x.0) {
            Cell::Archived
        } else if c.iter().any(|x| !x.0 && x.1) {
            Cell::Observed
        } else {
            Cell::Documented
        };
    }
    if net.cidr.is_edge(ip::to_num(addr)) {
        return Cell::Net;
    }
    // Reservierung geht vor DHCP-Bereich.
    let hit = |k: &str| net.ranges.iter().any(|r| r.kind == k && r.contains(addr));
    if hit("reserved") {
        Cell::Reserved
    } else if hit("dhcp") {
        Cell::Dhcp
    } else {
        Cell::Unknown
    }
}

/// Alle Zellen der Karte, leer wenn das Netz keine Karte hat.
pub fn map(inv: &Inventory, net: &Network) -> Vec<Cell> {
    if !net.cidr.has_map() {
        return vec![];
    }
    let claims = claims(inv, net.id);
    (net.cidr.first()..=net.cidr.last()).map(|n| cell_with(inv, net, ip::from_num(true, n), &claims)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{tests::*, Range};

    #[test]
    fn states() {
        let mut n = net(1, "10.77.1.0/24");
        n.gateway = Some("10.77.1.1".parse().unwrap());
        let r = |a: &str, b: &str, k: &str| Range { id: 0, from: a.parse().unwrap(), to: b.parse().unwrap(), kind: k.into(), label: None, color: None };
        n.ranges = vec![r("10.77.1.100", "10.77.1.199", "dhcp"), r("10.77.1.150", "10.77.1.150", "reserved")];
        let mut old = ent(3, "alt", vec![iface(None, vec![addr("10.77.1.9", Some(1))])]);
        old.archived_at = Some(1);
        let i = inv(
            vec![
                ent(1, "a", vec![iface(None, vec![addr("10.77.1.5", Some(1)), addr("10.77.1.7", Some(1))])]),
                ent(2, "b", vec![iface(None, vec![addr("10.77.1.5", Some(1))])]),
                old,
            ],
            vec![n],
        );
        let m = map(&i, &i.networks[0]);
        assert_eq!(m.len(), 256);
        for (k, c) in [(0, Cell::Net), (1, Cell::Gateway), (5, Cell::Conflict), (7, Cell::Documented), (9, Cell::Archived), (20, Cell::Unknown), (120, Cell::Dhcp), (150, Cell::Reserved), (255, Cell::Net)] {
            assert_eq!(m[k], c, "{k}");
        }
    }

    #[test]
    fn small_and_large() {
        for (c, len) in [("10.77.1.0/31", 2), ("10.77.1.1/32", 1), ("10.77.0.0/22", 1024), ("10.77.0.0/16", 0), ("2001:db8:77::/64", 0)] {
            let i = inv(vec![], vec![net(1, c)]);
            let m = map(&i, &i.networks[0]);
            assert_eq!(m.len(), len, "{c}");
            if len < 3 {
                assert!(m.iter().all(|c| *c == Cell::Unknown));
            }
        }
    }
}
