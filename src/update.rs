//! Updates über GitHub-Releases: suchen, prüfen und die laufende Programmdatei austauschen.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// `https://github.com/<Besitzer>/<Repo>`
pub const REPO: &str = env!("CARGO_PKG_REPOSITORY");
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Dorthin legen die Pakete für Linux das Programm.
const PAKET: &str = "/usr/bin/justizbeleg";
/// Höchstens alle sechs Stunden von selbst nachsehen.
const ABSTAND: i64 = 6 * 60 * 60;

/// Wie das Programm auf den Computer kam.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Art {
    /// Eigene Datei, die das Programm selbst austauscht
    Einzeln,
    Deb,
    Rpm,
}

impl Art {
    fn von(exe: &Path) -> Art {
        if cfg!(windows) || exe != Path::new(PAKET) {
            return Art::Einzeln;
        }
        // Auch in Debian kann es `rpm` geben, dort kennt es aber kein Paket.
        match Command::new("rpm").arg("-qf").arg(exe).output() {
            Ok(o) if o.status.success() => Art::Rpm,
            _ => Art::Deb,
        }
    }

    fn datei(self) -> &'static str {
        match self {
            Art::Einzeln if cfg!(windows) => "JustizBeleg.exe",
            Art::Einzeln => "JustizBeleg-linux-x86_64.tar.gz",
            Art::Deb => "JustizBeleg-linux-amd64.deb",
            Art::Rpm => "JustizBeleg-linux-x86_64.rpm",
        }
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    published_at: String,
    /// Beschreibung als Markdown, fehlt bei leeren Releases.
    body: Option<String>,
    assets: Vec<Datei>,
}

impl Release {
    fn version(&self) -> String {
        self.tag_name.trim_start_matches('v').into()
    }

    fn datei(&self, art: Art) -> Option<&Datei> {
        self.assets.iter().find(|a| a.name == art.datei())
    }
}

#[derive(Deserialize)]
struct Datei {
    name: String,
    browser_download_url: String,
    /// „sha256:…“, berechnet GitHub beim Hochladen.
    digest: Option<String>,
}

pub fn faellig(zuletzt: i64, jetzt: i64) -> bool {
    // Liegt die letzte Suche in der Zukunft, ging die Uhr einmal falsch.
    !(0..ABSTAND).contains(&(jetzt - zuletzt))
}

pub fn ist_neuer(version: &str, als: &str) -> bool {
    let teile = |v: &str| -> Option<Vec<u32>> {
        let t: Vec<u32> = v.trim_start_matches('v').split('.').map(|t| t.parse().ok()).collect::<Option<_>>()?;
        (t.len() == 3).then_some(t)
    };
    matches!((teile(version), teile(als)), (Some(a), Some(b)) if a > b)
}

fn holen(url: &str, minuten: u64) -> Result<Vec<u8>, String> {
    use ureq::tls::{RootCerts, TlsConfig};
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(Duration::from_secs(minuten * 60)))
        .user_agent(concat!("JustizBeleg/", env!("CARGO_PKG_VERSION")))
        // Zertifikate des Systems, sonst scheitert es hinter Virenscannern, die HTTPS mitlesen.
        .tls_config(TlsConfig::builder().root_certs(RootCerts::PlatformVerifier).build())
        .build()
        .into();
    let mut antwort = agent.get(url).call().map_err(|f| match f {
        ureq::Error::StatusCode(404) => "Es ist noch keine Version veröffentlicht.".to_string(),
        ureq::Error::StatusCode(403 | 429) => "GitHub nimmt gerade keine Anfragen an. Bitte später noch einmal versuchen.".into(),
        f => format!("Keine Verbindung zu GitHub. Ist der Computer mit dem Internet verbunden? ({f})"),
    })?;
    antwort.body_mut().with_config().limit(200 << 20).read_to_vec().map_err(|f| format!("Der Download wurde unterbrochen: {f}"))
}

