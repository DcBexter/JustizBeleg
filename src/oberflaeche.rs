use crate::ablage::{self, Eintrag, FREMD, MONATE, Spalte, Summe, freie_nummer, statistik};
use crate::rechnung::{
    ARTEN, Auslage, Eingabe, Fahrt, Gericht, Stammdaten, Termin, berechne, datum, datum_text, euro, heute, iban_ok,
    leitweg_ok, maengel, maengel_daten, mail_ok, minuten, schreibgebuehr, telefon_ok, ust_id_ok, zahl, zeit_text,
};
use crate::update::PROGRAMM;
use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense, Stroke, vec2};
use jiff::{ToSpan, ZonedDateTime, civil::Date};
use rust_bausteine::look::{
    BandButton, Pal, band_group, bold, button, danger_button, icon, icon_button, main_button, menu_bar, menu_rows, pal,
    step,
};
use rust_decimal::prelude::ToPrimitive;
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

/// Was nach der Rückfrage zu einer angefangenen Rechnung passieren soll.
#[derive(Clone)]
enum Danach {
    Neu(Gericht),
    Bearbeiten(Box<Eingabe>, PathBuf),
    Vorlage(Box<Eingabe>),
    Schliessen,
}

enum Dialog {
    /// Titel, Texte, mit Knopf „Zu Meine Daten“
    Hinweis(String, Vec<String>, bool),
    /// Nummer und Dateien der gerade erstellten Rechnung, das PDF zuerst.
    Fertig(String, Vec<PathBuf>),
    Ersetzen,
    Verwerfen(Danach),
    /// Platz in der Liste (`None` = neu), Eingaben, Fehler
    Empfaenger(Option<usize>, Gericht, Vec<String>),
    /// Rückfrage zu den Eingaben im Empfänger-Dialog. `true`: Danach soll sich das Programm schließen.
    EmpfaengerVerwerfen(Option<usize>, Gericht, bool),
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
    /// Dasselbe nur unter „Meine Daten“, nach dem Speichern dort
    daten_streng: bool,
    /// Schritt der Einrichtung
    schritt: usize,
    /// PDF der Rechnung im Formular, falls es sie schon gibt. Speichern ersetzt sie dann.
    vorhanden: Option<PathBuf>,
    /// Dieses Fenster hat vor einem Update einen Entwurf abgelegt.
    entwurf: bool,
    /// Entfernte Zeilen mit ihrem Platz, die letzte lässt sich zurückholen.
    termine_weg: Vec<(usize, Termin)>,
    auslagen_weg: Vec<(usize, Auslage)>,
    liste: Vec<Eintrag>,
    /// Die Liste ist nur leer, weil sich der Rechnungsordner nicht öffnen lässt.
    ordner_unerreichbar: bool,
    /// Suchtext der gerade offenen Seite
    suche: String,
    /// Gewähltes Jahr in der Liste. `None` = alle, `Some(None)` = Rechnungen ohne lesbares Datum.
    jahr: Option<Option<i32>>,
    /// Reihenfolge der Liste, und ob sie umgedreht ist
    sortierung: (Spalte, bool),
    /// Monate und Empfänger über der Liste zeigen
    statistik_offen: bool,
    dialog: Option<Dialog>,
    /// Der Dialog wird zum ersten Mal gezeigt: Die wichtigste Schaltfläche bekommt den Fokus.
    dialog_neu: bool,
    status: String,
    schliessen: bool,
    /// Höhe der Fußzeile im vorigen Bild
    fuss_hoehe: f32,
    /// Um so viel soll die Seite im nächsten Bild nach unten rollen.
    blaettern: f32,
    /// Die Ordnerauswahl braucht das Fenster und öffnet sich deshalb erst am Ende des Bildaufbaus.
    ordner_waehlen: bool,
    update: rust_bausteine::update::Updater,
    logo: egui::TextureHandle,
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
        // Zwei Spalten nebeneinander stehen bei egui im Blocksatz, der zieht umbrochene Texte auseinander.
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.heading(titel);
            inhalt(ui);
        });
    });
    ui.add_space(step::S);
}

/// Die eine Schaltfläche, um die es auf der ganzen Seite geht.
fn grosser_hauptknopf(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let text = fett(text, 21.0).color(pal(ui).on_accent);
    ui.add(egui::Button::new(text).fill(pal(ui).accent).min_size(vec2(240.0, GROSS)))
}

const GROSS: f32 = 56.0;

/// Kleines Fenster oder große Schrift: Menüband und Fußzeile fassen sich kurz, damit Platz für die Seite bleibt.
fn eng(ctx: &egui::Context) -> bool {
    let platz = ctx.content_rect().size();
    platz.x < 640.0 || platz.y < 400.0
}

/// Einer von mehreren Werten zum Umschalten. Der Haken zeigt den gewählten auch ohne Farbe.
fn wahlknopf(ui: &mut egui::Ui, gewaehlt: bool, text: &str, breite: f32) -> bool {
    let haken = if gewaehlt { format!("{} {text}", icon::CHECK) } else { text.into() };
    let knopf = egui::Button::selectable(gewaehlt, haken).frame_when_inactive(true).min_size(vec2(breite, 38.0));
    let r = ui.add(knopf);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, text));
    r.clicked()
}

/// Gleiche Schaltflächen und Felder in mehreren Zeilen unterscheidet ein Screenreader nur am Namen.
fn benennen(r: egui::Response, name: impl FnOnce() -> String) -> egui::Response {
    r.ctx.accesskit_node_builder(r.id, |n| n.set_label(name()));
    r
}

/// Textfeld, rot umrandet, sobald etwas Falsches darin steht. Den Grund zeigt `fehlertext`, Screenreader lesen ihn am Feld.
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
        if let Some(f) = fehler {
            zum_fehler(ui, &r);
            ui.ctx().accesskit_node_builder(r.id, |n| {
                n.set_invalid(egui::accesskit::Invalid::True);
                n.set_description(f);
            });
        }
        r
    })
    .inner
}

/// Rot allein reicht nicht, wenn jemand Farben schlecht unterscheidet.
fn fehlertext(ui: &mut egui::Ui, fehler: Option<String>) {
    if let Some(f) = fehler {
        ui.add(egui::Label::new(RichText::new(f).color(pal(ui).danger)).wrap());
    }
}

fn zeile(ui: &mut egui::Ui, name: &str, wert: &mut String, hinweis: &str, breite: f32, fehler: Option<String>) {
    let l = ui.label(name);
    ui.vertical(|ui| {
        feld(ui, wert, hinweis, breite, fehler.clone()).labelled_by(l.id);
        fehlertext(ui, fehler);
    });
    ui.end_row();
}

/// Fehlertext, sofern überhaupt etwas eingetragen ist. Leere Felder meldet erst „Rechnung erstellen“.
fn falsch<T>(wert: &str, pruefe: impl FnOnce(&str) -> Result<T, String>) -> Option<String> {
    if wert.trim().is_empty() { None } else { pruefe(wert).err() }
}

/// Wie `falsch`, für Prüfungen ohne eigenen Text.
fn ungueltig(wert: &str, ok: fn(&str) -> bool, text: &str) -> Option<String> {
    falsch(wert, |w| if ok(w) { Ok(()) } else { Err(text.into()) })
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

/// Wo eine Auswahl aufklappt, ohne das Feld zu verdecken, und wie hoch sie dort werden darf. Passt `bedarf` nirgends
/// hin, muss sie rollen.
fn neben(feld: egui::Rect, schirm: egui::Rect, bedarf: egui::Vec2) -> (egui::RectAlign, f32) {
    use egui::RectAlign;
    let (oben, unten) = (feld.top() - schirm.top(), schirm.bottom() - feld.bottom());
    let seitlich = schirm.height() >= bedarf.y;
    if unten >= bedarf.y {
        (RectAlign::BOTTOM_START, unten)
    } else if oben >= bedarf.y {
        (RectAlign::TOP_START, oben)
    } else if seitlich && feld.left() - schirm.left() >= bedarf.x {
        (RectAlign::LEFT, schirm.height())
    } else if seitlich && schirm.right() - feld.right() >= bedarf.x {
        (RectAlign::RIGHT, schirm.height())
    } else if unten >= oben {
        (RectAlign::BOTTOM_START, unten)
    } else {
        (RectAlign::TOP_START, oben)
    }
}

/// Rand einer aufgeklappten Auswahl und Abstand zum Feld
fn klapprand(ui: &egui::Ui) -> f32 {
    egui::Frame::popup(ui.style()).total_margin().sum().y + step::S
}

/// So groß ist der Kalender mit Rand und Abstand.
const KALENDER: egui::Vec2 = vec2(390.0, 404.0);

/// Datum zum Eintippen, beim Anklicken geht zusätzlich ein Kalender auf.
fn datum_feld(ui: &mut egui::Ui, wert: &mut String, name: &str, streng: bool) {
    let fehler = fehlt(streng, wert, falsch(wert, datum));
    ui.vertical(|ui| {
        datum_eingabe(ui, wert, name, fehler.clone());
        fehlertext(ui, fehler);
    });
}

fn datum_eingabe(ui: &mut egui::Ui, wert: &mut String, name: &str, fehler: Option<String>) {
    use egui::{Popup, PopupCloseBehavior, SetOpenCommand};
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::XS;
        let r = benennen(feld(ui, wert, "TT.MM.JJJJ", 118.0, fehler), || name.into());
        if r.lost_focus()
            && let Ok(d) = datum(wert)
        {
            *wert = datum_text(d);
        }
        let k = icon_button(ui, icon::CALENDAR_BLANK, "Kalender");
        let k = benennen(k, || format!("Kalender, {name}"));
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
            ui.data_mut(|d| d.remove::<Date>(monat_id));
        }
        let mut anker = r;
        anker.rect |= k.rect;
        let (seite, hoehe) = neben(anker.rect, ui.ctx().content_rect(), KALENDER);
        let hoehe = hoehe - klapprand(ui);
        Popup::from_response(&anker)
            .id(id)
            .open_memory(befehl)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .align(seite)
            .align_alternatives(&[])
            .gap(step::XS)
            .show(|ui| {
                egui::ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                    let schon_da = gezeichneter_fokus(ui.ctx()).is_some();
                    let gewaehlt = datum(wert).ok();
                    let heute = ZonedDateTime::now().date();
                    let mut monat = ui.data(|d| d.get_temp(monat_id)).unwrap_or(gewaehlt.unwrap_or(heute));
                    if let Some(d) = kalender(ui, &mut monat, gewaehlt, heute) {
                        *wert = datum_text(d);
                        ui.close();
                    }
                    ui.data_mut(|d| d.insert_temp(monat_id, monat));
                    zum_fokus_rollen(ui, schon_da);
                });
            });
    });
}

/// Sechs Wochen ab dem Montag vor dem Monatsersten.
fn kalendertage(monat: Date) -> impl Iterator<Item = Date> {
    let erster = monat.first_of_month();
    let montag = erster - erster.weekday().to_monday_zero_offset().days();
    montag.series(1.day()).take(42)
}

