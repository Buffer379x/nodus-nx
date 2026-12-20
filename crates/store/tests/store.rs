use nodus_core::filter;
use nodus_store::*;
use serde_json::json;
use std::collections::BTreeMap;

async fn store() -> (tempfile::TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::open(d.path()).await.unwrap();
    (d, s)
}

fn input(v: serde_json::Value) -> EntityInput {
    serde_json::from_value(v).unwrap()
}

async fn net(s: &Store, cidr: &str) -> Result<i64> {
    s.save_network(None, NetworkInput { cidr: cidr.into(), name: "Netz".into(), vlan: None, description: None, gateway: None, domain: None }).await
}

fn field(e: &Error) -> &'static str {
    match e {
        Error::Invalid { field: Some(f), .. } => f,
        e => panic!("{e}"),
    }
}

#[tokio::test]
async fn entity_lifecycle() {
    let (_d, s) = store().await;
    let n = net(&s, "10.77.10.0/24").await.unwrap();
    let id = s
        .create_entity(input(json!({"set": {"name": " atlas ", "kind": "server", "category": "Server"}, "tags": ["kern", "Kern"],
            "interfaces": [{"medium": "lan", "mac": "00-00-5E-00-53-01", "addresses": [{"ip": "10.77.10.5", "assignment": "static"}]}]})))
        .await
        .unwrap();
    let inv = s.inventory().await.unwrap();
    let e = inv.entity(id).unwrap();
    assert_eq!((e.name.as_str(), e.kind.as_str(), e.status_name()), ("atlas", "server", "nur dokumentiert"));
    assert_eq!(inv.category_name(e.category), Some("Server"));
    assert_eq!(e.tags.len(), 1);
    assert_eq!(e.interfaces[0].mac.as_deref(), Some("00:00:5e:00:53:01"));
    assert_eq!(e.main_address().unwrap().network, Some(n));
    assert_eq!(e.sources, ["manual"]);
    assert!(e.overridden.is_empty());

    s.update_entity(id, input(json!({"set": {"location": "Keller"}}))).await.unwrap();
    s.update_entity(id, input(json!({"set": {"location": "Keller"}}))).await.unwrap();
    s.update_entity(id, input(json!({"set": {"location": null}}))).await.unwrap();
    let c = s.changes(ChangeQuery { entity: Some(id), ..Default::default() }).await.unwrap();
    assert_eq!(c.iter().filter(|c| c.field.as_deref() == Some("location")).count(), 2, "unverändert schreibt nichts");
    assert_eq!(c.last().unwrap().kind, "created");
    assert_eq!(s.inventory().await.unwrap().entity(id).unwrap().location, None);

    s.delete_entity(id).await.unwrap();
    assert!(s.inventory().await.unwrap().entity(id).is_none());
    let c = s.changes(ChangeQuery::default()).await.unwrap();
    assert!(c.iter().all(|c| c.subject == "atlas" || c.kind == "network"));
    assert!(matches!(s.delete_entity(id).await, Err(Error::NotFound)));
}

#[tokio::test]
async fn validation() {
    let (_d, s) = store().await;
    let id = s.create_entity(input(json!({"set": {"name": "a"}}))).await.unwrap();
    for (v, f) in [
        (json!({"set": {"name": " "}}), "name"),
        (json!({"set": {"name": null}}), "name"),
        (json!({"set": {"kind": "ufo"}}), "kind"),
        (json!({"set": {"url": "javascript:alert(1)"}}), "url"),
        (json!({"set": {"host": id.to_string()}}), "host"),
        (json!({"set": {"host": "999"}}), "host"),
        (json!({"set": {"status": "online"}}), "set"),
        (json!({"interfaces": [{"medium": "lan", "mac": "x"}]}), "mac"),
        (json!({"interfaces": [{"medium": "lan", "addresses": [{"ip": "10.77.1"}]}]}), "ip"),
        (json!({"interfaces": [{"medium": "lan", "addresses": [{"ip": "10.77.1.1"}, {"ip": "10.77.1.1"}]}]}), "ip"),
        (json!({"interfaces": [{"medium": "lan", "uplink": id}]}), "interfaces"),
        (json!({"custom": {"7": "x"}}), "custom"),
    ] {
        assert_eq!(field(&s.update_entity(id, input(v.clone())).await.unwrap_err()), f, "{v}");
    }
    let e = s.inventory().await.unwrap();
    assert_eq!(e.entity(id).unwrap().name, "a", "Fehler lassen nichts zurück");
    assert!(e.entity(id).unwrap().interfaces.is_empty());
    assert_eq!(field(&net(&s, "10.77.1.0").await.unwrap_err()), "cidr");
    net(&s, "10.77.1.0/24").await.unwrap();
    assert_eq!(field(&net(&s, "10.77.1.9/24").await.unwrap_err()), "cidr");
}

