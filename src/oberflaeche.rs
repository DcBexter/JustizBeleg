use crate::rechnung::*;
use crate::{dateiname, pdf, schreiben, speichern};
use eframe::egui::{self, Color32, RichText};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ROT: Color32 = Color32::from_rgb(180, 30, 30);
const GRUEN: Color32 = Color32::from_rgb(20, 110, 50);

#[derive(Clone, Copy, PartialEq)]
enum Seite {
    Rechnung,
    Liste,
    Daten,
}

/// Eine Rechnung im Rechnungsordner. `eingabe` fehlt, wenn sie nicht mit diesem Programm erstellt wurde.
struct Eintrag {
    pdf: PathBuf,
    eingabe: Option<Eingabe>,
    betrag: String,
}

struct App {
    s: Stammdaten,
    e: Eingabe,
    seite: Seite,
    /// Die Rechnung im Formular gibt es schon und wird beim Speichern ersetzt.
    bearbeiten: bool,
    liste: Vec<Eintrag>,
    meldung: Option<Result<String, String>>,
    /// Zuletzt erstellte Rechnung, das PDF zuerst.
    dateien: Vec<PathBuf>,
}

fn datei() -> PathBuf {
    let ordner = std::env::var_os("ERECHNUNG_DATEN").map(PathBuf::from).or_else(|| dirs::config_dir().map(|d| d.join("ERechnung")));
    ordner.unwrap_or_default().join("daten.json")
}

/// Eingaben zu einer Rechnung: Aus dem PDF ließen sie sich nicht vollständig zurücklesen.
fn eingabe_datei(name: &str) -> PathBuf {
    datei().with_file_name("rechnungen").join(format!("{name}.json"))
}

fn liste_laden(ordner: &Path) -> Vec<Eintrag> {
    let mut liste: Vec<Eintrag> = std::fs::read_dir(ordner)
        .into_iter()
        .flatten()
        .flatten()
        .map(|d| d.path())
        .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("pdf")))
        .map(|pdf| {
            let name = pdf.file_stem().unwrap_or_default().to_string_lossy();
            let eingabe: Option<Eingabe> = std::fs::read(eingabe_datei(&name)).ok().and_then(|t| serde_json::from_slice(&t).ok());
            let betrag = eingabe.as_ref().and_then(|e| berechne(e).ok()).map(|r| euro(r.brutto)).unwrap_or_default();
            Eintrag { pdf, eingabe, betrag }
        })
        .collect();
    liste.sort_by(|a, b| b.pdf.cmp(&a.pdf));
    liste
}

fn laden(p: &Path) -> (Stammdaten, Option<String>) {
    let neu = || Stammdaten {
        zahlungsziel: "30".into(),
        ordner: dirs::document_dir().unwrap_or_default().join("Rechnungen").display().to_string(),
        ..Default::default()
    };
    let Ok(text) = std::fs::read(p) else { return (neu(), None) };
    match serde_json::from_slice(&text) {
        Ok(s) => (s, None),
        Err(_) => {
            // Nicht beim nächsten Speichern überschreiben.
            let kopie = p.with_extension("defekt.json");
            let _ = std::fs::rename(p, &kopie);
            (neu(), Some(format!("Die gespeicherten Daten waren nicht lesbar und liegen jetzt in {}.", kopie.display())))
        }
    }
}

fn sichern(p: &Path, s: &impl serde::Serialize) -> std::io::Result<()> {
    std::fs::create_dir_all(p.parent().unwrap_or(Path::new(".")))?;
    schreiben(p, &serde_json::to_vec_pretty(s)?)
}

fn leere_eingabe(s: &Stammdaten) -> Eingabe {
    Eingabe {
        jveg: !s.ohne_jveg,
        nummer: naechste_nummer(&s.letzte_nummer),
        datum: heute(),
        aktenzeichen: String::new(),
        gericht: Gericht::default(),
        stundensatz: s.stundensatz.clone(),
        termine: vec![Termin::neu(!s.ohne_jveg)],
        schluss: true,
        bisher: String::new(),
        auslagen: vec![],
    }
}

fn feld(ui: &mut egui::Ui, wert: &mut String, hinweis: &str, breite: f32) {
    // Feste Größe: In Tabellen würde das Feld sonst auf die Breite der Überschrift schrumpfen.
    ui.add_sized([breite, 28.0], egui::TextEdit::singleline(wert).hint_text(hinweis));
}