/// Monatsblatt, liefert den angeklickten Tag.
fn kalender(ui: &mut egui::Ui, monat: &mut Date, gewaehlt: Option<Date>, heute: Date) -> Option<Date> {
    // Bei großer Schrift im kleinen Fenster schmaler, sonst fehlt der Sonntag.
    let breite = (ui.ctx().content_rect().width() / 7.0 - 2.0 * step::XS).min(50.0);
    let groesse = vec2(breite, 36.0);
    let mut wahl = None;
    ui.set_width(7.0 * breite + 6.0 * step::XS);
    ui.horizontal(|ui| {
        if icon_button(ui, icon::CARET_LEFT, "Voriger Monat").clicked() {
            *monat -= 1.month();
        }
        let hoehe = ui.spacing().interact_size.y;
        let platz = vec2(ui.available_width() - hoehe - step::S, hoehe);
        ui.add_sized(
            platz,
            egui::Label::new(fett(format!("{} {}", MONATE[monat.month() as usize - 1], monat.year()), 18.0)),
        );
        if icon_button(ui, icon::CARET_RIGHT, "Nächster Monat").clicked() {
            *monat += 1.month();
        }
    });
    egui::Grid::new("tage").spacing([step::XS; 2]).min_col_width(breite).show(ui, |ui| {
        ui.spacing_mut().button_padding.x = 0.0;
        for t in ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"] {
            ui.add_sized([breite, 24.0], egui::Label::new(RichText::new(t).color(grau(ui))));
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
            let r = ui.add_sized(groesse, knopf);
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
fn zeit_feld(ui: &mut egui::Ui, wert: &mut String, zeile: usize, streng: bool) {
    let (h, m) = wert.split_once(':').unwrap_or((wert, ""));
    let (mut h, mut m) = (h.to_string(), m.to_string());
    let fehler = match minuten(wert) {
        Ok(0) if streng => Some(FEHLT.into()),
        ergebnis => ergebnis.err(),
    };
    let felder = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::S;
        let rh = feld(ui, &mut h, "0", 56.0, fehler.clone());
        let rh = benennen(rh, || format!("Dauer, Stunden, Tätigkeit {zeile}"));
        ui.label("Std.");
        let rm = feld(ui, &mut m, "00", 56.0, fehler.clone());
        let rm = benennen(rm, || format!("Dauer, Minuten, Tätigkeit {zeile}"));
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
    ui.set_max_width(felder.response.rect.width());
    fehlertext(ui, fehler);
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
        // Eine aufgeklappte Auswahl rollt selbst, die Seite dahinter bleibt stehen.
        && f.layer_id == ui.layer_id()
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

/// So hoch wird die Auswahlliste höchstens.
const LISTE_HOCH: f32 = 340.0;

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
    let schirm = ui.ctx().content_rect();
    // Das Feld kann breiter sein als das Fenster, dann rollt die Seite auch seitwärts.
    let breite = breite.min(schirm.width());
    let (seite, hoehe) = neben(r.rect, schirm, vec2(breite, 160.0));
    let hoehe = hoehe.min(LISTE_HOCH) - klapprand(ui);
    let offen = Popup::from_response(&r)
        .id(r.id.with("liste"))
        .open_memory(befehl)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .align(seite)
        .align_alternatives(&[])
        .gap(step::XS)
        .show(|ui| {
            ui.set_width(breite - egui::Frame::popup(ui.style()).total_margin().sum().x);
            let treffer = treffer(alle, suche, empfaenger_text);
            if treffer.is_empty() {
                ui.label("Kein gespeicherter Empfänger passt dazu.");
            }
            egui::ScrollArea::vertical().max_height(hoehe).show(ui, |ui| {
                let schon_da = gezeichneter_fokus(ui.ctx()).is_some();
                ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
                    for (_, g) in treffer {
                        if ui.selectable_label(g == wahl, format!("{} ({})", g.name, g.ort)).clicked() {
                            *wahl = g.clone();
                            suche.clear();
                            ui.close();
                        }
                    }
                });
                zum_fokus_rollen(ui, schon_da);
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
            let f = ungueltig(&s.telefon, telefon_ok, "Diese Telefonnummer ist zu kurz");
            let f = fehlt(streng, &s.telefon, f);
            zeile(ui, "Telefon", &mut s.telefon, "", 420.0, f);
            let f = ungueltig(&s.email, mail_ok, "Diese E-Mail-Adresse ist nicht vollständig");
            let f = fehlt(streng, &s.email, f);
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
            let f = f.or(ungueltig(
                &s.ust_id,
                ust_id_ok,
                "Die USt-IdNr. beginnt mit dem Land, für Deutschland DE und neun Ziffern.",
            ));
            zeile(ui, "USt-IdNr.", &mut s.ust_id, "DE…", 260.0, f);
            let text = "Die IBAN ist noch nicht vollständig oder enthält einen Tippfehler.";
            let f = fehlt(streng, &s.iban, ungueltig(&s.iban, iban_ok, text));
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

const LISTE_SPALTEN: [(Spalte, &str); 4] = [
    (Spalte::Nummer, "Nummer"),
    (Spalte::Datum, "Datum"),
    (Spalte::Empfaenger, "Empfänger"),
    (Spalte::Betrag, "Betrag"),
];

/// Ein Klick auf einen Spaltenkopf sortiert danach, ein zweiter dreht die Reihenfolge um.
fn listenkopf(ui: &mut egui::Ui, sortierung: &mut (Spalte, bool)) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::L;
        for ((nach, name), breite) in LISTE_SPALTEN.into_iter().zip(LISTE_BREITEN) {
            let (aktiv, umgekehrt) = (sortierung.0 == nach, sortierung.1);
            // Daten und Beträge beginnen beim größten Wert, Namen bei A.
            let abwaerts = matches!(nach, Spalte::Datum | Spalte::Betrag) != umgekehrt;
            let pfeil = if abwaerts { icon::CARET_DOWN } else { icon::CARET_UP };
            let text = if aktiv { format!("{name} {pfeil}") } else { name.to_owned() };
            let hoehe = ui.spacing().interact_size.y;
            let r = ui.allocate_ui_with_layout(
                vec2(breite, hoehe),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(breite);
                    // Der Text steht über der Spalte, nicht eingerückt wie in einem Knopf.
                    ui.add(egui::Label::new(fett(text, 16.0)).selectable(false).sense(egui::Sense::click()))
                },
            );
            let r = r.inner.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text("Danach sortieren");
            r.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::ColumnHeader, true, name));
            if aktiv {
                use egui::accesskit::SortDirection::{Ascending, Descending};
                let richtung = if abwaerts { Descending } else { Ascending };
                ui.ctx().accesskit_node_builder(r.id, |n| n.set_sort_direction(richtung));
            }
            if r.has_focus() {
                let rand = egui::Stroke::new(2.0, pal(ui).accent);
                ui.painter().rect_stroke(r.rect.expand(2.0), 4.0, rand, egui::StrokeKind::Outside);
            }
            if r.clicked() {
                *sortierung = (nach, aktiv && !umgekehrt);
            }
        }
    });
}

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
    let knopf = |ui: &mut egui::Ui, text: &str| {
        let r = button(ui, text);
        benennen(r, || match &x.eingabe {
            Some(e) => format!("{text}, {}", e.nummer),
            None => format!("{text}, {}", x.pdf.file_stem().unwrap_or_default().to_string_lossy()),
        })
    };
    if knopf(ui, "Ansehen").clicked() {
        *oeffnen = Some(x.pdf.clone());
    }
    if let Some(e) = &x.eingabe {
        if knopf(ui, "Ändern").on_hover_text("Fehler in einer noch nicht verschickten Rechnung korrigieren").clicked()
        {
            *ziel = Some(Danach::Bearbeiten(Box::new(e.clone()), x.pdf.clone()));
        }
        if knopf(ui, "Als Vorlage").on_hover_text("Neue Rechnung mit denselben Angaben beginnen").clicked() {
            *ziel = Some(Danach::Vorlage(Box::new(e.clone())));
        }
    }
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
            if wahlknopf(ui, *jahr == j, &name, 64.0) {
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

fn taetigkeit_feld(ui: &mut egui::Ui, t: &mut Termin, breite: f32, zeile: usize, streng: bool, jveg: bool) {
    let f = (streng && jveg && t.tag_fehlt()).then(|| "Bitte „…“ durch das Datum ersetzen".into());
    let f = fehlt(streng, &t.text, f);
    let r = feld(ui, &mut t.text, "z. B. Ortsbesichtigung", breite, f.clone());
    benennen(r, || format!("Was wurde gemacht?, Tätigkeit {zeile}"));
    fehlertext(ui, f);
}

/// Alle Tätigkeiten. Liefert den Platz der Zeile, die entfernt werden soll.
fn taetigkeiten_tabelle(ui: &mut egui::Ui, e: &mut Eingabe, streng: bool) -> Option<usize> {
    let textbreite = (ui.available_width() - if e.jveg { 380.0 } else { 566.0 }).max(200.0);
    let entfernbar = e.termine.len() > 1 || !e.jveg;
    let mut weg = None;
    egui::Grid::new("termine").num_columns(4).spacing([step::L, step::S]).show(ui, |ui| {
        if !e.jveg {
            ui.label(fett("Datum", 16.0));
        }
        for k in ["Was wurde gemacht?", "Dauer"] {
            ui.label(fett(k, 16.0));
        }
        ui.end_row();
        for (i, t) in e.termine.iter_mut().enumerate() {
            let zeile = i + 1;
            // Steht unter einem Feld ein Fehler, bleiben die anderen in der Zeile oben.
            if !e.jveg {
                ui.vertical(|ui| {
                    ui.set_max_width(160.0);
                    datum_feld(ui, &mut t.datum, &format!("Datum, Tätigkeit {zeile}"), streng);
                });
            }
            ui.vertical(|ui| taetigkeit_feld(ui, t, textbreite, zeile, streng, e.jveg));
            ui.vertical(|ui| zeit_feld(ui, &mut t.arbeit, zeile, streng));
            if entfernbar {
                let r = ui.vertical(|ui| button(ui, "Entfernen")).inner;
                if benennen(r, || format!("Entfernen, Tätigkeit {zeile}")).clicked() {
                    weg = Some(i);
                }
            }
            ui.end_row();
        }
    });
    weg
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
            if wahlknopf(ui, stundensatz.trim() == satz, &format!("{name}: {satz} €"), breite) {
                *stundensatz = satz.into();
            }
        }
    });
}

fn schreibgebuehr_feld(ui: &mut egui::Ui, zeichen: &mut String) {
    let f = falsch(zeichen, schreibgebuehr);
    mit_titel(ui, "Schreibgebühr (freiwillig)", |ui, l| {
        ui.spacing_mut().item_spacing.x = step::S;
        feld(ui, zeichen, "z. B. 24300", 120.0, f.clone()).labelled_by(l);
        ui.label("Zeichen");
        if let Ok(p) = schreibgebuehr(zeichen) {
            ui.label(format!("= {}", euro(p.netto)));
        }
    });
    fehlertext(ui, f);
}

