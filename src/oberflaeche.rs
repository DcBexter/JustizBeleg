use crate::rechnung::{
    ARTEN, Auslage, Eingabe, Fahrt, Gericht, Stammdaten, Termin, berechne, datum, datum_text, euro, heute, iban_ok,
    leitweg_ok, maengel, mail_ok, minuten, naechste_nummer, schreibgebuehr, telefon_ok, zahl, zeit_text,
};
use crate::update::PROGRAMM;
use crate::{dateiname, speichern};
use chrono::{Datelike, NaiveDate};
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, vec2};
use rust_bausteine::look::{Pal, bold, button, danger_button, icon, icon_button, main_button, pal, step};
use rust_bausteine::settings::{self, Problem};
use rust_decimal::{Decimal, prelude::ToPrimitive};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

const NAME: &str = PROGRAMM.name;
const EINRICHTUNG_STARTEN: &str = "Einrichtung starten";
#[derive(Clone, Copy, PartialEq)]
enum Seite {
    /// Assistent beim ersten Start
    Einrichtung,
    Rechnung,
    Liste,
    Empfaenger,
    Daten,
}

/// Eine Rechnung im Rechnungsordner. `eingabe` fehlt, wenn sie nicht mit diesem Programm erstellt wurde.
#[derive(serde::Serialize, serde::Deserialize)]
struct Eintrag {
    pdf: PathBuf,
    eingabe: Option<Eingabe>,
    betrag: String,
    /// Jahr und Monat des Rechnungsdatums
    monat: Option<(i32, u32)>,
    summe: Option<Summe>,
    /// Änderungszeit und Größe der gelesenen Eingaben. Solange sie gleich bleiben, muss die Datei nicht noch einmal geöffnet werden.
    stand: Option<Stand>,
    /// Alles, was die Zeile zeigt, in Kleinbuchstaben für die Suche.
    text: String,
}

type Stand = (std::time::SystemTime, u64);

/// Zahlen einer oder mehrerer Rechnungen.
#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Summe {
    anzahl: usize,
    netto: Decimal,
    steuer: Decimal,
    /// Abgerechnete Zeit
    minuten: u32,
}

impl std::ops::AddAssign for Summe {
    fn add_assign(&mut self, x: Self) {
        self.anzahl += x.anzahl;
        self.netto += x.netto;
        self.steuer += x.steuer;
        self.minuten += x.minuten;
    }
}

impl Eintrag {
    fn neu(pdf: PathBuf, eingabe: Option<Eingabe>, stand: Option<Stand>) -> Self {
        let r = eingabe.as_ref().and_then(|e| berechne(e).ok());
        let betrag = r.as_ref().map(|r| euro(r.brutto)).unwrap_or_default();
        let summe = r.map(|r| Summe {
            anzahl: 1,
            netto: r.netto,
            steuer: r.steuer,
            minuten: r.zeit.map_or(0, |z| z.abgerechnet),
        });
        let monat = eingabe.as_ref().and_then(|e| datum(&e.datum).ok()).map(|d| (d.year(), d.month()));
        let text = match &eingabe {
            // Der Betrag auch ohne Tausenderpunkt
            Some(e) => format!("{} {} {} {} {}", e.nummer, e.datum, e.gericht.name, betrag, betrag.replace('.', "")),
            None => format!("{} {FREMD}", pdf.file_stem().unwrap_or_default().to_string_lossy()),
        };
        Eintrag { pdf, eingabe, betrag, monat, summe, stand, text: text.to_lowercase() }
    }

    fn jahr(&self) -> Option<i32> {
        self.monat.map(|m| m.0)
    }

    fn lesen(pdf: PathBuf, eingaben: &Path, stand: Option<Stand>) -> Self {
        let name = format!("{}.json", pdf.file_stem().unwrap_or_default().to_string_lossy());
        // Lässt sich die Datei gerade nicht lesen, versucht es das nächste Laden wieder.
        match stand.and_then(|_| std::fs::read(eingaben.join(name)).ok()) {
            Some(t) => Self::neu(pdf, serde_json::from_slice(&t).ok().map(Eingabe::fahrzeit_umziehen), stand),
            None => Self::neu(pdf, None, None),
        }
    }
}

const FREMD: &str = "nicht mit diesem Programm erstellt";

/// Was nach der Rückfrage zu einer angefangenen Rechnung passieren soll.
#[derive(Clone)]
enum Danach {
    Neu(Gericht),
    Bearbeiten(Box<Eingabe>, PathBuf),
    Vorlage(Box<Eingabe>),
    Schliessen,
}

enum Dialog {
    Hinweis(String, Vec<String>),
    /// Nummer und Dateien der gerade erstellten Rechnung, das PDF zuerst.
    Fertig(String, Vec<PathBuf>),
    Ersetzen,
    Verwerfen(Danach),
    /// Platz in der Liste (`None` = neu), Eingaben, Fehler
    Empfaenger(Option<usize>, Gericht, Vec<String>),
    Loeschen(usize),
    Hilfe,
}

struct App {
    /// Ziel von `--screenshot` und die bisher gezeichneten Bilder.
    bild: Option<(PathBuf, u32)>,
    s: Stammdaten,
    e: Eingabe,
    /// Stand beim Laden oder letzten Speichern, um ungespeicherte Änderungen zu erkennen.
    stand: Eingabe,
    seite: Seite,
    /// Leere Pflichtfelder rot zeigen
    streng: bool,
    /// Schritt der Einrichtung
    schritt: usize,
    /// PDF der Rechnung im Formular, falls es sie schon gibt. Speichern ersetzt sie dann.
    vorhanden: Option<PathBuf>,
    liste: Vec<Eintrag>,
    /// Suchtext der gerade offenen Seite
    suche: String,
    /// Gewähltes Jahr in der Liste. `None` = alle, `Some(None)` = Rechnungen ohne lesbares Datum.
    jahr: Option<Option<i32>>,
    /// Monate und Empfänger über der Liste zeigen
    statistik_offen: bool,
    dialog: Option<Dialog>,
    /// Der Dialog wird zum ersten Mal gezeigt: Die wichtigste Schaltfläche bekommt den Fokus.
    dialog_neu: bool,
    status: String,
    schliessen: bool,
    /// Um so viel soll die Seite im nächsten Bild nach unten rollen.
    blaettern: f32,
    /// Die Ordnerauswahl braucht das Fenster und öffnet sich deshalb erst am Ende des Bildaufbaus.
    ordner_waehlen: bool,
    update: rust_bausteine::update::Updater,
    logo: egui::TextureHandle,
}

fn datei() -> PathBuf {
    let ordner =
        std::env::var_os("JUSTIZBELEG_DATEN").map(PathBuf::from).or_else(|| dirs::config_dir().map(|d| d.join(NAME)));
    ordner.unwrap_or_default().join("daten.json")
}

/// Eingaben zu einer Rechnung: Aus dem PDF ließen sie sich nicht vollständig zurücklesen.
fn eingabe_datei(name: &str) -> PathBuf {
    eingaben_ordner().join(format!("{name}.json"))
}

fn eingaben_ordner() -> PathBuf {
    datei().with_file_name("rechnungen")
}

/// Eine angefangene Rechnung übersteht damit den Neustart nach einem Update.
fn entwurf_datei() -> PathBuf {
    datei().with_file_name("entwurf.json")
}

/// Alle Rechnungen im Ordner, die neueste zuerst, und ob sich gegenüber `alt` etwas geändert hat.
/// Jede Datei zu öffnen dauert mit Virenschutz lange, deshalb nur neue und geänderte.
fn liste_laden(ordner: &Path, eingaben: &Path, alt: Vec<Eintrag>) -> (Vec<Eintrag>, bool) {
    let dateien = |ordner: &Path, endung: &'static str| {
        let alle = std::fs::read_dir(ordner).into_iter().flatten().flatten();
        alle.filter(move |d| d.path().extension().is_some_and(|x| x.eq_ignore_ascii_case(endung)))
    };
    // Windows unterscheidet bei Dateinamen nicht zwischen Groß- und Kleinschreibung.
    let name = |p: &Path| {
        let n = p.file_stem().unwrap_or_default().to_string_lossy();
        if cfg!(windows) { n.to_lowercase() } else { n.into_owned() }
    };
    let staende: HashMap<String, Stand> = dateien(eingaben, "json")
        .filter_map(|d| d.metadata().and_then(|m| Ok((name(&d.path()), (m.modified()?, m.len())))).ok())
        .collect();
    let mut alt: HashMap<PathBuf, Eintrag> = alt.into_iter().map(|x| (x.pdf.clone(), x)).collect();
    let (mut liste, mut neu) = (vec![], vec![]);
    for pdf in dateien(ordner, "pdf").map(|d| d.path()) {
        let stand = staende.get(&name(&pdf)).copied();
        match alt.remove(&pdf).filter(|x| x.stand == stand) {
            Some(x) => liste.push(x),
            None => neu.push((pdf, stand)),
        }
    }
    let geaendert = !neu.is_empty() || !alt.is_empty();
    let je_faden = neu.len().div_ceil(std::thread::available_parallelism().map_or(4, |n| n.get().max(4))).max(1);
    std::thread::scope(|s| {
        let lesen = |teil: &[(PathBuf, Option<Stand>)]| {
            teil.iter().map(|(pdf, stand)| Eintrag::lesen(pdf.clone(), eingaben, *stand)).collect::<Vec<_>>()
        };
        let faeden: Vec<_> = neu.chunks(je_faden).map(|teil| s.spawn(move || lesen(teil))).collect();
        for f in faeden {
            liste.extend(f.join().unwrap());
        }
    });
    // Nach Datum: Bei Nummern wie 001/27 stünden die Jahre sonst durcheinander.
    liste.sort_by_cached_key(|x| {
        std::cmp::Reverse((x.eingabe.as_ref().and_then(|e| datum(&e.datum).ok()), x.pdf.clone()))
    });
    (liste, geaendert)
}

/// Beim Start: mit dem Stand vom letzten Mal, damit auch tausende Rechnungen sofort da sind.
fn liste_starten(ordner: &Path) -> Vec<Eintrag> {
    let merker = datei().with_file_name("liste.json");
    let alt = std::fs::read(&merker).ok().and_then(|t| serde_json::from_slice::<(String, Vec<Eintrag>)>(&t).ok());
    // Eine andere Version rechnet vielleicht anders.
    let alt = alt.filter(|(version, _)| version == PROGRAMM.version).map(|(_, l)| l).unwrap_or_default();
    let (liste, geaendert) = liste_laden(ordner, &eingaben_ordner(), alt);
    if geaendert && let Ok(t) = serde_json::to_vec(&(PROGRAMM.version, &liste)) {
        // Klappt das nicht, liest der nächste Start eben wieder alles.
        let _ = settings::write(&merker, &t);
    }
    liste
}

fn laden(p: &Path) -> (Stammdaten, Option<String>) {
    let neu = || Stammdaten {
        zahlungsziel: "30".into(),
        ordner: dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_default()
            .join("Rechnungen")
            .display()
            .to_string(),
        ..Default::default()
    };
    match settings::load(p) {
        Ok(s) => (s.unwrap_or_else(neu), None),
        Err(Problem::Damaged { kept }) => {
            (neu(), Some(format!("Die gespeicherten Daten waren nicht lesbar und liegen jetzt in {}.", kept.display())))
        }
        Err(Problem::Unreadable(f)) => (
            neu(),
            Some(format!(
                "Die gespeicherten Daten lassen sich gerade nicht öffnen und bleiben unverändert. Bitte das Programm schließen und neu starten.\n\n{f}"
            )),
        ),
    }
}

/// Fortlaufend nach der letzten Rechnung, ohne eine schon vergebene Nummer zu wiederholen.
fn freie_nummer(s: &Stammdaten) -> String {
    let jahr = chrono::Local::now().year();
    let mut nummer = naechste_nummer(&s.letzte_nummer, jahr);
    while Path::new(s.ordner.trim()).join(format!("{}.pdf", dateiname(&nummer))).exists() {
        nummer = naechste_nummer(&nummer, jahr);
    }
    nummer
}

/// Öffnet eine Datei oder einen Ordner mit dem Standardprogramm.
#[cfg(windows)]
fn oeffnen_befehl(p: &Path) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    // Mit vollem Pfad: Sonst startet Windows zuerst eine explorer.exe, die neben diesem Programm liegt.
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let mut befehl = std::process::Command::new(Path::new(&windows).join("explorer.exe"));
    // Ohne Anführungszeichen trennt der Explorer den Pfad an jedem Komma.
    befehl.raw_arg(format!("\"{}\"", p.display()));
    befehl
}

#[cfg(not(windows))]
fn oeffnen_befehl(p: &Path) -> std::process::Command {
    let mut befehl = std::process::Command::new("xdg-open");
    befehl.arg(p);
    befehl
}

fn leere_eingabe(s: &Stammdaten) -> Eingabe {
    Eingabe {
        jveg: !s.ohne_jveg,
        nummer: freie_nummer(s),
        datum: heute(),
        stundensatz: s.satz_vorgabe(),
        termine: vec![Termin::neu(!s.ohne_jveg)],
        // Eine leere Zeile zeigt gleich, was sich eintragen lässt.
        auslagen: vec![Auslage::neu(Fahrt::Oeffentlich)],
        ..Default::default()
    }
}

/// Breite der Bildlaufleisten, wie sie in Windows eingestellt ist (bei 100 % Anzeigeskalierung).
#[cfg(windows)]
fn balkenbreite() -> f32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        safe fn GetSystemMetricsForDpi(index: i32, dpi: u32) -> i32;
    }
    const SM_CXVSCROLL: i32 = 2;
    GetSystemMetricsForDpi(SM_CXVSCROLL, 96).max(8) as f32
}

#[cfg(not(windows))]
fn balkenbreite() -> f32 {
    17.0
}

// ---- Bausteine ----

fn fett(text: impl Into<String>, groesse: f32) -> RichText {
    RichText::new(text).font(bold(groesse))
}

/// Etwas kräftiger als `weak`: Hier stehen ganze Sätze, die auch ältere Augen lesen sollen.
fn grau(ui: &egui::Ui) -> Color32 {
    pal(ui).text.lerp_to_gamma(pal(ui).weak, 0.6)
}

fn hinweis(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(RichText::new(text).color(grau(ui)));
}

fn karte(ui: &mut egui::Ui, titel: &str, inhalt: impl FnOnce(&mut egui::Ui)) {
    rust_bausteine::look::card(ui, |ui| {
        ui.heading(titel);
        inhalt(ui);
    });
    ui.add_space(step::S);
}

/// Die eine Schaltfläche, um die es auf der ganzen Seite geht.
fn grosser_hauptknopf(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let text = fett(text, 21.0).color(pal(ui).on_accent);
    ui.add(egui::Button::new(text).fill(pal(ui).accent).min_size(vec2(240.0, GROSS)))
}

const GROSS: f32 = 56.0;

/// Schaltfläche im Menüband: großes Symbol, darunter bis zu zwei Zeilen Text.
fn bandknopf(ui: &mut egui::Ui, zeichen: &str, titel: &str, gewaehlt: bool, an: bool) -> bool {
    let (rect, r) = ui.allocate_exact_size(vec2(96.0, 84.0), if an { Sense::click() } else { Sense::hover() });
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, an, gewaehlt, titel.replace('\n', " ")));
    let fuellung = if gewaehlt {
        pal(ui).selected
    } else if an && r.hovered() {
        pal(ui).hover
    } else {
        Color32::TRANSPARENT
    };
    let rahmen = if r.has_focus() { Stroke::new(2.0, pal(ui).accent) } else { Stroke::NONE };
    let p = ui.painter();
    p.rect(rect, 6.0, fuellung, rahmen, egui::StrokeKind::Inside);
    let (farbe, text) = if an { (pal(ui).accent, pal(ui).text) } else { (pal(ui).weak, pal(ui).weak) };
    p.text(rect.center_top() + vec2(0.0, 22.0), Align2::CENTER_CENTER, zeichen, FontId::proportional(32.0), farbe);
    for (i, zeile) in titel.split('\n').enumerate() {
        p.text(
            rect.center_top() + vec2(0.0, 50.0 + 19.0 * i as f32),
            Align2::CENTER_CENTER,
            zeile,
            FontId::proportional(15.5),
            text,
        );
    }
    an && r.clicked()
}

