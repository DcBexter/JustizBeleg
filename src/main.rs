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

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let [_, schalter, ordner] = &args[..]
        && schalter == "--selftest"
    {
        if let Err(f) = selftest(Path::new(ordner)) {
            eprintln!("{f}");
            std::process::exit(1);
        }
        return;
    }
    let bild = match &args[..] {
        [_, schalter, datei] if schalter == "--screenshot" => Some(PathBuf::from(datei)),
        _ => None,
    };
    if let Err(f) = oberflaeche::starten(bild) {
        // Unter Windows gibt es keine Konsole, der Fehler bliebe sonst unsichtbar.
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("JustizBeleg startet nicht")
            .set_description(f.to_string())
            .show();
        std::process::exit(1);
    }
}