#[tokio::test]
async fn host_cycle_and_delete() {
    let (_d, s) = store().await;
    let a = s.create_entity(input(json!({"set": {"name": "a"}}))).await.unwrap();
    let b = s.create_entity(input(json!({"set": {"name": "b", "host": a.to_string()}}))).await.unwrap();
    assert_eq!(field(&s.update_entity(a, input(json!({"set": {"host": b.to_string()}}))).await.unwrap_err()), "host");
    s.delete_entity(a).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entity(b).unwrap().host, None);
    assert!(s.fields(b).await.unwrap().iter().all(|f| f.field != "host"));
}

#[tokio::test]
async fn networks_relocate() {
    let (_d, s) = store().await;
    let id = s.create_entity(input(json!({"set": {"name": "a"}, "interfaces": [{"medium": "lan", "addresses": [{"ip": "10.77.1.5"}, {"ip": "2001:db8:77::5"}]}]}))).await.unwrap();
    let loc = async |s: &Store| s.inventory().await.unwrap().entity(id).unwrap().addresses().map(|a| a.network).collect::<Vec<_>>();
    assert_eq!(loc(&s).await, [None, None]);
    let wide = net(&s, "10.77.0.0/16").await.unwrap();
    assert_eq!(loc(&s).await, [Some(wide), None]);
    let narrow = net(&s, "10.77.1.0/24").await.unwrap();
    let v6 = net(&s, "2001:db8:77::/64").await.unwrap();
    assert_eq!(loc(&s).await, [Some(narrow), Some(v6)]);
    s.delete_network(narrow).await.unwrap();
    assert_eq!(loc(&s).await, [Some(wide), Some(v6)]);
}

#[tokio::test]
async fn ranges() {
    let (_d, s) = store().await;
    let n = net(&s, "10.77.1.0/24").await.unwrap();
    let r = |a: &str, b: &str, k: &str| RangeInput { from: a.into(), to: Some(b.into()), kind: k.into(), label: None, color: None };
    let id = s.save_range(n, None, r("10.77.1.100", "10.77.1.199", "dhcp")).await.unwrap();
    assert_eq!(field(&s.save_range(n, None, r("10.77.1.150", "10.77.1.220", "dhcp")).await.unwrap_err()), "from");
    s.save_range(n, None, r("10.77.1.150", "", "reserved")).await.unwrap();
    assert_eq!(field(&s.save_range(n, None, r("10.77.1.9", "10.77.1.5", "dhcp")).await.unwrap_err()), "to");
    assert_eq!(field(&s.save_range(n, None, r("10.77.2.1", "", "dhcp")).await.unwrap_err()), "from");
    s.save_range(n, Some(id), r("10.77.1.100", "10.77.1.180", "dhcp")).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().network(n).unwrap().ranges.len(), 2);
    let shrink = NetworkInput { cidr: "10.77.1.0/26".into(), name: "x".into(), vlan: None, description: None, gateway: None, domain: None };
    assert_eq!(field(&s.save_network(Some(n), shrink).await.unwrap_err()), "cidr");
    s.delete_range(n, id).await.unwrap();
}