fn bandgruppe(ui: &mut egui::Ui, titel: &str, inhalt: impl FnOnce(&mut egui::Ui)) {
    ui.vertical(|ui| {
        let breite = ui
            .horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = step::XS;
                inhalt(ui);
            })
            .response
            .rect
            .width();
        ui.allocate_ui_with_layout(vec2(breite, 18.0), egui::Layout::top_down(egui::Align::Center), |ui| {
            ui.label(RichText::new(titel).size(14.0).color(grau(ui)));
        });
    });
}

/// Textfeld mit rotem Rahmen und Erklärung, sobald etwas Falsches darin steht.
fn feld(ui: &mut egui::Ui, wert: &mut String, hinweis: &str, breite: f32, fehler: Option<String>) -> egui::Response {
    ui.scope(|ui| {
        let rot = fehler.is_some();
        if rot {
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(2.0, pal(ui).danger);
        }
        // Feste Größe: In Tabellen würde das Feld sonst auf die Breite der Überschrift schrumpfen.
        let r = ui.add_sized(
            [breite, 38.0],
            egui::TextEdit::singleline(wert)
                .hint_text(RichText::new(hinweis).color(pal(ui).weak))
                .align(egui::Align2::LEFT_CENTER),
        );
        if rot {
            zum_fehler(ui, &r);
        }
        match fehler {
            Some(f) => r.on_hover_text(f),
            None => r,
        }
    })
    .inner
}

fn zeile(ui: &mut egui::Ui, name: &str, wert: &mut String, hinweis: &str, breite: f32, fehler: Option<String>) {
    let l = ui.label(name);
    ui.vertical(|ui| {
        feld(ui, wert, hinweis, breite, fehler.clone()).labelled_by(l.id);
        // Rot allein reicht nicht, wenn jemand Farben schlecht unterscheidet.
        if let Some(f) = fehler {
            ui.label(RichText::new(f).color(pal(ui).danger));
        }
    });
    ui.end_row();
}

/// Fehlertext, sofern überhaupt etwas eingetragen ist. Leere Felder meldet erst „Rechnung erstellen“.
fn falsch<T>(wert: &str, pruefe: impl FnOnce(&str) -> Result<T, String>) -> Option<String> {
    if wert.trim().is_empty() { None } else { pruefe(wert).err() }
}

const FEHLT: &str = "Bitte ausfüllen";

/// Nach einem vergeblichen „Rechnung erstellen“ (`streng`) sind auch leere Pflichtfelder rot.
fn fehlt(streng: bool, wert: &str, sonst: Option<String>) -> Option<String> {
    if streng && wert.trim().is_empty() { Some(FEHLT.into()) } else { sonst }
}

fn sprung_id() -> egui::Id {
    egui::Id::unique("zum_ersten_fehler")
}

/// Rollt einmal zum obersten roten Feld, denn das Formular ist länger als das Fenster.
fn zum_fehler(ui: &egui::Ui, r: &egui::Response) {
    if ui.data_mut(|d| d.remove_temp::<bool>(sprung_id())).is_some() {
        r.scroll_to_me(Some(egui::Align::Center));
    }
}

/// Datum zum Eintippen, beim Anklicken geht zusätzlich ein Kalender auf.
fn datum_feld(ui: &mut egui::Ui, wert: &mut String, titel: egui::Id, streng: bool) {
    use egui::{Popup, PopupCloseBehavior, SetOpenCommand};
    let fehler = fehlt(streng, wert, falsch(wert, datum));
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::XS;
        let r = feld(ui, wert, "TT.MM.JJJJ", 118.0, fehler).labelled_by(titel);
        if r.lost_focus()
            && let Ok(d) = datum(wert)
        {
            *wert = datum_text(d);
        }
        let k = icon_button(ui, icon::CALENDAR_BLANK, "Kalender");
        let id = r.id.with("kalender");
        let monat_id = id.with("monat");
        let befehl = if k.clicked() {
            Some(SetOpenCommand::Toggle)
        } else if r.clicked() {
            Some(SetOpenCommand::Bool(true))
        } else if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Tab) || i.key_pressed(egui::Key::Enter)) {
            Some(SetOpenCommand::Bool(false))
        } else {
            None
        };
        // Beim Öffnen und beim Tippen zum eingetragenen Datum blättern.
        if befehl.is_some() || r.changed() {
            ui.data_mut(|d| d.remove::<NaiveDate>(monat_id));
        }
        Popup::from_response(&r)
            .id(id)
            .open_memory(befehl)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let gewaehlt = datum(wert).ok();
                let heute = chrono::Local::now().date_naive();
                let mut monat = ui.data(|d| d.get_temp(monat_id)).unwrap_or(gewaehlt.unwrap_or(heute));
                if let Some(d) = kalender(ui, &mut monat, gewaehlt, heute) {
                    *wert = datum_text(d);
                    ui.close();
                }
                ui.data_mut(|d| d.insert_temp(monat_id, monat));
            });
    });
}

/// Sechs Wochen ab dem Montag vor dem Monatsersten.
fn kalendertage(monat: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    let erster = monat.with_day(1).unwrap_or(monat);
    let montag = erster - chrono::Days::new(erster.weekday().num_days_from_monday().into());
    montag.iter_days().take(42)
}

const MONATE: [&str; 12] = [
    "Januar",
    "Februar",
    "März",
    "April",
    "Mai",
    "Juni",
    "Juli",
    "August",
    "September",
    "Oktober",
    "November",
    "Dezember",
];

/// Monatsblatt, liefert den angeklickten Tag.
fn kalender(
    ui: &mut egui::Ui,
    monat: &mut NaiveDate,
    gewaehlt: Option<NaiveDate>,
    heute: NaiveDate,
) -> Option<NaiveDate> {
    const TAG: egui::Vec2 = vec2(50.0, 36.0);
    let mut wahl = None;
    ui.set_width(7.0 * TAG.x + 6.0 * step::XS);
    ui.horizontal(|ui| {
        if icon_button(ui, icon::CARET_LEFT, "Voriger Monat").clicked() {
            *monat = *monat - chrono::Months::new(1);
        }
        let hoehe = ui.spacing().interact_size.y;
        let platz = vec2(ui.available_width() - hoehe - step::S, hoehe);
        ui.add_sized(
            platz,
            egui::Label::new(fett(format!("{} {}", MONATE[monat.month0() as usize], monat.year()), 18.0)),
        );
        if icon_button(ui, icon::CARET_RIGHT, "Nächster Monat").clicked() {
            *monat = *monat + chrono::Months::new(1);
        }
    });
    egui::Grid::new("tage").spacing([step::XS; 2]).min_col_width(TAG.x).show(ui, |ui| {
        for t in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] {
            ui.add_sized([TAG.x, 24.0], egui::Label::new(RichText::new(t).color(grau(ui))));
        }
        ui.end_row();
        for (i, tag) in kalendertage(*monat).enumerate() {
            let farbe = if Some(tag) == gewaehlt {
                pal(ui).on_accent
            } else if tag.month() == monat.month() {
                pal(ui).text
            } else {
                pal(ui).weak
            };
            let knopf = egui::Button::new(RichText::new(tag.day().to_string()).color(farbe))
                .fill(if Some(tag) == gewaehlt { pal(ui).accent } else { pal(ui).card })
                .stroke(if tag == heute { Stroke::new(2.0, pal(ui).accent) } else { Stroke::NONE });
            let r = ui.add_sized(TAG, knopf);
            r.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Button, true, Some(tag) == gewaehlt, datum_text(tag))
            });
            if r.clicked() {
                wahl = Some(tag);
            }
            if i % 7 == 6 {
                ui.end_row();
            }
        }
    });
    ui.add_space(step::XS);
    if button(ui, "Heute").clicked() {
        wahl = Some(heute);
    }
    wahl
}

/// Getrennte Felder für Stunden und Minuten, gespeichert als „Std:Min“.
fn zeit_feld(ui: &mut egui::Ui, wert: &mut String, titel: egui::Id, streng: bool) {
    let (h, m) = wert.split_once(':').unwrap_or((wert, ""));
    let (mut h, mut m) = (h.to_string(), m.to_string());
    let fehler = match minuten(wert) {
        Ok(0) if streng => Some(FEHLT.into()),
        ergebnis => ergebnis.err(),
    };
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::S;
        let rh = feld(ui, &mut h, "0", 56.0, fehler.clone()).labelled_by(titel);
        ui.label("Std.");
        let rm = feld(ui, &mut m, "00", 56.0, fehler).labelled_by(titel);
        ui.label("Min.");
        if rh.changed() || rm.changed() {
            // Wer aus Gewohnheit „0:55“ tippt, landet nach dem Doppelpunkt im Minutenfeld.
            if let Some((a, b)) = h.clone().split_once(':') {
                h = a.into();
                if !b.is_empty() {
                    m = b.into();
                }
                rm.request_focus();
            }
            *wert = if h.is_empty() && m.is_empty() { String::new() } else { format!("{h}:{m}") };
        }
    });
}

fn steuer_text(enthalten: u32, ust: u32) -> String {
    match enthalten {
        0 => format!("nichts abziehen, {ust} % berechnen"),
        x => format!("{x} % abziehen, {ust} % berechnen"),
    }
}

/// Jedes Wort muss vorkommen, Groß- und Kleinschreibung ist egal. `text` liefert Kleinbuchstaben.
fn treffer<'a, T, S: AsRef<str>>(alle: &'a [T], suche: &str, text: impl Fn(&'a T) -> S) -> Vec<(usize, &'a T)> {
    let suche = suche.to_lowercase();
    let worte: Vec<&str> = suche.split_whitespace().collect();
    let passt = |x| {
        let text = text(x);
        worte.iter().all(|wort| text.as_ref().contains(wort))
    };
    alle.iter().enumerate().filter(|(_, x)| worte.is_empty() || passt(x)).collect()
}

/// Zeichnet nur die sichtbaren Zeilen, damit auch sehr lange Listen flüssig bleiben.
/// Die anderen bekommen den Platz, den sie beim letzten Zeichnen hatten.
fn zeilen<T>(
    ui: &mut egui::Ui,
    name: &str,
    alle: &[(usize, T)],
    abstand: f32,
    mut zeile: impl FnMut(&mut egui::Ui, usize, &T),
) {
    let id = ui.scope_id().with(name);
    let mut hoehen: Vec<f32> = ui.data_mut(|d| d.remove_temp(id)).unwrap_or_default();
    hoehen.resize(alle.iter().map(|x| x.0 + 1).max().unwrap_or(0).max(hoehen.len()), 0.0);
    // Noch nie gezeichnete Zeilen: so hoch wie die erste bekannte
    let ueblich = hoehen.iter().copied().find(|h| *h > 0.0).unwrap_or(ui.spacing().interact_size.y + abstand);
    let hoehe = |h: f32| if h > 0.0 { h } else { ueblich };
    // Oben und unten etwas mehr, damit die Tabulatortaste immer eine nächste Zeile findet.
    let sicht = ui.clip_rect().expand(2.0 * ueblich);
    let (links, mut y) = (ui.cursor().left(), ui.cursor().top());
    let mut platz = egui::Rect::from_min_size(egui::pos2(links, y), vec2(0.0, 0.0));
    for (i, x) in alle {
        let h = hoehe(hoehen[*i]);
        if y + h >= sicht.top() && y <= sicht.bottom() {
            let rand = egui::Rect::from_min_size(egui::pos2(links, y), vec2(ui.available_width(), h));
            // Feste Kennung je Zeile, sonst verliert ein Knopf beim Blättern den Fokus.
            let mut innen = ui.new_child(
                egui::UiBuilder::new()
                    .scope_id(id.with(*i))
                    .max_rect(rand.shrink2(vec2(0.0, abstand / 2.0)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            innen.spacing_mut().item_spacing.x = step::L;
            zeile(&mut innen, *i, x);
            let belegt = innen.min_rect();
            hoehen[*i] = belegt.height() + abstand;
            platz |= belegt;
        }
        y += h;
    }
    platz.max.y = y;
    ui.allocate_rect(platz, Sense::hover());
    ui.data_mut(|d| d.insert_temp(id, hoehen));
}

/// Das Element mit dem Tastaturfokus, sobald es in diesem Bild gezeichnet ist.
fn gezeichneter_fokus(ctx: &egui::Context) -> Option<egui::Response> {
    let id = ctx.memory(|m| m.focused())?;
    ctx.viewport(|v| v.this_pass.widgets.contains(id)).then(|| ctx.read_response(id)).flatten()
}

/// Beim Weiterschalten mit der Tastatur mitblättern. In den Listen entsteht so auch die nächste Zeile.
fn zum_fokus_rollen(ui: &mut egui::Ui, schon_da: bool) {
    let ctx = ui.ctx().clone();
    if !schon_da
        && let Some(f) = gezeichneter_fokus(&ctx)
        && f.gained_focus()
    {
        ui.scroll_to_rect(f.rect.expand(12.0), None);
    }
}

/// Feste Breite, damit die Spalten beim Blättern nicht springen. Zu langer Text erscheint beim Zeigen ganz.
fn spalte(ui: &mut egui::Ui, breite: f32, text: impl Into<egui::WidgetText>) {
    ui.allocate_ui_with_layout(
        vec2(breite, ui.spacing().interact_size.y),
        egui::Layout::left_to_right(egui::Align::Center),
        |ui| {
            ui.set_width(breite);
            ui.add(egui::Label::new(text).truncate());
        },
    );
}

/// Filtert die Liste darunter schon beim Tippen.
fn suchfeld(ui: &mut egui::Ui, suche: &mut String, hinweis: &str) {
    ui.horizontal(|ui| {
        let l = ui.label("Suchen");
        feld(ui, suche, hinweis, 420.0, None).labelled_by(l.id);
        if !suche.is_empty() && button(ui, "Alle zeigen").clicked() {
            suche.clear();
        }
    });
    ui.add_space(step::S);
}

/// Textfeld mit Auswahlliste, die beim Tippen kürzer wird. Die Eingabetaste nimmt den obersten Treffer.
fn empfaenger_wahl(ui: &mut egui::Ui, suche: &mut String, alle: &[Gericht], wahl: &mut Gericht, streng: bool) {
    use egui::{Popup, PopupCloseBehavior, SetOpenCommand};
    let fehler = fehlt(streng, &wahl.name, None);
    let breite = ui.available_width();
    let r = feld(ui, suche, "Auswählen oder Namen eintippen …", breite, fehler);
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Empfänger suchen"));
    let eingabe = r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if eingabe
        && !suche.trim().is_empty()
        && let Some((_, g)) = treffer(alle, suche, empfaenger_text).first()
    {
        *wahl = (*g).clone();
        suche.clear();
    }
    let befehl = if r.clicked() || r.changed() {
        Some(SetOpenCommand::Bool(true))
    } else if eingabe {
        Some(SetOpenCommand::Bool(false))
    } else {
        None
    };
    let offen = Popup::from_response(&r)
        .id(r.id.with("liste"))
        .open_memory(befehl)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_width(breite - ui.spacing().menu_margin.sum().x);
            let treffer = treffer(alle, suche, empfaenger_text);
            if treffer.is_empty() {
                ui.label("Kein gespeicherter Empfänger passt dazu.");
            }
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for (_, g) in treffer {
                        if ui.selectable_label(g == wahl, format!("{} ({})", g.name, g.ort)).clicked() {
                            *wahl = g.clone();
                            suche.clear();
                            ui.close();
                        }
                    }
                });
            });
        });
    // Ohne Auswahl soll kein Suchtext stehen bleiben, der wie ein Empfänger aussieht.
    if offen.is_none() && !r.has_focus() {
        suche.clear();
    }
}

