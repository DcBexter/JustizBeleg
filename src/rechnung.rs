//! Eingaben, Berechnung (wahlweise nach JVEG) und Ausgabe als EN-16931-XML (Syntax CII).

use chrono::{Datelike, Days, Local, NaiveDate};
use rust_decimal::{Decimal, RoundingStrategy::MidpointAwayFromZero};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Stammdaten {
    pub name: String,
    pub zusatz: String,
    pub strasse: String,
    pub plz: String,
    pub ort: String,
    pub telefon: String,
    pub email: String,
    pub steuernummer: String,
    pub ust_id: String,
    pub iban: String,
    pub stundensatz: String,
    /// Stundensätze der Honorargruppen M2 und M3 (JVEG, Anlage 1 Teil 2).
    pub satz_m2: String,
    pub satz_m3: String,
    /// M2 und M3 sind einmal mit den gesetzlichen Sätzen ausgefüllt worden. Wer sie löscht, behält sie leer.
    pub saetze_vorbelegt: bool,
    pub zahlungsziel: String,
    pub ordner: String,
    pub letzte_nummer: String,
    /// Freie Abrechnung statt Vergütung nach JVEG.
    pub ohne_jveg: bool,
    pub gerichte: Vec<Gericht>,
    /// Schriftgröße als Faktor, 0 = noch nie geändert.
    pub zoom: f32,
    /// Dunkles oder helles Farbschema, `None` = wie im System eingestellt.
    pub dunkel: Option<bool>,
    #[serde(flatten)]
    pub update: rust_bausteine::update::Settings,
    /// Wie `update.off`. Diesen Namen lesen die Versionen bis 1.6.0, auch nach dem Zurückgehen.
    pub ohne_update_suche: bool,
    /// Die Einrichtung beim ersten Start ist durchlaufen oder übersprungen.
    pub eingerichtet: bool,
}

impl Stammdaten {
    pub fn saetze_vorbelegen(&mut self) {
        if !self.saetze_vorbelegt && self.satz_m2.trim().is_empty() && self.satz_m3.trim().is_empty() {
            (self.satz_m2, self.satz_m3) = ("98,00".into(), "131,00".into());
        }
        self.saetze_vorbelegt = true;
    }

    /// Alle eingetragenen Stundensätze mit ihrem Namen, jeder Betrag nur einmal.
    pub fn saetze(&self) -> Vec<(&'static str, &str)> {
        let m = |satz| if self.ohne_jveg { "" } else { satz };
        let (m2, m3) = (m(&self.satz_m2), m(&self.satz_m3));
        let doppelt = zahl(&self.stundensatz).is_ok_and(|x| [m2, m3].iter().any(|m| zahl(m) == Ok(x)));
        [("M2", m2), ("M3", m3), ("Anderer", if doppelt { "" } else { &self.stundensatz })]
            .into_iter()
            .map(|(name, satz)| (name, satz.trim()))
            .filter(|(_, satz)| !satz.is_empty() && zahl(satz).is_ok())
            .collect()
    }