#[tokio::test]
async fn bulk_and_undo() {
    let (_d, s) = store().await;
    let a = s.create_entity(input(json!({"set": {"name": "a", "location": "Büro"}, "tags": ["alt"]}))).await.unwrap();
    let b = s.create_entity(input(json!({"set": {"name": "b"}}))).await.unwrap();
    let op = s
        .bulk(Bulk { ids: vec![a, b], set: BTreeMap::from([("location".into(), Some("Keller".into()))]), add_tags: vec!["neu".into()], remove_tags: vec!["alt".into()], archived: Some(true) })
        .await
        .unwrap();
    let i = s.inventory().await.unwrap();
    assert!([a, b].iter().all(|x| i.entity(*x).unwrap().location.as_deref() == Some("Keller") && i.entity(*x).unwrap().archived_at.is_some()));
    // b wird danach von Hand geändert und bleibt so.
    s.update_entity(b, input(json!({"set": {"location": "Dach"}}))).await.unwrap();
    s.undo(op).await.unwrap();
    let i = s.inventory().await.unwrap();
    let (ea, eb) = (i.entity(a).unwrap(), i.entity(b).unwrap());
    assert_eq!((ea.location.as_deref(), eb.location.as_deref()), (Some("Büro"), Some("Dach")));
    assert_eq!(ea.tags.iter().map(|t| i.tag_name(*t).unwrap()).collect::<Vec<_>>(), ["alt"]);
    assert!(eb.tags.is_empty() && ea.archived_at.is_none());
    assert!(matches!(s.undo(op).await, Err(Error::NotFound)));
}

#[tokio::test]
async fn sources_and_overrides() {
    let (_d, s) = store().await;
    let id = s.create_entity(input(json!({"set": {"name": "Wunschname"}}))).await.unwrap();
    s.exec(&format!(
        "INSERT INTO integration (id, kind, name, base_url, created_at) VALUES (1, 'unraid', 'Fels', 'https://10.77.0.1', 1); \
         INSERT INTO source_record (source, integration_id, record_type, external_key, attrs, attrs_hash, first_seen, last_seen, entity_id) VALUES \
         ('unraid', 1, 'container','x','{{\"fields\":{{\"name\":\"ct-1\",\"image\":\"beispiel/app:1\"}}}}', x'00', 1, 1, {id})"
    ))
    .await
    .unwrap();
    s.update_entity(id, input(json!({"set": {"os": "Linux"}}))).await.unwrap();
    let f = s.fields(id).await.unwrap();
    let name = f.iter().find(|f| f.field == "name").unwrap();
    assert_eq!((name.value.as_deref(), name.from.as_deref(), name.values.len()), (Some("Wunschname"), Some("manual"), 2));
    let i = s.inventory().await.unwrap();
    assert_eq!(i.entity(id).unwrap().image.as_deref(), Some("beispiel/app:1"));
    assert_eq!(i.entity(id).unwrap().sources, ["unraid", "manual"]);
    // Aufheben zeigt wieder die Quelle.
    s.update_entity(id, input(json!({"set": {"name": null}}))).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entity(id).unwrap().name, "ct-1");
}

#[tokio::test]
async fn custom_fields_and_labels() {
    let (_d, s) = store().await;
    let f = s.save_field(None, CustomFieldInput { name: "Kauf".into(), kind: "date".into(), options: vec![] }).await.unwrap();
    let id = s.create_entity(input(json!({"set": {"name": "a", "category": "Alt"}}))).await.unwrap();
    let up = |v: &str| input(json!({"custom": {f.to_string(): v}}));
    assert_eq!(field(&s.update_entity(id, up("morgen")).await.unwrap_err()), "custom");
    s.update_entity(id, up("2026-01-31")).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entity(id).unwrap().custom[&f], "2026-01-31");
    let cat = s.inventory().await.unwrap().categories[0].id;
    s.rename_label(false, cat, "Neu").await.unwrap();
    assert_eq!(s.inventory().await.unwrap().category_name(Some(cat)), Some("Neu"));
    s.delete_label(false, cat).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entity(id).unwrap().category, None);
}

#[tokio::test]
async fn accounts_and_sessions() {
    let (_d, s) = store().await;
    assert!(!s.has_user().await.unwrap());
    let u = s.create_user("ich", "hash").await.unwrap();
    assert!(matches!(s.create_user("zwei", "hash").await, Err(Error::Conflict(_))));
    assert_eq!(s.password_of("ICH").await.unwrap().unwrap().0, u);
    s.create_session(&[1; 32], u, "c", "10.77.0.2", "x").await.unwrap();
    s.create_session(&[2; 32], u, "c", "10.77.0.3", "x").await.unwrap();
    assert_eq!(s.sessions(u, &[1; 32]).await.unwrap().len(), 2);
    assert_eq!(s.revoke(u, Some("0202020202020202"), &[1; 32]).await.unwrap(), 1);
    assert!(s.session(&[2; 32]).await.unwrap().is_none() && s.session(&[1; 32]).await.unwrap().is_some());
}