fn empfaenger_text(g: &Gericht) -> String {
    format!("{} {} {}", g.name, anschrift(g), g.leitweg_id).to_lowercase()
}

fn anschrift(g: &Gericht) -> String {
    format!("{}, {} {}", g.zeilen().join(", "), g.plz.trim(), g.ort.trim())
}

/// Willkommen, vier Schritte mit Angaben, unter Windows die Taskleiste, Abschluss
const SCHRITTE: usize = if cfg!(windows) { 7 } else { 6 };

fn gitter(id: &str) -> egui::Grid {
    egui::Grid::new(id.to_string()).num_columns(2).min_col_width(210.0).spacing([step::M, step::S])
}

fn anschrift_karte(ui: &mut egui::Ui, s: &mut Stammdaten, streng: bool) {
    karte(ui, "Name und Anschrift", |ui| {
        gitter("anschrift").show(ui, |ui| {
            let pflicht = |wert: &str| fehlt(streng, wert, None);
            let f = pflicht(&s.name);
            zeile(ui, "Name", &mut s.name, "", 420.0, f);
            zeile(ui, "Zusatz (freiwillig)", &mut s.zusatz, "z. B. Sachverständiger für …", 420.0, None);
            let f = pflicht(&s.strasse);
            zeile(ui, "Straße und Hausnummer", &mut s.strasse, "", 420.0, f);
            let f = pflicht(&s.plz);
            zeile(ui, "Postleitzahl", &mut s.plz, "", 100.0, f);
            let f = pflicht(&s.ort);
            zeile(ui, "Ort", &mut s.ort, "", 420.0, f);
            let f = pflicht(&s.telefon)
                .or((streng && !telefon_ok(&s.telefon)).then(|| "Diese Telefonnummer ist zu kurz".into()));
            zeile(ui, "Telefon", &mut s.telefon, "", 420.0, f);
            let f = pflicht(&s.email)
                .or((streng && !mail_ok(&s.email)).then(|| "Diese E-Mail-Adresse ist nicht vollständig".into()));
            zeile(ui, "E-Mail", &mut s.email, "", 420.0, f);
        });
    });
}

fn steuer_karte(ui: &mut egui::Ui, s: &mut Stammdaten, streng: bool) {
    karte(ui, "Steuer und Bank", |ui| {
        hinweis(ui, "Steuernummer oder USt-IdNr.: Eine der beiden genügt.");
        ui.add_space(step::XS);
        gitter("steuer").show(ui, |ui| {
            let f = (streng && s.steuernummer.trim().is_empty() && s.ust_id.trim().is_empty())
                .then(|| "Bitte eine der beiden Nummern eintragen".to_string());
            zeile(ui, "Steuernummer", &mut s.steuernummer, "", 260.0, f.clone());
            zeile(ui, "USt-IdNr.", &mut s.ust_id, "DE…", 260.0, f);
            let f = falsch(&s.iban, |i| {
                if iban_ok(i) {
                    Ok(())
                } else {
                    Err("Die IBAN ist noch nicht vollständig oder enthält einen Tippfehler.".into())
                }
            });
            let f = fehlt(streng, &s.iban, f);
            zeile(ui, "IBAN", &mut s.iban, "DE…", 320.0, f);
        });
    });
}

fn abrechnung_karte(ui: &mut egui::Ui, s: &mut Stammdaten, streng: bool) {
    karte(ui, "Abrechnung", |ui| {
        gitter("abrechnung").show(ui, |ui| {
            if !s.ohne_jveg {
                let f = falsch(&s.satz_m2, zahl);
                zeile(ui, "Stundensatz M2 in €", &mut s.satz_m2, "z. B. 98,00", 118.0, f);
                let f = falsch(&s.satz_m3, zahl);
                zeile(ui, "Stundensatz M3 in €", &mut s.satz_m3, "z. B. 131,00", 118.0, f);
            }
            let name =
                if s.ohne_jveg { "Üblicher Stundensatz in €" } else { "Anderer Stundensatz in € (freiwillig)" };
            let f = falsch(&s.stundensatz, zahl);
            zeile(ui, name, &mut s.stundensatz, "z. B. 120,00", 118.0, f);
            let f =
                falsch(&s.zahlungsziel, |z| z.trim().parse::<u16>().map_err(|_| "Bitte ganze Tage eingeben".into()));
            let f = fehlt(streng, &s.zahlungsziel, f);
            zeile(ui, "Zahlbar innerhalb von Tagen", &mut s.zahlungsziel, "z. B. 30", 80.0, f);
        });
        ui.add_space(step::S);
        let mut jveg = !s.ohne_jveg;
        ui.checkbox(&mut jveg, "Ich rechne nach JVEG ab (Gerichte, Staatsanwaltschaften und andere Justizbehörden)");
        s.ohne_jveg = !jveg;
    });
}

/// Liefert `true`, wenn die Ordnerauswahl aufgehen soll.
fn ordner_karte(ui: &mut egui::Ui, s: &Stammdaten) -> bool {
    let mut waehlen = false;
    karte(ui, "Ordner für die Rechnungen", |ui| {
        ui.label(&s.ordner);
        ui.add_space(step::XS);
        waehlen = button(ui, "Ordner auswählen …").clicked();
    });
    waehlen
}

fn farbschema(dunkel: Option<bool>) -> egui::ThemePreference {
    dunkel.map_or(egui::ThemePreference::System, |d| egui::Theme::from_dark_mode(d).into())
}

fn darstellung_karte(ui: &mut egui::Ui, s: &mut Stammdaten) {
    karte(ui, "Darstellung", |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = step::XL;
            for (wert, name) in [(None, "Wie im System eingestellt"), (Some(false), "Hell"), (Some(true), "Dunkel")] {
                if ui.radio_value(&mut s.dunkel, wert, name).changed() {
                    ui.ctx().set_theme(farbschema(wert));
                }
            }
        });
    });
}

// ---- Programm ----

const LISTE_BREITEN: [f32; 4] = [120.0, 95.0, 330.0, 100.0];

fn listenzeile(ui: &mut egui::Ui, x: &Eintrag, oeffnen: &mut Option<PathBuf>, ziel: &mut Option<Danach>) {
    match &x.eingabe {
        Some(e) => {
            spalte(ui, LISTE_BREITEN[0], &e.nummer);
            spalte(ui, LISTE_BREITEN[1], &e.datum);
            spalte(ui, LISTE_BREITEN[2], &e.gericht.name);
        }
        None => {
            spalte(
                ui,
                LISTE_BREITEN[0] + step::L + LISTE_BREITEN[1],
                x.pdf.file_stem().unwrap_or_default().to_string_lossy(),
            );
            let fremd = RichText::new(FREMD).color(grau(ui));
            spalte(ui, LISTE_BREITEN[2], fremd);
        }
    }
    spalte(ui, LISTE_BREITEN[3], &x.betrag);
    if button(ui, "Ansehen").clicked() {
        *oeffnen = Some(x.pdf.clone());
    }
    if let Some(e) = &x.eingabe {
        if button(ui, "Ändern").on_hover_text("Fehler in einer noch nicht verschickten Rechnung korrigieren").clicked()
        {
            *ziel = Some(Danach::Bearbeiten(Box::new(e.clone()), x.pdf.clone()));
        }
        if button(ui, "Als Vorlage").on_hover_text("Neue Rechnung mit denselben Angaben beginnen").clicked() {
            *ziel = Some(Danach::Vorlage(Box::new(e.clone())));
        }
    }
}

struct Statistik {
    gesamt: Summe,
    /// Nach Monaten oder Jahren, das älteste zuerst
    zeiten: Vec<(String, Summe)>,
    /// Die mit dem höchsten Betrag zuerst, der Rest zusammengefasst
    empfaenger: Vec<(String, Summe)>,
}

/// Rechnungen ohne lesbaren Betrag zählen nicht mit.
fn statistik(liste: &[(usize, &Eintrag)], nach_jahren: bool) -> Statistik {
    const EMPFAENGER: usize = 5;
    let mut gesamt = Summe::default();
    let mut zeiten: BTreeMap<(i32, u32), Summe> = BTreeMap::new();
    let mut empfaenger: HashMap<&str, Summe> = HashMap::new();
    for (_, x) in liste {
        let (Some(e), Some(s), Some((jahr, monat))) = (&x.eingabe, x.summe, x.monat) else { continue };
        gesamt += s;
        *zeiten.entry((jahr, if nach_jahren { 0 } else { monat })).or_default() += s;
        *empfaenger.entry(e.gericht.name.trim()).or_default() += s;
    }
    let mut empfaenger: Vec<_> = empfaenger.into_iter().map(|(name, s)| (name.to_string(), s)).collect();
    empfaenger.sort_by(|a, b| b.1.netto.cmp(&a.1.netto).then_with(|| a.0.cmp(&b.0)));
    // Ein einzelner Übriger bekommt lieber seine eigene Zeile.
    if empfaenger.len() > EMPFAENGER + 1 {
        let rest = empfaenger.split_off(EMPFAENGER);
        let mut summe = Summe::default();
        rest.iter().for_each(|x| summe += x.1);
        empfaenger.push((format!("{} weitere", rest.len()), summe));
    }
    let name =
        |(jahr, monat): (i32, u32)| if monat == 0 { jahr.to_string() } else { MONATE[monat as usize - 1].into() };
    Statistik { gesamt, zeiten: zeiten.into_iter().map(|(k, s)| (name(k), s)).collect(), empfaenger }
}

fn rechnungen(anzahl: usize) -> String {
    if anzahl == 1 { "1 Rechnung".into() } else { format!("{anzahl} Rechnungen") }
}

fn jahr_auswahl(ui: &mut egui::Ui, liste: &[Eintrag], jahr: &mut Option<Option<i32>>) {
    // Die Liste ist nach Datum sortiert, gleiche Jahre stehen also beieinander.
    let mut jahre: Vec<_> = liste.iter().map(|x| Some(x.jahr())).collect();
    jahre.dedup();
    if jahre.len() < 2 {
        return;
    }
    jahre.push(None);
    ui.horizontal_wrapped(|ui| {
        ui.label("Jahr");
        for j in jahre {
            let name = match j {
                Some(Some(j)) => j.to_string(),
                Some(None) => "Ohne Datum".into(),
                None => "Alle".into(),
            };
            if ui
                .add(egui::Button::selectable(*jahr == j, name).frame_when_inactive(true).min_size(vec2(64.0, 38.0)))
                .clicked()
            {
                *jahr = j;
            }
        }
    });
    ui.add_space(step::S);
}

/// Die Summen der gezeigten Rechnungen, auf Wunsch mit Monaten und Empfängern.
fn statistik_zeigen(ui: &mut egui::Ui, liste: &[(usize, &Eintrag)], nach_jahren: bool, offen: &mut bool) {
    let st = statistik(liste, nach_jahren);
    if st.gesamt.anzahl == 0 {
        return;
    }
    let g = st.gesamt;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = step::XL;
        for (titel, wert) in [
            ("Rechnungen", g.anzahl.to_string()),
            ("Gesamtbetrag", euro(g.netto + g.steuer)),
            ("Ohne Umsatzsteuer", euro(g.netto)),
            ("Umsatzsteuer", euro(g.steuer)),
            ("Stunden", zeit_text(g.minuten)),
        ] {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                hinweis(ui, titel);
                ui.label(fett(wert, 20.0));
            });
        }
        if button(ui, if *offen { "Statistik ausblenden" } else { "Statistik zeigen" }).clicked() {
            *offen = !*offen;
        }
    });
    if *offen {
        ui.add_space(step::S);
        ui.columns(2, |ui| {
            balken(&mut ui[0], if nach_jahren { "Nach Jahren" } else { "Nach Monaten" }, 100.0, &st.zeiten);
            balken(&mut ui[1], "Nach Empfängern", 280.0, &st.empfaenger);
        });
        ui.add_space(step::S);
        let ohne = liste.len() - g.anzahl;
        let ohne = if ohne > 0 {
            format!(" {} ohne lesbaren Betrag nicht mitgezählt.", rechnungen(ohne))
        } else {
            String::new()
        };
        hinweis(
            ui,
            format!(
                "Beträge ohne Umsatzsteuer, nach Rechnungsdatum. Ob schon bezahlt wurde, ist nicht berücksichtigt.{ohne}"
            ),
        );
    }
    ui.add_space(step::S);
    ui.separator();
}

fn balken(ui: &mut egui::Ui, titel: &str, name_breite: f32, werte: &[(String, Summe)]) {
    const BETRAG: f32 = 120.0;
    ui.label(fett(titel, 16.0));
    let groesster = werte.iter().map(|x| x.1.netto).max().unwrap_or_default();
    let name_breite = name_breite.min(ui.available_width() * 0.4);
    // look: Hier gibt es nichts anzuklicken. So passt ein ganzes Jahr auf eine Seite.
    ui.spacing_mut().interact_size.y = 24.0;
    ui.spacing_mut().item_spacing.y = step::XS;
    for (name, s) in werte {
        ui.horizontal(|ui| {
            spalte(ui, name_breite, name);
            let breite = (ui.available_width() - BETRAG - step::L).max(40.0);
            let anteil = (s.netto / groesster).to_f32().unwrap_or_default();
            ui.add(
                egui::ProgressBar::new(anteil)
                    .desired_width(breite)
                    .desired_height(14.0)
                    .corner_radius(4)
                    .fill(pal(ui).accent),
            )
            .on_hover_text(format!("{}, {} Std.", rechnungen(s.anzahl), zeit_text(s.minuten)));
            spalte(ui, BETRAG, euro(s.netto));
        });
    }
}

/// Ein Feld mit der Überschrift darüber, weil die Felder je nach Auswahl wechseln.
fn mit_titel<R>(ui: &mut egui::Ui, titel: &str, inhalt: impl FnOnce(&mut egui::Ui, egui::Id) -> R) -> R {
    ui.vertical(|ui| {
        let l = ui.label(fett(titel, 16.0));
        ui.horizontal(|ui| {
            ui.set_min_height(38.0);
            inhalt(ui, l.id)
        })
        .inner
    })
    .inner
}

fn taetigkeit_feld(ui: &mut egui::Ui, t: &mut Termin, breite: f32, streng: bool, jveg: bool) -> egui::Response {
    let f = (streng && jveg && t.tag_fehlt()).then(|| "Bitte „…“ durch das Datum ersetzen".into());
    let f = fehlt(streng, &t.text, f);
    feld(ui, &mut t.text, "z. B. Ortsbesichtigung", breite, f)
}

fn art_auswahl(ui: &mut egui::Ui, e: &mut Eingabe, breite: f32) {
    const OHNE: &str = "Ohne Einleitungstext";
    const EIGENER: &str = "Eigener Einleitungstext";
    let l = ui.label("Einleitungstext");
    let gewaehlt = match e.art() {
        Some(art) => art.name,
        None if e.einleitung.is_empty() && !e.eigener_text => OHNE,
        None => EIGENER,
    };
    egui::ComboBox::from_id_salt("art")
        .selected_text(gewaehlt)
        .width(breite)
        .height(400.0)
        .truncate()
        .show_ui(ui, |ui| {
            for art in &ARTEN {
                if ui.selectable_label(gewaehlt == art.name, art.name).clicked() {
                    e.art_waehlen(art);
                }
            }
            for (name, eigener) in [(EIGENER, true), (OHNE, false)] {
                if ui.selectable_label(gewaehlt == name, name).clicked() && gewaehlt != name {
                    e.einleitung.clear();
                    e.eigener_text = eigener;
                }
            }
        })
        .response
        .labelled_by(l.id);
}