fn github<T: serde::de::DeserializeOwned>(was: &str) -> Result<T, String> {
    let url = format!("{}/{was}", REPO.replace("https://github.com/", "https://api.github.com/repos/"));
    serde_json::from_slice(&holen(&url, 1)?).map_err(|f| format!("Unerwartete Antwort von GitHub: {f}"))
}

/// Liefert die Versionsnummer und was seit der installierten Version neu ist, falls es eine neuere gibt.
pub fn suchen() -> Result<Option<(String, String)>, String> {
    let r: Release = github("releases/latest")?;
    if !ist_neuer(&r.tag_name, VERSION) {
        return Ok(None);
    }
    let version = r.version();
    // Auch übersprungene Versionen beschreiben. Klappt das nicht, genügt die neueste.
    let alle = github("releases?per_page=100").unwrap_or_else(|_| vec![r]);
    Ok(Some((version.clone(), neues(&alle, VERSION, &version))))
}

/// Beschreibungen aller Versionen nach `von` bis `bis`, ohne die Hinweise zum Herunterladen.
fn neues(alle: &[Release], von: &str, bis: &str) -> String {
    let mut text = String::new();
    for r in alle.iter().filter(|r| ist_neuer(&r.tag_name, von) && !ist_neuer(&r.tag_name, bis)) {
        let zeilen = r.body.as_deref().unwrap_or_default().lines();
        let zeilen: Vec<_> = zeilen.take_while(|z| z.trim_matches(['#', '*', ':', ' ']) != "Herunterladen").collect();
        let inhalt = zeilen.join("\n");
        if !inhalt.trim().is_empty() {
            text += &format!("{}{}\n", ueberschrift(&r.version()), inhalt.trim());
        }
    }
    text
}

fn ueberschrift(version: &str) -> String {
    format!("# Neu in Version {version}\n")
}

/// Kürzt den gemerkten Text, falls inzwischen eine Version dazwischen installiert wurde. Die neueste steht oben.
pub fn neues_kuerzen(text: &mut String, installiert: &str) {
    if let Some(ab) = text.find(&ueberschrift(installiert)) {
        text.truncate(ab);
    }
}

/// Alle Versionen für dieses System mit Datum, die neueste zuerst.
pub fn versionen() -> Result<Vec<(String, String)>, String> {
    let alle: Vec<Release> = github("releases?per_page=100")?;
    let art = std::env::current_exe().map_or(Art::Einzeln, |e| Art::von(&e));
    let tag = |r: &Release| chrono::DateTime::parse_from_rfc3339(&r.published_at).map(|d| d.format("%d.%m.%Y").to_string()).unwrap_or_default();
    Ok(alle.iter().filter(|r| r.datei(art).is_some()).map(|r| (r.version(), tag(r))).collect())
}

fn mit_endung(p: &Path, endung: &str) -> PathBuf {
    let mut n = p.as_os_str().to_owned();
    n.push(endung);
    n.into()
}

fn pruefsumme_ok(daten: &[u8], digest: Option<&str>) -> bool {
    let ist: String = Sha256::digest(daten).iter().map(|b| format!("{b:02x}")).collect();
    digest.and_then(|d| d.strip_prefix("sha256:")).is_some_and(|soll| soll.eq_ignore_ascii_case(&ist))
}

/// Lädt die Version, prüft sie und tauscht die Programmdatei aus. Liefert die Datei zum Neustarten.
pub fn installieren(version: &str) -> Result<PathBuf, String> {
    // Vor dem Austausch fragen: Linux nennt ein ersetztes Programm danach „… (deleted)“.
    let exe = std::env::current_exe().map_err(|f| f.to_string())?;
    let art = Art::von(&exe);
    let r: Release = github(&format!("releases/tags/v{version}"))?;
    let datei = r.datei(art).ok_or(format!("Version {version} enthält keine Datei für dieses System."))?;
    let daten = holen(&datei.browser_download_url, 15)?;
    if !pruefsumme_ok(&daten, datei.digest.as_deref()) {
        return Err("Die geladene Datei ist beschädigt. Es wurde nichts verändert.".into());
    }
    let ergebnis = if art == Art::Einzeln { ersetzen(&exe, &daten) } else { paket_installieren(art, &daten) };
    ergebnis.map_err(|f| format!("Die Programmdatei {} lässt sich nicht austauschen: {f}", exe.display()))?;
    Ok(exe)
}