/// Was unter „Meine Daten“ noch fehlt oder falsch ist, auch bei den Stundensätzen.
fn daten_fehler(s: &Stammdaten) -> Vec<String> {
    let anderer = ("Stundensatz", &s.stundensatz);
    let saetze: &[_] = if s.ohne_jveg {
        &[anderer]
    } else {
        &[("Stundensatz M2", &s.satz_m2), ("Stundensatz M3", &s.satz_m3), anderer]
    };
    let mut m = maengel_daten(s);
    m.extend(saetze.iter().filter_map(|(name, satz)| Some(format!("{name}: {}", falsch(satz, zahl)?))));
    m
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
    // Unter der ganzen Zeile, neben den schmalen Feldern ist kein Platz.
    let mut fehler = vec![];
    let zeile = i + 1;
    let weg = ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = step::L;
        mit_titel(ui, "Art", |ui, _| {
            let r =
                egui::ComboBox::from_id_salt(("fahrt", i)).selected_text(a.art.name()).width(180.0).show_ui(ui, |ui| {
                    for art in Fahrt::ALLE {
                        ui.selectable_value(&mut a.art, art, art.name());
                    }
                });
            benennen(r.response, || format!("Art, Auslage {zeile}"));
        });
        match a.art {
            Fahrt::Oeffentlich | Fahrt::Andere => {
                let (titel, beispiel, f) = if a.art == Fahrt::Andere {
                    ("Bezeichnung", "z. B. Parkgebühr", fehlt(streng, &a.text, None))
                } else {
                    ("Bezeichnung (freiwillig)", "z. B. Bahnfahrt hin und zurück", None)
                };
                fehler.push((titel, f.clone()));
                mit_titel(ui, titel, |ui, _| {
                    let r = feld(ui, &mut a.text, beispiel, textbreite, f);
                    benennen(r, || format!("{titel}, Auslage {zeile}"));
                });
                fehler.push(betrag_feld(ui, zeile, "Preis", &mut a.preis, "€", streng));
            }
            Fahrt::Pkw => {
                fehler.push(betrag_feld(ui, zeile, "Kilometer", &mut a.km, "km", streng));
                fehler.push(betrag_feld(ui, zeile, "Preis je Kilometer", &mut a.preis_km, "€", streng));
            }
            Fahrt::Fahrrad => fehler.push(betrag_feld(ui, zeile, "Preis (freiwillig)", &mut a.preis_rad, "€", false)),
        }
        mit_titel(ui, "Umsatzsteuer", |ui, _| {
            let (enthalten, ust) = a.steuer();
            if a.art != Fahrt::Andere {
                ui.label(if enthalten == 0 { format!("{ust} % berechnen") } else { steuer_text(enthalten, ust) });
                return;
            }
            let r = egui::ComboBox::from_id_salt(("steuer", i))
                .selected_text(steuer_text(enthalten, ust))
                .width(262.0)
                .show_ui(ui, |ui| {
                    for (enthalten, ust) in [(0, 19), (7, 19), (19, 19), (0, 7), (7, 7)] {
                        if ui.selectable_label(a.steuer() == (enthalten, ust), steuer_text(enthalten, ust)).clicked() {
                            (a.enthalten, a.ust) = (enthalten, ust);
                        }
                    }
                });
            benennen(r.response, || format!("Umsatzsteuer, Auslage {zeile}"));
        });
        let r = mit_titel(ui, "", |ui, _| button(ui, "Entfernen"));
        benennen(r, || format!("Entfernen, Auslage {zeile}")).clicked()
    });
    for (titel, f) in fehler {
        fehlertext(ui, f.map(|f| format!("{titel}: {f}")));
    }
    weg.inner
}

fn zurueckholen<T>(zeilen: &mut Vec<T>, weg: &mut Vec<(usize, T)>) {
    if let Some((i, zeile)) = weg.pop() {
        zeilen.insert(i.min(zeilen.len()), zeile);
    }
}

/// `true`, wenn die zuletzt entfernte Zeile zurückkommen soll.
fn rueckgaengig(ui: &mut egui::Ui, name: &str) -> bool {
    let geklickt = button(ui, "Rückgängig").clicked();
    let text = if name.is_empty() { "Zeile entfernt".into() } else { format!("„{name}“ entfernt") };
    ui.add(egui::Label::new(RichText::new(text).color(grau(ui))).truncate());
    geklickt
}

/// Liefert den Titel und was an der Eingabe falsch ist.
fn betrag_feld<'a>(
    ui: &mut egui::Ui,
    zeile: usize,
    titel: &'a str,
    wert: &mut String,
    einheit: &str,
    streng: bool,
) -> (&'a str, Option<String>) {
    let fehler = fehlt(streng, wert, falsch(wert, zahl));
    mit_titel(ui, titel, |ui, _| {
        ui.spacing_mut().item_spacing.x = step::S;
        // Platz für „12.345,67“
        let r = feld(ui, wert, if einheit == "km" { "0" } else { "0,00" }, 108.0, fehler.clone());
        benennen(r, || format!("{titel}, Auslage {zeile}"));
        ui.label(einheit);
    });
    (titel, fehler)
}

fn dialog_kopf(ui: &mut egui::Ui, zeichen: &str, farbe: impl Fn(&Pal) -> Color32, titel: &str) {
    let farbe = farbe(pal(ui));
    ui.horizontal(|ui| {
        ui.label(RichText::new(zeichen).size(34.0).color(farbe));
        ui.add(egui::Label::new(fett(titel, 21.0)).wrap());
    });
    ui.add_space(step::S);
}

const SCHRIFT_SCHRITT: f32 = 0.1;

/// Die Schriftgröße einen Schritt weiter, solange es noch größer oder kleiner geht.
fn neue_schriftgroesse(ctx: &egui::Context, schritt: f32) -> Option<f32> {
    Some(ctx.zoom_factor() + schritt).filter(|neu| (0.75..2.05).contains(neu))
}

fn dialog_id(d: &Dialog) -> egui::Id {
    egui::Id::unique(("dialog", std::mem::discriminant(d)))
}