/// Zeigt den Text mit eingesetztem Namen. Beide Felder ändern sich gegenseitig.
fn einleitung_feld(ui: &mut egui::Ui, e: &mut Eingabe) {
    let l = ui.label("Text auf der Rechnung (lässt sich ändern)");
    let mut text = e.einleitung_sichtbar();
    // Feste Id: Das Namensfeld darüber kann beim Tippen verschwinden.
    let mut feld = egui::TextEdit::multiline(&mut text)
        .id(egui::Id::unique("einleitung"))
        .desired_rows(2)
        .desired_width(f32::INFINITY)
        .hint_text(
            RichText::new("z. B. Für die Exploration am 12.01.2027 erlaube ich mir, in Rechnung zu stellen:")
                .color(pal(ui).weak),
        )
        .show(ui);
    let r = feld.response.response.labelled_by(l.id);
    if !r.changed() {
        return;
    }
    e.einleitung_aendern(&text);
    let neu = e.einleitung_sichtbar();
    // „…“ ist beim Tippen verschwunden oder wieder da: Die Schreibmarke bleibt vor demselben Resttext.
    if let Some(marke) = feld.cursor_range.filter(|_| neu != text) {
        let rest = text.chars().skip(marke.primary.index.0).filter(|c| *c != '…').count();
        let stelle = egui::text::CCursor::new(neu.chars().count().saturating_sub(rest));
        feld.state.cursor.set_char_range(Some(egui::text::CCursorRange::one(stelle)));
        feld.state.store(ui.ctx(), r.id);
    }
}

fn satz_auswahl(ui: &mut egui::Ui, saetze: Vec<(&str, &str)>, stundensatz: &mut String, nebeneinander: bool) {
    // Bei großer Schrift untereinander, damit alles in die Karte passt.
    let (breite, layout) = if nebeneinander {
        (0.0, egui::Layout::left_to_right(egui::Align::Center))
    } else {
        (190.0, egui::Layout::top_down(egui::Align::Min))
    };
    ui.with_layout(layout, |ui| {
        for (name, satz) in saetze {
            let knopf = egui::Button::selectable(stundensatz.trim() == satz, format!("{name}: {satz} €"));
            if ui.add(knopf.frame_when_inactive(true).min_size(vec2(breite, 38.0))).clicked() {
                *stundensatz = satz.into();
            }
        }
    });
}

fn schreibgebuehr_feld(ui: &mut egui::Ui, zeichen: &mut String) {
    mit_titel(ui, "Schreibgebühr (freiwillig)", |ui, l| {
        ui.spacing_mut().item_spacing.x = step::S;
        let f = falsch(zeichen, schreibgebuehr);
        feld(ui, zeichen, "z. B. 24300", 120.0, f).labelled_by(l);
        ui.label("Zeichen");
        if let Ok(p) = schreibgebuehr(zeichen) {
            ui.label(format!("= {}", euro(p.netto)));
        }
    });
}

/// Was beim Empfänger noch fehlt oder falsch ist.
fn empfaenger_fehler(g: &Gericht) -> Vec<String> {
    let mut fehler: Vec<String> = [
        (&g.name, "Der Name"),
        (&g.zeilen().concat(), "Die Geschäftsstelle oder Straße"),
        (&g.plz, "Die Postleitzahl"),
        (&g.ort, "Der Ort"),
    ]
    .into_iter()
    .filter(|(wert, _)| wert.trim().is_empty())
    .map(|(_, name)| format!("{name} fehlt noch."))
    .collect();
    if !g.leitweg_id.trim().is_empty() && !leitweg_ok(&g.leitweg_id) {
        fehler.push("Die Leitweg-ID enthält einen Tippfehler.".into());
    }
    fehler
}

/// Ein Eintrag bei Fahrt und Auslagen. `true`, wenn er entfernt werden soll.
fn auslage_zeile(ui: &mut egui::Ui, i: usize, a: &mut Auslage, textbreite: f32, streng: bool) -> bool {
    let streng = streng && !a.leer();
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::L;
        mit_titel(ui, "Art", |ui, l| {
            egui::ComboBox::from_id_salt(("fahrt", i))
                .selected_text(a.art.name())
                .width(180.0)
                .show_ui(ui, |ui| {
                    for art in Fahrt::ALLE {
                        ui.selectable_value(&mut a.art, art, art.name());
                    }
                })
                .response
                .labelled_by(l);
        });
        match a.art {
            Fahrt::Oeffentlich | Fahrt::Andere => {
                let (titel, beispiel, f) = if a.art == Fahrt::Andere {
                    ("Bezeichnung", "z. B. Parkgebühr", fehlt(streng, &a.text, None))
                } else {
                    ("Bezeichnung (freiwillig)", "z. B. Bahnfahrt hin und zurück", None)
                };
                mit_titel(ui, titel, |ui, l| feld(ui, &mut a.text, beispiel, textbreite, f).labelled_by(l));
                let f = fehlt(streng, &a.preis, falsch(&a.preis, zahl));
                betrag_feld(ui, "Preis", &mut a.preis, "€", f);
            }
            Fahrt::Pkw => {
                let f = fehlt(streng, &a.km, falsch(&a.km, zahl));
                betrag_feld(ui, "Kilometer", &mut a.km, "km", f);
                let f = fehlt(streng, &a.preis_km, falsch(&a.preis_km, zahl));
                betrag_feld(ui, "Preis je Kilometer", &mut a.preis_km, "€", f);
            }
            Fahrt::Fahrrad => {
                let f = falsch(&a.preis_rad, zahl);
                betrag_feld(ui, "Preis (freiwillig)", &mut a.preis_rad, "€", f);
            }
        }
        mit_titel(ui, "Umsatzsteuer", |ui, l| {
            let (enthalten, ust) = a.steuer();
            if a.art != Fahrt::Andere {
                ui.label(if enthalten == 0 { format!("{ust} % berechnen") } else { steuer_text(enthalten, ust) });
                return;
            }
            egui::ComboBox::from_id_salt(("steuer", i))
                .selected_text(steuer_text(enthalten, ust))
                .width(262.0)
                .show_ui(ui, |ui| {
                    for (enthalten, ust) in [(0, 19), (7, 19), (19, 19), (0, 7), (7, 7)] {
                        if ui.selectable_label(a.steuer() == (enthalten, ust), steuer_text(enthalten, ust)).clicked() {
                            (a.enthalten, a.ust) = (enthalten, ust);
                        }
                    }
                })
                .response
                .labelled_by(l);
        });
        mit_titel(ui, "", |ui, _| button(ui, "Entfernen").clicked())
    })
    .inner
}

fn betrag_feld(ui: &mut egui::Ui, titel: &str, wert: &mut String, einheit: &str, fehler: Option<String>) {
    mit_titel(ui, titel, |ui, l| {
        ui.spacing_mut().item_spacing.x = step::S;
        feld(ui, wert, if einheit == "km" { "0" } else { "0,00" }, 80.0, fehler).labelled_by(l);
        ui.label(einheit);
    });
}

fn dialog_kopf(ui: &mut egui::Ui, zeichen: &str, farbe: impl Fn(&Pal) -> Color32, titel: &str) {
    let farbe = farbe(pal(ui));
    ui.horizontal(|ui| {
        ui.label(RichText::new(zeichen).size(34.0).color(farbe));
        ui.label(fett(titel, 21.0));
    });
    ui.add_space(step::S);
}

fn dialog_id(d: &Dialog) -> egui::Id {
    egui::Id::unique(("dialog", std::mem::discriminant(d)))
}

/// Die wichtigste Schaltfläche eines Dialogs hat den Fokus, die Eingabetaste löst sie aus.
fn haupt(ui: &mut egui::Ui, text: &str, neu: bool) -> bool {
    let r = main_button(ui, text);
    if neu {
        r.request_focus();
    }
    r.clicked()
}

impl App {
    fn zeige(&mut self, d: Dialog) {
        self.dialog = Some(d);
        self.dialog_neu = true;
    }

    fn fehler(&mut self, titel: &str, text: String) {
        self.zeige(Dialog::Hinweis(titel.into(), vec![text]));
    }

    fn daten_sichern(&mut self) {
        self.s.ohne_update_suche = self.s.update.off;
        if let Err(f) = settings::save(&datei(), &self.s) {
            self.fehler(
                "Speichern hat nicht geklappt",
                format!("Die eigenen Angaben konnten nicht gespeichert werden: {f}"),
            );
        }
    }

    fn gehe_zu(&mut self, seite: Seite) {
        if self.seite == Seite::Daten {
            self.daten_uebernehmen();
        }
        if matches!(seite, Seite::Liste | Seite::Rechnung) {
            self.liste_auffrischen();
        }
        self.seite = seite;
        self.suche.clear();
        // Das neueste Jahr steht oben.
        self.jahr = self.liste.first().map(Eintrag::jahr);
        self.status.clear();
        self.daten_sichern();
    }

    /// Geänderte Vorgaben wirken auf die angefangene Rechnung, aber nie auf eine schon erstellte.
    fn daten_uebernehmen(&mut self) {
        if self.vorhanden.is_some() {
            return;
        }
        let leer = leere_eingabe(&self.s);
        if self.e == self.stand {
            self.e = leer.clone();
        } else {
            self.e.jveg = leer.jveg;
            if self.e.stundensatz.trim().is_empty() || self.e.stundensatz == self.stand.stundensatz {
                self.e.stundensatz = leer.stundensatz.clone();
            }
        }
        self.stand = leer;
    }

    fn oeffnen(&mut self, p: &Path) {
        let ergebnis = if p.exists() {
            oeffnen_befehl(p).spawn().map(|_| ()).map_err(|f| f.to_string())
        } else {
            Err("nicht mehr vorhanden".into())
        };
        if let Err(f) = ergebnis {
            self.fehler("Öffnen hat nicht geklappt", format!("{}: {f}", p.display()));
        }
    }

    fn ordner_oeffnen(&mut self) {
        let ordner = PathBuf::from(self.s.ordner.trim());
        let _ = std::fs::create_dir_all(&ordner);
        self.oeffnen(&ordner);
    }

    /// Fragt nach, wenn im Formular noch etwas Ungespeichertes steht.
    fn wechseln(&mut self, ziel: Danach) {
        if self.e == self.stand { self.ausfuehren(ziel) } else { self.zeige(Dialog::Verwerfen(ziel)) }
    }

    fn ausfuehren(&mut self, ziel: Danach) {
        self.stand = leere_eingabe(&self.s);
        self.streng = false;
        let mut status = String::new();
        (self.e, self.vorhanden) = match ziel {
            Danach::Neu(g) => (Eingabe { gericht: g, ..self.stand.clone() }, None),
            Danach::Vorlage(e) => {
                status = format!(
                    "Aus Rechnung {} übernommen. Bitte Datum und Arbeitszeit eintragen und die Auslagen prüfen.",
                    e.nummer
                );
                // Was sich von Termin zu Termin ändert, muss neu eingetragen werden.
                let termine = e.termine.iter().map(Termin::als_vorlage).collect();
                (
                    Eingabe {
                        nummer: self.stand.nummer.clone(),
                        datum: heute(),
                        termine,
                        schluss: None,
                        zeichen: String::new(),
                        ..*e
                    },
                    None,
                )
            }
            Danach::Bearbeiten(e, pdf) => {
                self.stand = (*e).clone();
                (*e, Some(pdf))
            }
            Danach::Schliessen => {
                self.schliessen = true;
                return;
            }
        };
        self.gehe_zu(Seite::Rechnung);
        self.status = status;
    }

    fn liste_auffrischen(&mut self) {
        (self.liste, _) =
            liste_laden(Path::new(self.s.ordner.trim()), &eingaben_ordner(), std::mem::take(&mut self.liste));
    }

    fn erstellen(&mut self, ctx: &egui::Context) {
        let mut m = maengel(&self.s, &self.e);
        m.extend(berechne(&self.e).err());
        if !m.is_empty() {
            self.streng = true;
            ctx.data_mut(|d| d.insert_temp(sprung_id(), true));
            return self.zeige(Dialog::Hinweis("Es fehlt noch etwas".into(), m));
        }
        if self.vorhanden.is_some() { self.zeige(Dialog::Ersetzen) } else { self.schreibe_rechnung() }
    }

    fn schreibe_rechnung(&mut self) {
        match speichern(Path::new(self.s.ordner.trim()), &self.s, &self.e, self.vorhanden.is_some()) {
            Err(f) => self.fehler("Die Rechnung wurde nicht gespeichert", f),
            Ok(dateien) => {
                if self.vorhanden.is_none() {
                    self.s.letzte_nummer = self.e.nummer.trim().into();
                }
                let e = self.e.clone();
                let gesichert = settings::save(&eingabe_datei(&dateiname(&e.nummer)), &e);
                self.ausfuehren(Danach::Neu(Gericht::default()));
                self.gehe_zu(Seite::Liste);
                // Die neue Rechnung soll zu sehen sein, auch mit einem Datum aus dem Vorjahr.
                self.jahr = Some(datum(&e.datum).ok().map(|d| d.year()));
                match gesichert {
                    // Ein Fehler beim Speichern der eigenen Angaben geht vor.
                    Ok(()) if self.dialog.is_some() => {}
                    Ok(()) => self.zeige(Dialog::Fertig(e.nummer.trim().into(), dateien)),
                    Err(f) => self.fehler(
                        "Hinweis",
                        format!("Die Rechnung ist fertig, lässt sich später aber nicht ändern: {f}"),
                    ),
                }
            }
        }
    }

    /// Die Fenster für Updates und über das Programm, zuletzt gezeichnet.
    fn update_fenster(&mut self, ctx: &egui::Context) {
        match self.update.show(ctx, self.logo.id(), &mut self.s.update) {
            Some(rust_bausteine::update::Event::Save) => self.daten_sichern(),
            Some(rust_bausteine::update::Event::Install(version)) => {
                // Die neue Version liest beides beim Start.
                if self.e == self.stand {
                    let _ = std::fs::remove_file(entwurf_datei());
                } else if let Err(f) = settings::save(&entwurf_datei(), &(&self.e, &self.vorhanden)) {
                    return self.fehler("Update nicht installiert", format!("Die angefangene Rechnung ließ sich nicht zwischenspeichern. Bitte vorher fertigstellen. ({f})"));
                }
                self.daten_sichern();
                self.update.install(ctx, version);
            }
            None => {}
        }
    }