/// Ein Paket gehört dem System: Dessen Paketverwaltung installiert es, nachdem das Passwort eingegeben ist.
#[cfg(unix)]
fn paket_installieren(art: Art, daten: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let befehl: &[&str] = match art {
        // Die Pakete sind nicht signiert, neuere Fedora-Versionen lehnen sie sonst ab. Die Prüfsumme ist schon verglichen.
        Art::Rpm => &["rpm", "-U", "--oldpackage", "--replacepkgs", "--nosignature"],
        _ => &["apt-get", "install", "-y", "--allow-downgrades"],
    };
    // Nur für diesen Benutzer und noch nicht vorhanden, sonst könnte jemand ein anderes Paket unterschieben.
    let ordner = std::env::temp_dir().join(format!("justizbeleg-paket-{}", std::process::id()));
    std::fs::DirBuilder::new().mode(0o700).create(&ordner)?;
    let datei = ordner.join(art.datei());
    let aus = std::fs::write(&datei, daten).and_then(|()| Command::new("pkexec").args(befehl).arg(&datei).output());
    let _ = std::fs::remove_dir_all(&ordner);
    let aus = aus?;
    if aus.status.success() {
        return Ok(());
    }
    let text = String::from_utf8_lossy(&aus.stderr);
    Err(std::io::Error::other(text.trim().lines().last().unwrap_or("pkexec").to_string()))
}

#[cfg(windows)]
fn paket_installieren(_: Art, _: &[u8]) -> std::io::Result<()> {
    Err(std::io::ErrorKind::Unsupported.into())
}

fn ersetzen(exe: &Path, daten: &[u8]) -> std::io::Result<()> {
    let (neu, alt) = (mit_endung(exe, ".neu"), mit_endung(exe, ".alt"));
    let ergebnis = auspacken(&neu, daten).and_then(|()| {
        // Dieselben Rechte wie bisher, unter Linux gehört dazu das Ausführen.
        #[cfg(unix)]
        std::fs::set_permissions(&neu, std::fs::metadata(exe)?.permissions())?;
        // Eine laufende Datei lässt sich unter Windows umbenennen, aber nicht überschreiben.
        let _ = std::fs::remove_file(&alt);
        std::fs::rename(exe, &alt)?;
        std::fs::rename(&neu, exe).inspect_err(|_| _ = std::fs::rename(&alt, exe))
    });
    ergebnis.inspect_err(|_| _ = std::fs::remove_file(&neu))
}

#[cfg(windows)]
fn auspacken(ziel: &Path, daten: &[u8]) -> std::io::Result<()> {
    if !daten.starts_with(b"MZ") {
        return Err(std::io::Error::other("kein Windows-Programm"));
    }
    std::fs::write(ziel, daten)
}

#[cfg(unix)]
fn auspacken(ziel: &Path, daten: &[u8]) -> std::io::Result<()> {
    let archiv = mit_endung(ziel, ".tar.gz");
    std::fs::write(&archiv, daten)?;
    let aus = Command::new("tar").arg("-xzOf").arg(&archiv).arg("justizbeleg").output();
    let _ = std::fs::remove_file(&archiv);
    let aus = aus?;
    if !aus.status.success() || !aus.stdout.starts_with(b"\x7fELF") {
        return Err(std::io::Error::other("das Archiv enthält kein Programm"));
    }
    std::fs::write(ziel, aus.stdout)
}