fn zeile(ui: &mut egui::Ui, name: &str, wert: &mut String, hinweis: &str, breite: f32) {
    let l = ui.label(name);
    ui.add(egui::TextEdit::singleline(wert).hint_text(hinweis).desired_width(breite)).labelled_by(l.id);
    ui.end_row();
}

fn ust_wahl(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, wert: &mut u32, optionen: &[(u32, &str)]) {
    let text = optionen.iter().find(|o| o.0 == *wert).map_or("", |o| o.1);
    egui::ComboBox::from_id_salt(id).selected_text(text).width(110.0).show_ui(ui, |ui| {
        for (w, t) in optionen {
            ui.selectable_value(wert, *w, *t);
        }
    });
}

impl App {
    fn daten_sichern(&mut self) {
        if let Err(f) = sichern(&datei(), &self.s) {
            self.meldung = Some(Err(format!("Meine Daten konnten nicht gespeichert werden: {f}")));
        }
    }

    /// Öffnet Datei oder Ordner mit dem Standardprogramm.
    fn oeffnen(&mut self, p: &Path) {
        let programm = if cfg!(windows) { "explorer" } else { "xdg-open" };
        let ergebnis = if p.exists() {
            std::process::Command::new(programm).arg(p).spawn().map(|_| ()).map_err(|f| f.to_string())
        } else {
            Err("nicht mehr vorhanden".into())
        };
        if let Err(f) = ergebnis {
            self.meldung = Some(Err(format!("{} lässt sich nicht öffnen: {f}", p.display())));
        }
    }

    fn erstellen(&mut self) {
        match speichern(Path::new(self.s.ordner.trim()), &self.s, &self.e, self.bearbeiten) {
            Err(f) => self.meldung = Some(Err(f)),
            Ok(dateien) => {
                self.dateien = dateien;
                self.meldung = None;
                if !ist_xrechnung(&self.e) && self.e.jveg {
                    self.meldung = Some(Ok("Ohne Leitweg-ID gibt es nur das ZUGFeRD-PDF. Für eine XRechnung bitte die Leitweg-ID beim Empfänger erfragen.".into()));
                }
                if let Err(f) = sichern(&eingabe_datei(&dateiname(&self.e.nummer)), &self.e) {
                    self.meldung = Some(Ok(format!("Die Rechnung ist fertig, lässt sich später aber nicht bearbeiten: {f}")));
                }
                if !self.bearbeiten {
                    self.s.letzte_nummer = self.e.nummer.trim().into();
                }
                let g = self.e.gericht.clone();
                self.s.gerichte.retain(|x| x.name.trim() != g.name.trim());
                self.s.gerichte.push(g);
                self.s.gerichte.sort_by(|a, b| a.name.cmp(&b.name));
                self.daten_sichern();
            }
        }
    }

    fn meine_rechnungen(&mut self, ui: &mut egui::Ui) {
        ui.label(format!("Rechnungen in {}", self.s.ordner));
        ui.label("Bitte nur Rechnungen bearbeiten, die noch nicht verschickt sind.");
        ui.add_space(8.0);
        if self.liste.is_empty() {
            ui.label("Hier liegt noch keine Rechnung.");
        }
        let mut oeffnen = None;
        let mut laden: Option<(Eingabe, bool)> = None;
        egui::Grid::new("liste").num_columns(7).striped(true).spacing([14.0, 8.0]).show(ui, |ui| {
            for x in &self.liste {
                let name = x.pdf.file_stem().unwrap_or_default().to_string_lossy();
                match &x.eingabe {
                    Some(e) => {
                        ui.strong(&e.nummer);
                        ui.label(&e.datum);
                        ui.add_sized([250.0, 20.0], egui::Label::new(&e.gericht.name).truncate());
                    }
                    None => {
                        ui.strong(name.as_ref());
                        ui.label("");
                        ui.label("nicht mit diesem Programm erstellt");
                    }
                }
                ui.label(&x.betrag);
                if ui.button("Ansehen").clicked() {
                    oeffnen = Some(x.pdf.clone());
                }
                if let Some(e) = &x.eingabe {
                    if ui.button("Bearbeiten").clicked() {
                        laden = Some((e.clone(), true));
                    }
                    if ui.button("Als Vorlage").clicked() {
                        laden = Some((e.clone(), false));
                    }
                }
                ui.end_row();
            }
        });
        if let Some(p) = oeffnen {
            self.oeffnen(&p);
        }
        if let Some((mut e, bearbeiten)) = laden {
            self.meldung = None;
            if !bearbeiten {
                self.meldung = Some(Ok(format!("Aus Rechnung {} übernommen. Bitte Termine und Auslagen anpassen.", e.nummer)));
                e.nummer = naechste_nummer(&self.s.letzte_nummer);
                e.datum = heute();
            }
            self.e = e;
            self.bearbeiten = bearbeiten;
            self.dateien.clear();
            self.seite = Seite::Rechnung;
        }
    }