    fn update_knopf(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let neue = self.update.newer(&self.s.update).is_some();
        if neue {
            if bandknopf(ui, icon::DOWNLOAD_SIMPLE, "Update\ninstallieren", true, true) {
                self.update.open_newer();
            }
        } else if bandknopf(ui, icon::ARROWS_CLOCKWISE, "Updates\nsuchen", false, true) {
            self.update.look(&ctx);
        }
        let (rect, r) = ui.allocate_exact_size(vec2(26.0, 84.0), Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Weitere Möglichkeiten zum Update"));
        let rahmen = if r.has_focus() { Stroke::new(2.0, pal(ui).accent) } else { Stroke::NONE };
        ui.painter().rect(
            rect,
            6.0,
            if r.hovered() {
                pal(ui).hover
            } else if neue {
                pal(ui).selected
            } else {
                Color32::TRANSPARENT
            },
            rahmen,
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            icon::CARET_DOWN,
            FontId::proportional(16.0),
            pal(ui).accent,
        );
        egui::Popup::menu(&r).show(|ui| {
            if neue && ui.button("Erneut nach Updates suchen").clicked() {
                self.update.look(&ctx);
            }
            if ui.button("Andere Version installieren …").clicked() {
                self.update.list_versions(&ctx);
            }
            if ui.button("Was ist neu?").clicked() {
                ctx.open_url(egui::OpenUrl::new_tab(format!("{}/releases", PROGRAMM.repo)));
            }
        });
    }

    fn menueband(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_top(|ui| {
            bandgruppe(ui, "Seiten", |ui| {
                for (seite, zeichen, titel) in [
                    (Seite::Rechnung, icon::NOTE_PENCIL, "Rechnung\nschreiben"),
                    (Seite::Liste, icon::FILES, "Meine\nRechnungen"),
                    (Seite::Empfaenger, icon::ADDRESS_BOOK, "Empfänger"),
                    (Seite::Daten, icon::USER_CIRCLE, "Meine\nDaten"),
                ] {
                    if bandknopf(ui, zeichen, titel, self.seite == seite, true) {
                        // Eine angefangene Rechnung bleibt stehen, sonst beginnt eine neue.
                        if seite == Seite::Rechnung && self.e == self.stand {
                            self.ausfuehren(Danach::Neu(Gericht::default()));
                        } else if self.seite != seite {
                            self.gehe_zu(seite);
                        }
                    }
                }
            });
            ui.separator();
            bandgruppe(ui, "Anzeige", |ui| {
                let zoom = ui.ctx().zoom_factor();
                for (zeichen, titel, neu) in [
                    (icon::MAGNIFYING_GLASS_PLUS, "Schrift\ngrößer", zoom + 0.1),
                    (icon::MAGNIFYING_GLASS_MINUS, "Schrift\nkleiner", zoom - 0.1),
                ] {
                    if bandknopf(ui, zeichen, titel, false, (0.75..2.05).contains(&neu)) {
                        ui.ctx().set_zoom_factor(neu);
                    }
                }
            });
            ui.separator();
            bandgruppe(ui, "Programm", |ui| {
                if bandknopf(ui, icon::QUESTION, "Hilfe", false, true) {
                    self.zeige(Dialog::Hilfe);
                }
                if bandknopf(ui, icon::INFO, "Über", false, true) {
                    self.update.open_about();
                }
                self.update_knopf(ui);
            });
        });
    }

    fn seite_rechnung(&mut self, ui: &mut egui::Ui) {
        let mut dialog = None;
        ui.columns(2, |sp| {
            dialog = self.karte_empfaenger(&mut sp[0]);
            if self.e.jveg {
                self.karte_art(&mut sp[0]);
            }
            self.karte_angaben(&mut sp[1]);
        });
        self.karte_taetigkeiten(ui);
        self.karte_auslagen(ui);
        if self.e.jveg && self.e.hat_zeit() {
            self.karte_schluss(ui);
        }
        if let Some((platz, g)) = dialog {
            self.zeige(Dialog::Empfaenger(platz, g, vec![]));
        }
    }

    /// Gibt den Empfänger zurück, der im Dialog bearbeitet werden soll.
    fn karte_empfaenger(&mut self, ui: &mut egui::Ui) -> Option<(Option<usize>, Gericht)> {
        let mut empfaenger_dialog = None;
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, "1. Empfänger", |ui| {
            if self.s.gerichte.is_empty() && e.gericht.name.is_empty() {
                ui.label("Es ist noch kein Empfänger gespeichert.");
            } else {
                empfaenger_wahl(ui, &mut self.suche, &self.s.gerichte, &mut e.gericht, streng);
                if !e.gericht.name.is_empty() {
                    ui.add_space(step::XS);
                    ui.scope(|ui| {
                        ui.spacing_mut().item_spacing.y = step::XS;
                        ui.label(fett(&e.gericht.name, 17.0));
                        for zeile in e.gericht.zeilen() {
                            ui.label(zeile);
                        }
                        ui.label(format!("{} {}", e.gericht.plz, e.gericht.ort));
                        if !e.gericht.leitweg_id.is_empty() {
                            hinweis(ui, format!("Leitweg-ID {}", e.gericht.leitweg_id));
                        }
                    });
                }
            }
            if streng && !e.gericht.vollstaendig() {
                let r = ui.label(
                    RichText::new("Bitte einen Empfänger mit vollständiger Anschrift auswählen").color(pal(ui).danger),
                );
                zum_fehler(ui, &r);
            }
            ui.add_space(step::S);
            ui.horizontal(|ui| {
                if button(ui, "Neuer Empfänger …").clicked() {
                    empfaenger_dialog = Some((None, Gericht::default()));
                }
                if !e.gericht.name.is_empty() && button(ui, "Ändern …").clicked() {
                    empfaenger_dialog = Some((self.s.gerichte.iter().position(|g| *g == e.gericht), e.gericht.clone()));
                }
            });
        });
        empfaenger_dialog
    }

