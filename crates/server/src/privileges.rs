//! Rechte setzen und endgültig abgeben, bevor Datenbank und Netz geöffnet werden.
use crate::config::Config;
use nix::{
    fcntl::OFlag,
    sys::stat::{umask, Mode},
    unistd::{setgid, setgroups, setuid, Gid, Uid},
};
use std::{
    fs,
    os::unix::fs::{fchown, MetadataExt, OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
};

pub fn prepare(c: &Config) -> Result<(), String> {
    umask(Mode::from_bits_truncate(0o007));
    let dir = &c.data_dir;
    let as_user = !Uid::effective().is_root();
    if !as_user {
        if c.uid == 0 {
            return Err("PUID=0 ist nicht vorgesehen, Nodus.nx läuft nie als Root. Unraid-Standard ist PUID=99, PGID=100.".into());
        }
        fs::create_dir_all(dir).map_err(|e| format!("{} lässt sich nicht anlegen: {e}", dir.display()))?;
        hand_over(dir, c)?;
        let (uid, gid) = (Uid::from_raw(c.uid), Gid::from_raw(c.gid));
        let e = |what: &'static str| move |err: nix::Error| format!("Benutzerwechsel nicht möglich ({what}: {err}). Der Container braucht SETUID und SETGID oder den Start mit --user.");
        setgroups(&[]).map_err(e("setgroups"))?;
        setgid(gid).map_err(e("setgid"))?;
        setuid(uid).map_err(e("setuid"))?;
        if Uid::effective() != uid || Uid::current() != uid || Gid::effective() != gid || setuid(Uid::from_raw(0)).is_ok() {
            return Err("Der Benutzerwechsel ist nicht endgültig.".into());
        }
    }
    if as_user {
        tracing::info!(uid = %Uid::effective(), gid = %Gid::effective(), "Start ohne Root, PUID und PGID werden nicht ausgewertet");
    }
    own_modes(dir);
    writable(dir, as_user)
}

/// Rechte der eigenen Dateien. Läuft nach dem Benutzerwechsel, denn nur der Besitzer darf sie ohne weitere Capability ändern.
pub fn own_modes(dir: &Path) {
    set_mode(dir, 0o770);
    for (p, kind) in own_files(dir) {
        set_mode(&p, kind);
    }
}

/// Dateien, die Nodus.nx selbst anlegt, mit ihren Rechten.
fn own_files(dir: &Path) -> Vec<(PathBuf, u32)> {
    let list = |d: &Path| fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).collect::<Vec<_>>();
    let mut out = vec![];
    for p in list(dir) {
        match p.file_name().and_then(|n| n.to_str()) {
            Some("secret.key") => out.push((p, 0o600)),
            Some(n) if n.starts_with("nodus.db") || n.starts_with("restore.") => out.push((p, 0o660)),
            Some("backups") if is_dir(&p) => {
                out.extend(list(&p).into_iter().filter(|b| b.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("nodus-"))).map(|b| (b, 0o660)));
                out.push((p, 0o770));
            }
            _ => {}
        }
    }
    out
}

fn set_mode(p: &Path, mode: u32) {
    let Ok(m) = fs::symlink_metadata(p) else { return };
    if !m.file_type().is_symlink() && m.uid() == Uid::effective().as_raw() && m.mode() & 0o777 != mode {
        let _ = fs::set_permissions(p, fs::Permissions::from_mode(mode));
    }
}

/// Übergibt ein leeres oder von Nodus.nx angelegtes Verzeichnis. Fremde Dateien bleiben unverändert.
fn hand_over(dir: &Path, c: &Config) -> Result<(), String> {
    let mut list = fs::read_dir(dir).map_err(|e| format!("{} ist nicht lesbar: {e}", dir.display()))?.flatten().peekable();
    if list.peek().is_some() && !dir.join("nodus.db").exists() {
        return Ok(());
    }
    give(dir, c);
    for (p, _) in own_files(dir) {
        give(&p, c);
    }
    Ok(())
}

fn is_dir(p: &Path) -> bool {
    fs::symlink_metadata(p).is_ok_and(|m| m.is_dir())
}

/// Fehler bleiben hier ohne Folge, die Schreibprobe danach entscheidet. Verweise werden nie verfolgt.
fn give(p: &Path, c: &Config) {
    // Erst öffnen, dann über die offene Datei ändern: dazwischen lässt sich nichts unterschieben.
    let Ok(f) = fs::File::options().read(true).custom_flags(OFlag::O_NOFOLLOW.bits() | OFlag::O_NONBLOCK.bits()).open(p) else { return };
    let Ok(m) = f.metadata() else { return };
    if (m.is_dir() || m.is_file() && m.nlink() == 1) && (m.uid(), m.gid()) != (c.uid, c.gid) {
        let _ = fchown(&f, Some(c.uid), Some(c.gid));
    }
}

fn writable(dir: &Path, as_user: bool) -> Result<(), String> {
    let (uid, gid) = (Uid::effective(), Gid::effective());
    let what = |p: &Path| {
        let found = fs::metadata(p).map_or("nicht vorhanden oder nicht lesbar".into(), |m| format!("Besitzer {}:{}, Rechte {:04o}", m.uid(), m.gid(), m.mode() & 0o7777));
        let by = if as_user { "--user" } else { "PUID/PGID" };
        format!(
            "{} ist nicht beschreibbar.\n  Gefunden:  {found}\n  Benötigt:  schreibbar für {uid}:{gid} ({by})\n  Lösung:    Unraid, Tools, New Permissions auf appdata/nodus-nx anwenden\n             oder {by} auf den Besitzer des Ordners setzen.",
            p.display()
        )
    };
    let probe = dir.join(".nodus-schreibprobe");
    fs::write(&probe, b"").map_err(|e| match e.kind() {
        std::io::ErrorKind::ReadOnlyFilesystem => format!("{} ist schreibgeschützt eingebunden.\n  Lösung:    Die Einbindung ohne „:ro“ anlegen.", dir.display()),
        std::io::ErrorKind::StorageFull => format!("Auf dem Datenträger von {} ist kein Platz mehr.", dir.display()),
        _ => what(dir),
    })?;
    let _ = fs::remove_file(&probe);
    for n in ["nodus.db", "nodus.db-wal"] {
        let p = dir.join(n);
        if p.exists() && fs::OpenOptions::new().read(true).append(true).open(&p).is_err() {
            return Err(what(&p));
        }
    }
    Ok(())
}
