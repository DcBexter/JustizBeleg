#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod oberflaeche;
mod pdf;
mod rechnung;
#[cfg(windows)]
mod taskleiste;
mod update;

use rechnung::{Auslage, Eingabe, Fahrt, Stammdaten, beispiel, berechne, ist_xrechnung, maengel, xml};
use std::path::{Path, PathBuf};

/// Dateiname ohne Endung, z. B. `Rechnung_2027-001`.
fn dateiname(nummer: &str) -> String {
    let nr: String = nummer.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    format!("Rechnung_{nr}")
}

/// Schreibt über eine Zwischendatei, damit bei einem Fehler nie eine halbe Datei übrig bleibt.
fn schreiben(p: &Path, inhalt: &[u8]) -> std::io::Result<()> {
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    std::fs::write(&tmp, inhalt)?;
    std::fs::rename(&tmp, p).inspect_err(|_| _ = std::fs::remove_file(&tmp))
}

/// Schreibt das PDF und, mit Leitweg-ID, das XML. Überschreibt nur, wenn `ersetzen` gesetzt ist.
fn speichern(ordner: &Path, s: &Stammdaten, e: &Eingabe, ersetzen: bool) -> Result<Vec<PathBuf>, String> {
    let m = maengel(s, e);
    if !m.is_empty() {
        return Err(m.join("\n"));
    }
    let r = berechne(e)?;
    let name = dateiname(&e.nummer);
    let xml_datei = ordner.join(format!("{name}.xml"));
    let mut dateien = vec![(ordner.join(format!("{name}.pdf")), pdf::pdf(s, e, &r)?)];
    if ist_xrechnung(e) {
        dateien.push((xml_datei.clone(), xml(s, e, &r).into_bytes()));
    }
    std::fs::create_dir_all(ordner)
        .map_err(|f| format!("Ordner {} lässt sich nicht anlegen: {f}", ordner.display()))?;
    if !ersetzen && let Some((p, _)) = dateien.iter().find(|(p, _)| p.exists()) {
        return Err(format!(
            "{} gibt es schon. Bitte eine neue Rechnungsnummer wählen oder die Rechnung unter „Meine Rechnungen“ ändern.",
            p.display()
        ));
    }
    for (p, inhalt) in &dateien {
        schreiben(p, inhalt)
            .map_err(|f| format!("{} lässt sich nicht speichern. Ist die Datei noch geöffnet? ({f})", p.display()))?;
    }
    if ersetzen && !ist_xrechnung(e) && xml_datei.exists() {
        // Sonst läge neben dem neuen PDF noch das XML mit den alten Angaben.
        std::fs::remove_file(&xml_datei)
            .map_err(|f| format!("{} ist veraltet, lässt sich aber nicht löschen: {f}", xml_datei.display()))?;
    }
    Ok(dateien.into_iter().map(|(p, _)| p).collect())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ersetzen_nur_ausdruecklich() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-test-{}", std::process::id()));
        let (s, mut e) = beispiel();
        assert_eq!(speichern(&ordner, &s, &e, false).unwrap().len(), 2);
        let alt = std::fs::read(ordner.join("Rechnung_2027-001.xml")).unwrap();
        e.stundensatz = "130,00".into();
        assert!(speichern(&ordner, &s, &e, false).is_err());
        assert_eq!(std::fs::read(ordner.join("Rechnung_2027-001.xml")).unwrap(), alt);
        speichern(&ordner, &s, &e, true).unwrap();
        assert_ne!(std::fs::read(ordner.join("Rechnung_2027-001.xml")).unwrap(), alt);
        e.gericht.leitweg_id.clear();
        speichern(&ordner, &s, &e, true).unwrap();
        let rest: Vec<_> = std::fs::read_dir(&ordner).unwrap().map(|d| d.unwrap().file_name()).collect();
        std::fs::remove_dir_all(&ordner).unwrap();
        assert_eq!(rest, ["Rechnung_2027-001.pdf"]);
    }
}