    fn karte_angaben(&mut self, ui: &mut egui::Ui) {
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, if e.jveg { "3. Angaben zur Rechnung" } else { "2. Angaben zur Rechnung" }, |ui| {
            let nebeneinander = ui.available_width() > 620.0;
            egui::Grid::new("rechnung_felder").num_columns(2).spacing([step::M, step::S]).show(ui, |ui| {
                if self.vorhanden.is_some() {
                    ui.label("Rechnungsnummer");
                    ui.label(fett(&e.nummer, 17.0));
                    ui.end_row();
                } else {
                    let f = fehlt(streng, &e.nummer, None);
                    zeile(ui, "Rechnungsnummer", &mut e.nummer, "z. B. 2027-001", 190.0, f);
                }
                let l = ui.label("Datum");
                datum_feld(ui, &mut e.datum, l.id, streng);
                ui.end_row();
                if e.jveg {
                    let f = fehlt(streng, &e.aktenzeichen, None);
                    zeile(ui, "Aktenzeichen", &mut e.aktenzeichen, "z. B. 12 O 345/26", 190.0, f);
                } else {
                    zeile(ui, "Auftrag (freiwillig)", &mut e.aktenzeichen, "z. B. Bestellnummer", 190.0, None);
                }
                let saetze = self.s.saetze();
                if saetze.len() > 1 {
                    ui.label("Satz auswählen");
                    satz_auswahl(ui, saetze, &mut e.stundensatz, nebeneinander);
                    ui.end_row();
                }
                let f = fehlt(streng && e.hat_zeit(), &e.stundensatz, falsch(&e.stundensatz, zahl));
                zeile(ui, "Stundensatz in €", &mut e.stundensatz, "z. B. 120,00", 118.0, f);
            });
        });
    }

    fn karte_art(&mut self, ui: &mut egui::Ui) {
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, "2. Art der Rechnung", |ui| {
            // Bei großer Schrift ist die halbe Seite schmal.
            let breite = (ui.available_width() - 170.0).clamp(160.0, 480.0);
            egui::Grid::new("art").num_columns(2).spacing([step::M, step::S]).show(ui, |ui| {
                art_auswahl(ui, e, breite);
                ui.end_row();
                if e.einleitung.contains('…') {
                    let f = fehlt(streng, &e.person, None);
                    zeile(ui, "Gutachten über", &mut e.person, "z. B. Herrn Beispiel", breite, f);
                }
            });
            if e.einleitung.is_empty() && !e.eigener_text {
                return;
            }
            ui.add_space(step::XS);
            einleitung_feld(ui, e);
        });
    }

    fn karte_taetigkeiten(&mut self, ui: &mut egui::Ui) {
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, if e.jveg { "4. Tätigkeiten" } else { "3. Tätigkeiten" }, |ui| {
            let textbreite = (ui.available_width() - if e.jveg { 380.0 } else { 566.0 }).max(200.0);
            let mut weg = None;
            let entfernbar = e.termine.len() > 1 || !e.jveg;
            if !e.termine.is_empty() {
                egui::Grid::new("termine").num_columns(4).spacing([step::L, step::S]).show(ui, |ui| {
                    let kd = (!e.jveg).then(|| ui.label(fett("Datum", 16.0)).id);
                    let k = ["Was wurde gemacht?", "Dauer"].map(|k| ui.label(fett(k, 16.0)).id);
                    ui.end_row();
                    for (i, t) in e.termine.iter_mut().enumerate() {
                        if let Some(kd) = kd {
                            datum_feld(ui, &mut t.datum, kd, streng);
                        }
                        taetigkeit_feld(ui, t, textbreite, streng, e.jveg).labelled_by(k[0]);
                        zeit_feld(ui, &mut t.arbeit, k[1], streng);
                        if entfernbar && button(ui, "Entfernen").clicked() {
                            weg = Some(i);
                        }
                        ui.end_row();
                    }
                });
            }
            if let Some(i) = weg {
                e.termine.remove(i);
            }
            ui.add_space(step::XS);
            if button(ui, "+ Weitere Tätigkeit").clicked() {
                let datum = e.termine.last().map_or_else(heute, |t| t.datum.clone());
                e.termine.push(Termin { datum, ..Default::default() });
            }
            if e.jveg {
                ui.add_space(step::M);
                schreibgebuehr_feld(ui, &mut e.zeichen);
            }
        });
    }

    fn karte_auslagen(&mut self, ui: &mut egui::Ui) {
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, if e.jveg { "5. Fahrt und Auslagen" } else { "4. Fahrt und Auslagen" }, |ui| {
            let mut weg = None;
            let textbreite = (ui.available_width() - 800.0).max(100.0);
            for (i, a) in e.auslagen.iter_mut().enumerate() {
                if auslage_zeile(ui, i, a, textbreite, streng) {
                    weg = Some(i);
                }
                ui.add_space(step::S);
            }
            if let Some(i) = weg {
                e.auslagen.remove(i);
            }
            if button(ui, "+ Weiterer Eintrag").clicked() {
                e.auslagen.push(Auslage::neu(Fahrt::Andere));
            }
            ui.add_space(step::XS);
            hinweis(ui, "Als Preis den bezahlten Betrag eintragen. Die Fahrzeit gehört oben zu den Tätigkeiten.");
        });
    }

    fn karte_schluss(&mut self, ui: &mut egui::Ui) {
        let streng = self.streng;
        let e = &mut self.e;
        karte(ui, "6. Ist das der letzte Termin in dieser Sache?", |ui| {
            if streng && e.schluss.is_none() {
                let r = ui.label(RichText::new("Bitte auswählen").color(pal(ui).danger));
                zum_fehler(ui, &r);
            }
            ui.radio_value(
                &mut e.schluss,
                Some(false),
                "Nein, es kommen noch weitere. Die Zeit wird auf die Minute genau abgerechnet.",
            );
            ui.radio_value(
                &mut e.schluss,
                Some(true),
                "Ja. Die Zeit dieses Termins wird auf halbe Stunden aufgerundet (§ 8 Abs. 2 JVEG).",
            );
        });
    }

    fn seite_liste(&mut self, ui: &mut egui::Ui) {
        let mut oeffnen = None;
        let mut ziel = None;
        karte(ui, "Meine Rechnungen", |ui| {
            if self.liste.is_empty() {
                ui.label("Hier erscheinen alle Rechnungen, sobald die erste erstellt ist.");
                return;
            }
            let vorher = self.suche.clone();
            suchfeld(ui, &mut self.suche, "Nummer, Datum, Empfänger oder Betrag");
            if self.suche != vorher {
                // Wer sucht, weiß oft das Jahr nicht mehr.
                self.jahr = None;
            }
            jahr_auswahl(ui, &self.liste, &mut self.jahr);
            let mut treffer = treffer(&self.liste, &self.suche, |x| &x.text);
            treffer.retain(|(_, x)| self.jahr.is_none_or(|j| x.jahr() == j));
            if treffer.is_empty() {
                let ort = if self.jahr.is_some() { " in diesem Jahr" } else { "" };
                ui.label(format!("Keine Rechnung{ort} passt zu „{}“.", self.suche.trim()));
                return;
            }
            statistik_zeigen(ui, &treffer, self.jahr.is_none(), &mut self.statistik_offen);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = step::L;
                for (k, breite) in ["Nummer", "Datum", "Empfänger", "Betrag"].into_iter().zip(LISTE_BREITEN) {
                    spalte(ui, breite, fett(k, 16.0));
                }
            });
            zeilen(ui, "liste", &treffer, step::S, |ui, _, x| listenzeile(ui, x, &mut oeffnen, &mut ziel));
        });
        ui.horizontal(|ui| {
            if button(ui, "Ordner öffnen").clicked() {
                self.ordner_oeffnen();
            }
            hinweis(ui, format!("Gespeichert in {}", self.s.ordner));
        });
        if let Some(p) = oeffnen {
            self.oeffnen(&p);
        }
        if let Some(z) = ziel {
            self.wechseln(z);
        }
    }

    fn seite_empfaenger(&mut self, ui: &mut egui::Ui) {
        let mut dialog = None;
        let mut ziel = None;
        karte(ui, "Gespeicherte Empfänger", |ui| {
            if self.s.gerichte.is_empty() {
                ui.label("Es ist noch kein Empfänger gespeichert. Hier stehen später alle Gerichte, Behörden und Firmen, an die Rechnungen gehen.");
            } else {
                suchfeld(ui, &mut self.suche, "Name, Anschrift oder Leitweg-ID");
            }
            let treffer = treffer(&self.s.gerichte, &self.suche, empfaenger_text);
            if treffer.is_empty() && !self.suche.is_empty() {
                ui.label(format!("Kein Empfänger passt zu „{}“.", self.suche.trim()));
            }
            zeilen(ui, "empfaenger", &treffer, step::M, |ui, i, g| {
                ui.vertical(|ui| {
                    ui.set_width(430.0);
                    ui.spacing_mut().item_spacing.y = step::XS;
                    ui.label(fett(&g.name, 17.0));
                    ui.label(anschrift(g));
                    if !g.leitweg_id.is_empty() {
                        hinweis(ui, format!("Leitweg-ID {}", g.leitweg_id));
                    }
                });
                if button(ui, "Rechnung schreiben").clicked() {
                    ziel = Some(Danach::Neu((*g).clone()));
                }
                if button(ui, "Ändern …").clicked() {
                    dialog = Some(Dialog::Empfaenger(Some(i), (*g).clone(), vec![]));
                }
                if button(ui, "Löschen …").clicked() {
                    dialog = Some(Dialog::Loeschen(i));
                }
            });
            ui.add_space(step::S);
            if main_button(ui, "Neuer Empfänger …").clicked() {
                dialog = Some(Dialog::Empfaenger(None, Gericht::default(), vec![]));
            }
        });
        if let Some(d) = dialog {
            self.zeige(d);
        }
        if let Some(z) = ziel {
            self.wechseln(z);
        }
    }

    fn seite_daten(&mut self, ui: &mut egui::Ui) {
        anschrift_karte(ui, &mut self.s, self.streng);
        steuer_karte(ui, &mut self.s, self.streng);
        abrechnung_karte(ui, &mut self.s, self.streng);
        self.ordner_waehlen |= ordner_karte(ui, &self.s);
        darstellung_karte(ui, &mut self.s);
        ui.add_space(step::S);
        if button(ui, "Einrichtung erneut starten")
            .on_hover_text("Alle Angaben Schritt für Schritt durchgehen. Sie bleiben ausgefüllt.")
            .clicked()
        {
            self.schritt = 0;
            self.gehe_zu(Seite::Einrichtung);
        }
    }

    fn seite_einrichtung(&mut self, ui: &mut egui::Ui) {
        ui.add_space(step::S);
        if self.schritt > 0 {
            hinweis(ui, format!("Schritt {} von {}", self.schritt, SCHRITTE - 1));
            ui.add(
                egui::ProgressBar::new(self.schritt as f32 / (SCHRITTE - 1) as f32)
                    .desired_height(8.0)
                    .fill(pal(ui).accent),
            );
            ui.add_space(step::M);
        }
        match self.schritt {
            0 => self.schritt_willkommen(ui),
            1 => anschrift_karte(ui, &mut self.s, self.streng),
            2 => steuer_karte(ui, &mut self.s, self.streng),
            3 => abrechnung_karte(ui, &mut self.s, self.streng),
            4 => {
                self.ordner_waehlen |= ordner_karte(ui, &self.s);
                ui.label("Wer nichts ändert, findet die Rechnungen im angezeigten Ordner.");
            }
            #[cfg(windows)]
            5 => self.schritt_taskleiste(ui),
            _ => self.schritt_fertig(ui),
        }
        ui.add_space(step::S);
        self.knoepfe_einrichtung(ui);
    }

    fn schritt_willkommen(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(96.0, 96.0)));
            ui.vertical(|ui| {
                ui.add_space(step::L);
                ui.label(fett("Willkommen!", 30.0));
                ui.label(format!("In wenigen Schritten ist alles für die Rechnungen bereit. Zum Beginnen auf den blauen Knopf „{EINRICHTUNG_STARTEN}“ klicken."));
            });
        });
        ui.add_space(step::L);
        karte(ui, "Das wird gebraucht", |ui| {
            for t in [
                "Name und Anschrift",
                "Steuernummer und IBAN",
                "Stundensatz",
                "Der Ordner, in dem die Rechnungen liegen sollen",
            ] {
                ui.label(format!("•  {t}"));
            }
            ui.add_space(step::S);
            hinweis(ui, "Alle Angaben bleiben auf diesem Computer und lassen sich später unter „Meine Daten“ ändern.");
        });
        karte(ui, "Ist die Schrift groß genug?", |ui| {
            ui.horizontal(|ui| {
                let zoom = ui.ctx().zoom_factor();
                for (titel, neu) in [("Größer", zoom + 0.1), ("Kleiner", zoom - 0.1)] {
                    if button(ui, titel).clicked() && (0.75..2.05).contains(&neu) {
                        ui.ctx().set_zoom_factor(neu);
                    }
                }
            });
        });
    }

    /// Eine eigene Seite: Als Hinweis am Ende wurde das Anheften leicht übersehen.
    #[cfg(windows)]
    fn schritt_taskleiste(&mut self, ui: &mut egui::Ui) {
        karte(ui, "Programm an die Taskleiste anheften", |ui| {
            ui.label("Dann genügt künftig ein Klick unten am Bildschirmrand, um JustizBeleg zu öffnen.");
            ui.add_space(step::S);
            if crate::taskleiste::moeglich() {
                if main_button(ui, "An Taskleiste anheften").clicked() && crate::taskleiste::anheften().is_err() {
                    self.status =
                        "Das hat nicht geklappt. Bitte wie beschrieben mit der rechten Maustaste anheften.".into();
                }
                ui.add_space(step::S);
                ui.label("Oder von Hand:");
            }
            ui.horizontal(|ui| {
                ui.label("1.  Ganz unten am Bildschirm dieses Symbol suchen:");
                ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(32.0, 32.0)));
            });
            ui.label("2.  Mit der rechten Maustaste darauf klicken.");
            ui.label("3.  „An Taskleiste anheften“ auswählen.");
        });
    }

    fn schritt_fertig(&mut self, ui: &mut egui::Ui) {
        let fehlt: Vec<String> = maengel(&self.s, &self.e)
            .into_iter()
            .filter_map(|m| m.strip_prefix("Meine Daten: ").map(String::from))
            .collect();
        karte(ui, if fehlt.is_empty() { "Alles bereit" } else { "Fast fertig" }, |ui| {
            if fehlt.is_empty() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(icon::CHECK_CIRCLE).size(30.0).color(pal(ui).good));
                    ui.label("Die Angaben sind vollständig. Jetzt können Rechnungen geschrieben werden.");
                });
            } else {
                ui.label("Für eine gültige Rechnung wird noch gebraucht:");
                for f in &fehlt {
                    ui.label(format!("•  {f}"));
                }
                ui.add_space(step::S);
                ui.label("Mit „Zurück“ gleich ergänzen oder später unter „Meine Daten“ nachtragen.");
            }
        });
    }

    /// Direkt unter dem Inhalt: Am unteren Fensterrand werden sie leicht übersehen.
    fn knoepfe_einrichtung(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let letzter = self.schritt + 1 >= SCHRITTE;
            if self.schritt > 0 && ui.add(egui::Button::new("Zurück").min_size(vec2(128.0, GROSS))).clicked() {
                self.schritt -= 1;
                self.daten_sichern();
            }
            let text = match self.schritt {
                0 => EINRICHTUNG_STARTEN,
                _ if letzter => "Zur Rechnung",
                _ => "Weiter",
            };
            if grosser_hauptknopf(ui, text).clicked() {
                if letzter {
                    self.einrichtung_beenden();
                } else {
                    self.schritt += 1;
                    // Wer vom Ergebnis zurückgeht, sieht gleich, was noch fehlt.
                    self.streng |= self.schritt + 1 == SCHRITTE;
                    self.daten_sichern();
                }
            }
            if !letzter {
                ui.add_space(step::XL);
                if button(ui, if self.s.eingerichtet { "Einrichtung beenden" } else { "Einrichtung überspringen" })
                    .clicked()
                {
                    self.einrichtung_beenden();
                }
            }
        });
        if !self.status.is_empty() {
            ui.label(RichText::new(&self.status).color(pal(ui).good));
        }
    }

    fn einrichtung_beenden(&mut self) {
        self.streng = false;
        self.s.eingerichtet = true;
        self.daten_uebernehmen();
        self.gehe_zu(Seite::Rechnung);
    }

    fn fuss_rechnung(&mut self, ui: &mut egui::Ui) {
        let rechnung = berechne(&self.e);
        ui.horizontal(|ui| {
            let titel = if self.vorhanden.is_some() { "Änderungen speichern" } else { "Rechnung erstellen" };
            // Rechts die Schaltfläche, links der Betrag: Zuerst rechts belegen, damit nichts überlappt.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if grosser_hauptknopf(ui, titel).clicked() {
                    self.erstellen(ui.ctx());
                }
                if self.e != self.stand && ui.add(egui::Button::new("Verwerfen …").min_size(vec2(0.0, GROSS))).clicked()
                {
                    self.wechseln(Danach::Neu(Gericht::default()));
                }
                ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| match rechnung {
                    Ok(r) => {
                        ui.label(fett(format!("Rechnungsbetrag: {}", euro(r.brutto)), 24.0));
                        let steuern: Vec<String> =
                            r.steuern.iter().map(|t| format!("{} % USt {}", t.satz, euro(t.betrag))).collect();
                        let mut text = format!("Netto {} + {}", euro(r.netto), steuern.join(" + "));
                        if let Some(z) = r.zeit {
                            text += &format!(
                                "     Zeit: {} Std. eingetragen, {} Std. abgerechnet",
                                zeit_text(z.erfasst),
                                zeit_text(z.abgerechnet)
                            );
                        }
                        hinweis(ui, text);
                    }
                    Err(f) => {
                        ui.label(fett("Noch nicht vollständig", 20.0));
                        hinweis(ui, f);
                    }
                });
            });
        });
        if !self.status.is_empty() {
            ui.label(RichText::new(&self.status).color(pal(ui).good));
        }
    }

    fn fuss_daten(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if main_button(ui, "Speichern").clicked() {
                self.daten_uebernehmen();
                self.status = "Gespeichert.".into();
                self.daten_sichern();
            }
            if button(ui, "Weiter zur Rechnung").clicked() {
                self.gehe_zu(Seite::Rechnung);
            }
            ui.label(RichText::new(&self.status).color(pal(ui).good));
        });
    }

    /// Zeigt den Inhalt des Dialogs. `false` schließt ihn.
    fn dialog_inhalt(&mut self, ui: &mut egui::Ui, d: &mut Dialog, neu: bool) -> bool {
        match d {
            Dialog::Hinweis(titel, texte) => self.dialog_hinweis(ui, titel, texte, neu),
            Dialog::Fertig(nummer, dateien) => self.dialog_fertig(ui, nummer, dateien, neu),
            Dialog::Ersetzen => self.dialog_ersetzen(ui, neu),
            Dialog::Verwerfen(ziel) => self.dialog_verwerfen(ui, ziel, neu),
            Dialog::Loeschen(i) => self.dialog_loeschen(ui, *i, neu),
            Dialog::Empfaenger(platz, g, fehler) => self.dialog_empfaenger(ui, *platz, g, fehler, neu),
            Dialog::Hilfe => Self::dialog_hilfe(ui, neu),
        }
    }

    fn dialog_hinweis(&mut self, ui: &mut egui::Ui, titel: &str, texte: &[String], neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, titel);
        for t in texte.iter() {
            ui.label(if texte.len() > 1 { format!("•  {t}") } else { t.clone() });
        }
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "OK", neu) {
                offen = false;
            }
            if texte.iter().any(|t| t.starts_with("Meine Daten"))
                && self.seite != Seite::Daten
                && button(ui, "Zu „Meine Daten“").clicked()
            {
                self.gehe_zu(Seite::Daten);
                offen = false;
            }
        });
        offen
    }

    fn dialog_fertig(&mut self, ui: &mut egui::Ui, nummer: &str, dateien: &[PathBuf], neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::CHECK_CIRCLE, |p| p.good, &format!("Rechnung {nummer} ist fertig"));
        let mut oeffnen = None;
        for p in dateien.iter() {
            let xml = p.extension().is_some_and(|x| x == "xml");
            if ui
                .link(
                    RichText::new(p.file_name().unwrap_or_default().to_string_lossy())
                        .size(18.0)
                        .color(pal(ui).accent)
                        .underline(),
                )
                .clicked()
            {
                oeffnen = Some(p.clone());
            }
            ui.label(if xml {
                "Nur verschicken, wenn die Behörde eine reine XRechnung verlangt."
            } else {
                "Diese Datei verschicken. Sie ist zum Lesen da und enthält zugleich die E-Rechnung (ZUGFeRD)."
            });
            ui.add_space(step::S);
        }
        hinweis(ui, format!("Gespeichert in {}. Später zu finden unter „Meine Rechnungen“.", self.s.ordner));
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "Rechnung ansehen", neu) {
                oeffnen = dateien.first().cloned();
            }
            if button(ui, "Ordner öffnen").clicked() {
                self.ordner_oeffnen();
            }
            if button(ui, "Schließen").clicked() {
                offen = false;
            }
        });
        if let Some(p) = oeffnen {
            self.oeffnen(&p);
        }
        offen
    }

    fn dialog_ersetzen(&mut self, ui: &mut egui::Ui, neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, &format!("Rechnung {} ersetzen?", self.e.nummer.trim()));
        ui.label("Die bisherige Fassung wird überschrieben. Das ist nur in Ordnung, solange die Rechnung noch nicht verschickt ist.");
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "Ersetzen", neu) {
                offen = false;
                self.schreibe_rechnung();
            }
            if button(ui, "Abbrechen").clicked() {
                offen = false;
            }
        });
        offen
    }

    fn dialog_verwerfen(&mut self, ui: &mut egui::Ui, ziel: &Danach, neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, "Die Rechnung ist noch nicht gespeichert");
        ui.label("Sollen die Eingaben verworfen werden?");
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "Weiter an der Rechnung schreiben", neu) {
                offen = false;
                self.gehe_zu(Seite::Rechnung);
            }
            if button(ui, "Verwerfen").clicked() {
                offen = false;
                self.ausfuehren(ziel.clone());
            }
        });
        offen
    }

    fn dialog_loeschen(&mut self, ui: &mut egui::Ui, i: usize, neu: bool) -> bool {
        let mut offen = true;
        let name = self.s.gerichte.get(i).map(|g| g.name.clone()).unwrap_or_default();
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, "Empfänger löschen?");
        ui.label(format!("„{name}“ wird aus der Liste entfernt. Schon erstellte Rechnungen bleiben erhalten."));
        rust_bausteine::look::buttons(ui, |ui| {
            if danger_button(ui, "Löschen").clicked() {
                offen = false;
                self.s.gerichte.remove(i);
                self.daten_sichern();
            }
            let behalten = button(ui, "Behalten");
            if neu {
                behalten.request_focus();
            }
            if behalten.clicked() {
                offen = false;
            }
        });
        offen
    }

    fn dialog_empfaenger(
        &mut self,
        ui: &mut egui::Ui,
        platz: Option<usize>,
        g: &mut Gericht,
        fehler: &mut Vec<String>,
        neu: bool,
    ) -> bool {
        let mut offen = true;
        dialog_kopf(
            ui,
            icon::ADDRESS_BOOK,
            |p| p.accent,
            if platz.is_some() { "Empfänger ändern" } else { "Neuer Empfänger" },
        );
        egui::Grid::new("empfaenger_felder").num_columns(2).spacing([step::M, step::S]).show(ui, |ui| {
            let l = ui.label("Name");
            let pflicht = |wert: &str| fehlt(!fehler.is_empty(), wert, None);
            let f = pflicht(&g.name);
            ui.vertical(|ui| {
                let r = feld(ui, &mut g.name, "z. B. Landgericht … oder Firma", 400.0, f.clone()).labelled_by(l.id);
                if neu {
                    r.request_focus();
                }
                if let Some(f) = f {
                    ui.label(RichText::new(f).color(pal(ui).danger));
                }
            });
            ui.end_row();
            let f = (!fehler.is_empty() && g.zeilen().is_empty())
                .then(|| "Bitte eines der beiden Felder ausfüllen".to_string());
            zeile(ui, "Geschäftsstelle", &mut g.geschaeftsstelle, "z. B. 108", 190.0, f.clone());
            zeile(ui, "Straße und Hausnummer", &mut g.strasse, "", 400.0, f);
            let f = pflicht(&g.plz);
            zeile(ui, "Postleitzahl", &mut g.plz, "", 100.0, f);
            let f = pflicht(&g.ort);
            zeile(ui, "Ort", &mut g.ort, "", 400.0, f);
            let f = falsch(&g.leitweg_id, |l| {
                if leitweg_ok(l) { Ok(()) } else { Err("Noch nicht vollständig oder ein Tippfehler".into()) }
            });
            zeile(ui, "Leitweg-ID (freiwillig)", &mut g.leitweg_id, "", 400.0, f);
        });
        hinweis(ui, "Geschäftsstelle oder Straße: Eines von beiden genügt.");
        hinweis(ui, "Die Leitweg-ID haben nur Behörden und Gerichte. Sie teilen sie auf Nachfrage mit.");
        rust_bausteine::look::buttons(ui, |ui| {
            if main_button(ui, "Speichern").clicked() {
                *fehler = empfaenger_fehler(g);
                if fehler.is_empty() {
                    self.empfaenger_sichern(platz, g.clone());
                    offen = false;
                }
            }
            if button(ui, "Abbrechen").clicked() {
                offen = false;
            }
        });
        offen
    }

    fn dialog_hilfe(ui: &mut egui::Ui, neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::QUESTION, |p| p.accent, "So geht’s");
        for t in [
            "1.  Unter „Meine Daten“ einmal die eigenen Angaben eintragen.",
            "2.  Auf „Rechnung schreiben“ den Empfänger auswählen oder neu anlegen.",
            "3.  Tätigkeiten und Fahrten mit Dauer eintragen, dann Fahrtkosten und Auslagen.",
            "4.  Unten rechts auf „Rechnung erstellen“ klicken.",
            "5.  Die fertige PDF-Datei verschicken. Mehr ist nicht nötig, die E-Rechnung steckt darin.",
        ] {
            ui.label(t);
            ui.add_space(step::XS);
        }
        ui.add_space(step::S);
        ui.label("Für den nächsten Termin in derselben Sache: „Meine Rechnungen“ öffnen und „Als Vorlage“ wählen. Aufgerundet wird nur der letzte Termin.");
        ui.add_space(step::S);
        hinweis(ui, "Tasten: F1 Hilfe, Strg+N neue Rechnung, Strg+S speichern, Strg +/− Schriftgröße.");
        rust_bausteine::look::buttons(ui, |ui| offen = !haupt(ui, "Schließen", neu));
        offen
    }

    /// Speichert den Empfänger und setzt ihn in die Rechnung ein, die gerade geschrieben wird.
    fn empfaenger_sichern(&mut self, platz: Option<usize>, g: Gericht) {
        let alt = platz.map(|i| self.s.gerichte.remove(i));
        if self.seite == Seite::Rechnung || alt.is_some_and(|a| a == self.e.gericht) {
            self.e.gericht = g.clone();
        }
        self.s.gerichte.retain(|x| *x != g);
        self.s.gerichte.push(g);
        self.s.gerichte.sort_by_key(|g| g.name.to_lowercase());
        self.daten_sichern();
    }

    fn dialog(&mut self, ctx: &egui::Context) {
        let Some(mut d) = self.dialog.take() else { return };
        let neu = std::mem::take(&mut self.dialog_neu);
        let rahmen = rust_bausteine::look::dialog_frame(ctx);
        let platz = ctx.content_rect().size() - rahmen.total_margin().sum();
        let r = egui::Modal::new(dialog_id(&d)).frame(rahmen).show(ctx, |ui| {
            let breite = platz.x.min(660.0);
            ui.set_width(breite);
            // Die Modal-Fläche gibt sonst nur etwa 350 Punkte Höhe vor, also erst hier das ganze Fenster freigeben.
            ui.set_max_height(platz.y);
            // Bei großer Schrift oder in einem kleinen Fenster lägen die Schaltflächen sonst außerhalb.
            let inhalt = egui::ScrollArea::both().max_height(platz.y).max_width(breite);
            inhalt
                .show(ui, |ui| {
                    // Ein frisch geöffneter Dialog bleibt oben, auch wenn sein Fokus unten liegt (etwa bei Fehlern).
                    // Schon gezeichnet ist hier nur die Seite dahinter: Liegt der Fokus dort, gibt es nichts zu rollen.
                    let schon_da = neu || gezeichneter_fokus(ctx).is_some();
                    let offen = self.dialog_inhalt(ui, &mut d, neu);
                    zum_fokus_rollen(ui, schon_da);
                    offen
                })
                .inner
        });
        // Ein verworfener Durchgang zeigt noch nichts: Dann bleibt der Dialog "neu" für den nächsten.
        self.dialog_neu |= neu && ctx.will_discard();
        // Nur Esc schließt, ein Klick daneben nicht: Sonst gingen Eingaben aus Versehen verloren.
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if r.inner && !esc && self.dialog.is_none() {
            self.dialog = Some(d);
        }
    }

    fn tasten(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let gedrueckt = |m, k| ctx.input_mut(|i| i.consume_key(m, k));
        if gedrueckt(Modifiers::NONE, Key::F1) {
            self.zeige(Dialog::Hilfe);
        } else if gedrueckt(Modifiers::COMMAND, Key::N) {
            self.wechseln(Danach::Neu(Gericht::default()));
        } else if self.seite == Seite::Rechnung && gedrueckt(Modifiers::COMMAND, Key::S) {
            self.erstellen(ctx);
        }
    }

    /// Fragt nach, bevor eine angefangene Rechnung verloren geht.
    fn schliessen_abfangen(&mut self, ctx: &egui::Context) {
        if ctx.input(|i| i.viewport().close_requested())
            && !self.schliessen
            && !self.update.replaced()
            && self.e != self.stand
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.zeige(Dialog::Verwerfen(Danach::Schliessen));
        }
    }

    /// Die Seite im Bildlaufbereich.
    fn inhalt(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let blaettern = std::mem::take(&mut self.blaettern);
        let bild =
            egui::ScrollArea::both().id_salt((self.seite as u8, self.schritt)).auto_shrink(false).show(ui, |ui| {
                if blaettern > 0.0 {
                    ui.scroll_with_delta(vec2(0.0, -blaettern));
                }
                // Nur die Tabellen brauchen viel Platz.
                let mindestens = if matches!(self.seite, Seite::Rechnung | Seite::Liste) { 860.0 } else { 700.0 };
                // Einen Punkt Luft: Bei krummen Schriftgrößen rundet egui den Inhalt sonst breiter als das Fenster,
                // und unten erscheint eine Bildlaufleiste.
                ui.set_width((ui.available_width().floor() - 1.0).clamp(mindestens, 1560.0));
                let schon_da = gezeichneter_fokus(&ctx).is_some();
                match self.seite {
                    Seite::Einrichtung => self.seite_einrichtung(ui),
                    Seite::Rechnung => self.seite_rechnung(ui),
                    Seite::Liste => self.seite_liste(ui),
                    Seite::Empfaenger => self.seite_empfaenger(ui),
                    Seite::Daten => self.seite_daten(ui),
                }
                zum_fokus_rollen(ui, schon_da);
            });
        // Nicht jeder achtet auf den Scrollbalken: Sagen, dass es weiter unten noch etwas gibt.
        let sicht = bild.inner_rect;
        if bild.state.clamped_offset().y + sicht.height() + 30.0 < bild.content_size.y {
            let platz = egui::Rect::from_center_size(sicht.center_bottom() - vec2(0.0, 26.0), vec2(300.0, 42.0));
            let pfeil =
                egui::Button::new(fett("Weiter nach unten", 17.0).color(pal(ui).card)).fill(grau(ui)).corner_radius(21);
            if ui.put(platz, pfeil).clicked() {
                self.blaettern = sicht.height() * 0.8;
                ctx.request_repaint();
            }
        }
    }

    fn ordner_fragen(&mut self, fenster: &eframe::Frame) {
        let wahl = rfd::FileDialog::new()
            .set_parent(fenster)
            .set_title("Ordner für die Rechnungen auswählen")
            .set_directory(self.s.ordner.trim());
        if let Some(p) = wahl.pick_folder() {
            self.s.ordner = p.display().to_string();
            self.liste_auffrischen();
            self.status = if self.seite == Seite::Einrichtung {
                ""
            } else {
                "Neuer Ordner gespeichert. Schon erstellte Rechnungen bleiben im bisherigen Ordner."
            }
            .into();
            self.daten_sichern();
        }
    }
}