    fn meine_daten(&mut self, ui: &mut egui::Ui) {
        ui.label("Diese Angaben stehen auf jeder Rechnung. Sie werden nur auf diesem Computer gespeichert.");
        ui.add_space(8.0);
        let s = &mut self.s;
        egui::Grid::new("daten").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
            zeile(ui, "Name", &mut s.name, "", 380.0);
            zeile(ui, "Zusatz (freiwillig)", &mut s.zusatz, "z. B. Sachverständiger für …", 380.0);
            zeile(ui, "Straße und Hausnummer", &mut s.strasse, "", 380.0);
            zeile(ui, "PLZ", &mut s.plz, "", 90.0);
            zeile(ui, "Ort", &mut s.ort, "", 380.0);
            zeile(ui, "Telefon", &mut s.telefon, "", 380.0);
            zeile(ui, "E-Mail", &mut s.email, "", 380.0);
            zeile(ui, "Steuernummer", &mut s.steuernummer, "oder USt-IdNr.", 220.0);
            zeile(ui, "USt-IdNr.", &mut s.ust_id, "DE…", 220.0);
            zeile(ui, "IBAN", &mut s.iban, "DE…", 300.0);
            zeile(ui, "Üblicher Stundensatz (€)", &mut s.stundensatz, "z. B. 120,00", 110.0);
            zeile(ui, "Zahlungsziel (Tage)", &mut s.zahlungsziel, "30", 90.0);
            zeile(ui, "Rechnungen speichern in", &mut s.ordner, "", 480.0);
        });
        ui.add_space(8.0);
        let mut jveg = !s.ohne_jveg;
        ui.checkbox(&mut jveg, "Ich rechne nach JVEG ab (Gerichte, Staatsanwaltschaften und andere Justizbehörden)");
        s.ohne_jveg = !jveg;
        self.e.jveg = jveg;
        ui.add_space(12.0);
        if ui.button(RichText::new("Speichern").strong()).clicked() {
            self.e.stundensatz = self.s.stundensatz.clone();
            self.meldung = Some(Ok("Meine Daten sind gespeichert.".into()));
            self.daten_sichern();
        }
    }

    fn rechnung(&mut self, ui: &mut egui::Ui) {
        let e = &mut self.e;
        ui.columns(2, |sp| {
            let ui = &mut sp[0];
            ui.heading("Empfänger");
            if !self.s.gerichte.is_empty() {
                egui::ComboBox::from_id_salt("gericht").selected_text("Gespeicherten Empfänger wählen …").width(300.0).show_ui(ui, |ui| {
                    for g in &self.s.gerichte {
                        if ui.selectable_label(*g == e.gericht, &g.name).clicked() {
                            e.gericht = g.clone();
                        }
                    }
                });
            }
            egui::Grid::new("gericht_felder").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                zeile(ui, "Name", &mut e.gericht.name, if e.jveg { "z. B. Landgericht …" } else { "Firma oder Behörde" }, 270.0);
                zeile(ui, "Straße", &mut e.gericht.strasse, "", 270.0);
                zeile(ui, "PLZ", &mut e.gericht.plz, "", 80.0);
                zeile(ui, "Ort", &mut e.gericht.ort, "", 270.0);
                zeile(ui, "Leitweg-ID", &mut e.gericht.leitweg_id, "nur bei Behörden", 270.0);
            });
            let ui = &mut sp[1];
            ui.heading("Rechnung");
            egui::Grid::new("rechnung_felder").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                if self.bearbeiten {
                    ui.label("Rechnungsnummer");
                    ui.strong(&e.nummer);
                    ui.end_row();
                } else {
                    zeile(ui, "Rechnungsnummer", &mut e.nummer, "z. B. 2027-001", 170.0);
                }
                zeile(ui, "Datum", &mut e.datum, "TT.MM.JJJJ", 110.0);
                if e.jveg {
                    zeile(ui, "Aktenzeichen", &mut e.aktenzeichen, "z. B. 12 O 345/26", 170.0);
                } else {
                    zeile(ui, "Auftrag (freiwillig)", &mut e.aktenzeichen, "z. B. Bestellnummer", 170.0);
                }
                zeile(ui, "Stundensatz (€)", &mut e.stundensatz, "120,00", 110.0);
            });
        });

        ui.add_space(10.0);
        ui.separator();
        ui.heading("Termine");
        ui.label("Zeiten als Stunden:Minuten, zum Beispiel 0:55. Hin- und Rückfahrt zusammenzählen.");
        ui.add_space(4.0);
        let mut weg = None;
        egui::Grid::new("termine").num_columns(5).spacing([10.0, 6.0]).show(ui, |ui| {
            for k in ["Datum", "Bezeichnung", "Fahrzeit", "Arbeitszeit", ""] {
                ui.strong(k);
            }
            ui.end_row();
            for (i, t) in e.termine.iter_mut().enumerate() {
                feld(ui, &mut t.datum, "TT.MM.JJJJ", 100.0);
                feld(ui, &mut t.text, "", 330.0);
                feld(ui, &mut t.reise, "0:00", 70.0);
                feld(ui, &mut t.arbeit, "0:00", 70.0);
                if ui.button("Entfernen").clicked() {
                    weg = Some(i);
                }
                ui.end_row();
            }
        });
        if let Some(i) = weg {
            e.termine.remove(i);
        }
        if ui.button("+ Termin").clicked() {
            e.termine.push(Termin::neu(e.jveg));
        }
        ui.add_space(6.0);
        if e.jveg {
            ui.checkbox(&mut e.schluss, "Der letzte Termin ist dabei: Gesamtzeit aufrunden (§ 8 Abs. 2 JVEG)");
        }
        if e.rundet() {
            ui.horizontal(|ui| {
                ui.label("In früheren Rechnungen zu dieser Sache schon abgerechnete Zeit:");
                feld(ui, &mut e.bisher, "0:00", 70.0);
            });
        } else {
            ui.label("Es wird minutengenau abgerechnet, ohne Aufrunden.");
        }

        ui.add_space(10.0);
        ui.separator();
        ui.heading("Fahrtkosten und Auslagen");
        if !e.auslagen.is_empty() {
            let mut weg = None;
            egui::Grid::new("auslagen").num_columns(6).spacing([10.0, 6.0]).show(ui, |ui| {
                for k in ["Bezeichnung", "Menge", "Preis (€)", "Im Preis enthaltene USt", "USt auf Rechnung", ""] {
                    ui.strong(k);
                }
                ui.end_row();
                for (i, a) in e.auslagen.iter_mut().enumerate() {
                    feld(ui, &mut a.text, "", 250.0);
                    ui.horizontal(|ui| {
                        feld(ui, &mut a.menge, "", 50.0);
                        ui.label(if a.km { "km" } else { "" });
                    });
                    feld(ui, &mut a.preis, "0,00", 70.0);
                    ust_wahl(ui, ("enthalten", i), &mut a.enthalten, &[(0, "keine"), (7, "7 % abziehen"), (19, "19 % abziehen")]);
                    ust_wahl(ui, ("ust", i), &mut a.ust, &[(19, "19 %"), (7, "7 %")]);
                    if ui.button("Entfernen").clicked() {
                        weg = Some(i);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = weg {
                e.auslagen.remove(i);
            }
        }
        let jveg = e.jveg;
        ui.horizontal(|ui| {
            let mut knopf = |titel: &str, text: &str, menge: &str, preis: &str, km, enthalten| {
                if ui.button(titel).clicked() {
                    e.auslagen.push(Auslage { text: text.into(), menge: menge.into(), preis: preis.into(), km, enthalten, ust: 19 });
                }
            };
            let (km, satz) = if jveg { ("Fahrtkosten PKW (§ 5 JVEG)", "0,42") } else { ("Fahrtkosten PKW", "") };
            knopf("+ Kilometergeld", km, "", satz, true, 0);
            knopf("+ Fahrkarte / Taxi (7 % enthalten)", "Fahrkarte", "1", "", false, 7);
            knopf("+ Sonstiges", "", "1", "", false, 0);
        });
        ui.add_space(10.0);
    }

    fn fuss(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        if self.seite == Seite::Rechnung {
            match berechne(&self.e) {
                Ok(r) => {
                    if let Some(z) = r.zeit {
                        ui.label(format!("Zeit: {} Std. erfasst, {} Std. werden abgerechnet", zeit_text(z.erfasst), zeit_text(z.abgerechnet)));
                    }
                    let steuern: Vec<String> = r.steuern.iter().map(|t| format!("{} % USt {}", t.satz, euro(t.betrag))).collect();
                    ui.label(RichText::new(format!("Netto {}  +  {}  =  {}", euro(r.netto), steuern.join("  +  "), euro(r.brutto))).size(19.0).strong());
                }
                Err(f) => {
                    ui.label(f);
                }
            }
            ui.add_space(4.0);
            let mut oeffnen = None;
            ui.horizontal(|ui| {
                let titel = if self.bearbeiten { "Änderungen speichern" } else { "E-Rechnung erstellen" };
                if ui.button(RichText::new(titel).size(18.0).strong()).clicked() {
                    self.erstellen();
                }
                if let Some(d) = self.dateien.first()
                    && ui.button("Rechnung ansehen").clicked()
                {
                    oeffnen = Some(d.clone());
                }
                if ui.button("Neue Rechnung").clicked() {
                    self.e = leere_eingabe(&self.s);
                    self.meldung = None;
                    self.dateien.clear();
                    self.bearbeiten = false;
                }
                if ui.button("Ordner öffnen").clicked() {
                    let ordner = PathBuf::from(self.s.ordner.trim());
                    let _ = std::fs::create_dir_all(&ordner);
                    oeffnen = Some(ordner);
                }
            });
            if !self.dateien.is_empty() && !matches!(self.meldung, Some(Err(_))) {
                ui.colored_label(GRUEN, "Rechnung gespeichert (zum Öffnen anklicken):");
                for d in &self.dateien {
                    if ui.link(d.display().to_string()).clicked() {
                        oeffnen = Some(d.clone());
                    }
                }
            }
            if let Some(p) = oeffnen {
                self.oeffnen(&p);
            }
        }
        match &self.meldung {
            Some(Ok(t)) => _ = ui.colored_label(GRUEN, t),
            Some(Err(t)) => _ = ui.colored_label(ROT, t),
            None => {}
        }
        ui.add_space(6.0);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        egui::Panel::top("reiter").show(ui, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (seite, titel) in [(Seite::Rechnung, "Rechnung schreiben"), (Seite::Liste, "Meine Rechnungen"), (Seite::Daten, "Meine Daten")] {
                    if ui.selectable_label(self.seite == seite, RichText::new(titel).size(18.0)).clicked() && self.seite != seite {
                        self.seite = seite;
                        if seite == Seite::Liste {
                            self.liste = liste_laden(Path::new(self.s.ordner.trim()));
                        }
                        self.meldung = None;
                        self.daten_sichern();
                        if self.e.stundensatz.is_empty() {
                            self.e.stundensatz = self.s.stundensatz.clone();
                        }
                    }
                }
            });
            ui.add_space(4.0);
        });
        egui::Panel::bottom("fuss").show(ui, |ui| self.fuss(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                match self.seite {
                    Seite::Rechnung => self.rechnung(ui),
                    Seite::Liste => self.meine_rechnungen(ui),
                    Seite::Daten => self.meine_daten(ui),
                }
            });
        });
    }

    fn on_exit(&mut self) {
        self.daten_sichern();
    }
}

