#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod oberflaeche;
mod pdf;
mod rechnung;

use rechnung::*;
use std::path::{Path, PathBuf};

/// Schreibt `Rechnung_<Nr>.pdf` und, mit Leitweg-ID, `Rechnung_<Nr>.xml`. Überschreibt nie.
fn speichern(ordner: &Path, s: &Stammdaten, e: &Eingabe) -> Result<Vec<PathBuf>, String> {
    let m = maengel(s, e);
    if !m.is_empty() {
        return Err(m.join("\n"));
    }
    let r = berechne(e)?;
    let nr: String = e.nummer.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    let mut dateien = vec![(ordner.join(format!("Rechnung_{nr}.pdf")), pdf::pdf(s, e, &r)?)];
    if ist_xrechnung(e) {
        dateien.push((ordner.join(format!("Rechnung_{nr}.xml")), xml(s, e, &r).into_bytes()));
    }
    std::fs::create_dir_all(ordner).map_err(|f| format!("Ordner {} lässt sich nicht anlegen: {f}", ordner.display()))?;
    if let Some((p, _)) = dateien.iter().find(|(p, _)| p.exists()) {
        return Err(format!("{} gibt es schon. Bitte eine neue Rechnungsnummer wählen oder die alte Datei löschen.", p.display()));
    }
    for (p, inhalt) in &dateien {
        std::fs::write(p, inhalt).map_err(|f| format!("{} lässt sich nicht speichern: {f}", p.display()))?;
    }
    Ok(dateien.into_iter().map(|(p, _)| p).collect())
}

/// Erzeugt Beispielrechnungen für die Prüfung mit externen Validatoren.
fn selftest(ordner: &Path) -> Result<(), String> {
    let (s, schluss) = beispiel();
    speichern(ordner, &s, &schluss)?;

    let mut teil = schluss.clone();
    teil.nummer = "2027-002-teil".into();
    teil.schluss = false;
    teil.termine.truncate(1);
    teil.auslagen[0].ust = 7;
    speichern(ordner, &s, &teil)?;

    let mut lang = schluss.clone();
    lang.nummer = "2027-003-lang".into();
    lang.bisher = "0:55".into();
    lang.gericht.leitweg_id.clear();
    lang.termine = vec![lang.termine[0].clone(); 25];
    lang.auslagen = vec![lang.auslagen[0].clone(); 20];
    let mit_ustid = Stammdaten { ust_id: "DE123456788".into(), steuernummer: String::new(), ..s };
    speichern(ordner, &mit_ustid, &lang)?;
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
    if let Err(f) = oberflaeche::starten() {
        eprintln!("{f}");
        std::process::exit(1);
    }
}