impl App {
    /// Für `--screenshot`: speichert ein Bild des Fensters und beendet das Programm. Die ersten Bilder sind noch nicht fertig aufgebaut.
    fn bild_speichern(&mut self, ctx: &egui::Context) {
        let Some((datei, bilder)) = &mut self.bild else { return };
        *bilder += 1;
        if *bilder == 30 {
            let datei = datei.clone();
            ctx.request_screenshot(move |bild: std::sync::Arc<egui::ColorImage>| {
                let [breite, hoehe] = bild.resolution().map(|n| n as u32);
                let art = image::ExtendedColorType::Rgba8;
                let ergebnis = image::save_buffer(&datei, bild.as_raw(), breite, hoehe, art);
                std::process::exit(ergebnis.is_err() as i32);
            });
        }
        ctx.request_repaint();
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, fenster: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.bild_speichern(&ctx);
        self.s.zoom = ctx.zoom_factor();
        // Die Schriftgröße im Programm soll die Balken nicht mitvergrößern.
        let balken = balkenbreite() / self.s.zoom;
        if ctx.global_style().spacing.scroll.bar_width != balken {
            ctx.global_style_mut(|st| st.spacing.scroll.bar_width = balken);
        }
        if self.dialog.is_none() && !self.update.is_open() && self.seite != Seite::Einrichtung {
            self.tasten(&ctx);
        }
        self.schliessen_abfangen(&ctx);

        let leiste =
            |farbe| egui::Frame::new().fill(farbe).inner_margin(egui::Margin::symmetric(step::L as i8, step::S as i8));
        if self.seite != Seite::Einrichtung {
            egui::Panel::top("menueband").frame(leiste(pal(ui).card)).show(ui, |ui| {
                egui::ScrollArea::horizontal().show(ui, |ui| self.menueband(ui));
            });
        }
        if matches!(self.seite, Seite::Rechnung | Seite::Daten) {
            egui::Panel::bottom("fuss").frame(leiste(pal(ui).card)).show(ui, |ui| match self.seite {
                Seite::Rechnung => self.fuss_rechnung(ui),
                _ => self.fuss_daten(ui),
            });
        }
        egui::CentralPanel::default().frame(leiste(pal(ui).back).inner_margin(step::L)).show(ui, |ui| {
            self.inhalt(ui);
        });
        self.dialog(&ctx);
        self.update_fenster(&ctx);
        if std::mem::take(&mut self.ordner_waehlen) {
            self.ordner_fragen(fenster);
        }
        if self.schliessen {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.bild.is_some() {
            return;
        }
        // Sonst hat die neue Version den gespeicherten Stand schon übernommen.
        if !self.update.replaced() {
            self.daten_sichern();
            // Bleibt übrig, wenn die Installation nicht geklappt hat.
            let _ = std::fs::remove_file(entwurf_datei());
        }
    }
}

fn symbolbild() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../packaging/icon.png")).unwrap_or_default()
}

fn aussehen(ctx: &egui::Context) {
    rust_bausteine::look::set_up(ctx, rust_bausteine::look::Density::Large);
    // Wer hier schreibt, sieht oft nicht mehr so gut: Ränder, Häkchen und die Bildlaufleiste sind deshalb kräftiger als sonst.
    ctx.all_styles_mut(|st| {
        // Breite, immer sichtbare Bildlaufleiste statt der schwebenden, der Griff in der Farbe der Schrift.
        st.spacing.scroll = egui::style::ScrollStyle::solid();
        st.spacing.scroll.handle_min_length = 60.0;
        st.spacing.scroll.foreground_color = true;
        let v = &mut st.visuals;
        v.widgets.inactive.bg_stroke.color = v.weak_text_color();
        // Gilt auch für das Element mit Tastaturfokus.
        v.widgets.active.bg_stroke.width = 3.0;
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.fg_stroke.width = 3.0;
        }
    });
}

/// Das Programm mit einer leeren Rechnung, ohne eigene Dateien anzufassen.
fn app_neu(ctx: &egui::Context, s: Stammdaten, liste: Vec<Eintrag>) -> App {
    let symbol = symbolbild();
    let logo = egui::ColorImage::from_rgba_unmultiplied([symbol.width as usize, symbol.height as usize], &symbol.rgba);
    let e = leere_eingabe(&s);
    App {
        bild: None,
        stand: e.clone(),
        e,
        seite: if s.eingerichtet || !s.name.is_empty() { Seite::Rechnung } else { Seite::Einrichtung },
        streng: false,
        schritt: 0,
        vorhanden: None,
        liste,
        suche: String::new(),
        jahr: None,
        statistik_offen: false,
        dialog: None,
        dialog_neu: false,
        status: String::new(),
        schliessen: false,
        ordner_waehlen: false,
        blaettern: 0.0,
        update: rust_bausteine::update::Updater::new(PROGRAMM),
        logo: ctx.load_texture("logo", logo, Default::default()),
        s,
    }
}

fn app_laden(ctx: &egui::Context, bild: Option<PathBuf>) -> App {
    let (mut s, warnung) = laden(&datei());
    s.saetze_vorbelegen();
    s.update.off = s.ohne_update_suche;
    if s.zoom > 0.0 {
        ctx.set_zoom_factor(s.zoom);
    }
    ctx.set_theme(farbschema(s.dunkel));
    let liste = liste_starten(Path::new(s.ordner.trim()));
    let mut app = app_neu(ctx, s, liste);
    app.bild = bild.map(|datei| (datei, 0));
    if let Some((e, vorhanden)) =
        std::fs::read(entwurf_datei()).ok().and_then(|t| serde_json::from_slice::<(Eingabe, _)>(&t).ok())
    {
        (app.e, app.vorhanden, app.seite) = (e.fahrzeit_umziehen(), vorhanden, Seite::Rechnung);
        app.status = format!("Version {} läuft jetzt. Die angefangene Rechnung ist wieder da.", PROGRAMM.version);
        let _ = std::fs::remove_file(entwurf_datei());
    }
    // Erst hier steht fest, dass die Grafik läuft. Bis dahin wird die vorige Version noch gebraucht.
    if app.bild.is_none() {
        app.update.start(ctx, &app.s.update);
    }
    if let Some(w) = warnung {
        app.fehler("Gespeicherte Angaben nicht lesbar", w);
    }
    app
}

/// Gibt der Titelleiste die Farben des Programms, bevor das Fenster zu sehen ist. Danach bleibt sie in Windows
/// manchmal halb dunkel.
fn titelleiste(cc: &eframe::CreationContext<'_>) {
    use winit::window::Theme;
    let farben = match cc.egui_ctx.options(|o| o.theme_preference) {
        egui::ThemePreference::Dark => Some(Theme::Dark),
        egui::ThemePreference::Light => Some(Theme::Light),
        egui::ThemePreference::System => None,
    };
    if let Some(fenster) = cc.winit_window() {
        fenster.set_theme(farben);
    }
}