#[tokio::test]
async fn backup_and_restore() {
    let (d, s) = store().await;
    let u = s.create_user("ich", "hash").await.unwrap();
    s.create_session(&[1; 32], u, "c", "", "").await.unwrap();
    let id = s.create_entity(input(json!({"set": {"name": "vorher"}}))).await.unwrap();
    let name = s.backup("manual").await.unwrap();
    let list = s.backups().await.unwrap();
    assert_eq!((list.len(), list[0].kind.as_str(), list[0].sha256.as_ref().unwrap().len()), (1, "manual", 64));
    s.update_entity(id, input(json!({"set": {"name": "nachher"}}))).await.unwrap();

    let file = s.backup_path(&name).unwrap();
    s.restore(&file, None, false).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entity(id).unwrap().name, "vorher");
    assert!(s.session(&[1; 32]).await.unwrap().is_none(), "Sitzungen sind nie Teil einer Sicherung");
    assert!(s.backups().await.unwrap().iter().any(|b| b.kind == "restore"));
    s.create_entity(input(json!({"set": {"name": "weiter"}}))).await.unwrap();

    // Ungeeignetes ändert nichts.
    let bad = d.path().join("bad");
    std::fs::write(&bad, b"nichts").unwrap();
    assert_eq!(field(&s.restore(&bad, None, false).await.unwrap_err()), "file");
    let mut broken = std::fs::read(&file).unwrap();
    let len = broken.len();
    broken[4096..len / 2].fill(0xff);
    std::fs::write(&bad, &broken).unwrap();
    assert!(s.restore(&bad, None, false).await.is_err());
    assert_eq!(s.inventory().await.unwrap().entities.len(), 2);
    // Nach der Einrichtung gibt es keine Wiederherstellung ohne Anmeldung mehr.
    assert!(matches!(s.restore(&file, None, true).await.unwrap_err(), Error::Conflict(_)));
    // Veränderte Sicherung aus dem eigenen Ordner.
    let sum = format!("{}.sha256", file.display());
    let right = std::fs::read_to_string(&sum).unwrap();
    std::fs::write(&sum, format!("{}  x", "0".repeat(64))).unwrap();
    assert_eq!(field(&s.restore(&file, None, false).await.unwrap_err()), "file");
    std::fs::write(&sum, right).unwrap();
    // Auslöser, fremde Tabellen und ein zweites Konto kommen nicht hinein.
    for sql in [
        "CREATE TRIGGER t AFTER INSERT ON entity BEGIN DELETE FROM entity; END",
        "CREATE TABLE \"x\" (a)",
        "CREATE VIEW v AS SELECT password FROM user",
        "INSERT INTO user (name, password, created_at) VALUES ('zweite', 'x', 0)",
    ] {
        let evil = d.path().join("evil");
        std::fs::copy(&file, &evil).unwrap();
        let other = tempfile::tempdir().unwrap();
        std::fs::rename(&evil, other.path().join("nodus.db")).unwrap();
        let e = Store::open(other.path()).await.unwrap();
        e.exec(sql).await.unwrap();
        let made = other.path().join("made");
        e.exec(&format!("VACUUM INTO '{}'", made.display())).await.unwrap();
        assert_eq!(field(&s.restore(&made, None, false).await.unwrap_err()), "file", "{sql}");
    }
    assert_eq!(s.inventory().await.unwrap().entities.len(), 2);
    assert!(!d.path().join("restore.db").exists() && !d.path().join("restore.schema.db").exists());
    for n in ["../nodus.db", "nodus-..-x.db", "nodus.db", "x"] {
        assert!(s.backup_path(n).is_err(), "{n}");
    }
}

