#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ablage;
mod oberflaeche;
mod pdf;
mod rechnung;
#[cfg(windows)]
mod taskleiste;
mod update;

use ablage::speichern;
use rechnung::{Auslage, Fahrt, Stammdaten, beispiel};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Erzeugt Beispielrechnungen für die Prüfung mit externen Validatoren.
fn selftest(ordner: &Path) -> Result<(), String> {
    let (s, schluss) = beispiel();
    speichern(ordner, &s, &schluss, false)?;

    let mut teil = schluss.clone();
    teil.nummer = "2027-002-teil".into();
    teil.schluss = Some(false);
    teil.einleitung = rechnung::ARTEN[0].text.into();
    teil.person = "Herrn Beispiel".into();
    teil.zeichen = "24.300".into();
    teil.gericht.geschaeftsstelle = "108".into();
    teil.gericht.strasse.clear();
    teil.termine.truncate(1);
    teil.termine[0].arbeit = "0:55".into();
    teil.auslagen[0].ust = 7;
    teil.auslagen.extend([Fahrt::Pkw, Fahrt::Fahrrad].map(|art| Auslage { km: "84".into(), ..Auslage::neu(art) }));
    speichern(ordner, &s, &teil, false)?;

    let mut lang = schluss.clone();
    lang.nummer = "2027-003-lang".into();
    lang.gericht.leitweg_id.clear();
    lang.gericht.name = "Beispiel GmbH".into();
    lang.jveg = false;
    lang.aktenzeichen.clear();
    lang.termine = vec![lang.termine[0].clone(); 25];
    lang.auslagen = vec![lang.auslagen[0].clone(); 20];
    let mit_ustid = Stammdaten { ust_id: "DE123456788".into(), steuernummer: String::new(), ..s };
    speichern(ordner, &mit_ustid, &lang, false)?;
    Ok(())
}

const HILFE: &str = "\
JustizBeleg schreibt E-Rechnungen. Ohne Schalter öffnet sich das Fenster.

  --screenshot DATEI.png   Bild des Fensters speichern
  --selftest ORDNER        Beispielrechnungen in den Ordner schreiben
  --version                Version anzeigen
  --help                   diese Hilfe anzeigen";

/// Ein Programm mit Fenster hat unter Windows keine Konsole. Ohne sie sähe man dort keinen der Texte.
#[cfg(windows)]
fn konsole_nutzen() {
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        safe fn AttachConsole(prozess: u32) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    // Bei `> datei` in cmd würde Windows die Umleitung sonst durch die Konsole ersetzen.
    if std::io::stdout().as_raw_handle().is_null() && std::io::stderr().as_raw_handle().is_null() {
        AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

/// Beendet das Programm mit einem Text. `code` 0 = alles gut, 1 = Fehler, 2 = falscher Aufruf.
/// Anders als `println!` stürzt es nicht ab, wenn der Aufrufer die Ausgabe schon geschlossen hat.
fn ende(code: i32, text: &str) -> ! {
    let _ = if code == 0 { writeln!(std::io::stdout(), "{text}") } else { writeln!(std::io::stderr(), "{text}") };
    std::process::exit(code)
}

/// Führt die Schalter aus. Zurück kommt die Datei für `--screenshot`, sonst öffnet sich das normale Fenster.
fn schalter_ausfuehren() -> Option<PathBuf> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let schalter = args.first()?.to_string_lossy();
    if !schalter.starts_with('-') {
        return None;
    }
    #[cfg(windows)]
    konsole_nutzen();
    match (&*schalter, &args[1..]) {
        ("--screenshot", [datei]) => Some(datei.into()),
        ("--selftest", [ordner]) => match selftest(Path::new(ordner)) {
            Ok(()) => std::process::exit(0),
            Err(f) => ende(1, &f),
        },
        ("--version", []) => ende(0, &format!("{} {}", update::PROGRAMM.name, update::PROGRAMM.version)),
        ("--help", []) => ende(0, HILFE),
        ("--screenshot" | "--selftest", []) => {
            ende(2, &format!("Hinter {schalter} fehlt, wohin gespeichert werden soll.\n\n{HILFE}"))
        }
        ("--screenshot" | "--selftest" | "--version" | "--help", _) => {
            ende(2, &format!("Hinter {schalter} steht zu viel.\n\n{HILFE}"))
        }
        _ => ende(2, &format!("Den Schalter {schalter} gibt es nicht.\n\n{HILFE}")),
    }
}

fn main() {
    let bild = schalter_ausfuehren();
    if let Err(f) = oberflaeche::starten(bild) {
        // Unter Windows gibt es keine Konsole, der Fehler bliebe sonst unsichtbar.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("JustizBeleg startet nicht")
            .set_description(f.to_string())
            .show();
        // Ohne Bildschirm, etwa über SSH, erscheint auch das Meldungsfenster nicht.
        ende(1, &format!("JustizBeleg startet nicht: {f}"));
    }
}