pub fn starten(bild: Option<PathBuf>) -> eframe::Result {
    let mut app: Option<eframe::AppCreator> = Some(Box::new(|cc| {
        aussehen(&cc.egui_ctx);
        let app = app_laden(&cc.egui_ctx, bild);
        titelleiste(cc);
        Ok(Box::new(app))
    }));
    let mut oeffnen = |renderer| {
        let optionen = eframe::NativeOptions {
            centered: true,
            viewport: egui::ViewportBuilder::default()
                .with_inner_size([1600.0, 900.0])
                .with_min_inner_size([760.0, 520.0])
                .with_icon(symbolbild())
                .with_app_id("justizbeleg"),
            renderer,
            ..Default::default()
        };
        eframe::run_native(NAME, optionen, Box::new(|cc| app.take().ok_or("nur einmal geöffnet")?(cc)))
    };
    let ergebnis = oeffnen(eframe::Renderer::Glow);
    // Ohne Grafiktreiber kann Windows nur OpenGL 1.1, aber DirectX 12 in Software.
    #[cfg(windows)]
    let ergebnis = match ergebnis {
        Err(eframe::Error::OpenGL(_) | eframe::Error::Glutin(_) | eframe::Error::NoGlutinConfigs(..)) => {
            oeffnen(eframe::Renderer::Wgpu)
        }
        ergebnis => ergebnis,
    };
    ergebnis
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rechnung::beispiel;

    #[test]
    fn beschaedigte_angaben_bleiben_erhalten() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-laden-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir_all(&ordner).unwrap();
        let datei = ordner.join("daten.json");
        assert!(laden(&datei).1.is_none());
        settings::save(&datei, &Stammdaten { name: "Erika Muster".into(), ..Default::default() }).unwrap();
        let (s, warnung) = laden(&datei);
        assert_eq!((s.name.as_str(), warnung), ("Erika Muster", None));
        std::fs::write(&datei, "{ kaputt").unwrap();
        let (s, warnung) = laden(&datei);
        assert!(s.name.is_empty() && warnung.unwrap().contains("daten.damaged.json"));
        assert_eq!(std::fs::read_to_string(ordner.join("daten.damaged.json")).unwrap(), "{ kaputt");
        let _ = std::fs::remove_dir_all(&ordner);
    }

    /// Eine fremde explorer.exe im Download-Ordner darf nicht starten, ein Komma den Pfad nicht teilen.
    #[cfg(windows)]
    #[test]
    fn explorer_kommt_aus_windows() {
        let befehl = oeffnen_befehl(Path::new(r"C:\Meier, Klaus\Rechnungen,alt"));
        let programm = Path::new(befehl.get_program());
        assert!(programm.is_absolute() && programm.exists());
        assert!(format!("{befehl:?}").ends_with(r#""C:\Meier, Klaus\Rechnungen,alt""#));
    }

    #[test]
    fn suche_in_der_liste() {
        let (_, e) = beispiel();
        let findet = |x: &Eintrag, suche: &str| !treffer(std::slice::from_ref(x), suche, |x| &x.text).is_empty();
        let x = Eintrag::neu("Rechnung_2027-001.pdf".into(), Some(e), None);
        let betrag = x.betrag.replace('.', "");
        for ja in ["", "  ", "2027-0", "20.01", "landgericht", "MUSTERSTÄDT", &x.betrag, &betrag, "land 2027"] {
            assert!(findet(&x, ja), "{ja}");
        }
        assert!(!findet(&x, "amtsgericht") && !findet(&x, "land 2026"));
        let fremd = Eintrag::neu("Scan 12.pdf".into(), None, None);
        assert!(findet(&fremd, "scan") && !findet(&fremd, "2027"));
    }

    #[test]
    fn statistik_summiert() {
        let (_, vorlage) = beispiel();
        let liste: Vec<Eintrag> = (0..8)
            .map(|i| {
                let mut e = vorlage.clone();
                e.datum = ["05.01.2027", "20.01.2027", "01.03.2027", "31.12.2026"][i % 4].into();
                e.gericht.name = format!("Gericht {i}");
                Eintrag::neu(format!("{i}.pdf").into(), Some(e), None)
            })
            .chain([Eintrag::neu("Scan.pdf".into(), None, None)])
            .collect();
        let alle: Vec<_> = liste.iter().enumerate().collect();
        let r = berechne(&vorlage).unwrap();
        let zahl = |x: &[(String, Summe)]| x.iter().map(|(n, s)| (n.clone(), s.anzahl)).collect::<Vec<_>>();
        let st = statistik(&alle, true);
        assert_eq!(
            st.gesamt,
            Summe {
                anzahl: 8,
                netto: r.netto * Decimal::from(8),
                steuer: r.steuer * Decimal::from(8),
                minuten: r.zeit.unwrap().abgerechnet * 8
            }
        );
        assert_eq!(zahl(&st.zeiten), [("2026".into(), 2), ("2027".into(), 6)]);
        assert_eq!((st.empfaenger.len(), zahl(&st.empfaenger)[5].clone()), (6, ("3 weitere".into(), 3)));
        let nur: Vec<_> = alle.into_iter().filter(|(_, x)| x.jahr() == Some(2027)).collect();
        assert_eq!(zahl(&statistik(&nur, false).zeiten), [("Januar".into(), 4), ("März".into(), 2)]);
    }

    #[test]
    fn liste_merkt_aenderungen() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-liste-{}", std::process::id()));
        let eingaben = ordner.join("eingaben");
        std::fs::create_dir_all(&eingaben).unwrap();
        let (_, mut e) = beispiel();
        let schreibe = |name: &str, e: &Eingabe| {
            std::fs::write(eingaben.join(format!("{name}.json")), serde_json::to_vec(e).unwrap()).unwrap()
        };
        for name in ["R_1", "R_2", "Fremd"] {
            std::fs::write(ordner.join(format!("{name}.pdf")), "").unwrap();
        }
        schreibe("R_1", &e);
        schreibe("R_2", &e);
        let (liste, neu) = liste_laden(&ordner, &eingaben, vec![]);
        let zeigt = |l: &[Eintrag]| {
            l.iter()
                .map(|x| {
                    (
                        x.pdf.file_stem().unwrap().to_string_lossy().into_owned(),
                        x.eingabe.as_ref().map(|e| e.nummer.clone()),
                    )
                })
                .collect::<Vec<_>>()
        };
        let nr = |s: &str| Some(s.to_string());
        assert!(neu);
        assert_eq!(
            zeigt(&liste),
            [("R_2".into(), nr("2027-001")), ("R_1".into(), nr("2027-001")), ("Fremd".into(), None)]
        );
        // Auch über die gemerkte Datei bleibt alles gleich, und nichts wird neu gelesen.
        let liste: Vec<Eintrag> = serde_json::from_slice(&serde_json::to_vec(&liste).unwrap()).unwrap();
        let (liste, neu) = liste_laden(&ordner, &eingaben, liste);
        assert!(!neu && liste.len() == 3 && !liste[0].betrag.is_empty());
        // Geändert, gelöscht und neu dazugekommen
        e.nummer = "2027-0099".into();
        schreibe("R_2", &e);
        // Ein späteres Datum steht oben, egal wie die Datei heißt.
        e.datum = "21.01.2027".into();
        schreibe("Fremd", &e);
        std::fs::remove_file(ordner.join("R_1.pdf")).unwrap();
        let (liste, neu) = liste_laden(&ordner, &eingaben, liste);
        assert!(neu);
        assert_eq!(zeigt(&liste), [("Fremd".into(), nr("2027-0099")), ("R_2".into(), nr("2027-0099"))]);
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn kalenderblatt() {
        let tag = |s| datum(s).unwrap();
        for (monat, erster, letzter) in [
            ("22.12.2026", "30.11.2026", "10.01.2027"),
            ("29.02.2028", "31.01.2028", "12.03.2028"),
            ("01.02.2027", "01.02.2027", "14.03.2027"),
        ] {
            let tage: Vec<_> = kalendertage(tag(monat)).collect();
            assert_eq!((tage[0], tage[41], tage.len()), (tag(erster), tag(letzter), 42), "{monat}");
        }
    }

    /// Farben und Abstände kommen aus dem gemeinsamen Aussehen. Ausnahmen brauchen `// look: Grund`.
    #[test]
    fn gemeinsames_aussehen() {
        rust_bausteine::look::check::sources(concat!(env!("CARGO_MANIFEST_DIR"), "/src"));
    }

    /// Messung mit vielen Daten: `JUSTIZBELEG_DATEN=… cargo test --release messen -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn messen() {
        let t = std::time::Instant::now();
        let ctx = egui::Context::default();
        aussehen(&ctx);
        let mut app = app_laden(&ctx, None);
        println!("Laden: {:?}, {} Rechnungen, {} Empfänger", t.elapsed(), app.liste.len(), app.s.gerichte.len());
        let az = app.liste.iter().find_map(|x| x.eingabe.as_ref()).map(|e| e.aktenzeichen.clone()).unwrap_or_default();
        app.e.aktenzeichen = az;
        app.statistik_offen = true;
        let mut fenster = eframe::Frame::_new_kittest();
        let mut zeit = 0.0;
        let mut zeichne = |app: &mut App, tasten: &[egui::Key]| {
            zeit += 1.0 / 60.0;
            let taste = |&key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            };
            let eingabe = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(Default::default(), vec2(1600.0, 900.0))),
                time: Some(zeit),
                events: tasten.iter().map(taste).collect(),
                ..Default::default()
            };
            let t = std::time::Instant::now();
            let bild = ctx.run_ui(eingabe, |ui| eframe::App::ui(app, ui, &mut fenster));
            ctx.tessellate(bild.shapes, bild.pixels_per_point);
            t.elapsed()
        };
        for (name, seite, suche, blaettern) in [
            ("Rechnung", Seite::Rechnung, "", 0.0),
            ("Liste", Seite::Liste, "", 0.0),
            ("Liste Suche", Seite::Liste, "sozialgericht 19", 0.0),
            ("Liste blättern", Seite::Liste, "", 9000.0),
            ("Empfänger", Seite::Empfaenger, "", 0.0),
            ("Empfänger Suche", Seite::Empfaenger, "amts", 0.0),
            ("Empfänger blättern", Seite::Empfaenger, "", 900.0),
            ("Daten", Seite::Daten, "", 0.0),
        ] {
            app.seite = seite;
            let mut zeiten: Vec<_> = (0..12)
                .map(|_| {
                    app.suche = suche.into();
                    app.blaettern = blaettern;
                    zeichne(&mut app, &[])
                })
                .collect();
            let erstes = zeiten.remove(0);
            zeiten.sort();
            println!(
                "{name:18} erstes Bild {erstes:>10.2?}  Mittel {:>10.2?}  längstes {:>10.2?}",
                zeiten[5], zeiten[10]
            );
        }
        let t = std::time::Instant::now();
        app.liste_auffrischen();
        println!("Auffrischen: {:?}", t.elapsed());
        // Auch Zeilen weit unten müssen sich nur mit der Tastatur erreichen lassen.
        app.seite = Seite::Liste;
        app.suche.clear();
        let mut ziele = std::collections::HashSet::new();
        for _ in 0..400 {
            zeichne(&mut app, &[egui::Key::Tab]);
            (0..30).for_each(|_| _ = zeichne(&mut app, &[]));
            ziele.extend(ctx.memory(|m| m.focused()));
        }
        println!("Mit der Tabulatortaste erreicht: {}", ziele.len());
        assert!(ziele.len() > 300);
    }

    #[test]
    fn dialog_passt_ins_fenster() {
        // Kleinstes Fenster bei größter Schrift, dann eines, in dem nichts rollen muss, dann die Hilfe bei 200 % ohne Rollen
        let empfaenger = || Dialog::Empfaenger(None, Gericht::default(), vec!["Der Name fehlt noch.".into()]);
        for (groesse, mindestens, ohne_rollen, dialog) in [
            (vec2(380.0, 260.0), 200.0, false, empfaenger()),
            (vec2(1600.0, 900.0), 600.0, true, empfaenger()),
            (vec2(800.0, 450.0), 400.0, true, Dialog::Hilfe),
        ] {
            let ctx = egui::Context::default();
            aussehen(&ctx);
            let mut app = app_neu(&ctx, Stammdaten::default(), vec![]);
            let schirm = egui::Rect::from_min_size(Default::default(), groesse);
            let id = dialog_id(&dialog);
            app.zeige(dialog);
            let mut fenster = eframe::Frame::_new_kittest();
            for _ in 0..3 {
                let eingabe = egui::RawInput { screen_rect: Some(schirm), ..Default::default() };
                ctx.run_ui(eingabe, |ui| eframe::App::ui(&mut app, ui, &mut fenster)).textures_delta.clear();
            }
            let rect = ctx.memory(|m| m.area_rect(id)).unwrap();
            // Ein gerollter Dialog füllt das ganze Fenster, ohne Rollen bleibt ein Rand.
            let rand = if ohne_rollen { schirm.shrink(1.0) } else { schirm };
            assert!(rand.contains_rect(rect) && rect.height() > mindestens, "{rect:?}");
        }
    }

    #[test]
    fn folgedialog_hat_den_fokus() {
        use egui::{Event, Key, Modifiers, RawInput};
        let ctx = egui::Context::default();
        // Kein Ordner, also folgt auf „Ersetzen“ eine Fehlermeldung
        let s =
            Stammdaten { ordner: concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml/x").into(), ..Default::default() };
        let mut app = app_neu(&ctx, s, vec![]);
        app.zeige(Dialog::Ersetzen);
        let mut fenster = eframe::Frame::_new_kittest();
        let mut schritt = |events| {
            let ein = RawInput { events, ..Default::default() };
            ctx.run_ui(ein, |ui| eframe::App::ui(&mut app, ui, &mut fenster)).textures_delta.clear();
            ctx.memory(|m| m.focused())
        };
        schritt(vec![]);
        let ersetzen = schritt(vec![]);
        let (key, modifiers) = (Key::Enter, Modifiers::NONE);
        schritt(vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }]);
        schritt(vec![]);
        let ok = schritt(vec![]);
        assert!(matches!(app.dialog, Some(Dialog::Hinweis(..))));
        assert!(ok.is_some() && ok != ersetzen, "{ersetzen:?} -> {ok:?}");
    }

    #[test]
    fn dialog_rollt_mit_tab_mit() {
        use egui::{Event, Key, Modifiers, RawInput};
        let schirm = egui::Rect::from_min_size(Default::default(), vec2(380.0, 260.0));
        let ctx = egui::Context::default();
        aussehen(&ctx);
        let mut app = app_neu(&ctx, Stammdaten::default(), vec![]);
        let dialog = || Dialog::Empfaenger(None, Gericht::default(), vec![]);
        app.zeige(dialog());
        let mut fenster = eframe::Frame::_new_kittest();
        // Die Rollanimation braucht verstrichene Zeit, also jeder Schritt 1/30 Sekunde weiter
        let mut zeit = 0.0;
        let mut schritt = |ereignisse: Vec<Event>| {
            zeit += 1.0 / 30.0;
            let ein =
                RawInput { screen_rect: Some(schirm), events: ereignisse, time: Some(zeit), ..Default::default() };
            ctx.run_ui(ein, |ui| eframe::App::ui(&mut app, ui, &mut fenster)).textures_delta.clear();
        };
        for _ in 0..3 {
            schritt(vec![]);
        }
        // Nach dem Öffnen ist das erste Feld mit dem Fokus oben, der Dialog ist nicht nach unten gerollt
        let anfang = ctx.memory(|m| m.focused()).unwrap();
        let erstes = ctx.read_response(anfang).unwrap();
        assert!(erstes.rect.min.y < schirm.min.y + 120.0, "Dialog beim Öffnen gerollt: {:?}", erstes.rect);
        let taste =
            Event::Key { key: Key::Tab, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let mut gesehen = std::collections::HashSet::new();
        for _ in 0..30 {
            schritt(vec![taste.clone()]);
            for _ in 0..20 {
                schritt(vec![]);
            }
            let id = ctx.memory(|m| m.focused()).unwrap();
            let knopf = ctx.read_response(id).unwrap();
            assert!(
                (knopf.interact_rect.height() - knopf.rect.height()).abs() < 1.0,
                "Fokus außerhalb des sichtbaren Teils: {:?} von {:?}",
                knopf.interact_rect,
                knopf.rect
            );
            if !gesehen.insert(id) {
                break;
            }
        }
        assert!(gesehen.len() >= 8, "Nur {} Felder mit Tab erreicht", gesehen.len());
    }

    #[test]
    fn name_im_einleitungstext_tippen() {
        use egui::{Event, Key, Modifiers, RawInput};
        let ctx = egui::Context::default();
        let nach = " in Rechnung:";
        let mut e = Eingabe { jveg: true, einleitung: format!("Über …{nach}"), ..Default::default() };
        let mut tippen = |events: Vec<Event>| {
            for event in events {
                ctx.run_ui(RawInput { events: vec![event], ..Default::default() }, |ui| einleitung_feld(ui, &mut e))
                    .textures_delta
                    .clear();
            }
            (e.person.clone(), e.einleitung_sichtbar())
        };
        let taste =
            |key| Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE };
        let text = |t: &str| t.chars().map(|c| Event::Text(c.into())).collect::<Vec<_>>();
        tippen(vec![Event::PointerGone]);
        ctx.memory_mut(|m| m.request_focus(egui::Id::unique("einleitung")));
        tippen(vec![Event::PointerGone, taste(Key::End)]);
        // Hinter „…“ klicken und tippen
        tippen(vec![taste(Key::ArrowLeft); nach.chars().count()]);
        assert_eq!(tippen(text("Herrn Meier")), ("Herrn Meier".into(), format!("Über Herrn Meier{nach}")));
        // Alles löschen und neu tippen
        assert_eq!(tippen(vec![taste(Key::Backspace); 11]), (String::new(), format!("Über …{nach}")));
        assert_eq!(tippen(text("Frau A")), ("Frau A".into(), format!("Über Frau A{nach}")));
        // Vor „…“ tippen
        tippen(vec![taste(Key::Backspace); 6]);
        tippen(vec![taste(Key::ArrowLeft)]);
        assert_eq!(tippen(text("Max")), ("Max".into(), format!("Über Max{nach}")));
    }
}