#[tokio::test]
async fn reopen_keeps_data() {
    let d = tempfile::tempdir().unwrap();
    let s = Store::open(d.path()).await.unwrap();
    s.create_entity(input(json!({"set": {"name": "bleibt"}}))).await.unwrap();
    s.set_setting("appearance", &json!({"theme": "strang"})).await.unwrap();
    s.close().await;
    let s = Store::open(d.path()).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entities[0].name, "bleibt");
    assert_eq!(s.settings().await.unwrap()["appearance"]["theme"], "strang");
    s.close().await;
    // Datenbank einer neueren Version wird nicht angefasst.
    let s = Store::open(d.path()).await.unwrap();
    s.exec("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (9999,'x',1,x'00',0)").await.unwrap();
    s.close().await;
    assert!(matches!(Store::open(d.path()).await, Err(Error::Migration(_))));
}

#[tokio::test]
async fn five_thousand_entries() {
    let (_d, s) = store().await;
    net(&s, "10.77.0.0/16").await.unwrap();
    let mut sql = String::from("BEGIN;");
    for i in 1..=5000 {
        sql += &format!("INSERT INTO entity (id, kind, name, created_at) VALUES ({i}, 'iot', 'geraet-{i}', 0);INSERT INTO interface (id, entity_id, mac) VALUES ({i}, {i}, '00:00:5e:00:53:01');INSERT INTO address (interface_id, network_id, ip) VALUES ({i}, 1, x'00000000000000000000ffff0a4d{:04x}');", i);
    }
    s.exec(&(sql + "COMMIT;")).await.unwrap();
    let t = std::time::Instant::now();
    let i = s.inventory().await.unwrap();
    let load = t.elapsed();
    let t = std::time::Instant::now();
    let p = filter::parse("art:iot ip:10.77.1 geraet");
    let n = i.entities.iter().filter(|e| filter::matches(&i, e, &p, 0)).count();
    println!("laden {load:?}, filtern {:?}, {n} Treffer", t.elapsed());
    assert_eq!(i.entities.len(), 5000);
    assert!(n > 0);
}

#[tokio::test]
async fn pages_know_their_links_and_notice_conflicts() {
    let dir = tempfile::tempdir().unwrap();
    let s = Store::open(dir.path()).await.unwrap();
    let x = |title: &str, body: &str, at: i64| nodus_store::PageInput { title: title.into(), body: body.into(), updated_at: at };
    let p = s.add_page(x(" Neustart ", "[a](#/geraet/7) [b](#/geraet/12?x) #/geraet/7 #/geraet/", 0)).await.unwrap();
    assert_eq!((p.title.as_str(), p.entities()), ("Neustart", vec![7, 12]));
    assert!(s.add_page(x("neustart", "", 0)).await.is_err(), "Titel doppelt");
    assert!(s.add_page(x("", "", 0)).await.is_err() && s.add_page(x("x", &"a".repeat(200_001), 0)).await.is_err());
    let q = s.save_page(p.id, x("Neustart", "neu", p.updated_at)).await.unwrap().unwrap();
    assert!(q.updated_at > p.updated_at);
    assert!(s.save_page(p.id, x("Neustart", "alt", p.updated_at)).await.unwrap().is_none(), "veralteter Stand");
    assert_eq!(s.pages().await.unwrap()[0].body, "neu");
    s.delete_page(p.id).await.unwrap();
    assert!(s.save_page(p.id, x("a", "", 0)).await.is_err() && s.delete_page(p.id).await.is_err());
}