/// Die wichtigste Schaltfläche eines Dialogs hat den Fokus, die Eingabetaste löst sie aus. Geht dabei etwas verloren,
/// bekommt ihn die sichere Antwort.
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
        self.zeige(Dialog::Hinweis(titel.into(), vec![text], false));
    }

    fn daten_sichern(&mut self) {
        self.s.ohne_update_suche = self.s.update.off;
        if let Err(f) = ablage::daten_speichern(&self.s) {
            self.fehler(
                "Speichern hat nicht geklappt",
                format!("Die eigenen Angaben konnten nicht gespeichert werden. {f}"),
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
        // Vor der ersten Rechnung fehlt er noch. Später wäre ein neuer leerer irreführend.
        if !ablage::ordner_unerreichbar(&ordner) {
            let _ = std::fs::create_dir_all(&ordner);
        }
        self.oeffnen(&ordner);
    }

    /// Fragt nach, wenn im Formular noch etwas Ungespeichertes steht.
    fn wechseln(&mut self, ziel: Danach) {
        if self.e == self.stand { self.ausfuehren(ziel) } else { self.zeige(Dialog::Verwerfen(ziel)) }
    }

    /// Eine neue Rechnung ohne Reste der vorigen, auch nicht unter „Rückgängig“.
    fn formular_leeren(&mut self) {
        self.stand = leere_eingabe(&self.s);
        (self.e, self.vorhanden, self.streng) = (self.stand.clone(), None, false);
        self.termine_weg.clear();
        self.auslagen_weg.clear();
    }

    fn ausfuehren(&mut self, ziel: Danach) {
        self.formular_leeren();
        let mut status = String::new();
        match ziel {
            Danach::Neu(g) => self.e.gericht = g,
            Danach::Vorlage(e) => {
                status = format!(
                    "Aus Rechnung {} übernommen. Bitte Datum und Arbeitszeit eintragen und die Auslagen prüfen.",
                    e.nummer
                );
                // Was sich von Termin zu Termin ändert, muss neu eingetragen werden.
                self.e = Eingabe {
                    nummer: self.stand.nummer.clone(),
                    datum: heute(),
                    termine: e.termine.iter().map(Termin::als_vorlage).collect(),
                    schluss: None,
                    zeichen: String::new(),
                    ..*e
                };
            }
            Danach::Bearbeiten(e, pdf) => {
                self.stand = (*e).clone();
                (self.e, self.vorhanden) = (*e, Some(pdf));
            }
            Danach::Schliessen => {
                self.schliessen = true;
                return;
            }
        }
        self.gehe_zu(Seite::Rechnung);
        self.status = status;
    }

    fn liste_auffrischen(&mut self) {
        let ordner = Path::new(self.s.ordner.trim());
        self.liste = ablage::liste_auffrischen(ordner, std::mem::take(&mut self.liste));
        self.ordner_unerreichbar = self.liste.is_empty() && ablage::ordner_unerreichbar(ordner);
    }

    fn erstellen(&mut self, ctx: &egui::Context) {
        let mut m = maengel(&self.s, &self.e);
        m.extend(berechne(&self.e).err());
        if !m.is_empty() {
            self.streng = true;
            ctx.data_mut(|d| d.insert_temp(sprung_id(), true));
            let daten = !maengel_daten(&self.s).is_empty();
            return self.zeige(Dialog::Hinweis("Es fehlt noch etwas".into(), m, daten));
        }
        if self.vorhanden.is_some() || ablage::nur_reste_vorhanden(&self.s, &self.e.nummer) {
            self.zeige(Dialog::Ersetzen)
        } else {
            self.schreibe_rechnung()
        }
    }

    fn schreibe_rechnung(&mut self) {
        // Eine geänderte Rechnung bleibt, wo sie ist, auch wenn der Ordner inzwischen gewechselt hat.
        let bisher = self.vorhanden.as_deref().and_then(Path::parent);
        let ordner = bisher.unwrap_or(Path::new(self.s.ordner.trim()));
        match ablage::speichern(ordner, &self.s, &self.e, self.vorhanden.is_some()) {
            Err(f) => self.fehler("Die Rechnung wurde nicht gespeichert", f),
            Ok(dateien) => {
                if self.vorhanden.is_none() {
                    self.s.letzte_nummer = self.e.nummer.trim().into();
                }
                let e = self.e.clone();
                let gesichert = ablage::eingabe_speichern(&e);
                self.formular_leeren();
                self.gehe_zu(Seite::Liste);
                // Die neue Rechnung soll zu sehen sein, auch mit einem Datum aus dem Vorjahr.
                self.jahr = Some(datum(&e.datum).ok().map(|d| d.year().into()));
                match gesichert {
                    // Ein Fehler beim Speichern der eigenen Angaben geht vor.
                    Ok(()) if self.dialog.is_some() => {}
                    Ok(()) => self.zeige(Dialog::Fertig(e.nummer.trim().into(), dateien)),
                    Err(f) => self.fehler(
                        "Hinweis",
                        format!("Die Rechnung ist fertig, lässt sich später aber nicht ändern. {f}"),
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
                    self.entwurf_loeschen();
                } else if let Err(f) = ablage::entwurf_speichern(&self.e, &self.vorhanden) {
                    return self.fehler("Update nicht installiert", format!("Die angefangene Rechnung ließ sich nicht zwischenspeichern. Bitte vorher fertigstellen.\n\n{f}"));
                }
                self.entwurf = self.e != self.stand;
                self.daten_sichern();
                self.update.install(ctx, version);
            }
            None => {}
        }
    }

    /// Nur den eigenen: Ein fremder ist vielleicht nur gerade nicht lesbar.
    fn entwurf_loeschen(&mut self) {
        if std::mem::take(&mut self.entwurf) {
            ablage::entwurf_loeschen();
        }
    }

    fn update_knopf(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let neue = self.update.newer(&self.s.update).is_some();
        let knopf = if neue {
            BandButton::new(icon::DOWNLOAD_SIMPLE, "Update\ninstallieren").selected(true)
        } else {
            BandButton::new(icon::ARROWS_CLOCKWISE, "Updates\nsuchen")
        };
        let knopf = ui.add(knopf);
        if knopf.clicked() {
            if neue {
                self.update.open_newer();
            } else {
                self.update.look(&ctx);
            }
        }
        if eng(&ctx) {
            return self.update_menue(ui, neue);
        }
        let (rect, r) = ui.allocate_exact_size(vec2(26.0, knopf.rect.height()), Sense::click());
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
        egui::Popup::menu(&r).show(|ui| menu_rows(ui, Some(r.rect), |ui| self.update_menue(ui, neue)));
    }

    fn update_menue(&mut self, ui: &mut egui::Ui, neue: bool) {
        if neue && ui.button("Erneut nach Updates suchen").clicked() {
            self.update.look(ui.ctx());
        }
        if ui.button("Andere Version installieren …").clicked() {
            self.update.list_versions(ui.ctx());
        }
        if ui.button("Was ist neu?").clicked() {
            self.update.whats_new(ui.ctx());
        }
    }

    fn menueband(&mut self, ui: &mut egui::Ui) {
        band_group(ui, "Seiten", &mut |ui| {
            for (seite, zeichen, titel) in [
                (Seite::Rechnung, icon::NOTE_PENCIL, "Rechnung\nschreiben"),
                (Seite::Liste, icon::FILES, "Meine\nRechnungen"),
                (Seite::Empfaenger, icon::ADDRESS_BOOK, "Empfänger"),
                (Seite::Daten, icon::USER_CIRCLE, "Meine\nDaten"),
            ] {
                if ui.add(BandButton::new(zeichen, titel).selected(self.seite == seite)).clicked() {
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
        band_group(ui, "Anzeige", &mut |ui| {
            for (zeichen, titel, schritt) in [
                (icon::MAGNIFYING_GLASS_PLUS, "Schrift\ngrößer", SCHRIFT_SCHRITT),
                (icon::MAGNIFYING_GLASS_MINUS, "Schrift\nkleiner", -SCHRIFT_SCHRITT),
            ] {
                let neu = neue_schriftgroesse(ui.ctx(), schritt);
                if ui.add_enabled(neu.is_some(), BandButton::new(zeichen, titel)).clicked()
                    && let Some(neu) = neu
                {
                    ui.ctx().set_zoom_factor(neu);
                }
            }
        });
        ui.separator();
        band_group(ui, "Programm", &mut |ui| {
            if ui.add(BandButton::new(icon::QUESTION, "Hilfe")).clicked() {
                self.zeige(Dialog::Hilfe);
            }
            if ui.add(BandButton::new(icon::INFO, "Über")).clicked() {
                self.update.open_about();
            }
            self.update_knopf(ui);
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
                ui.label("Datum");
                datum_feld(ui, &mut e.datum, "Datum", streng);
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
            // Ohne Zeilen auch keine Überschriften
            let weg = if e.termine.is_empty() { None } else { taetigkeiten_tabelle(ui, e, streng) };
            if let Some(i) = weg {
                self.termine_weg.push((i, e.termine.remove(i)));
            }
            ui.add_space(step::XS);
            ui.horizontal(|ui| {
                if button(ui, "+ Weitere Tätigkeit").clicked() {
                    let datum = e.termine.last().map_or_else(heute, |t| t.datum.clone());
                    e.termine.push(Termin { datum, ..Default::default() });
                }
                if self.termine_weg.last().is_some_and(|(_, t)| rueckgaengig(ui, &t.text)) {
                    zurueckholen(&mut e.termine, &mut self.termine_weg);
                }
            });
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
            let textbreite = (ui.available_width() - 828.0).max(100.0);
            for (i, a) in e.auslagen.iter_mut().enumerate() {
                if auslage_zeile(ui, i, a, textbreite, streng) {
                    weg = Some(i);
                }
                ui.add_space(step::S);
            }
            if let Some(i) = weg {
                self.auslagen_weg.push((i, e.auslagen.remove(i)));
            }
            ui.horizontal(|ui| {
                if button(ui, "+ Weiterer Eintrag").clicked() {
                    e.auslagen.push(Auslage::neu(Fahrt::Andere));
                }
                let name = |a: &Auslage| if a.text.is_empty() { a.art.name().into() } else { a.text.clone() };
                if self.auslagen_weg.last().is_some_and(|(_, a)| rueckgaengig(ui, &name(a))) {
                    zurueckholen(&mut e.auslagen, &mut self.auslagen_weg);
                }
            });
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
        let mut erneut = false;
        karte(ui, "Meine Rechnungen", |ui| {
            if self.ordner_unerreichbar {
                ui.label(
                    RichText::new(format!("Der Ordner {} lässt sich gerade nicht öffnen.", self.s.ordner))
                        .color(pal(ui).danger),
                );
                ui.label("Liegt er auf einem USB-Stick oder im Netzwerk? Dann bitte verbinden und noch einmal versuchen. Ist er umgezogen, unter „Meine Daten“ den neuen Ordner auswählen.");
                erneut = button(ui, "Noch einmal versuchen").clicked();
                return;
            }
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
            listenkopf(ui, &mut self.sortierung);
            // ponytail: sortiert in jedem Bild, bei zehntausenden Rechnungen besser nur nach einer Änderung
            ablage::sortieren(&mut treffer, self.sortierung.0, self.sortierung.1);
            zeilen(ui, "liste", &treffer, step::S, |ui, _, x| listenzeile(ui, x, &mut oeffnen, &mut ziel));
        });
        if erneut {
            self.gehe_zu(Seite::Liste);
        }
        ui.horizontal(|ui| {
            if button(ui, "Ordner öffnen").clicked() {
                self.ordner_oeffnen();
            }
            let text = RichText::new(format!("Gespeichert in {}", self.s.ordner)).color(grau(ui));
            ui.add(egui::Label::new(text).wrap());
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
                let knopf = |ui: &mut egui::Ui, text: &str| {
                    let r = button(ui, text);
                    benennen(r, || format!("{text}, {}", g.name)).clicked()
                };
                if knopf(ui, "Rechnung schreiben") {
                    ziel = Some(Danach::Neu((*g).clone()));
                }
                if knopf(ui, "Ändern …") {
                    dialog = Some(Dialog::Empfaenger(Some(i), (*g).clone(), vec![]));
                }
                if knopf(ui, "Löschen …") {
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
        let streng = self.streng || self.daten_streng;
        anschrift_karte(ui, &mut self.s, streng);
        steuer_karte(ui, &mut self.s, streng);
        abrechnung_karte(ui, &mut self.s, streng);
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
                for (titel, schritt) in [("Größer", SCHRIFT_SCHRITT), ("Kleiner", -SCHRIFT_SCHRITT)] {
                    if button(ui, titel).clicked()
                        && let Some(neu) = neue_schriftgroesse(ui.ctx(), schritt)
                    {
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
                    self.fehler(
                        "Anheften hat nicht geklappt",
                        "Bitte wie beschrieben mit der rechten Maustaste anheften.".into(),
                    );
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
        let fehlt = daten_fehler(&self.s);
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
    }

    fn einrichtung_beenden(&mut self) {
        self.streng = false;
        self.s.eingerichtet = true;
        self.daten_uebernehmen();
        self.gehe_zu(Seite::Rechnung);
    }

    fn fuss_rechnung(&mut self, ui: &mut egui::Ui) {
        let rechnung = berechne(&self.e);
        let titel = if self.vorhanden.is_some() { "Änderungen speichern" } else { "Rechnung erstellen" };
        if eng(ui.ctx()) {
            let betrag = match rechnung {
                Ok(r) => fett(format!("Rechnungsbetrag: {}", euro(r.brutto)), 18.0),
                Err(f) => RichText::new(format!("Noch nicht vollständig. {f}")),
            };
            ui.add(egui::Label::new(betrag).truncate());
            ui.horizontal(|ui| {
                if main_button(ui, titel).clicked() {
                    self.erstellen(ui.ctx());
                }
                self.verwerfen_knopf(ui, 0.0);
            });
            return;
        }
        ui.horizontal(|ui| {
            // Rechts die Schaltfläche, links der Betrag: Zuerst rechts belegen, damit nichts überlappt.
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if grosser_hauptknopf(ui, titel).clicked() {
                    self.erstellen(ui.ctx());
                }
                self.verwerfen_knopf(ui, GROSS);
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
        self.status_zeigen(ui);
    }

    fn verwerfen_knopf(&mut self, ui: &mut egui::Ui, hoehe: f32) {
        if self.e != self.stand && ui.add(egui::Button::new("Verwerfen …").min_size(vec2(0.0, hoehe))).clicked() {
            self.wechseln(Danach::Neu(Gericht::default()));
        }
    }

    fn status_zeigen(&self, ui: &mut egui::Ui) {
        if !self.status.is_empty() {
            ui.add(egui::Label::new(RichText::new(&self.status).color(pal(ui).good)).wrap());
        }
    }

    /// Im engen Fenster steht der Status oben auf der Seite, unten nähme er ihr den Platz. Ein neuer rollt ins Bild.
    fn status_oben(&self, ui: &mut egui::Ui, breite: f32) {
        let zeigen = |ui: &mut egui::Ui| {
            ui.set_max_width(breite);
            self.status_zeigen(ui);
        };
        let r = ui.scope(zeigen).response;
        let id = egui::Id::unique("status_oben");
        let bisher: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_default();
        if bisher != self.status {
            ui.data_mut(|d| d.insert_temp(id, self.status.clone()));
            r.scroll_to_me(None);
        }
    }

    fn fuss_daten(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if main_button(ui, "Speichern").clicked() {
                self.daten_speichern(ui.ctx());
            }
            if button(ui, "Weiter zur Rechnung").clicked() {
                self.gehe_zu(Seite::Rechnung);
            }
            if !eng(ui.ctx()) {
                self.status_zeigen(ui);
            }
        });
    }

    fn daten_speichern(&mut self, ctx: &egui::Context) {
        self.daten_uebernehmen();
        self.status.clear();
        self.daten_sichern();
        if self.dialog.is_some() {
            return;
        }
        let m = daten_fehler(&self.s);
        if m.is_empty() {
            self.status = "Gespeichert.".into();
            return;
        }
        self.daten_streng = true;
        ctx.data_mut(|d| d.insert_temp(sprung_id(), true));
        self.zeige(Dialog::Hinweis("Gespeichert, aber es fehlt noch etwas".into(), m, false));
    }

    /// Zeigt den Inhalt des Dialogs. `false` schließt ihn.
    fn dialog_inhalt(&mut self, ui: &mut egui::Ui, d: &mut Dialog, neu: bool) -> bool {
        match d {
            Dialog::Hinweis(titel, texte, daten) => self.dialog_hinweis(ui, titel, texte, *daten, neu),
            Dialog::Fertig(nummer, dateien) => self.dialog_fertig(ui, nummer, dateien, neu),
            Dialog::Ersetzen => self.dialog_ersetzen(ui, neu),
            Dialog::Verwerfen(ziel) => self.dialog_verwerfen(ui, ziel, neu),
            Dialog::Loeschen(i) => self.dialog_loeschen(ui, *i, neu),
            Dialog::Empfaenger(platz, g, fehler) => self.dialog_empfaenger(ui, *platz, g, fehler, neu),
            Dialog::EmpfaengerVerwerfen(platz, g, schliessen) => {
                self.dialog_empfaenger_verwerfen(ui, *platz, g, *schliessen, neu)
            }
            Dialog::Hilfe => Self::dialog_hilfe(ui, neu),
        }
    }

    fn dialog_hinweis(&mut self, ui: &mut egui::Ui, titel: &str, texte: &[String], daten: bool, neu: bool) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, titel);
        for t in texte.iter() {
            ui.label(if texte.len() > 1 { format!("•  {t}") } else { t.clone() });
        }
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "OK", neu) {
                offen = false;
            }
            if daten && button(ui, "Zu „Meine Daten“").clicked() {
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
        let ordner = dateien.first().and_then(|p| p.parent()).unwrap_or(Path::new(""));
        let spaeter = if ordner == Path::new(self.s.ordner.trim()) {
            " Später zu finden unter „Meine Rechnungen“."
        } else {
            ""
        };
        hinweis(ui, format!("Gespeichert in {}.{spaeter}", ordner.display()));
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "Rechnung ansehen", neu) {
                oeffnen = dateien.first().cloned();
            }
            if button(ui, "Ordner öffnen").clicked() {
                self.oeffnen(ordner);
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
        let folge = if self.vorhanden.is_some() {
            "Die bisherige Fassung wird überschrieben."
        } else {
            "Unter dieser Nummer gibt es schon eine Rechnung, ihr PDF ist gelöscht oder liegt in einem anderen Ordner. Ihre gespeicherten Eingaben und ein übriges XML im Rechnungsordner werden ersetzt."
        };
        ui.label(format!("{folge} Das ist nur in Ordnung, solange die Rechnung noch nicht verschickt ist."));
        rust_bausteine::look::buttons(ui, |ui| {
            if danger_button(ui, "Ersetzen").clicked() {
                offen = false;
                self.schreibe_rechnung();
            }
            let abbrechen = button(ui, "Abbrechen");
            if neu {
                abbrechen.request_focus();
            }
            if abbrechen.clicked() {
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
                fehlertext(ui, f);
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

            let f = ungueltig(&g.leitweg_id, leitweg_ok, "Noch nicht vollständig oder ein Tippfehler");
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

    /// Steht im Empfänger-Dialog etwas, das noch nirgends gespeichert ist?
    fn empfaenger_geaendert(&self, platz: Option<usize>, g: &Gericht) -> bool {
        match platz {
            Some(i) => self.s.gerichte.get(i) != Some(g),
            None => *g != Gericht::default() && *g != self.e.gericht,
        }
    }

    fn dialog_empfaenger_verwerfen(
        &mut self,
        ui: &mut egui::Ui,
        platz: Option<usize>,
        g: &Gericht,
        schliessen: bool,
        neu: bool,
    ) -> bool {
        let mut offen = true;
        dialog_kopf(ui, icon::WARNING_CIRCLE, |p| p.danger, "Der Empfänger ist noch nicht gespeichert");
        ui.label("Sollen die Eingaben verworfen werden?");
        rust_bausteine::look::buttons(ui, |ui| {
            if haupt(ui, "Weiter bearbeiten", neu) {
                offen = false;
                self.zeige(Dialog::Empfaenger(platz, g.clone(), vec![]));
            }
            if button(ui, "Verwerfen").clicked() {
                offen = false;
                if schliessen {
                    self.wechseln(Danach::Schliessen);
                }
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
        if self.dialog.is_some() || !r.inner {
            return;
        }
        match d {
            Dialog::Empfaenger(platz, g, _) if esc && self.empfaenger_geaendert(platz, &g) => {
                self.zeige(Dialog::EmpfaengerVerwerfen(platz, g, false));
            }
            Dialog::EmpfaengerVerwerfen(platz, g, _) if esc => self.zeige(Dialog::Empfaenger(platz, g, vec![])),
            _ if esc => {}
            _ => self.dialog = Some(d),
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
        } else if self.seite == Seite::Daten && gedrueckt(Modifiers::COMMAND, Key::S) {
            self.daten_speichern(ctx);
        }
    }

    /// Fragt nach, bevor ein angefangener Empfänger oder eine angefangene Rechnung verloren geht.
    fn schliessen_abfangen(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) || self.schliessen || self.update.replaced() {
            return;
        }
        let frage = match &self.dialog {
            Some(Dialog::Empfaenger(platz, g, _)) if self.empfaenger_geaendert(*platz, g) => {
                Dialog::EmpfaengerVerwerfen(*platz, g.clone(), true)
            }
            Some(Dialog::EmpfaengerVerwerfen(platz, g, _)) => Dialog::EmpfaengerVerwerfen(*platz, g.clone(), true),
            _ if self.e != self.stand => Dialog::Verwerfen(Danach::Schliessen),
            _ => return,
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        self.zeige(frage);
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
                // Nur die Tabellen brauchen viel Platz. Steht statt der Liste ein Hinweis da, soll er ganz zu lesen sein.
                let mindestens = match self.seite {
                    Seite::Liste if self.liste.is_empty() => 0.0,
                    Seite::Rechnung | Seite::Liste => 860.0,
                    _ => 700.0,
                };
                // Einen Punkt Luft: Bei krummen Schriftgrößen rundet egui den Inhalt sonst breiter als das Fenster,
                // und unten erscheint eine Bildlaufleiste.
                let sicht = ui.available_width().floor() - 1.0;
                ui.set_width(sicht.clamp(mindestens, 1560.0));
                if eng(&ctx) {
                    self.status_oben(ui, sicht);
                }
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
        // Noch nicht gezeichnet ist hier der Pfeil selbst: Mit dem Fokus darauf bleibt er stehen.
        let fokus = gezeichneter_fokus(&ctx).map_or(egui::Rect::NOTHING, |r| r.rect);
        if bild.state.clamped_offset().y + sicht.height() + 30.0 < bild.content_size.y {
            const TEXT: &str = "Weiter nach unten";
            // Ist wenig von der Seite zu sehen, verdeckt der Text zu viel.
            let (text, mitte, breite) = if eng(&ctx) {
                (icon::ARROW_DOWN, sicht.right_bottom() - vec2(26.0, 26.0), 42.0)
            } else if sicht.height() < 200.0 {
                (icon::ARROW_DOWN, sicht.center_bottom() - vec2(0.0, 26.0), 42.0)
            } else {
                (TEXT, sicht.center_bottom() - vec2(0.0, 26.0), 300.0)
            };
            let platz = egui::Rect::from_center_size(mitte, vec2(breite, 42.0));
            // Wer gerade etwas eingibt, muss es sehen.
            if platz.intersects(fokus) {
                return;
            }
            let pfeil = egui::Button::new(fett(text, 17.0).color(pal(ui).card)).fill(grau(ui)).corner_radius(21);
            let r = ui.put(platz, pfeil);
            r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, TEXT));
            if r.clicked() {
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

    /// Für `--screenshot`: speichert ein Bild des Fensters und beendet das Programm. Die ersten Bilder sind noch nicht fertig aufgebaut.
    fn bild_speichern(&mut self, ctx: &egui::Context) {
        let Some((datei, bilder)) = &mut self.bild else { return };
        *bilder += 1;
        if *bilder == 30 {
            let datei = datei.clone();
            ctx.request_screenshot(move |bild: std::sync::Arc<egui::ColorImage>| {
                let [breite, hoehe] = bild.resolution().map(|n| n as u32);
                let art = image::ExtendedColorType::Rgba8;
                if let Err(f) = image::save_buffer(&datei, bild.as_raw(), breite, hoehe, art) {
                    eprintln!("{} lässt sich nicht speichern: {f}", datei.display());
                    std::process::exit(1);
                }
                std::process::exit(0);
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
                egui::ScrollArea::horizontal().show(ui, |ui| {
                    if eng(&ctx) {
                        menu_bar(ui, |ui| {
                            // Ohne Rahmen ist der Fokus in der Leiste kaum zu sehen.
                            ui.visuals_mut().widgets.active.bg_stroke = Stroke::new(2.0, pal(ui).accent);
                            self.menueband(ui);
                        });
                    } else {
                        ui.horizontal_top(|ui| self.menueband(ui));
                    }
                    zum_fokus_rollen(ui, false);
                });
            });
        }
        let seite = self.seite;
        let mit_fuss = matches!(seite, Seite::Rechnung | Seite::Daten);
        // Die Seite kommt vor der Fußzeile, so erreicht die Tabulatortaste erst die Felder und dann „Rechnung erstellen“.
        let mut platz = ui.available_rect_before_wrap();
        if mit_fuss {
            platz.max.y -= self.fuss_hoehe;
        }
        let mut oben = ui.new_child(egui::UiBuilder::new().max_rect(platz));
        let rand = if eng(&ctx) { step::S } else { step::L };
        egui::CentralPanel::default().frame(leiste(pal(ui).back).inner_margin(rand)).show(&mut oben, |ui| {
            self.inhalt(ui);
        });
        if mit_fuss {
            let fuss = egui::Panel::bottom("fuss").frame(leiste(pal(ui).card)).show(ui, |ui| match seite {
                Seite::Rechnung => self.fuss_rechnung(ui),
                _ => self.fuss_daten(ui),
            });
            let hoehe = fuss.response.rect.height();
            if self.fuss_hoehe != hoehe {
                self.fuss_hoehe = hoehe;
                ctx.request_discard("Die Fußzeile ist anders hoch");
            }
        }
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
            self.entwurf_loeschen();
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
        // Gilt auch für das Element mit Tastaturfokus, die zweite Zeile für Textfelder.
        v.widgets.active.bg_stroke.width = 3.0;
        v.selection.stroke.width = 3.0;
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
        daten_streng: false,
        schritt: 0,
        vorhanden: None,
        entwurf: false,
        termine_weg: vec![],
        auslagen_weg: vec![],
        liste,
        ordner_unerreichbar: false,
        suche: String::new(),
        jahr: None,
        sortierung: (Spalte::Datum, false),
        statistik_offen: false,
        dialog: None,
        dialog_neu: false,
        status: String::new(),
        schliessen: false,
        ordner_waehlen: false,
        fuss_hoehe: 0.0,
        blaettern: 0.0,
        update: rust_bausteine::update::Updater::new(PROGRAMM),
        logo: ctx.load_texture("logo", logo, Default::default()),
        s,
    }
}

fn app_laden(ctx: &egui::Context, bild: Option<PathBuf>) -> App {
    let (mut s, warnung) = ablage::daten_laden();
    s.saetze_vorbelegen();
    s.update.off = s.ohne_update_suche;
    if s.zoom > 0.0 {
        ctx.set_zoom_factor(s.zoom);
    }
    ctx.set_theme(farbschema(s.dunkel));
    let liste = ablage::liste_starten(Path::new(s.ordner.trim()));
    let mut app = app_neu(ctx, s, liste);
    app.bild = bild.map(|datei| (datei, 0));
    let mut hinweise = Vec::from_iter(warnung);
    // Für ein Bild bleibt der Entwurf liegen, sonst wäre die angefangene Rechnung weg.
    if app.bild.is_none() {
        match ablage::entwurf_abholen() {
            Ok(Some((e, vorhanden))) => {
                (app.e, app.vorhanden, app.seite) = (e, vorhanden, Seite::Rechnung);
                app.status =
                    format!("Version {} läuft jetzt. Die angefangene Rechnung ist wieder da.", PROGRAMM.version);
            }
            Ok(None) => {}
            Err(f) => hinweise.push(f),
        }
        // Erst hier steht fest, dass die Grafik läuft. Bis dahin wird die vorige Version noch gebraucht.
        app.update.start(ctx, &app.s.update);
    }
    if !hinweise.is_empty() {
        app.zeige(Dialog::Hinweis("Gespeicherte Angaben nicht lesbar".into(), hinweise, false));
    }
    app
}

pub fn starten(bild: Option<PathBuf>) -> eframe::Result {
    let optionen = || eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1600.0, 900.0])
            .with_min_inner_size([760.0, 520.0])
            .with_icon(symbolbild())
            .with_app_id("justizbeleg"),
        ..Default::default()
    };
    rust_bausteine::window::run(
        NAME,
        optionen,
        Box::new(|cc| {
            aussehen(&cc.egui_ctx);
            Ok(Box::new(app_laden(&cc.egui_ctx, bild)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rechnung::beispiel;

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
    fn spaltenkoepfe_sortieren_die_liste() {
        let (s, e) = beispiel();
        let rechnung = |nummer: &str, empfaenger: &str| {
            let mut e = e.clone();
            (e.nummer, e.gericht.name) = (nummer.into(), empfaenger.into());
            Eintrag::neu(format!("{nummer}.pdf").into(), Some(e), None)
        };
        let fremd = Eintrag::neu("a-Scan.pdf".into(), None, None);
        let liste = vec![rechnung("b-2", "Zeuge"), rechnung("B-1", "amt"), fremd];
        let folge = |nach, umgekehrt| {
            let mut zeilen: Vec<_> = liste.iter().enumerate().collect();
            ablage::sortieren(&mut zeilen, nach, umgekehrt);
            zeilen.iter().map(|x| x.0).collect::<Vec<_>>()
        };
        assert_eq!(folge(Spalte::Datum, false), [0, 1, 2]);
        assert_eq!(folge(Spalte::Datum, true), [2, 1, 0]);
        assert_eq!(folge(Spalte::Nummer, false), [2, 1, 0]);
        assert_eq!(folge(Spalte::Empfaenger, false), [1, 0, 2]);
        assert_eq!(folge(Spalte::Betrag, false), [0, 1, 2], "ohne Betrag am Ende");

        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let mut app = app_neu(&ctx, s, liste);
        app.seite = Seite::Liste;
        let groesse = vec2(1400.0, 1000.0);
        klicke(&ctx, &mut app, groesse, "Nummer");
        assert_eq!(app.sortierung, (Spalte::Nummer, false));
        // Auch mit der Tastatur ist der Kopf zu erreichen.
        let kopf = flaeche(&warte(&ctx, &mut app, groesse, Default::default()), "Nummer").unwrap();
        let am_kopf = |ctx: &egui::Context| {
            let fokus = ctx.memory(|m| m.focused()).and_then(|id| ctx.read_response(id));
            fokus.is_some_and(|r| kopf.contains(r.rect.center()))
        };
        for _ in 0..60 {
            if am_kopf(&ctx) {
                break;
            }
            warte(&ctx, &mut app, groesse, taste(egui::Key::Tab));
        }
        assert!(am_kopf(&ctx));
        warte(&ctx, &mut app, groesse, taste(egui::Key::Enter));
        assert_eq!(app.sortierung, (Spalte::Nummer, true));
        klicke(&ctx, &mut app, groesse, "Betrag");
        assert_eq!(app.sortierung, (Spalte::Betrag, false));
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
        let abbrechen = schritt(vec![]);
        let taste =
            |key, modifiers| vec![Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }];
        // Der Fokus steht auf „Abbrechen“, davor kommt „Ersetzen“.
        schritt(taste(Key::Tab, Modifiers::SHIFT));
        schritt(vec![]);
        schritt(taste(Key::Enter, Modifiers::NONE));
        schritt(vec![]);
        let ok = schritt(vec![]);
        assert!(matches!(app.dialog, Some(Dialog::Hinweis(..))));
        assert!(ok.is_some() && ok != abbrechen, "{abbrechen:?} -> {ok:?}");
    }

    #[test]
    fn eingabetaste_ersetzt_keine_rechnung() {
        let ctx = egui::Context::default();
        // Ohne Ordner käme nach „Ersetzen“ eine Fehlermeldung.
        let s =
            Stammdaten { ordner: concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml/x").into(), ..Default::default() };
        for vorhanden in [None, Some("x.pdf".into())] {
            let mut app = app_neu(&ctx, s.clone(), vec![]);
            app.vorhanden = vorhanden;
            app.zeige(Dialog::Ersetzen);
            for ein in [Default::default(), Default::default(), taste(egui::Key::Enter)] {
                zeichne(&ctx, &mut app, vec2(1600.0, 900.0), ein);
            }
            assert!(app.dialog.is_none());
        }
    }

    #[test]
    fn geaenderte_rechnung_bleibt_in_ihrem_ordner() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-aendern-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let (alt, neu) = (ordner.join("alt"), ordner.join("neu"));
        let (s, mut e) = beispiel();
        e.nummer = "2027-101".into();
        let pdf = ablage::speichern(&alt, &s, &e, false).unwrap().remove(0);
        let vorher = std::fs::read(&pdf).unwrap();
        // Inzwischen steht unter „Meine Daten“ ein anderer Ordner.
        let ctx = egui::Context::default();
        let mut app = app_neu(&ctx, Stammdaten { ordner: neu.display().to_string(), ..s }, vec![]);
        app.ausfuehren(Danach::Bearbeiten(Box::new(e), pdf.clone()));
        app.e.stundensatz = "130,00".into();
        app.schreibe_rechnung();
        let geaendert = std::fs::read(&pdf).unwrap() != vorher;
        let _ = std::fs::remove_dir_all(&ordner);
        assert!(geaendert);
        assert!(matches!(&app.dialog, Some(Dialog::Fertig(_, dateien)) if dateien[0] == pdf));
    }

    #[test]
    fn eingaben_aus_anderem_ordner_nur_nach_rueckfrage() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-doppelt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let ctx = egui::Context::default();
        let erstellen = |unter: &str, aktenzeichen: &str| {
            let (s, mut e) = beispiel();
            (e.nummer, e.aktenzeichen) = ("A-201".into(), aktenzeichen.into());
            let s = Stammdaten { ordner: ordner.join(unter).display().to_string(), letzte_nummer: "A-200".into(), ..s };
            let mut app = app_neu(&ctx, s, vec![]);
            app.e = e;
            app.erstellen(&ctx);
            app
        };
        let gespeichert = || {
            let liste = ablage::liste_auffrischen(&ordner.join("alt"), vec![]);
            liste[0].eingabe.as_ref().unwrap().aktenzeichen.clone()
        };
        assert!(matches!(erstellen("alt", "eins").dialog, Some(Dialog::Fertig(..))));
        // Im selben Ordner schützt schon das PDF.
        assert!(matches!(erstellen("alt", "zwei").dialog, Some(Dialog::Hinweis(..))));
        let mut app = erstellen("neu", "zwei");
        assert_eq!(gespeichert(), "eins");
        assert!(matches!(app.dialog, Some(Dialog::Ersetzen)) && !ordner.join("neu").exists());
        assert_eq!(freie_nummer(&app.s), "A-202");
        app.schreibe_rechnung();
        assert_eq!(gespeichert(), "zwei");
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn uebriges_xml_nur_nach_rueckfrage_ersetzt() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-xml-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        std::fs::create_dir(&ordner).unwrap();
        let ctx = egui::Context::default();
        let (s, mit_xml) = beispiel();
        let s = Stammdaten { ordner: ordner.display().to_string(), letzte_nummer: "A-300".into(), ..s };
        let mut ohne_xml = mit_xml.clone();
        ohne_xml.gericht.leitweg_id.clear();
        for (nummer, naechste, e) in [("A-301", "A-302", mit_xml), ("A-302", "A-303", ohne_xml)] {
            let xml = ordner.join(format!("Rechnung_{nummer}.xml"));
            std::fs::write(&xml, "alt").unwrap();
            assert_eq!(freie_nummer(&s), naechste);
            let mut app = app_neu(&ctx, s.clone(), vec![]);
            app.e = Eingabe { nummer: nummer.into(), ..e };
            app.erstellen(&ctx);
            assert!(matches!(app.dialog, Some(Dialog::Ersetzen)) && std::fs::read(&xml).unwrap() == b"alt");
            app.dialog = None;
            app.schreibe_rechnung();
            // Neben dem neuen PDF liegt das XML dieser Rechnung oder keins.
            let Some(Dialog::Fertig(_, dateien)) = &app.dialog else { panic!("{nummer} nicht gespeichert") };
            assert_eq!([dateien.contains(&xml), xml.exists()], [nummer == "A-301"; 2]);
            assert!(std::fs::read(&xml).map_or(true, |x| x != b"alt"));
        }
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn entwurf_verbraucht_nur_der_naechste_start() {
        let ctx = egui::Context::default();
        let (mut s, mut e) = beispiel();
        s.ordner = std::env::temp_dir().join("justizbeleg-gibt-es-nicht").display().to_string();
        e.nummer = "Entwurf-7".into();
        ablage::daten_speichern(&s).unwrap();
        ablage::entwurf_speichern(&e, &None).unwrap();
        assert!(app_laden(&ctx, Some("bild.png".into())).e.nummer != e.nummer);
        // Ein anderes Fenster hat ihn nicht angelegt und lässt ihn beim Beenden liegen.
        eframe::App::on_exit(&mut app_neu(&ctx, s, vec![]), None);
        assert!(app_laden(&ctx, None).e == e);
        assert!(app_laden(&ctx, None).e.nummer != e.nummer);
    }

    #[test]
    fn fehlender_rechnungsordner_wird_gemeldet() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-weg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let (s, mut e) = beispiel();
        e.nummer = "2027-301".into();
        let ctx = egui::Context::default();
        let mut app = app_neu(&ctx, Stammdaten { ordner: ordner.display().to_string(), ..s }, vec![]);
        app.e = e;
        app.schreibe_rechnung();
        assert!(!app.liste.is_empty() && !app.ordner_unerreichbar);
        std::fs::remove_dir_all(&ordner).unwrap();
        app.gehe_zu(Seite::Liste);
        assert!(app.liste.is_empty() && app.ordner_unerreichbar);
        // „Ordner öffnen“ daneben legt ihn nicht leer neu an, sonst sähen die Rechnungen gelöscht aus.
        app.ordner_oeffnen();
        assert!(!ordner.exists() && matches!(app.dialog, Some(Dialog::Hinweis(..))));
        // Ein leerer Ordner ist kein Fehler.
        std::fs::create_dir(&ordner).unwrap();
        app.gehe_zu(Seite::Liste);
        assert!(!app.ordner_unerreichbar);
        std::fs::remove_dir(&ordner).unwrap();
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

    /// Zeichnet ein Bild, die Uhr läuft dabei 1/30 Sekunde weiter.
    fn zeichne(ctx: &egui::Context, app: &mut App, groesse: egui::Vec2, ein: egui::RawInput) -> egui::FullOutput {
        let ein = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(Default::default(), groesse)),
            time: Some(ctx.input(|i| i.time) + 1.0 / 30.0),
            ..ein
        };
        let mut aus = ctx.run_ui(ein, |ui| eframe::App::ui(app, ui, &mut eframe::Frame::_new_kittest()));
        aus.textures_delta.clear();
        aus
    }

    fn taste(key: egui::Key) -> egui::RawInput {
        let modifiers = egui::Modifiers::NONE;
        let druck = egui::Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers };
        egui::RawInput { events: vec![druck], ..Default::default() }
    }

    #[test]
    fn angefangener_empfaenger_nur_nach_rueckfrage_weg() {
        let ctx = egui::Context::default();
        let g = Gericht { name: "Landgericht Neu".into(), ..Default::default() };
        let offen = |g: &Gericht| {
            let mut app = app_neu(&ctx, Stammdaten::default(), vec![]);
            app.zeige(Dialog::Empfaenger(None, g.clone(), vec![]));
            app
        };
        let schritt = |app: &mut App, ein| zeichne(&ctx, app, vec2(1600.0, 900.0), ein);
        // Esc fragt nach, noch einmal Esc führt zurück zu den Eingaben.
        let mut app = offen(&g);
        schritt(&mut app, taste(egui::Key::Escape));
        assert!(matches!(&app.dialog, Some(Dialog::EmpfaengerVerwerfen(None, x, false)) if *x == g));
        schritt(&mut app, taste(egui::Key::Escape));
        assert!(matches!(&app.dialog, Some(Dialog::Empfaenger(None, x, _)) if *x == g));
        // Das Fenster schließt sich noch nicht.
        let mut zu = egui::RawInput::default();
        zu.viewports.entry(egui::ViewportId::ROOT).or_default().events.push(egui::ViewportEvent::Close);
        let befehle = &schritt(&mut app, zu).viewport_output[&egui::ViewportId::ROOT].commands;
        assert!(befehle.contains(&egui::ViewportCommand::CancelClose));
        assert!(matches!(app.dialog, Some(Dialog::EmpfaengerVerwerfen(_, _, true))));
        // Ohne Eingaben gibt es nichts zu fragen.
        let mut app = offen(&Gericht::default());
        schritt(&mut app, taste(egui::Key::Escape));
        assert!(app.dialog.is_none());
    }

    /// Die Bedienelemente, wie ein Screenreader sie sieht. Vorher `ctx.enable_accesskit()`.
    fn elemente(aus: egui::FullOutput) -> Vec<egui::accesskit::Node> {
        aus.platform_output.accesskit_update.unwrap().nodes.into_iter().map(|(_, n)| n).collect()
    }

    /// Kleinstes Fenster bei größter Schrift
    const ENG: egui::Vec2 = vec2(380.0, 260.0);

    #[test]
    fn betrag_und_formular_auch_im_engen_fenster() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, e) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        app.e = e;
        let alle = warte(&ctx, &mut app, ENG, Default::default());
        let flaeche = |name| flaeche(&alle, name).unwrap();
        let (betrag, knopf) = (flaeche("Rechnungsbetrag: 387,58 €"), flaeche("Rechnung erstellen"));
        assert!(knopf.bottom() <= ENG.y && knopf.right() <= ENG.x, "{knopf:?}");
        let formular = betrag.top() - flaeche("Seiten").bottom();
        assert!(formular > 110.0, "nur {formular} Punkte für das Formular");
    }

    #[test]
    fn menueband_rollt_zum_fokus() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        let (s, _) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        ctx.enable_accesskit();
        for i in 1..=10 {
            warte(&ctx, &mut app, KLEIN, taste(egui::Key::Tab));
            let r = ctx.read_response(ctx.memory(|m| m.focused()).unwrap()).unwrap();
            assert!(r.interact_rect.width() > r.rect.width() - 1.0, "{i}: {:?} von {:?}", r.interact_rect, r.rect);
        }
    }

    fn flaeche(alle: &[egui::accesskit::Node], name: &str) -> Option<egui::Rect> {
        let r = alle.iter().find(|n| n.label() == Some(name) || n.value() == Some(name))?.bounds()?;
        Some(egui::Rect::from_min_max(egui::pos2(r.x0 as f32, r.y0 as f32), egui::pos2(r.x1 as f32, r.y1 as f32)))
    }

    const KLEIN: egui::Vec2 = vec2(760.0, 520.0);
    /// Darin muss nichts rollen.
    const HOCH: egui::Vec2 = vec2(1600.0, 3000.0);

    /// Eine Eingabe, danach ein paar Bilder ohne, bis alles gerollt und aufgebaut ist.
    fn warte(
        ctx: &egui::Context,
        app: &mut App,
        groesse: egui::Vec2,
        ein: egui::RawInput,
    ) -> Vec<egui::accesskit::Node> {
        zeichne(ctx, app, groesse, ein);
        (0..20).for_each(|_| _ = zeichne(ctx, app, groesse, Default::default()));
        elemente(zeichne(ctx, app, groesse, Default::default()))
    }

    #[test]
    fn weiter_nach_unten_verdeckt_nicht_den_fokus() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, e) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        app.e = e;
        let (mut da, mut weg) = (0, 0);
        for i in 0..30 {
            let alle = warte(&ctx, &mut app, KLEIN, taste(egui::Key::Tab));
            let fokus = ctx.read_response(ctx.memory(|m| m.focused()).unwrap()).unwrap().rect;
            match flaeche(&alle, "Weiter nach unten") {
                Some(pfeil) => {
                    da += 1;
                    assert!(fokus == pfeil || !fokus.intersects(pfeil), "{i}: {fokus:?}");
                }
                None => weg += 1,
            }
        }
        assert!(da > 10 && weg > 0, "{da} mit, {weg} ohne");
    }

    #[test]
    fn weiter_nach_unten_ist_klein_wenn_wenig_zu_sehen_ist() {
        for (groesse, klein) in [(vec2(640.0, 480.0), true), (KLEIN, false)] {
            let ctx = egui::Context::default();
            aussehen(&ctx);
            ctx.enable_accesskit();
            let (s, e) = beispiel();
            let mut app = app_neu(&ctx, s, vec![]);
            app.e = e;
            let alle = warte(&ctx, &mut app, groesse, Default::default());
            let pfeil = flaeche(&alle, "Weiter nach unten").unwrap();
            assert_eq!(pfeil.width() < 60.0, klein, "{groesse}: {pfeil:?}");
        }
    }

    #[test]
    fn empfaengerliste_verdeckt_nicht_das_suchfeld() {
        for (groesse, mindestens) in [(KLEIN, 150.0), (ENG, 100.0)] {
            let ctx = egui::Context::default();
            aussehen(&ctx);
            ctx.enable_accesskit();
            let (s, e) = beispiel();
            let mut app = app_neu(&ctx, Stammdaten { gerichte: vec![e.gericht; 40], ..s }, vec![]);
            klicke(&ctx, &mut app, groesse, "Empfänger suchen");
            let feld = flaeche(&warte(&ctx, &mut app, groesse, Default::default()), "Empfänger suchen").unwrap();
            let id = ctx.memory(|m| m.focused()).unwrap().with("liste");
            let liste = ctx.memory(|m| m.area_rect(id)).expect("Liste ist nicht offen");
            assert!(!liste.intersects(feld) && liste.height() > mindestens, "{liste:?} über {feld:?}");
            assert!(egui::Rect::from_min_size(Default::default(), groesse).contains_rect(liste), "{liste:?}");
            // Mit der Tabulatortaste rollt sie mit.
            (0..12).for_each(|_| _ = zeichne(&ctx, &mut app, groesse, taste(egui::Key::Tab)));
            warte(&ctx, &mut app, groesse, Default::default());
            let fokus = ctx.read_response(ctx.memory(|m| m.focused()).unwrap()).unwrap().rect;
            assert!(liste.contains_rect(fokus), "{fokus:?} in {liste:?}");
            assert_eq!(ctx.memory(|m| m.area_rect(id)), Some(liste));
        }
    }

    #[test]
    fn kalender_verdeckt_nicht_das_datum() {
        for groesse in [KLEIN, vec2(800.0, 450.0), ENG] {
            let ctx = egui::Context::default();
            aussehen(&ctx);
            ctx.enable_accesskit();
            let (s, e) = beispiel();
            // Ohne JVEG steht in jeder Zeile ein Datum, auch weit unten.
            let mut app = app_neu(&ctx, Stammdaten { ohne_jveg: true, ..s }, vec![]);
            app.e = Eingabe { jveg: false, ..e };
            let mut gesehen = 0;
            for _ in 0..60 {
                zeichne(&ctx, &mut app, groesse, taste(egui::Key::Tab));
                let bild = zeichne(&ctx, &mut app, groesse, Default::default()).platform_output;
                let alle = bild.accesskit_update.unwrap();
                let fokus = alle.nodes.iter().find(|(id, _)| *id == alle.focus);
                let Some(name) = fokus.and_then(|(_, n)| n.label()?.strip_prefix("Kalender, ")) else { continue };
                gesehen += 1;
                // Oben und in der untersten Zeile
                if gesehen == 2 || gesehen == 3 {
                    continue;
                }
                let id = ctx.memory(|m| m.focused()).unwrap();
                let alle = warte(&ctx, &mut app, groesse, taste(egui::Key::Enter));
                let klappe = || {
                    let id = ctx.viewport(|v| v.this_pass.layers.values().flat_map(|l| l.open_popups.clone()).next());
                    ctx.memory(|m| m.area_rect(id.expect("Kalender ist nicht offen"))).unwrap()
                };
                let vorher = klappe();
                let feld = flaeche(&alle, name).unwrap();
                assert!(!vorher.intersects(feld), "{name} bei {groesse}: {vorher:?} über {feld:?}");
                assert!(vorher.width() <= KALENDER.x.min(groesse.x) && vorher.height() <= KALENDER.y, "{vorher:?}");
                // Auch wenn er rollt, ist der Tag mit dem Fokus ganz zu sehen und die Seite dahinter bleibt stehen.
                (0..12).for_each(|_| _ = zeichne(&ctx, &mut app, groesse, taste(egui::Key::Tab)));
                warte(&ctx, &mut app, groesse, Default::default());
                let tag = ctx.read_response(ctx.memory(|m| m.focused()).unwrap()).unwrap();
                assert!(vorher.contains_rect(tag.rect), "{name} bei {groesse}: {:?} in {vorher:?}", tag.rect);
                assert_eq!(klappe(), vorher);
                warte(&ctx, &mut app, groesse, taste(egui::Key::Escape));
                // Esc nimmt auch den Fokus weg.
                ctx.memory_mut(|m| m.request_focus(id));
            }
            assert!(gesehen >= 4, "{gesehen} bei {groesse}");
        }
    }

    #[test]
    fn grund_des_fehlers_steht_unter_dem_feld() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, e) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        (app.e, app.streng) = (e, true);
        app.e.datum = "31.02.27".into();
        app.e.termine[0].text.clear();
        app.e.termine[0].arbeit = "x:5".into();
        app.e.auslagen[0].preis = "53.50".into();
        app.e.auslagen.push(Auslage { km: "x".into(), ..Auslage::neu(Fahrt::Pkw) });
        let alle = warte(&ctx, &mut app, HOCH, Default::default());
        // Datum, Tätigkeit, Stunden und Minuten, Preis, Kilometer
        let gruende: Vec<_> = alle.iter().filter(|n| n.invalid().is_some()).map(|n| n.description().unwrap()).collect();
        assert_eq!(gruende.len(), 6, "{gruende:?}");
        for grund in gruende {
            assert!(
                alle.iter().any(|n| n.value().is_some_and(|text| text.ends_with(grund))),
                "„{grund}“ fehlt als Text"
            );
        }
    }

    #[test]
    fn falsche_eigene_angaben_werden_beim_speichern_genannt() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, _) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        app.seite = Seite::Daten;
        app.daten_speichern(&ctx);
        assert!(app.dialog.is_none() && app.status == "Gespeichert.");
        app.s.plz.clear();
        app.s.satz_m2 = "98.00".into();
        (app.s.email, app.s.ust_id, app.s.telefon) = ("erika".into(), "123456789".into(), "1".into());
        let rot = |app: &mut App| {
            let alle = warte(&ctx, app, HOCH, Default::default());
            alle.iter().filter(|n| n.invalid().is_some()).count()
        };
        // Leere Felder werden erst nach dem Speichern rot.
        assert_eq!(rot(&mut app), 4);
        app.daten_speichern(&ctx);
        assert!(matches!(&app.dialog, Some(Dialog::Hinweis(_, m, false)) if m.len() == 5));
        assert!(app.status.is_empty());
        app.dialog = None;
        assert_eq!(rot(&mut app), 5);
    }

    #[test]
    fn strg_s_speichert_die_eigenen_angaben() {
        let ctx = egui::Context::default();
        let (s, _) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        app.seite = Seite::Daten;
        app.s.name = "Erika Neu".into();
        let mut ein = taste(egui::Key::S);
        for e in &mut ein.events {
            let egui::Event::Key { modifiers, .. } = e else { continue };
            *modifiers = egui::Modifiers::COMMAND;
        }
        zeichne(&ctx, &mut app, HOCH, ein);
        assert_eq!((app.status.as_str(), ablage::daten_laden().0.name.as_str()), ("Gespeichert.", "Erika Neu"));
    }

    fn klicke(ctx: &egui::Context, app: &mut App, groesse: egui::Vec2, name: &str) {
        let ort = flaeche(&warte(ctx, app, groesse, Default::default()), name).expect(name).center();
        for pressed in [true, false] {
            let (button, modifiers) = (egui::PointerButton::Primary, egui::Modifiers::NONE);
            let klick = egui::Event::PointerButton { pos: ort, button, pressed, modifiers };
            let events = vec![egui::Event::PointerMoved(ort), klick];
            warte(ctx, app, groesse, egui::RawInput { events, ..Default::default() });
        }
    }

    #[test]
    fn entfernte_zeilen_lassen_sich_zurueckholen() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, e) = beispiel();
        let mut app = app_neu(&ctx, s, vec![]);
        app.e = e.clone();
        // Zweimal, wie bei einem Doppelklick aus Versehen
        klicke(&ctx, &mut app, HOCH, "Entfernen, Tätigkeit 1");
        klicke(&ctx, &mut app, HOCH, "Entfernen, Tätigkeit 1");
        assert_eq!(app.e.termine.len(), 1);
        klicke(&ctx, &mut app, HOCH, "Rückgängig");
        klicke(&ctx, &mut app, HOCH, "Rückgängig");
        assert!(app.e == e);
    }

    #[test]
    fn rueckgaengig_holt_nichts_aus_einer_anderen_rechnung() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-weg-{}-neu", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let ctx = egui::Context::default();
        let (s, e) = beispiel();
        let gespeichert = Eingabe { nummer: "2027-801".into(), ..e.clone() };
        let wege: [fn(&mut App, Eingabe); 4] = [
            |app, _| app.schreibe_rechnung(),
            |app, _| app.ausfuehren(Danach::Neu(Gericht::default())),
            |app, e| app.ausfuehren(Danach::Vorlage(Box::new(e))),
            |app, e| app.ausfuehren(Danach::Bearbeiten(Box::new(e), "x.pdf".into())),
        ];
        for (i, weg) in wege.into_iter().enumerate() {
            let mut app = app_neu(&ctx, Stammdaten { ordner: ordner.display().to_string(), ..s.clone() }, vec![]);
            app.e = gespeichert.clone();
            app.termine_weg.push((0, app.e.termine.remove(0)));
            app.auslagen_weg.push((0, app.e.auslagen.remove(0)));
            weg(&mut app, e.clone());
            assert!(app.termine_weg.is_empty() && app.auslagen_weg.is_empty(), "Weg {i}");
            assert!(i > 0 || matches!(app.dialog, Some(Dialog::Fertig(..))) && app.e == app.stand);
        }
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn bedienelemente_haben_eigene_namen() {
        use egui::accesskit::{Node, Role};
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, mut e) = beispiel();
        let gerichte = ["Landgericht", "Amtsgericht"].map(|n| Gericht { name: n.into(), ..e.gericht.clone() }).into();
        let liste = ["2027-001", "2027-002"]
            .map(|n| Eintrag::neu(format!("{n}.pdf").into(), Some(Eingabe { nummer: n.into(), ..e.clone() }), None))
            .into();
        e.auslagen = Fahrt::ALLE.into_iter().chain(Fahrt::ALLE).map(Auslage::neu).collect();
        let mut app = app_neu(&ctx, Stammdaten { gerichte, ..s }, liste);
        app.e = e;
        for (seite, jveg) in
            [(Seite::Rechnung, true), (Seite::Rechnung, false), (Seite::Liste, true), (Seite::Empfaenger, true)]
        {
            (app.seite, app.e.jveg) = (seite, jveg);
            warte(&ctx, &mut app, HOCH, Default::default());
            let bild = zeichne(&ctx, &mut app, HOCH, Default::default());
            let alle: std::collections::HashMap<_, _> =
                bild.platform_output.accesskit_update.unwrap().nodes.into_iter().collect();
            let name = |n: &Node| match n.label() {
                Some(name) => name.to_string(),
                None => n.labelled_by().iter().filter_map(|id| alle.get(id)?.value()).collect(),
            };
            let mut namen: Vec<_> = alle
                .values()
                .filter(|n| matches!(n.role(), Role::Button | Role::TextInput | Role::ComboBox))
                .map(name)
                .collect();
            namen.sort();
            for paar in namen.windows(2) {
                assert_ne!(paar[0], paar[1]);
            }
            assert!(!namen[0].is_empty() && namen.len() > 10, "{namen:?}");
        }
    }

    #[test]
    fn meldung_zum_ordner_passt_ins_kleine_fenster() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let mut app =
            app_neu(&ctx, Stammdaten { ordner: r"Q:\Ablage\Rechnungen".into(), ..Default::default() }, vec![]);
        (app.seite, app.ordner_unerreichbar) = (Seite::Liste, true);
        for groesse in [KLEIN, ENG] {
            for n in warte(&ctx, &mut app, groesse, Default::default()) {
                // Das Menüband darüber darf breiter sein.
                let breit = n.bounds().is_some_and(|r| r.x1 > groesse.x.into()) && n.value() != Some("Programm");
                assert!(!breit || n.role() != egui::accesskit::Role::Label, "{:?} bei {groesse}", n.value());
            }
        }
    }

    #[test]
    fn tabulatortaste_erreicht_die_felder_vor_der_fusszeile() {
        let ctx = egui::Context::default();
        aussehen(&ctx);
        ctx.enable_accesskit();
        let (s, _) = beispiel();
        let gerichte = vec![Gericht { name: "Landgericht".into(), ..Default::default() }];
        let mut app = app_neu(&ctx, Stammdaten { gerichte, ..s }, vec![]);
        let mut folge: Vec<&str> = vec![];
        for _ in 0..40 {
            let alle = warte(&ctx, &mut app, HOCH, taste(egui::Key::Tab));
            let fokus = ctx.read_response(ctx.memory(|m| m.focused()).unwrap()).unwrap().rect;
            folge
                .extend(["Empfänger suchen", "Rechnung erstellen"].iter().filter(|n| flaeche(&alle, n) == Some(fokus)));
        }
        assert_eq!(folge[..2], ["Empfänger suchen", "Rechnung erstellen"]);
    }
}
