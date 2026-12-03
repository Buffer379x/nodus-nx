//! Woran ein Eintrag hängt: Gäste am Host, alles andere am Uplink.
use crate::{Id, Inventory};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Serialize, Debug, PartialEq)]
pub struct Link {
    pub id: Id,
    pub parent: Option<Id>,
    /// `host`, `wifi` oder `lan`
    pub medium: &'static str,
    pub detail: Option<String>,
}

/// Jeder sichtbare Eintrag mit höchstens einem Weg nach oben. Kreise werden aufgetrennt.
pub fn links(inv: &Inventory) -> Vec<Link> {
    let mut up: HashMap<Id, Id> = HashMap::new();
    let mut out = vec![];
    let shown = |id: Id| inv.entity(id).is_some_and(|e| e.archived_at.is_none() && e.kind != "disk");
    for e in inv.entities.iter().filter(|e| shown(e.id)) {
        let mut l = Link { id: e.id, parent: None, medium: "lan", detail: None };
        if let Some(h) = e.host.filter(|h| shown(*h) && *h != e.id) {
            (l.parent, l.medium) = (Some(h), "host");
        } else {
            let mut c: Vec<_> = e.interfaces.iter().filter(|i| i.uplink.is_some_and(|u| shown(u) && u != e.id)).collect();
            // Kabel vor WLAN.
            c.sort_by_key(|i| i.medium == "wifi");
            if let Some(i) = c.first() {
                (l.parent, l.detail) = (i.uplink, i.uplink_detail.clone());
                if i.medium == "wifi" {
                    l.medium = "wifi";
                }
            }
        }
        if let Some(p) = l.parent {
            let mut at = Some(p);
            while let Some(x) = at.filter(|x| *x != e.id) {
                at = up.get(&x).copied();
            }
            if at == Some(e.id) {
                (l.parent, l.medium, l.detail) = (None, "lan", None);
            } else {
                up.insert(e.id, p);
            }
        }
        out.push(l);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::*;

    fn up(id: i64, to: &[(i64, &str)]) -> crate::Entity {
        let ifs = to.iter().map(|(u, m)| {
            let mut i = iface(None, vec![]);
            (i.uplink, i.medium) = (Some(*u), (*m).into());
            i
        });
        ent(id, &format!("e{id}"), ifs.collect())
    }

    #[test]
    fn one_way_up_and_no_circles() {
        let mut guest = up(5, &[(2, "lan")]);
        guest.host = Some(4);
        let mut disk = up(6, &[]);
        disk.kind = "disk".into();
        disk.host = Some(4);
        let mut old = up(7, &[]);
        old.archived_at = Some(1);
        // 1 und 2 hängen im Kreis, 3 hat WLAN und Kabel, 8 hängt an einem archivierten, 9 an sich selbst.
        let i = inv(vec![up(1, &[(2, "lan")]), up(2, &[(1, "lan")]), up(3, &[(1, "wifi"), (2, "lan")]), up(4, &[(2, "wifi")]), guest, disk, old, up(8, &[(7, "lan")]), up(9, &[(9, "lan")])], vec![]);
        let l = links(&i);
        let get = |id: i64| l.iter().find(|x| x.id == id).map(|x| (x.parent, x.medium));
        assert_eq!((get(1), get(2)), (Some((Some(2), "lan")), Some((None, "lan"))));
        assert_eq!((get(3), get(4), get(5)), (Some((Some(2), "lan")), Some((Some(2), "wifi")), Some((Some(4), "host"))));
        assert_eq!((get(6), get(7), get(8), get(9)), (None, None, Some((None, "lan")), Some((None, "lan"))));
    }
}