#[tokio::test]
async fn disk_fields_and_ack() {
    let (_d, s) = store().await;
    let id = s
        .create_entity(input(json!({
            "set": {
                "name": "Disk 1",
                "kind": "disk",
                "bay": "Bay 1",
                "disk_media": "HDD",
                "disk_size": "4 TB",
                "disk_rpm": "7200",
                "disk_cache": "256 MB",
                "disk_interface": "SATA",
                "disk_serial": "S77-0001",
                "disk_firmware": "1A-alt",
                "disk_fw_update": "ja",
                "disk_made": "2023-05-01",
                "disk_bought": "2024-02-15"
            }
        })))
        .await
        .unwrap();
    let e = s.inventory().await.unwrap().entity(id).cloned().unwrap();
    assert_eq!(e.bay.as_deref(), Some("Bay 1"));
    assert_eq!(e.disk_serial.as_deref(), Some("S77-0001"));
    assert_eq!(e.disk_firmware.as_deref(), Some("1A-alt"));
    assert_eq!(e.disk_fw_update.as_deref(), Some("ja"));
    assert_eq!(e.disk_bought.as_deref(), Some("2024-02-15"));

    // Freitext-Datum wird akzeptiert; ungültiger Update-Wert wird weiter abgewiesen.
    s.update_entity(id, input(json!({"set": {"disk_bought": "ca. 2021", "disk_made": "15.05.2020"}}))).await.unwrap();
    let e_dt = s.inventory().await.unwrap().entity(id).cloned().unwrap();
    assert_eq!(e_dt.disk_bought.as_deref(), Some("ca. 2021"));
    assert_eq!(e_dt.disk_made.as_deref(), Some("15.05.2020"));
    assert_eq!(field(&s.update_entity(id, input(json!({"set": {"disk_fw_update": "vielleicht"}}))).await.unwrap_err()), "disk_fw_update");

    // „Behalten“ speichert acked_value; spätere manuelle Änderung setzt acked_value zurück.
    s.update_entity(id, input(json!({"ack": {"disk_firmware": "2B"}}))).await.unwrap();
    let f = s.fields(id).await.unwrap();
    assert_eq!(f.iter().find(|x| x.field == "disk_firmware").and_then(|x| x.acked.as_deref()), Some("2B"));

    s.update_entity(id, input(json!({"set": {"disk_firmware": "1A-neu"}}))).await.unwrap();
    let f2 = s.fields(id).await.unwrap();
    assert_eq!(f2.iter().find(|x| x.field == "disk_firmware").and_then(|x| x.acked.as_deref()), None);

    // „Übernehmen“ (null) hebt den manuellen Override auf.
    s.update_entity(id, input(json!({"set": {"disk_firmware": null}}))).await.unwrap();
    let e2 = s.inventory().await.unwrap().entity(id).cloned().unwrap();
    assert_eq!(e2.disk_firmware, None);
}

#[tokio::test]
async fn smart_tests_crud_and_eu_date() {
    let (_d, s) = store().await;
    let disk_id = s.create_entity(input(json!({"set": {"name": "Disk 1", "kind": "disk"}}))).await.unwrap();

    // Ungültiges EU-Datum / falscher Status werden abgelehnt.
    assert_eq!(
        field(
            &s.create_smart_test(SmartTestInput {
                test_date: "2026-12-20".into(),
                kind: "SMART Short".into(),
                note: None,
                results: vec![],
            })
            .await
            .unwrap_err()
        ),
        "test_date"
    );
    assert_eq!(
        field(
            &s.create_smart_test(SmartTestInput {
                test_date: "31.02.2026".into(),
                kind: "SMART Short".into(),
                note: None,
                results: vec![],
            })
            .await
            .unwrap_err()
        ),
        "test_date"
    );

    // Anlegen, lesen, bearbeiten, archivieren, wiederherstellen und löschen.
    let id = s
        .create_smart_test(SmartTestInput {
            test_date: "20.12.2026".into(),
            kind: "SMART Extended".into(),
            note: Some("Q4".into()),
            results: vec![SmartResult { entity_id: disk_id, status: "warn".into(), note: Some("1 Sektor".into()) }],
        })
        .await
        .unwrap();
    let list = s.smart_tests().await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!((list[0].test_date.as_str(), list[0].results[0].status.as_str()), ("20.12.2026", "warn"));

    s.update_smart_test(
        id,
        SmartTestInput {
            test_date: "21.12.2026".into(),
            kind: "SMART Short".into(),
            note: None,
            results: vec![SmartResult { entity_id: disk_id, status: "ok".into(), note: None }],
        },
    )
    .await
    .unwrap();
    assert_eq!(s.smart_tests().await.unwrap()[0].test_date, "21.12.2026");

    s.archive_smart_test(id, true).await.unwrap();
    assert!(s.smart_tests().await.unwrap()[0].archived_at.is_some());
    s.archive_smart_test(id, false).await.unwrap();
    assert!(s.smart_tests().await.unwrap()[0].archived_at.is_none());

    s.delete_smart_test(id).await.unwrap();
    assert!(s.smart_tests().await.unwrap().is_empty());
}