/// Startet die neue Version. Virenscanner sperren eine frisch geladene Datei oft noch einige Sekunden.
/// Startet sie gar nicht, kommt die vorige zurück, sonst stünde man ohne Programm da.
pub fn starten(exe: &Path) -> Result<(), String> {
    starten_mit(exe, 15, Duration::from_secs(1)).map_err(|f| match zuruecknehmen(exe) {
        Ok(()) => format!("Die bisherige Version bleibt installiert. ({f})"),
        Err(z) => format!("Bitte das Programm neu herunterladen. ({f}; {z})"),
    })
}

fn zuruecknehmen(exe: &Path) -> std::io::Result<()> {
    let alt = mit_endung(exe, ".alt");
    // Ohne vorige Datei nichts löschen. Die neue kann der Virenscanner schon entfernt haben.
    std::fs::metadata(&alt)?;
    let _ = std::fs::remove_file(exe);
    std::fs::rename(alt, exe)
}

fn starten_mit(exe: &Path, versuche: u32, pause: Duration) -> Result<(), String> {
    let mut fehler = String::new();
    for _ in 0..versuche {
        match Command::new(exe).spawn() {
            Ok(mut kind) => {
                // Bricht sie gleich wieder ab, soll das alte Fenster offen bleiben.
                std::thread::sleep(pause * 3);
                return match kind.try_wait() {
                    Ok(Some(ende)) if !ende.success() => Err(format!("Das Programm wurde gleich wieder beendet, {ende}")),
                    _ => Ok(()),
                };
            }
            Err(f) => fehler = f.to_string(),
        }
        std::thread::sleep(pause);
    }
    Err(fehler)
}