pub fn starten() -> eframe::Result {
    let optionen = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([960.0, 860.0]).with_min_inner_size([900.0, 560.0]),
        ..Default::default()
    };
    eframe::run_native("ERechnung", optionen, Box::new(|cc| {
        let mut fonts = egui::FontDefinitions::default();
        fonts.font_data.insert("liberation".into(), Arc::new(egui::FontData::from_static(pdf::NORMAL)));
        fonts.families.entry(egui::FontFamily::Proportional).or_default().insert(0, "liberation".into());
        cc.egui_ctx.set_fonts(fonts);
        cc.egui_ctx.set_theme(egui::Theme::Light);
        cc.egui_ctx.all_styles_mut(|st| {
            for (art, f) in &mut st.text_styles {
                f.size = if *art == egui::TextStyle::Heading { 19.0 } else { 15.5 };
            }
            st.spacing.button_padding = egui::vec2(10.0, 5.0);
            st.visuals.override_text_color = Some(Color32::from_gray(20));
            st.visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, Color32::from_gray(150));
        });
        let (s, warnung) = laden(&datei());
        Ok(Box::new(App { e: leere_eingabe(&s), seite: if s.name.is_empty() { Seite::Daten } else { Seite::Rechnung }, bearbeiten: false, liste: vec![], s, meldung: warnung.map(Err), dateien: vec![] }))
    }))
}