    /// Der Satz für eine neue Rechnung. Bei mehreren bleibt er leer, damit keiner versehentlich stehen bleibt.
    pub fn satz_vorgabe(&self) -> String {
        match self.saetze()[..] {
            [(_, satz)] => satz.into(),
            _ => String::new(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Gericht {
    pub name: String,
    /// Manche Gerichte nennen statt einer Straße nur die Nummer der Geschäftsstelle.
    pub geschaeftsstelle: String,
    pub strasse: String,
    pub plz: String,
    pub ort: String,
    pub leitweg_id: String,
}

impl Gericht {
    /// Die Zeilen zwischen Name und Ort. Eine reine Nummer steht wie in Behördenbriefen als „- 108 -“ da.
    pub fn zeilen(&self) -> Vec<String> {
        let stelle = self.geschaeftsstelle.trim();
        let nummer = !stelle.is_empty() && stelle.chars().all(|c| c.is_ascii_digit());
        let stelle = if nummer { format!("- {stelle} -") } else { stelle.into() };
        [stelle, self.strasse.trim().into()].into_iter().filter(|z| !z.is_empty()).collect()
    }

    pub fn vollstaendig(&self) -> bool {
        !self.zeilen().is_empty() && [&self.name, &self.plz, &self.ort].iter().all(|w| !w.trim().is_empty())
    }
}

/// Eine Tätigkeit bei einem Termin.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Termin {
    pub datum: String,
    pub text: String,
    pub arbeit: String,
}

impl Termin {
    /// In vorausgefüllten Zeilen steht „am …“, bis dort das Datum eingetragen ist.
    pub fn tag_fehlt(&self) -> bool {
        self.text.contains("am …")
    }

    /// Dieselbe Tätigkeit für die nächste Rechnung: Tag und Zeit sind dann andere.
    pub fn als_vorlage(&self) -> Self {
        let worte: Vec<&str> = self.text.split(' ').map(|w| if datum(w).is_ok() { "…" } else { w }).collect();
        Self { datum: heute(), text: worte.join(" "), arbeit: String::new() }
    }

    pub fn neu(jveg: bool) -> Self {
        let text = if jveg { "Gerichtstermin am …" } else { "Termin" };
        Self { datum: heute(), text: text.into(), arbeit: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Default, PartialEq, Debug)]
pub enum Fahrt {
    Oeffentlich,
    Pkw,
    Fahrrad,
    /// Alles andere, etwa Parkgebühr oder Porto. Auch die Einträge aus Version 1.1.1 und älter.
    #[default]
    Andere,
}

impl Fahrt {
    pub const ALLE: [Self; 4] = [Self::Oeffentlich, Self::Pkw, Self::Fahrrad, Self::Andere];

    pub fn name(self) -> &'static str {
        match self {
            Self::Oeffentlich => "Öffentliche",
            Self::Pkw => "Pkw",
            Self::Fahrrad => "Fahrrad",
            Self::Andere => "Andere Auslage",
        }
    }
}

/// Euro je Kilometer mit dem eigenen Auto (§ 5 Abs. 2 Nr. 2 JVEG).
const KILOMETERSATZ: &str = "0,42";

/// Regelsatz der Umsatzsteuer in Prozent (§ 12 Abs. 1 UStG).
const REGELSATZ: u32 = 19;

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Auslage {
    pub art: Fahrt,
    pub text: String,
    /// Nur beim Pkw
    pub km: String,
    pub preis_km: String,
    /// Nur beim Fahrrad, leer = 0 €
    pub preis_rad: String,
    /// Nur noch in Rechnungen bis Version 1.1.1, siehe `Eingabe::fahrzeit_umziehen`.
    #[serde(skip_serializing)]
    pub zeit: String,
    pub preis: String,
    /// Im Preis bereits enthaltene USt (%), wird herausgerechnet.
    pub enthalten: u32,
    /// USt (%), die auf der Rechnung aufgeschlagen wird.
    pub ust: u32,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Eingabe {
    /// Vergütung nach JVEG: Rundung, Pflicht-Aktenzeichen und Hinweise auf die Paragrafen.
    pub jveg: bool,
    pub nummer: String,
    pub datum: String,
    pub aktenzeichen: String,
    pub gericht: Gericht,
    /// Satz über der Zeitaufstellung, darf leer sein. „…“ steht für `person`.
    pub einleitung: String,
    /// Auch ein noch leerer Einleitungstext wird zum Schreiben angeboten.
    pub eigener_text: bool,
    /// Über wen das Gutachten geht, im Wenfall („Herrn Beispiel“).
    pub person: String,
    pub stundensatz: String,
    pub termine: Vec<Termin>,
    /// Letzter Termin in der Sache: Zeit dieser Rechnung nach § 8 Abs. 2 JVEG aufrunden. `None` = noch nicht beantwortet.
    pub schluss: Option<bool>,
    /// Geschriebene Anschläge für die Schreibgebühr, leer = keine.
    pub zeichen: String,
    pub auslagen: Vec<Auslage>,
}

impl Auslage {
    pub fn neu(art: Fahrt) -> Self {
        Self { art, preis_km: KILOMETERSATZ.into(), enthalten: 0, ..Default::default() }
    }

    /// Eine Zeile ohne Angaben, mit so einer beginnt jede Rechnung.
    pub fn leer(&self) -> bool {
        match self.art {
            Fahrt::Oeffentlich | Fahrt::Andere => self.text.trim().is_empty() && self.preis.trim().is_empty(),
            // Wer Pkw oder Fahrrad auswählt, will die Fahrt auf der Rechnung haben.
            Fahrt::Pkw | Fahrt::Fahrrad => false,
        }
    }

    /// Enthaltene und berechnete USt (%). Nur bei anderen Auslagen frei wählbar.
    pub fn steuer(&self) -> (u32, u32) {
        match self.art {
            Fahrt::Oeffentlich => (7, REGELSATZ),
            Fahrt::Pkw | Fahrt::Fahrrad => (0, REGELSATZ),
            Fahrt::Andere => (self.enthalten, self.ust),
        }
    }
}

impl Default for Auslage {
    fn default() -> Self {
        Self {
            art: Fahrt::Andere,
            text: String::new(),
            km: String::new(),
            preis_km: String::new(),
            preis_rad: String::new(),
            zeit: String::new(),
            preis: String::new(),
            enthalten: 7,
            ust: REGELSATZ,
        }
    }
}

/// Eine übliche Rechnung für Gutachter mit ihrem Einleitungstext.
pub struct Art {
    pub name: &'static str,
    pub text: &'static str,
    pub taetigkeiten: &'static [&'static str],
}

const GUTACHTEN: &[&str] =
    &["Aktenstudium und Aktenauszug", "Exploration am …", "Ausarbeiten des Gutachtens (inkl. Korrekturen)"];
const VERHANDLUNG: &[&str] = &["Teilnahme an der Hauptverhandlung am …", "Hinfahrt", "Rückfahrt"];

pub const ARTEN: [Art; 4] = [
    Art {
        name: "Schriftliches Gutachten",
        text: "Für das Erstellen eines vorläufigen, schriftlichen Gutachtens über … erlaube ich mir, in Rechnung zu stellen:",
        taetigkeiten: GUTACHTEN,
    },
    Art {
        name: "Vorbereitung eines mündlichen Gutachtens",
        text: "Für die Vorbereitung eines mündlich zu erstattenden Sachverständigengutachtens über … erlaube ich mir, in Rechnung zu stellen:",
        taetigkeiten: GUTACHTEN,
    },
    Art {
        name: "Hauptverhandlung",
        text: "Für die Teilnahme an der Hauptverhandlung in obiger Sache erlaube ich mir, in Rechnung zu stellen:",
        taetigkeiten: VERHANDLUNG,
    },
    Art {
        name: "Hauptverhandlung mit mündlichem Gutachten",
        text: "Für die Teilnahme an der Hauptverhandlung in obiger Sache mit mündlicher Erstattung eines Sachverständigengutachtens erlaube ich mir, in Rechnung zu stellen:",
        taetigkeiten: VERHANDLUNG,
    },
];

impl Eingabe {
    pub fn art(&self) -> Option<&'static Art> {
        ARTEN.iter().find(|a| a.text == self.einleitung)
    }

    pub fn art_waehlen(&mut self, art: &Art) {
        self.einleitung = art.text.into();
        self.eigener_text = false;
        // Nur ersetzen, was noch niemand bearbeitet hat.
        let vorgabe = |t: &Termin| {
            t.arbeit.trim().is_empty()
                && (t.text == Termin::neu(true).text || ARTEN.iter().any(|a| a.taetigkeiten.contains(&t.text.as_str())))
        };
        if self.termine.iter().all(vorgabe) {
            let datum = self.termine.first().map_or_else(heute, |t| t.datum.clone());
            self.termine = art
                .taetigkeiten
                .iter()
                .map(|t| Termin { datum: datum.clone(), text: (*t).into(), ..Default::default() })
                .collect();
        }
    }

    pub fn person_fehlt(&self) -> bool {
        self.jveg && self.einleitung.contains('…') && self.person.trim().is_empty()
    }

    /// Der fertige Einleitungstext, leer ohne Vergütung nach JVEG.
    pub fn einleitungstext(&self) -> String {
        if self.jveg { self.einleitung.trim().replacen('…', self.person.trim(), 1) } else { String::new() }
    }

    /// Einleitungstext zum Bearbeiten: mit Namen, sobald einer eingetragen ist.
    pub fn einleitung_sichtbar(&self) -> String {
        if self.person.trim().is_empty() {
            self.einleitung.clone()
        } else {
            self.einleitung.replacen('…', &self.person, 1)
        }
    }

    /// Übernimmt eine Änderung am sichtbaren Text. Wer dort den Namen ändert, ändert `person`.
    pub fn einleitung_aendern(&mut self, neu: &str) {
        self.eigener_text = true;
        let Some((vor, nach)) = self.einleitung.split_once('…') else {
            self.einleitung = neu.into();
            return;
        };
        let name = if self.person.trim().is_empty() { "…" } else { &self.person };
        if let Some(person) = neu.strip_prefix(vor).and_then(|t| t.strip_suffix(nach)) {
            self.person = person.replace('…', "");
        } else if let Some(vor) = neu.strip_suffix(&format!("{name}{nach}")) {
            self.einleitung = format!("{vor}…{nach}");
        } else if let Some(nach) = neu.strip_prefix(&format!("{vor}{name}")) {
            self.einleitung = format!("{vor}…{nach}");
        } else {
            self.einleitung = neu.into();
        }
    }

    pub fn rundet(&self) -> bool {
        self.jveg && self.schluss == Some(true)
    }

    /// Alle Tätigkeiten am selben Tag? Dann steht das Datum nur einmal da.
    pub fn ein_tag(&self) -> bool {
        self.termine.windows(2).all(|t| t[0].datum.trim() == t[1].datum.trim())
    }

    pub fn hat_zeit(&self) -> bool {
        !self.termine.is_empty()
    }

    /// Bis Version 1.1.1 stand die Fahrzeit bei den Auslagen, jetzt ist sie eine Tätigkeit.
    pub fn fahrzeit_umziehen(mut self) -> Self {
        for a in &mut self.auslagen {
            if !a.zeit.trim().is_empty() {
                let datum = self.termine.last().map_or(&self.datum, |t| &t.datum).clone();
                self.termine.push(Termin { datum, text: a.text.clone(), arbeit: std::mem::take(&mut a.zeit) });
                if a.preis.trim().is_empty() {
                    a.text.clear();
                }
            }
        }
        self
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Zeit {
    pub erfasst: u32,
    pub abgerechnet: u32,
}

pub struct Position {
    pub name: String,
    pub detail: String,
    pub menge: Decimal,
    /// UN/ECE-Einheit: HUR Stunde, MIN Minute, C62 Stück
    pub einheit: &'static str,
    pub menge_text: String,
    pub preis: Decimal,
    /// Der Preis gilt für so viele Einheiten (60 bei Abrechnung in Minuten).
    pub preis_je: u32,
    pub ust: u32,
    pub netto: Decimal,
}

impl Position {
    /// Nur das Honorar wird nach Zeit abgerechnet.
    pub fn nach_zeit(&self) -> bool {
        matches!(self.einheit, "HUR" | "MIN")
    }
}

pub struct Steuer {
    pub satz: u32,
    pub basis: Decimal,
    pub betrag: Decimal,
}

pub struct Rechnung {
    pub datum: NaiveDate,
    /// Erster und letzter Tag der Leistung. Nach JVEG ohne: Dort steht der Tag, wo nötig, im Text der Tätigkeit.
    pub zeitraum: Option<(NaiveDate, NaiveDate)>,
    pub zeit: Option<Zeit>,
    pub positionen: Vec<Position>,
    pub steuern: Vec<Steuer>,
    pub netto: Decimal,
    pub steuer: Decimal,
    pub brutto: Decimal,
}

pub fn heute() -> String {
    datum_text(Local::now().date_naive())
}

pub fn datum_text(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

fn cent(d: Decimal) -> Decimal {
    d.round_dp_with_strategy(2, MidpointAwayFromZero)
}

pub fn datum(s: &str) -> Result<NaiveDate, String> {
    let t = s.trim();
    if t.is_empty() {
        return Err("Bitte ein Datum eintragen".into());
    }
    // Auch „5.1.27“ annehmen.
    let kurz = t.rsplit('.').next().is_some_and(|j| j.len() == 2);
    NaiveDate::parse_from_str(t, if kurz { "%d.%m.%y" } else { "%d.%m.%Y" })
        .ok()
        .filter(|d| (2000..2100).contains(&d.year()))
        .ok_or(format!("„{s}“ ist kein Datum (Beispiel: 15.01.2027)"))
}

/// Zeit als „Std:Min“ in Minuten; ein leerer Teil zählt als 0. Beide Teile kommen aus getrennten Feldern,
/// deshalb ist „1:5“ eindeutig 1 Std. 5 Min. und „0:90“ erlaubt.
pub fn minuten(s: &str) -> Result<u32, String> {
    if s.trim().is_empty() {
        return Ok(0);
    }
    let teil = |t: &str| {
        let t = t.trim();
        if t.is_empty() {
            Some(0)
        } else {
            t.parse::<u32>().ok().filter(|_| t.len() <= 3 && t.bytes().all(|b| b.is_ascii_digit()))
        }
    };
    s.split_once(':')
        .and_then(|(h, m)| Some(teil(h)? * 60 + teil(m)?))
        .ok_or("Bitte Stunden und Minuten als ganze Zahlen eingeben (Beispiel: 0 Std. 55 Min.)".into())
}

pub fn zeit_text(min: u32) -> String {
    format!("{}:{:02}", min / 60, min % 60)
}

/// Deutsche Zahl, z. B. „1.234,56“. Größer als 0.
pub fn zahl(s: &str) -> Result<Decimal, String> {
    if s.trim().is_empty() {
        return Err("Bitte eine Zahl eintragen".into());
    }
    let fehler = || format!("„{s}“ ist keine gültige Zahl (Beispiel: 12,50)");
    let t: String = s.chars().filter(|c| !c.is_whitespace() && *c != '€').collect();
    let (ganz, dezimal) = t.split_once(',').unwrap_or((&t, ""));
    // Punkte sind nur als Tausendertrennung erlaubt; „12.50“ wäre sonst 1250.
    let gruppen: Vec<&str> = ganz.split('.').collect();
    let gruppen_ok = gruppen.len() == 1 || (gruppen[0].len() <= 3 && gruppen[1..].iter().all(|g| g.len() == 3));
    let ziffern = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
    if !gruppen_ok
        || gruppen.iter().any(|g| g.is_empty() || !ziffern(g))
        || !ziffern(dezimal)
        || dezimal.len() > 4
        || ganz.len() > 11
    {
        return Err(fehler());
    }
    let d: Decimal = format!("{}.{}", gruppen.concat(), if dezimal.is_empty() { "0" } else { dezimal })
        .parse()
        .map_err(|_| fehler())?;
    if d > Decimal::ZERO { Ok(d) } else { Err(format!("„{s}“ muss größer als 0 sein")) }
}

/// 1234.5 → „1.234,50 €“. Ein Stundensatz darf mehr als zwei Nachkommastellen haben.
pub fn euro(d: Decimal) -> String {
    let d = d.normalize();
    let s = format!("{d:.*}", d.scale().max(2) as usize);
    let (ganz, dez) = s.split_once('.').unwrap_or((&s, "00"));
    let mut aus = String::new();
    for (i, c) in ganz.chars().enumerate() {
        if i > 0 && (ganz.len() - i).is_multiple_of(3) {
            aus.push('.');
        }
        aus.push(c);
    }
    format!("{aus},{dez} €")
}

/// Aufgerundet wird nur der letzte Termin in einer Sache, und zwar auf die nächste halbe Stunde.
/// Frühere Termine sind schon minutengenau abgerechnet und zählen nicht mit.
pub fn abrechnen(erfasst: u32, schluss: bool) -> Zeit {
    Zeit { erfasst, abgerechnet: if schluss { erfasst.next_multiple_of(30) } else { erfasst } }
}

/// Alle Tätigkeiten zusammen als eine Position. Die Tage der Termine kommen nach `tage`.
fn honorar(e: &Eingabe, tage: &mut Vec<NaiveDate>) -> Result<(Position, Zeit), String> {
    let satz = zahl(&e.stundensatz).map_err(|f| format!("Stundensatz: {f}"))?;
    let mut erfasst = 0;
    let mut details = vec![];
    for (i, t) in e.termine.iter().enumerate() {
        let hier = |f| format!("Tätigkeit {}: {f}", i + 1);
        if t.text.trim().is_empty() {
            return Err(hier("Es fehlt die Beschreibung".into()));
        }
        if e.jveg && t.tag_fehlt() {
            return Err(hier("Bitte „…“ durch das Datum ersetzen".into()));
        }
        let arbeit = minuten(&t.arbeit).map_err(hier)?;
        if arbeit == 0 {
            return Err(hier("Es fehlt noch die Zeit".into()));
        }
        erfasst += arbeit;
        let mut tag = String::new();
        if !e.jveg {
            let d = datum(&t.datum).map_err(hier)?;
            tage.push(d);
            tag = datum_text(d) + " ";
        }
        details.push(format!("{tag}{}: {} Std.", t.text.trim(), zeit_text(arbeit)));
    }
    let z = abrechnen(erfasst, e.rundet());
    details.push(format!("Zeitaufwand gesamt {} Std.", zeit_text(erfasst)));
    if e.rundet() {
        details.push(format!("abgerechnet nach § 8 Abs. 2 JVEG {} Std.", zeit_text(z.abgerechnet)));
    }
    // Glatte halbe Stunden als Stunden, sonst minutengenau: 55/60 Std. wäre nicht exakt darstellbar.
    let min = Decimal::from(z.abgerechnet);
    let glatt = z.abgerechnet.is_multiple_of(30);
    let position = Position {
        name: if e.jveg { "Honorar nach Zeitaufwand (§ 9 JVEG)" } else { "Honorar nach Zeitaufwand" }.into(),
        detail: details.join("; "),
        menge: if glatt { min / Decimal::from(60) } else { min },
        einheit: if glatt { "HUR" } else { "MIN" },
        menge_text: format!("{} Std.", zeit_text(z.abgerechnet)),
        preis: satz,
        preis_je: if glatt { 1 } else { 60 },
        ust: REGELSATZ,
        netto: cent(min * satz / Decimal::from(60)),
    };
    Ok((position, z))
}

/// Schreibgebühr aus der Zeichenzahl, auch „24.300“: 1,50 € je angefangene 1.000 Anschläge (§ 12 Abs. 1 Nr. 3 JVEG).
pub fn schreibgebuehr(zeichen: &str) -> Result<Position, String> {
    let t = zeichen.trim();
    let punkte_ok = t.split('.').skip(1).all(|g| g.len() == 3);
    let anzahl = t.replace('.', "").parse::<u32>().ok().filter(|n| punkte_ok && *n > 0);
    let tausend = Decimal::from(anzahl.ok_or("Bitte die Zahl der Zeichen eintragen (Beispiel: 24300)")?.div_ceil(1000));
    let preis = Decimal::new(150, 2);
    Ok(Position {
        name: "Schreibgebühr (§ 12 JVEG)".into(),
        detail: format!("{t} Zeichen, {} je angefangene 1.000 Zeichen", euro(preis)),
        menge: tausend,
        menge_text: tausend.to_string(),
        einheit: "C62",
        preis,
        preis_je: 1,
        ust: REGELSATZ,
        netto: cent(tausend * preis),
    })
}

/// Position aus einer Zeile bei „Fahrt und Auslagen“, falls dort ein Preis steht.
fn auslage(i: usize, a: &Auslage) -> Result<Option<Position>, String> {
    let hier = |f: String| format!("Fahrt und Auslagen, Zeile {}: {f}", i + 1);
    if a.leer() {
        return Ok(None);
    }
    let betrag = |wert: &str, was: &str| zahl(wert).map_err(|f| hier(format!("{was}: {f}")));
    let (enthalten, ust) = a.steuer();
    let einzeln = |name: &str, detail: String, netto: Decimal| Position {
        name: name.into(),
        detail,
        menge: Decimal::ONE,
        menge_text: "1".into(),
        einheit: "C62",
        preis: netto,
        preis_je: 1,
        ust,
        netto,
    };
    let p = match a.art {
        Fahrt::Pkw => {
            let km = betrag(&a.km, "Kilometer")?;
            let preis = betrag(&a.preis_km, "Preis je Kilometer")?;
            Position {
                menge: km,
                menge_text: format!("{} km", a.km.trim()),
                einheit: "KMT",
                preis,
                ..einzeln("Fahrt mit dem Pkw", String::new(), cent(km * preis))
            }
        }
        // Eine feste Pauschale gibt es im JVEG nicht, nur Ersatz für tatsächliche Kosten.
        // Ohne Kosten steht die Fahrt trotzdem da, weil ihre Zeit abgerechnet wird.
        Fahrt::Fahrrad => {
            let netto =
                if a.preis_rad.trim().is_empty() { Decimal::ZERO } else { cent(betrag(&a.preis_rad, "Preis")?) };
            return Ok(Some(einzeln("Fahrt mit dem Fahrrad", String::new(), netto)));
        }
        Fahrt::Oeffentlich | Fahrt::Andere => {
            let name = match (a.text.trim(), a.art) {
                ("", Fahrt::Oeffentlich) => "Fahrt mit öffentlichen Verkehrsmitteln",
                ("", _) => return Err(hier("Es fehlt die Bezeichnung".into())),
                (text, _) => text,
            };
            if a.preis.trim().is_empty() {
                return Err(hier("Es fehlt der Preis".into()));
            }
            let brutto = cent(betrag(&a.preis, "Preis")?);
            let netto = cent(brutto * Decimal::from(100) / Decimal::from(100 + enthalten));
            let detail = if enthalten == 0 {
                String::new()
            } else {
                format!("{} brutto, abzüglich {} enthaltener USt ({} %)", euro(brutto), euro(brutto - netto), enthalten)
            };
            einzeln(name, detail, netto)
        }
    };
    if p.netto.is_zero() {
        return Err(hier("Der Betrag ist 0,00 €".into()));
    }
    Ok(Some(p))
}

pub fn berechne(e: &Eingabe) -> Result<Rechnung, String> {
    let rdatum = datum(&e.datum).map_err(|f| format!("Rechnungsdatum: {f}"))?;
    let mut positionen = vec![];
    let mut zeit = None;
    let mut tage = vec![];

    if e.hat_zeit() {
        let (position, z) = honorar(e, &mut tage)?;
        positionen.push(position);
        zeit = Some(z);
    }
    if e.jveg && !e.zeichen.trim().is_empty() {
        positionen.push(schreibgebuehr(&e.zeichen).map_err(|f| format!("Schreibgebühr: {f}"))?);
    }
    for (i, a) in e.auslagen.iter().enumerate() {
        positionen.extend(auslage(i, a)?);
    }
    if positionen.is_empty() {
        return Err("Bitte mindestens eine Tätigkeit oder eine Auslage eintragen".into());
    }

    if positionen.iter().all(|p| p.netto.is_zero()) {
        return Err("Der Rechnungsbetrag ist 0,00 €".into());
    }

    let mut basen: BTreeMap<u32, Decimal> = BTreeMap::new();
    for p in &positionen {
        *basen.entry(p.ust).or_default() += p.netto;
    }
    let steuern: Vec<Steuer> = basen
        .into_iter()
        .rev()
        .map(|(satz, basis)| Steuer { satz, basis, betrag: cent(basis * Decimal::new(satz.into(), 2)) })
        .collect();
    let netto = steuern.iter().map(|s| s.basis).sum();
    let steuer = steuern.iter().map(|s| s.betrag).sum();
    Ok(Rechnung {
        datum: rdatum,
        zeitraum: (!e.jveg).then(|| {
            let tag = |t: Option<&NaiveDate>| t.copied().unwrap_or(rdatum);
            (tag(tage.iter().min()), tag(tage.iter().max()))
        }),
        zeit,
        positionen,
        steuern,
        netto,
        steuer,
        brutto: netto + steuer,
    })
}

fn kompakt(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect::<String>().to_uppercase()
}

/// Prüfziffer nach ISO 7064 Mod 97-10 (Buchstaben zählen als 10–35).
fn mod97_ok(s: &str) -> bool {
    s.chars().try_fold(0u32, |r, c| {
        let w = c.to_digit(36)?;
        Some((r * if w > 9 { 100 } else { 10 } + w) % 97)
    }) == Some(1)
}

pub fn iban_ok(s: &str) -> bool {
    let s = kompakt(s);
    s.is_ascii()
        && (15..=34).contains(&s.len())
        && (!s.starts_with("DE") || s.len() == 22)
        && mod97_ok(&format!("{}{}", &s[4..], &s[..4]))
}

/// Die Länderkennung vorne ist Pflicht (BR-CO-09), für Deutschland folgen neun Ziffern.
/// Ob es das Land gibt, wird nicht geprüft; fremde Nummern sind sonst je Land verschieden aufgebaut.
pub fn ust_id_ok(s: &str) -> bool {
    let s = kompakt(s);
    match s.strip_prefix("DE") {
        Some(nr) => nr.len() == 9 && nr.bytes().all(|b| b.is_ascii_digit()),
        None => s.bytes().take(2).all(|b| b.is_ascii_alphabetic()) && s.bytes().any(|b| b.is_ascii_digit()),
    }
}

pub fn leitweg_ok(s: &str) -> bool {
    let s = kompakt(s);
    let teile: Vec<&str> = s.split('-').collect();
    (2..=3).contains(&teile.len()) && teile.last().is_some_and(|p| p.len() == 2) && mod97_ok(&s.replace('-', ""))
}

pub fn mail_ok(s: &str) -> bool {
    let mail = s.trim();
    mail.split_once('@')
        .is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@') && !mail.contains(' '))
}

pub fn telefon_ok(s: &str) -> bool {
    s.chars().filter(char::is_ascii_digit).count() >= 3
}

/// Was unter „Meine Daten“ für eine gültige E-Rechnung fehlt oder falsch ist.
pub fn maengel_daten(s: &Stammdaten) -> Vec<String> {
    let mut m = vec![];
    for (wert, was) in [
        (&s.name, "Name"),
        (&s.strasse, "Straße"),
        (&s.plz, "PLZ"),
        (&s.ort, "Ort"),
        (&s.telefon, "Telefon"),
        (&s.email, "E-Mail"),
        (&s.iban, "IBAN"),
    ] {
        if wert.trim().is_empty() {
            m.push(format!("{was} fehlt"));
        }
    }
    if s.steuernummer.trim().is_empty() && s.ust_id.trim().is_empty() {
        m.push("Steuernummer oder USt-IdNr. fehlt".into());
    }
    if !s.ust_id.trim().is_empty() && !ust_id_ok(&s.ust_id) {
        m.push("Die USt-IdNr. ist ungültig (Beispiel: DE123456789)".into());
    }
    if !s.iban.trim().is_empty() && !iban_ok(&s.iban) {
        m.push("Die IBAN enthält einen Tippfehler".into());
    }
    if !s.email.trim().is_empty() && !mail_ok(&s.email) {
        m.push("Die E-Mail-Adresse ist ungültig".into());
    }
    if !s.telefon.trim().is_empty() && !telefon_ok(&s.telefon) {
        m.push("Die Telefonnummer ist ungültig".into());
    }
    if s.zahlungsziel.trim().parse::<u16>().is_err() {
        m.push("Zahlungsziel bitte als ganze Tage eingeben".into());
    }
    m
}

/// Alles, was außer den Beträgen für eine gültige E-Rechnung fehlt oder falsch ist.
pub fn maengel(s: &Stammdaten, e: &Eingabe) -> Vec<String> {
    let mut m: Vec<String> = maengel_daten(s).into_iter().map(|m| format!("Meine Daten: {m}")).collect();
    let g = &e.gericht;
    if e.nummer.trim().is_empty() {
        m.push("Rechnungsnummer fehlt".into());
    }
    if !g.vollstaendig() {
        m.push("Bitte einen Empfänger mit vollständiger Anschrift auswählen".into());
    }
    if e.person_fehlt() {
        m.push("Einleitungstext: Es fehlt noch, über wen das Gutachten geht".into());
    }
    if e.jveg && e.schluss.is_none() && e.hat_zeit() {
        m.push("Bitte auswählen, ob es der letzte Termin in dieser Sache ist".into());
    }
    if e.jveg && e.aktenzeichen.trim().is_empty() {
        m.push("Aktenzeichen fehlt".into());
    }
    if !g.leitweg_id.trim().is_empty() && !leitweg_ok(&g.leitweg_id) {
        m.push("Empfänger: Die Leitweg-ID enthält einen Tippfehler (Prüfziffer stimmt nicht)".into());
    }
    m
}

pub fn faellig(s: &Stammdaten, r: &Rechnung) -> NaiveDate {
    r.datum + Days::new(s.zahlungsziel.trim().parse().unwrap_or(30))
}

/// XRechnung verlangt eine Leitweg-ID; ohne sie entsteht das allgemeine Profil EN 16931.
pub fn ist_xrechnung(e: &Eingabe) -> bool {
    !e.gericht.leitweg_id.trim().is_empty()
}

fn esc(s: &str) -> String {
    let s: String = s.trim().chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn tag(d: NaiveDate) -> String {
    format!(r#"<udt:DateTimeString format="102">{}</udt:DateTimeString>"#, d.format("%Y%m%d"))
}

pub fn xml(s: &Stammdaten, e: &Eingabe, r: &Rechnung) -> String {
    let g = &e.gericht;
    let xr = ist_xrechnung(e);
    let leitweg = esc(&kompakt(&g.leitweg_id));
    let k_zeilen: String = ["LineOne", "LineTwo"]
        .iter()
        .zip(g.zeilen())
        .map(|(feld, z)| format!("<ram:{feld}>{}</ram:{feld}>", esc(&z)))
        .collect();
    let az = esc(&e.aktenzeichen);
    let notizen = [
        if e.jveg { format!("Vergütung nach JVEG, Aktenzeichen {}", e.aktenzeichen) } else { String::new() },
        e.einleitungstext(),
    ];

    let zeilen: String = r.positionen.iter().enumerate().map(|(i, p)| {
        let beschreibung = if p.detail.is_empty() { String::new() } else { format!("<ram:Description>{}</ram:Description>", esc(&p.detail)) };
        format!(r#"
    <ram:IncludedSupplyChainTradeLineItem>
      <ram:AssociatedDocumentLineDocument><ram:LineID>{nr}</ram:LineID></ram:AssociatedDocumentLineDocument>
      <ram:SpecifiedTradeProduct><ram:Name>{name}</ram:Name>{beschreibung}</ram:SpecifiedTradeProduct>
      <ram:SpecifiedLineTradeAgreement>
        <ram:NetPriceProductTradePrice><ram:ChargeAmount>{preis}</ram:ChargeAmount><ram:BasisQuantity unitCode="{einheit}">{je}</ram:BasisQuantity></ram:NetPriceProductTradePrice>
      </ram:SpecifiedLineTradeAgreement>
      <ram:SpecifiedLineTradeDelivery><ram:BilledQuantity unitCode="{einheit}">{menge}</ram:BilledQuantity></ram:SpecifiedLineTradeDelivery>
      <ram:SpecifiedLineTradeSettlement>
        <ram:ApplicableTradeTax><ram:TypeCode>VAT</ram:TypeCode><ram:CategoryCode>S</ram:CategoryCode><ram:RateApplicablePercent>{ust}</ram:RateApplicablePercent></ram:ApplicableTradeTax>
        <ram:SpecifiedTradeSettlementLineMonetarySummation><ram:LineTotalAmount>{netto:.2}</ram:LineTotalAmount></ram:SpecifiedTradeSettlementLineMonetarySummation>
      </ram:SpecifiedLineTradeSettlement>
    </ram:IncludedSupplyChainTradeLineItem>"#,
            nr = i + 1, name = esc(&p.name), preis = p.preis.normalize(), einheit = p.einheit, je = p.preis_je,
            menge = p.menge.normalize(), ust = p.ust, netto = p.netto)
    }).collect();

    let steuern: String = r.steuern.iter().map(|t| format!(r#"
      <ram:ApplicableTradeTax><ram:CalculatedAmount>{:.2}</ram:CalculatedAmount><ram:TypeCode>VAT</ram:TypeCode><ram:BasisAmount>{:.2}</ram:BasisAmount><ram:CategoryCode>S</ram:CategoryCode><ram:RateApplicablePercent>{}</ram:RateApplicablePercent></ram:ApplicableTradeTax>"#,
        t.betrag, t.basis, t.satz)).collect();

    let (lieferung, zeitraum) = r.zeitraum.map_or_else(Default::default, |(von, bis)| {
        let (von, bis) = (tag(von), tag(bis));
        (format!("\n      <ram:ActualDeliverySupplyChainEvent><ram:OccurrenceDateTime>{bis}</ram:OccurrenceDateTime></ram:ActualDeliverySupplyChainEvent>\n    "),
            format!("\n      <ram:BillingSpecifiedPeriod><ram:StartDateTime>{von}</ram:StartDateTime><ram:EndDateTime>{bis}</ram:EndDateTime></ram:BillingSpecifiedPeriod>"))
    });

    // BR-CO-26 verlangt ohne USt-IdNr. eine andere Verkäuferkennung: dafür dient die Steuernummer.
    let (kennung, ust_id) = if s.ust_id.trim().is_empty() {
        (format!("<ram:ID>{}</ram:ID>", esc(&s.steuernummer)), String::new())
    } else {
        (
            String::new(),
            format!(
                r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="VA">{}</ram:ID></ram:SpecifiedTaxRegistration>"#,
                esc(&kompakt(&s.ust_id))
            ),
        )
    };
    let steuernr = if s.steuernummer.trim().is_empty() {
        String::new()
    } else {
        format!(
            r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="FC">{}</ram:ID></ram:SpecifiedTaxRegistration>"#,
            esc(&s.steuernummer)
        )
    };

    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100" xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">
  <rsm:ExchangedDocumentContext>{prozess}
    <ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>{profil}</ram:ID></ram:GuidelineSpecifiedDocumentContextParameter>
  </rsm:ExchangedDocumentContext>
  <rsm:ExchangedDocument>
    <ram:ID>{nummer}</ram:ID>
    <ram:TypeCode>380</ram:TypeCode>
    <ram:IssueDateTime>{datum}</ram:IssueDateTime>{notiz}
  </rsm:ExchangedDocument>
  <rsm:SupplyChainTradeTransaction>{zeilen}
    <ram:ApplicableHeaderTradeAgreement>{referenz}
      <ram:SellerTradeParty>{kennung}
        <ram:Name>{v_name}</ram:Name>
        <ram:DefinedTradeContact>
          <ram:PersonName>{v_name}</ram:PersonName>
          <ram:TelephoneUniversalCommunication><ram:CompleteNumber>{tel}</ram:CompleteNumber></ram:TelephoneUniversalCommunication>
          <ram:EmailURIUniversalCommunication><ram:URIID>{mail}</ram:URIID></ram:EmailURIUniversalCommunication>
        </ram:DefinedTradeContact>
        <ram:PostalTradeAddress><ram:PostcodeCode>{v_plz}</ram:PostcodeCode><ram:LineOne>{v_str}</ram:LineOne><ram:CityName>{v_ort}</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress>
        <ram:URIUniversalCommunication><ram:URIID schemeID="EM">{mail}</ram:URIID></ram:URIUniversalCommunication>
        {steuernr}{ust_id}
      </ram:SellerTradeParty>
      <ram:BuyerTradeParty>
        <ram:Name>{k_name}</ram:Name>
        <ram:PostalTradeAddress><ram:PostcodeCode>{k_plz}</ram:PostcodeCode>{k_zeilen}<ram:CityName>{k_ort}</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress>{k_adresse}
      </ram:BuyerTradeParty>{bezug}
    </ram:ApplicableHeaderTradeAgreement>
    <ram:ApplicableHeaderTradeDelivery>{lieferung}</ram:ApplicableHeaderTradeDelivery>
    <ram:ApplicableHeaderTradeSettlement>
      <ram:PaymentReference>{nummer}</ram:PaymentReference>
      <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>
      <ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>58</ram:TypeCode><ram:PayeePartyCreditorFinancialAccount><ram:IBANID>{iban}</ram:IBANID><ram:AccountName>{v_name}</ram:AccountName></ram:PayeePartyCreditorFinancialAccount></ram:SpecifiedTradeSettlementPaymentMeans>{steuern}{zeitraum}
      <ram:SpecifiedTradePaymentTerms><ram:DueDateDateTime>{faellig}</ram:DueDateDateTime></ram:SpecifiedTradePaymentTerms>
      <ram:SpecifiedTradeSettlementHeaderMonetarySummation>
        <ram:LineTotalAmount>{netto:.2}</ram:LineTotalAmount>
        <ram:TaxBasisTotalAmount>{netto:.2}</ram:TaxBasisTotalAmount>
        <ram:TaxTotalAmount currencyID="EUR">{steuer:.2}</ram:TaxTotalAmount>
        <ram:GrandTotalAmount>{brutto:.2}</ram:GrandTotalAmount>
        <ram:DuePayableAmount>{brutto:.2}</ram:DuePayableAmount>
      </ram:SpecifiedTradeSettlementHeaderMonetarySummation>
    </ram:ApplicableHeaderTradeSettlement>
  </rsm:SupplyChainTradeTransaction>
</rsm:CrossIndustryInvoice>
"#,
        prozess = if xr {
            "\n    <ram:BusinessProcessSpecifiedDocumentContextParameter><ram:ID>urn:fdc:peppol.eu:2017:poacc:billing:01:1.0</ram:ID></ram:BusinessProcessSpecifiedDocumentContextParameter>"
        } else {
            ""
        },
        profil = if xr {
            "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0"
        } else {
            "urn:cen.eu:en16931:2017"
        },
        referenz = if xr { format!("<ram:BuyerReference>{leitweg}</ram:BuyerReference>") } else { String::new() },
        k_adresse = if xr {
            format!(
                r#"<ram:URIUniversalCommunication><ram:URIID schemeID="0204">{leitweg}</ram:URIID></ram:URIUniversalCommunication>"#
            )
        } else {
            String::new()
        },
        notiz = notizen
            .iter()
            .filter(|n| !n.is_empty())
            .map(|n| format!("\n    <ram:IncludedNote><ram:Content>{}</ram:Content></ram:IncludedNote>", esc(n)))
            .collect::<String>(),
        bezug = if az.is_empty() {
            String::new()
        } else {
            format!(
                "\n      <ram:BuyerOrderReferencedDocument><ram:IssuerAssignedID>{az}</ram:IssuerAssignedID></ram:BuyerOrderReferencedDocument>"
            )
        },
        nummer = esc(&e.nummer),
        datum = tag(r.datum),
        v_name = esc(&s.name),
        tel = esc(&s.telefon),
        mail = esc(&s.email),
        v_plz = esc(&s.plz),
        v_str = esc(&s.strasse),
        v_ort = esc(&s.ort),
        k_name = esc(&g.name),
        k_plz = esc(&g.plz),
        k_ort = esc(&g.ort),
        iban = kompakt(&s.iban),
        faellig = tag(faellig(s, r)),
        netto = r.netto,
        steuer = r.steuer,
        brutto = r.brutto
    )
}

/// Nummern mit dem Jahr am Ende, etwa „001/27“: Hochgezählt wird vorne.
fn nummer_vor_jahr(s: &str, jahr: i32) -> Option<String> {
    let (vorne, hinten) = s.split_once('/')?;
    let (n, j) = (vorne.parse::<u64>().ok()?, hinten.parse::<i32>().ok()?);
    let altes_jahr = match hinten.len() {
        2 => 2000 + j,
        4 => j,
        _ => return None,
    };
    let ist_jahr = |j: i32| (2000..=jahr + 1).contains(&j);
    // Steht vorne schon das Jahr (2027/01), zählt die Zahl dahinter.
    if !ist_jahr(altes_jahr) || vorne.parse().is_ok_and(ist_jahr) {
        return None;
    }
    let (n, neues_jahr) = if altes_jahr < jahr { (1, jahr) } else { (n.saturating_add(1), altes_jahr) };
    let neues_jahr = if hinten.len() == 2 { neues_jahr % 100 } else { neues_jahr };
    Some(format!("{n:0b$}/{neues_jahr:02}", b = vorne.len()))
}

/// Erhöht die letzte Zahl: „2027-009“ → „2027-010“. Beginnt die Nummer mit einem vergangenen Jahr,
/// geht es im neuen Jahr wieder bei 1 los. Ohne brauchbare Vorgabe: „2027-001“.
pub fn naechste_nummer(s: &str, jahr: i32) -> String {
    let s = s.trim();
    if let Some(n) = nummer_vor_jahr(s, jahr) {
        return n;
    }
    let start = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    match s[start..].parse::<u64>() {
        Ok(n) => {
            let breite = s.len() - start;
            let altes_jahr =
                s[..start].get(..4).and_then(|j| j.parse::<i32>().ok()).filter(|j| (2000..jahr).contains(j));
            match altes_jahr {
                Some(_) => format!("{jahr}{}{:0breite$}", &s[4..start], 1),
                None => format!("{}{:0breite$}", &s[..start], n.saturating_add(1)),
            }
        }
        Err(_) => format!("{jahr}-001"),
    }
}

/// Erfundene Beispieldaten für Tests und `--selftest`.
pub fn beispiel() -> (Stammdaten, Eingabe) {
    let t = |s: &str| s.to_string();
    let s = Stammdaten {
        name: t("Dr. Erika Mustermann"),
        zusatz: t("Sachverständige für Prüfwesen & Übungsfälle"),
        strasse: t("Beispielstraße 1"),
        plz: t("12345"),
        ort: t("Musterstädt"),
        telefon: t("+49 30 1234567"),
        email: t("erika@example.org"),
        steuernummer: t("12/345/67890"),
        iban: t("DE02 1203 0000 0000 2020 51"),
        stundensatz: t("120,00"),
        zahlungsziel: t("30"),
        ..Default::default()
    };
    let termin = |datum: &str, text: &str, arbeit: &str| Termin { datum: t(datum), text: t(text), arbeit: t(arbeit) };
    let e = Eingabe {
        jveg: true,
        nummer: t("2027-001"),
        datum: t("20.01.2027"),
        aktenzeichen: t("12 O 345/26"),
        gericht: Gericht {
            name: t("Landgericht Musterstädt"),
            geschaeftsstelle: String::new(),
            strasse: t("Gerichtsplatz 1"),
            plz: t("12345"),
            ort: t("Musterstädt"),
            leitweg_id: t("04011000-1234512345-06"),
        },
        eigener_text: false,
        einleitung: String::new(),
        person: String::new(),
        stundensatz: t("120,00"),
        termine: vec![
            termin("12.01.2027", "Gerichtstermin", "0:35"),
            termin("19.01.2027", "Gerichtstermin", "0:45"),
            termin("19.01.2027", "Hin- und Rückfahrt", "0:40"),
        ],
        schluss: Some(true),
        zeichen: String::new(),
        auslagen: vec![
            Auslage { text: t("Bahnfahrt Hin- und Rückfahrt"), preis: t("53,50"), ..Default::default() },
            Auslage { text: t("Parkgebühr"), preis: t("35,70"), enthalten: 0, ..Default::default() },
        ],
    };
    (s, e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dez(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn nur_letzter_termin_wird_gerundet() {
        let ab = |erfasst, schluss| abrechnen(erfasst, schluss).abgerechnet;
        assert_eq!((ab(55, false), ab(215, false)), (55, 215));
        assert_eq!((ab(55, true), ab(60, true), ab(61, true), ab(90, true), ab(91, true)), (60, 60, 90, 90, 120));
        assert_eq!(ab(215, true), 240); // 3:35 → 4:00
        assert_eq!(ab(470, true), 480); // 7:50 → 8:00
    }

    #[test]
    fn beispielrechnung() {
        let (_, mut e) = beispiel();
        let r = berechne(&e).unwrap();
        // 2,0 Std. × 120 = 240,00; 53,50/1,07 = 50,00; Parkgebühr 35,70
        assert_eq!((r.netto, r.steuer, r.brutto), (dez("325.70"), dez("61.88"), dez("387.58")));

        assert!(!e.ein_tag());
        e.schluss = Some(false);
        e.termine.truncate(1);
        assert!(e.ein_tag());
        // Leere Zeile zählt nicht, ein Betrag ohne Bezeichnung ist ein Fehler.
        e.auslagen.push(Auslage::default());
        let mut ohne_text = e.clone();
        ohne_text.auslagen[2].preis = "5".into();
        assert!(berechne(&ohne_text).is_err());
        let mut ohne_preis = e.clone();
        ohne_preis.auslagen[2].text = "Porto".into();
        assert!(berechne(&ohne_preis).is_err());
        e.termine[0].arbeit = "0:55".into();
        e.auslagen[0].ust = 7;
        let r = berechne(&e).unwrap();
        assert_eq!(
            (r.positionen[0].menge, r.positionen[0].einheit, r.positionen[0].netto),
            (dez("55"), "MIN", dez("110.00"))
        );
        let s: Vec<_> = r.steuern.iter().map(|s| (s.satz, s.basis, s.betrag)).collect();
        assert_eq!(s, [(19, dez("145.70"), dez("27.68")), (7, dez("50.00"), dez("3.50"))]);
    }

    #[test]
    fn ohne_jveg_kein_runden_und_kein_aktenzeichen() {
        let (s, mut e) = beispiel();
        e.termine[1].arbeit = "0:20".into(); // 0:55 + 0:40 = 1:35
        assert_eq!(berechne(&e).unwrap().zeit.unwrap().abgerechnet, 120);
        e.jveg = false;
        e.aktenzeichen.clear();
        assert!(maengel(&s, &e).is_empty());
        let r = berechne(&e).unwrap();
        assert_eq!(r.zeit.unwrap().abgerechnet, 95);
        let x = xml(&s, &e, &r);
        assert!(!x.contains("JVEG, Akten") && !x.contains("§ 8") && !x.contains("§ 9") && !x.contains("BuyerOrder"));
    }

    #[test]
    fn fahrt_je_verkehrsmittel() {
        let (_, mut e) = beispiel();
        let bahn = Auslage { preis: "27,80".into(), ..Auslage::neu(Fahrt::Oeffentlich) };
        let auto = Auslage { km: "84,5".into(), ..Auslage::neu(Fahrt::Pkw) };
        e.auslagen = vec![Auslage::neu(Fahrt::Oeffentlich), bahn, auto, Auslage::neu(Fahrt::Fahrrad)];
        let r = berechne(&e).unwrap();
        let p: Vec<_> =
            r.positionen[1..].iter().map(|p| (p.name.as_str(), p.menge_text.as_str(), p.netto, p.ust)).collect();
        assert_eq!(
            p,
            [
                ("Fahrt mit öffentlichen Verkehrsmitteln", "1", dez("25.98"), 19),
                ("Fahrt mit dem Pkw", "84,5 km", dez("35.49"), 19),
                ("Fahrt mit dem Fahrrad", "1", dez("0"), 19),
            ]
        );
        // Pkw ohne Kilometer ist ein Fehler, das Fahrrad allein ergibt keine Rechnung.
        e.auslagen = vec![Auslage::neu(Fahrt::Pkw)];
        assert!(berechne(&e).is_err());
        (e.auslagen, e.termine) = (vec![Auslage::neu(Fahrt::Fahrrad)], vec![]);
        assert!(berechne(&e).is_err());
        // Tatsächliche Kosten, etwa für ein Leihrad
        e.auslagen[0].preis_rad = "4,50".into();
        assert_eq!(berechne(&e).unwrap().netto, dez("4.50"));
        e.auslagen[0].preis_rad = "viel".into();
        assert!(berechne(&e).is_err());
    }

    #[test]
    fn schreibgebuehr_je_angefangene_tausend() {
        for (zeichen, netto) in [("1", "1.50"), ("1000", "1.50"), ("1001", "3.00"), ("24.300", "37.50")] {
            assert_eq!(schreibgebuehr(zeichen).unwrap().netto, dez(netto), "{zeichen}");
        }
        for falsch in ["0", "24,3", "24.3", "viele", "-5"] {
            assert!(schreibgebuehr(falsch).is_err(), "{falsch}");
        }
        let (_, mut e) = beispiel();
        let vorher = berechne(&e).unwrap().netto;
        e.zeichen = "24300".into();
        assert_eq!(berechne(&e).unwrap().netto, vorher + dez("37.50"));
    }

    #[test]
    fn eigener_einleitungstext() {
        let mut e = Eingabe { jveg: true, ..Default::default() };
        e.art_waehlen(&ARTEN[0]);
        assert!(e.art().is_some() && !e.eigener_text);
        // Text ganz gelöscht: Das Feld bleibt zum Schreiben da.
        e.einleitung_aendern("");
        assert!(e.art().is_none() && e.eigener_text && e.einleitungstext().is_empty());
        e.einleitung_aendern("Für die Exploration berechne ich:");
        assert_eq!(e.einleitungstext(), "Für die Exploration berechne ich:");
    }

    #[test]
    fn name_und_einleitungstext_bleiben_gleich() {
        let mut e = Eingabe { jveg: true, einleitung: "Gutachten über … in Rechnung:".into(), ..Default::default() };
        // Im Text getippt, Zeichen für Zeichen, auch mit Leerzeichen am Ende
        for (neu, person) in [("…H", "H"), ("Herrn", "Herrn"), ("Herrn ", "Herrn "), ("Herrn R", "Herrn R")] {
            e.einleitung_aendern(&format!("Gutachten über {neu} in Rechnung:"));
            assert_eq!(e.person, person);
        }
        // Im Feld getippt
        e.person = "Frau Beispiel".into();
        assert_eq!(e.einleitung_sichtbar(), "Gutachten über Frau Beispiel in Rechnung:");
        // Text davor und danach geändert: Der Name bleibt verbunden.
        e.einleitung_aendern("Attest über Frau Beispiel in Rechnung:");
        e.einleitung_aendern("Attest über Frau Beispiel berechnet:");
        assert_eq!((e.einleitung.as_str(), e.person.as_str()), ("Attest über … berechnet:", "Frau Beispiel"));
        assert_eq!(e.einleitungstext(), "Attest über Frau Beispiel berechnet:");
        // Name gelöscht: Der Platzhalter kommt zurück.
        e.einleitung_aendern("Attest über  berechnet:");
        assert_eq!(e.einleitung_sichtbar(), "Attest über … berechnet:");
        assert!(e.person_fehlt());
        // Alles neu geschrieben
        e.einleitung_aendern("Eigener Text");
        assert_eq!(e.einleitungstext(), "Eigener Text");
    }

    #[test]
    fn datum_steht_in_der_taetigkeit() {
        let (_, mut e) = beispiel();
        e.termine[0].text = "Exploration am …".into();
        assert!(berechne(&e).is_err());
        e.termine[0].text = "Exploration am 12.01.2027".into();
        assert!(berechne(&e).is_ok());
        assert_eq!(e.termine[0].als_vorlage().text, "Exploration am …");
        assert_eq!(e.termine[2].als_vorlage().text, "Hin- und Rückfahrt");
    }

    #[test]
    fn alte_fahrzeit_bleibt_erhalten() {
        let alt = r#"{"datum":"20.01.2027","stundensatz":"120","termine":[{"datum":"12.01.2027","text":"Termin","arbeit":"0:35"}],
            "auslagen":[{"text":"Bahn","zeit":"0:20","preis":"53,50"},{"text":"Rückweg","zeit":"0:10","preis":""}]}"#;
        let e = serde_json::from_str::<Eingabe>(alt).unwrap().fahrzeit_umziehen();
        let r = berechne(&e).unwrap();
        assert_eq!((r.zeit.unwrap().erfasst, r.positionen.len()), (65, 2));
        assert!(e.termine.iter().all(|t| t.datum == "12.01.2027") && e.clone().fahrzeit_umziehen() == e);
    }

    #[test]
    fn art_fuellt_nur_unbearbeitetes() {
        let (s, mut e) = beispiel();
        let x = |e: &Eingabe| xml(&s, e, &berechne(e).unwrap());
        assert_eq!(x(&e).matches("IncludedNote>").count(), 2);
        // Eingetragene Zeiten und die Antwort zum letzten Termin bleiben stehen.
        e.art_waehlen(&ARTEN[0]);
        assert_eq!((e.termine[0].text.as_str(), e.schluss), ("Gerichtstermin", Some(true)));
        assert_eq!(maengel(&s, &e).len(), 1);
        e.person = "Frau <Beispiel>".into();
        assert!(maengel(&s, &e).is_empty() && x(&e).contains("Gutachtens über Frau &lt;Beispiel&gt; erlaube"));
        // Eine frische Rechnung bekommt die üblichen Tätigkeiten, auch beim Wechsel der Art.
        e.termine = vec![Termin::neu(true)];
        e.art_waehlen(&ARTEN[0]);
        assert_eq!(e.termine.len(), 3);
        e.art_waehlen(&ARTEN[2]);
        assert_eq!((e.termine[0].text.as_str(), e.schluss), ("Teilnahme an der Hauptverhandlung am …", Some(true)));
        e.jveg = false;
        assert!(e.einleitungstext().is_empty());
    }

    #[test]
    fn geschaeftsstelle_statt_strasse() {
        let (s, mut e) = beispiel();
        e.gericht.geschaeftsstelle = "108".into();
        let x = |e: &Eingabe| xml(&s, e, &berechne(e).unwrap());
        assert!(
            x(&e)
                .contains("<ram:LineOne>- 108 -</ram:LineOne><ram:LineTwo>Gerichtsplatz 1</ram:LineTwo><ram:CityName>")
        );
        e.gericht.strasse.clear();
        assert!(x(&e).contains("<ram:LineOne>- 108 -</ram:LineOne><ram:CityName>") && maengel(&s, &e).is_empty());
        e.gericht.geschaeftsstelle.clear();
        assert_eq!(maengel(&s, &e).len(), 1);
    }

    #[test]
    fn gesetzliche_saetze_nur_einmal_vorbelegt() {
        let mut s = Stammdaten { stundensatz: "120,00".into(), ..Default::default() };
        s.saetze_vorbelegen();
        assert_eq!((s.satz_m2.as_str(), s.satz_m3.as_str(), s.stundensatz.as_str()), ("98,00", "131,00", "120,00"));
        (s.satz_m2, s.satz_m3) = Default::default();
        s.saetze_vorbelegen();
        assert!(s.satz_m2.is_empty() && s.satz_m3.is_empty());
        let mut s = Stammdaten { satz_m3: "120,00".into(), ..Default::default() };
        s.saetze_vorbelegen();
        assert_eq!((s.satz_m2.as_str(), s.satz_m3.as_str()), ("", "120,00"));
    }

    #[test]
    fn stundensatz_nur_vorgegeben_wenn_eindeutig() {
        let mut s = Stammdaten { satz_m3: "131,00".into(), ..Default::default() };
        assert_eq!(s.satz_vorgabe(), "131,00");
        s.satz_m2 = "98,00".into();
        assert_eq!((s.satz_vorgabe().as_str(), s.saetze()), ("", vec![("M2", "98,00"), ("M3", "131,00")]));
        s.stundensatz = "131".into();
        assert_eq!(s.saetze().len(), 2);
        s.stundensatz = "120,00".into();
        assert_eq!(s.saetze().len(), 3);
        s.ohne_jveg = true;
        assert_eq!(s.satz_vorgabe(), "120,00");
    }

    #[test]
    fn eingaben() {
        assert_eq!(zahl("1.234,56 €"), Ok(dez("1234.56")));
        assert_eq!(zahl("0,42"), Ok(dez("0.42")));
        for falsch in ["12.50", "1.23,4", "", ",5", "-3", "0", "abc", "1,2,3", "1e5"] {
            assert!(zahl(falsch).is_err(), "{falsch}");
        }
        assert_eq!((minuten("0:55"), minuten("12:05"), minuten("")), (Ok(55), Ok(725), Ok(0)));
        assert_eq!((minuten("1:5"), minuten(":30"), minuten("2:"), minuten("0:90")), (Ok(65), Ok(30), Ok(120), Ok(90)));
        for falsch in ["2", "1,5:", "0:5a", "-1:00", "+1:00", "1:2:3"] {
            assert!(minuten(falsch).is_err(), "{falsch}");
        }
        assert!(
            datum("31.02.2027").is_err()
                && datum("1.1.277").is_err()
                && datum("1.1.2027") == datum("01.01.27")
                && datum("1.1.27").is_ok()
        );
        assert_eq!(
            [euro(dez("1234567.5")), euro(dez("120.1250")), euro(dez("85"))],
            ["1.234.567,50 €", "120,125 €", "85,00 €"]
        );
        for (alt, neu) in [
            ("2027-009", "2027-010"),
            ("001/27", "002/27"),
            ("099/26", "001/27"),
            ("9/2027", "10/2027"),
            ("001/28", "002/28"),
            ("2027/01", "2027/02"),
            ("12/34", "12/35"),
            ("2026-117", "2027-001"),
            ("2026/R-9", "2027/R-1"),
            ("117", "118"),
            ("G 2026-99", "G 2026-100"),
            ("", "2027-001"),
            ("abc", "2027-001"),
        ] {
            assert_eq!(naechste_nummer(alt, 2027), neu, "{alt}");
        }
    }

    #[test]
    fn halber_cent_wird_kaufmaennisch_gerundet() {
        // Jeder Betrag liegt genau auf der Hälfte. Zur geraden Ziffer gerundet, wäre jeder einen Cent kleiner.
        let e = Eingabe {
            datum: "20.01.2027".into(),
            stundensatz: "0,30".into(),
            termine: vec![Termin { datum: "20.01.2027".into(), text: "Termin".into(), arbeit: "0:01".into() }],
            auslagen: vec![
                Auslage { km: "0,5".into(), preis_km: "0,25".into(), ..Auslage::neu(Fahrt::Pkw) },
                Auslage { text: "Porto".into(), preis: "1,50".into(), enthalten: 0, ust: 7, ..Default::default() },
            ],
            ..Default::default()
        };
        let r = berechne(&e).unwrap();
        let netto: Vec<_> = r.positionen.iter().map(|p| p.netto).collect();
        // 0,005 und 0,125, dazu 7 % aus 1,50 = 0,105
        assert_eq!((netto, r.steuern[1].betrag), (vec![dez("0.01"), dez("0.13"), dez("1.50")], dez("0.11")));
    }

    #[test]
    fn maengel_nennen_die_ursache() {
        let (s, e) = beispiel();
        assert_eq!(maengel(&s, &e), Vec::<String>::new());
        type Aenderung = fn(&mut Stammdaten, &mut Eingabe);
        let faelle: [(Aenderung, &str); 17] = [
            (|s, _| s.name.clear(), "Meine Daten: Name fehlt"),
            (|s, _| s.telefon.clear(), "Meine Daten: Telefon fehlt"),
            (|s, _| s.email = " ".into(), "Meine Daten: E-Mail fehlt"),
            (|s, _| s.iban.clear(), "Meine Daten: IBAN fehlt"),
            (|_, e| e.nummer.clear(), "Rechnungsnummer fehlt"),
            (|_, e| e.gericht.ort.clear(), "Bitte einen Empfänger mit vollständiger Anschrift auswählen"),
            (|_, e| e.art_waehlen(&ARTEN[0]), "Einleitungstext: Es fehlt noch, über wen das Gutachten geht"),
            (|_, e| e.schluss = None, "Bitte auswählen, ob es der letzte Termin in dieser Sache ist"),
            (|_, e| e.aktenzeichen.clear(), "Aktenzeichen fehlt"),
            (|s, _| s.steuernummer.clear(), "Meine Daten: Steuernummer oder USt-IdNr. fehlt"),
            (|s, _| s.ust_id = "123456788".into(), "Meine Daten: Die USt-IdNr. ist ungültig (Beispiel: DE123456789)"),
            (|s, _| s.iban = "DE03 1203 0000 0000 2020 51".into(), "Meine Daten: Die IBAN enthält einen Tippfehler"),
            (|s, _| s.email = "erika@example".into(), "Meine Daten: Die E-Mail-Adresse ist ungültig"),
            (|s, _| s.telefon = "12".into(), "Meine Daten: Die Telefonnummer ist ungültig"),
            (|s, _| s.zahlungsziel = "1 Monat".into(), "Meine Daten: Zahlungsziel bitte als ganze Tage eingeben"),
            (|s, _| s.zahlungsziel.clear(), "Meine Daten: Zahlungsziel bitte als ganze Tage eingeben"),
            (
                |_, e| e.gericht.leitweg_id = "04011000-1234512345-07".into(),
                "Empfänger: Die Leitweg-ID enthält einen Tippfehler (Prüfziffer stimmt nicht)",
            ),
        ];
        for (aendern, mangel) in faelle {
            let (mut s, mut e) = (s.clone(), e.clone());
            aendern(&mut s, &mut e);
            assert_eq!(maengel(&s, &e), [mangel]);
        }
        assert!(!iban_ok("ÄÖÜ") && !iban_ok("DE"));
    }

    #[test]
    fn mail_telefon_und_faelligkeit() {
        for (mail, ok) in [
            (" erika@example.org ", true),
            ("erika@post.example.org", true),
            ("erika", false),
            ("@example.org", false),
            ("erika@example", false),
            ("erika@a@example.org", false),
            ("erika muster@example.org", false),
        ] {
            assert_eq!(mail_ok(mail), ok, "{mail}");
        }
        for (telefon, ok) in [("110", true), ("+49 30 1234567", true), ("0-1", false), ("keins", false)] {
            assert_eq!(telefon_ok(telefon), ok, "{telefon}");
        }
        let (mut s, e) = beispiel();
        let r = berechne(&e).unwrap();
        for (ziel, tag) in [("30", "19.02.2027"), (" 14 ", "03.02.2027"), ("0", "20.01.2027")] {
            s.zahlungsziel = ziel.into();
            assert_eq!(datum_text(faellig(&s, &r)), tag, "{ziel}");
        }
    }

    #[test]
    fn ust_id_mit_laenderkennung() {
        for ok in
            ["DE123456788", " de 123 456 788 ", "ATU12345678", "CHE-123.456.788 MWST", "ESX1234567X", "XI123456789"]
        {
            assert!(ust_id_ok(ok), "{ok}");
        }
        for falsch in
            ["", "123456788", "12/345/67890", "DE12345678", "DE1234567890", "DE12345678X", "D123456788", "AT", "ÄT1"]
        {
            assert!(!ust_id_ok(falsch), "{falsch}");
        }
    }

    #[test]
    fn xml_maskiert_sonderzeichen() {
        let (s, mut e) = beispiel();
        e.gericht.name = "A & B <Kammer>".into();
        assert!(xml(&s, &e, &berechne(&e).unwrap()).contains("A &amp; B &lt;Kammer&gt;"));
    }
}