/// Entfernt die vorige Programmdatei. Direkt nach dem Neustart kann sie noch kurz gesperrt sein.
pub fn aufraeumen() {
    let Ok(alt) = std::env::current_exe().map(|e| mit_endung(&e, ".alt")) else { return };
    if alt.exists() {
        std::thread::spawn(move || {
            for _ in 0..20 {
                if std::fs::remove_file(&alt).is_ok() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(500));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versionen_und_abstand() {
        assert!(ist_neuer("v1.10.0", "1.9.9") && ist_neuer("2.0.0", "1.9.9"));
        for alt in ["v1.0.0", "1.0.1", "v1.0", "abc", "", "v2.0.0-beta.1"] {
            assert!(!ist_neuer(alt, "1.0.1"), "{alt}");
        }
        assert!(faellig(0, 1_800_000_000) && !faellig(1000, 1000 + ABSTAND - 1) && faellig(1000, 1000 + ABSTAND) && faellig(2000, 1000));
    }

    #[test]
    fn neues_seit_der_installierten_version() {
        let alle: Vec<Release> = serde_json::from_str(
            r###"[
                {"tag_name": "v1.4.0", "assets": [], "body": "zu neu"},
                {"tag_name": "v1.3.0", "assets": [], "body": "**Neu**\r\n\r\n- **A:** b\r\n\r\n**Herunterladen**\r\n\r\n- Windows"},
                {"tag_name": "v1.2.1", "assets": [], "body": null},
                {"tag_name": "v1.2.0", "assets": [], "body": "- c\n\n## Herunterladen\nx"},
                {"tag_name": "v1.1.0", "assets": [], "body": "installiert"}
            ]"###,
        )
        .unwrap();
        let mut text = neues(&alle, "1.1.0", "1.3.0");
        assert_eq!(text, "# Neu in Version 1.3.0\n**Neu**\n\n- **A:** b\n# Neu in Version 1.2.0\n- c\n");
        neues_kuerzen(&mut text, "1.1.0");
        assert!(text.contains("1.2.0"));
        neues_kuerzen(&mut text, "1.2.0");
        assert_eq!(text, neues(&alle, "1.2.0", "1.3.0"));
    }

    #[test]
    fn jede_art_bekommt_ihre_datei() {
        assert_eq!(Art::von(Path::new("/home/a/justizbeleg")), Art::Einzeln);
        let r: Release = serde_json::from_str(r#"{"tag_name": "v1.4.1", "body": null, "assets": [
            {"name": "JustizBeleg.exe", "browser_download_url": "x"}, {"name": "JustizBeleg-linux-x86_64.tar.gz", "browser_download_url": "x"}]}"#).unwrap();
        assert!(r.datei(Art::Einzeln).is_some());
        // Vor 1.5.0 gab es noch keine Pakete.
        assert!(r.datei(Art::Deb).is_none() && r.datei(Art::Rpm).is_none());
    }

    #[test]
    fn nur_mit_passender_pruefsumme() {
        let soll = "sha256:ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert!(pruefsumme_ok(b"abc", Some(soll)));
        assert!(!pruefsumme_ok(b"abd", Some(soll)) && !pruefsumme_ok(b"abc", None) && !pruefsumme_ok(b"abc", Some("sha256:")));
    }

    #[test]
    fn fehlschlag_laesst_das_programm_unveraendert() {
        let exe = std::env::temp_dir().join(format!("justizbeleg-update-{}", std::process::id()));
        std::fs::write(&exe, "alt").unwrap();
        assert!(ersetzen(&exe, b"<html>").is_err());
        assert_eq!(std::fs::read(&exe).unwrap(), b"alt");
        assert!(!mit_endung(&exe, ".neu").exists());
        std::fs::remove_file(&exe).unwrap();
    }

    #[test]
    fn neustart_meldet_fehler() {
        assert!(starten_mit(Path::new("gibt-es-nicht-justizbeleg"), 2, Duration::ZERO).is_err());
        // Startet, endet aber gleich mit einem Fehler.
        let abbruch = if cfg!(windows) { "where.exe" } else { "false" };
        assert!(starten_mit(Path::new(abbruch), 1, Duration::from_millis(300)).is_err());
    }

    #[test]
    fn vorige_version_kommt_zurueck() {
        let exe = std::env::temp_dir().join(format!("justizbeleg-zurueck-{}", std::process::id()));
        std::fs::write(&exe, "neu").unwrap();
        assert!(zuruecknehmen(&exe).is_err() && exe.exists());
        for neue_da in [true, false] {
            std::fs::write(mit_endung(&exe, ".alt"), "alt").unwrap();
            if !neue_da {
                std::fs::remove_file(&exe).unwrap();
            }
            zuruecknehmen(&exe).unwrap();
            assert_eq!(std::fs::read(&exe).unwrap(), b"alt");
        }
        std::fs::remove_file(&exe).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn neustart_wartet_auf_den_virenscanner() {
        use std::os::windows::fs::OpenOptionsExt;
        let exe = std::env::temp_dir().join(format!("justizbeleg-gesperrt-{}.exe", std::process::id()));
        std::fs::copy(Path::new(&std::env::var_os("WINDIR").unwrap()).join("System32/hostname.exe"), &exe).unwrap();
        let sperre = std::fs::OpenOptions::new().read(true).share_mode(0).open(&exe).unwrap();
        assert!(starten_mit(&exe, 1, Duration::ZERO).is_err());
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            drop(sperre);
        });
        assert_eq!(starten_mit(&exe, 50, Duration::from_millis(100)), Ok(()));
        std::fs::remove_file(&exe).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn austausch_behaelt_die_rechte() {
        use std::os::unix::fs::PermissionsExt;
        let ordner = std::env::temp_dir().join(format!("justizbeleg-austausch-{}", std::process::id()));
        std::fs::create_dir_all(&ordner).unwrap();
        let exe = ordner.join("justizbeleg");
        std::fs::write(&exe, b"\x7fELF neu").unwrap();
        let archiv = Command::new("tar").arg("-czC").arg(&ordner).arg("justizbeleg").output().unwrap().stdout;
        std::fs::write(&exe, "alt").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        ersetzen(&exe, &archiv).unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"\x7fELF neu");
        assert_eq!(std::fs::metadata(&exe).unwrap().permissions().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&ordner).unwrap();
    }
}
