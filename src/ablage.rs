//! Alles, was auf der Platte liegt: eigene Angaben, Rechnungen mit ihren Eingaben, die Liste daraus und der Entwurf.

use crate::rechnung::{Eingabe, Stammdaten, berechne, datum, euro, ist_xrechnung, maengel, naechste_nummer, xml};
use crate::update::PROGRAMM;
use rust_bausteine::settings::{self, Problem};
use rust_decimal::Decimal;
use std::collections::{BTreeMap, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Eine Rechnung im Rechnungsordner. `eingabe` fehlt, wenn sie nicht mit diesem Programm erstellt wurde.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Eintrag {
    pub pdf: PathBuf,
    pub eingabe: Option<Eingabe>,
    pub betrag: String,
    /// Jahr und Monat des Rechnungsdatums
    monat: Option<(i32, u32)>,
    summe: Option<Summe>,
    /// Änderungszeit und Größe der gelesenen Eingaben. Solange sie gleich bleiben, muss die Datei nicht noch einmal geöffnet werden.
    stand: Option<Stand>,
    /// Alles, was die Zeile zeigt, in Kleinbuchstaben für die Suche.
    pub text: String,
}

type Stand = (std::time::SystemTime, u64);

/// Wonach die Liste sortiert ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spalte {
    Nummer,
    Datum,
    Empfaenger,
    Betrag,
}

/// Namen von A an, das Neueste und Größte zuerst, `umgekehrt` andersherum. Nach Datum ist die Liste schon sortiert.
pub fn sortieren(zeilen: &mut [(usize, &Eintrag)], nach: Spalte, umgekehrt: bool) {
    match nach {
        Spalte::Datum => {}
        Spalte::Nummer => zeilen.sort_by_cached_key(|(_, x)| match &x.eingabe {
            Some(e) => e.nummer.to_lowercase(),
            // Die Zeile zeigt dort den Namen der Datei.
            None => x.pdf.file_stem().unwrap_or_default().to_string_lossy().to_lowercase(),
        }),
        // Was sich nicht lesen lässt, kommt ans Ende.
        Spalte::Empfaenger => zeilen.sort_by_cached_key(|(_, x)| {
            (x.eingabe.is_none(), x.eingabe.as_ref().map(|e| e.gericht.name.to_lowercase()))
        }),
        Spalte::Betrag => zeilen.sort_by_key(|(_, x)| std::cmp::Reverse(x.summe.map(|s| s.netto + s.steuer))),
    }
    if umgekehrt {
        zeilen.reverse();
    }
}

/// Zahlen einer oder mehrerer Rechnungen.
#[derive(Clone, Copy, Default, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Summe {
    pub anzahl: usize,
    pub netto: Decimal,
    pub steuer: Decimal,
    /// Abgerechnete Zeit
    pub minuten: u32,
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
    pub fn neu(pdf: PathBuf, eingabe: Option<Eingabe>, stand: Option<Stand>) -> Self {
        let r = eingabe.as_ref().and_then(|e| berechne(e).ok());
        let betrag = r.as_ref().map(|r| euro(r.brutto)).unwrap_or_default();
        let summe = r.map(|r| Summe {
            anzahl: 1,
            netto: r.netto,
            steuer: r.steuer,
            minuten: r.zeit.map_or(0, |z| z.abgerechnet),
        });
        let monat = eingabe.as_ref().and_then(|e| datum(&e.datum).ok()).map(|d| (d.year().into(), d.month() as u32));
        let text = match &eingabe {
            // Der Betrag auch ohne Tausenderpunkt
            Some(e) => format!("{} {} {} {} {}", e.nummer, e.datum, e.gericht.name, betrag, betrag.replace('.', "")),
            None => format!("{} {FREMD}", pdf.file_stem().unwrap_or_default().to_string_lossy()),
        };
        Eintrag { pdf, eingabe, betrag, monat, summe, stand, text: text.to_lowercase() }
    }

    pub fn jahr(&self) -> Option<i32> {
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

pub const FREMD: &str = "nicht mit diesem Programm erstellt";

pub const MONATE: [&str; 12] = [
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

fn datei() -> PathBuf {
    let ordner = std::env::var_os("JUSTIZBELEG_DATEN").map(PathBuf::from).or_else(|| {
        // Tests dürfen nie an die echten Daten.
        #[cfg(test)]
        return Some(tests::datenordner());
        #[cfg(not(test))]
        dirs::config_dir().map(|d| d.join(PROGRAMM.name))
    });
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
pub fn liste_starten(ordner: &Path) -> Vec<Eintrag> {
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

/// Der Stand der Liste nach Änderungen im Ordner.
pub fn liste_auffrischen(ordner: &Path, alt: Vec<Eintrag>) -> Vec<Eintrag> {
    liste_laden(ordner, &eingaben_ordner(), alt).0
}

/// Es gibt schon Rechnungen, aber der Ordner dafür lässt sich nicht öffnen. Vor der ersten Rechnung darf er fehlen.
pub fn ordner_unerreichbar(ordner: &Path) -> bool {
    std::fs::read_dir(ordner).is_err_and(|f| f.kind() != ErrorKind::NotFound || eingaben_ordner().exists())
}

/// Die eigenen Angaben und ein Hinweis, falls sie sich nicht lesen ließen.
pub fn daten_laden() -> (Stammdaten, Option<String>) {
    laden(&datei())
}

pub fn daten_speichern(s: &Stammdaten) -> Result<(), String> {
    settings::save(&datei(), s).map_err(grund)
}

pub fn eingabe_speichern(e: &Eingabe) -> Result<(), String> {
    settings::save(&eingabe_datei(&dateiname(&e.nummer)), e).map_err(grund)
}

pub fn entwurf_speichern(e: &Eingabe, vorhanden: &Option<PathBuf>) -> Result<(), String> {
    settings::save(&entwurf_datei(), &(e, vorhanden)).map_err(grund)
}

/// Eine angefangene Rechnung mit dem PDF, das sie ersetzen soll.
type Entwurf = (Eingabe, Option<PathBuf>);

/// Nimmt den Entwurf aus der Ablage. Lässt er sich nicht lesen, bleibt die Datei erhalten und es kommt ein Hinweis.
pub fn entwurf_abholen() -> Result<Option<Entwurf>, String> {
    let entwurf = entwurf_lesen(&entwurf_datei())?;
    entwurf_loeschen();
    Ok(entwurf)
}

fn entwurf_lesen(p: &Path) -> Result<Option<Entwurf>, String> {
    settings::load::<Entwurf>(p)
        .map(|x| x.map(|(e, vorhanden)| (e.fahrzeit_umziehen(), vorhanden)))
        .map_err(|f| nicht_lesbar("Die Eingaben der angefangenen Rechnung", f))
}

pub fn entwurf_loeschen() {
    let _ = std::fs::remove_file(entwurf_datei());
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
        Err(f) => (neu(), Some(nicht_lesbar("Die gespeicherten Daten", f))),
    }
}

/// Häufige Ursachen auf Deutsch, der Text des Systems steht dahinter: Er ist oft englisch, hilft aber bei der Suche.
fn grund(f: std::io::Error) -> String {
    let text = match f.kind() {
        // Auch für eine Datei, die in einem anderen Programm offen ist, meldet Windows beim Ersetzen fehlenden Zugriff.
        ErrorKind::PermissionDenied => {
            "Kein Zugriff. Ist die Datei noch in einem anderen Programm geöffnet, bitte dort schließen. Sonst fehlt die Erlaubnis für diesen Ordner."
        }
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => "Der Speicherplatz reicht nicht aus.",
        ErrorKind::ReadOnlyFilesystem => "Das Laufwerk ist schreibgeschützt.",
        ErrorKind::NotFound => "Der Ordner oder das Laufwerk ist nicht erreichbar.",
        // So meldet es `settings::write`.
        ErrorKind::Other if f.raw_os_error().is_none() => {
            "Die Datei ließ sich vorher nicht lesen und bleibt deshalb unverändert. Bitte das Programm neu starten."
        }
        // 32 und 33: von einem anderen Programm gesperrt
        _ if cfg!(windows) && matches!(f.raw_os_error(), Some(32 | 33)) => {
            "Die Datei ist noch in einem anderen Programm geöffnet. Bitte dort schließen."
        }
        _ => return format!("Technischer Grund: {f}"),
    };
    format!("{text} (Technischer Grund: {f})")
}

fn nicht_lesbar(was: &str, problem: Problem) -> String {
    match problem {
        Problem::Damaged { kept } => format!("{was} waren nicht lesbar und liegen jetzt in {}.", kept.display()),
        Problem::Unreadable(f) => format!(
            "{was} lassen sich gerade nicht öffnen und bleiben unverändert. Bitte das Programm schließen und neu starten.\n\n{}",
            grund(f)
        ),
    }
}

/// Fortlaufend nach der letzten Rechnung, ohne eine schon vergebene Nummer zu wiederholen.
pub fn freie_nummer(s: &Stammdaten) -> String {
    let jahr = jiff::ZonedDateTime::now().year().into();
    let mut nummer = naechste_nummer(&s.letzte_nummer, jahr);
    while pdf_vorhanden(s, &nummer) || nur_reste_vorhanden(s, &nummer) {
        nummer = naechste_nummer(&nummer, jahr);
    }
    nummer
}

fn pdf_vorhanden(s: &Stammdaten, nummer: &str) -> bool {
    im_ordner(s, nummer, "pdf").exists()
}

fn im_ordner(s: &Stammdaten, nummer: &str, endung: &str) -> PathBuf {
    Path::new(s.ordner.trim()).join(format!("{}.{endung}", dateiname(nummer)))
}

/// Es gibt Eingaben oder ein XML zu dieser Nummer, aber kein PDF im Rechnungsordner: Es liegt in einem anderen oder
/// ist gelöscht. Eine neue Rechnung mit dieser Nummer ersetzt beides.
pub fn nur_reste_vorhanden(s: &Stammdaten, nummer: &str) -> bool {
    !pdf_vorhanden(s, nummer) && (eingabe_datei(&dateiname(nummer)).exists() || im_ordner(s, nummer, "xml").exists())
}

/// Dateiname ohne Endung, z. B. `Rechnung_2027-001`.
fn dateiname(nummer: &str) -> String {
    let nr: String = nummer.trim().chars().map(|c| if c.is_alphanumeric() || c == '-' { c } else { '_' }).collect();
    format!("Rechnung_{nr}")
}

/// Schreibt das PDF und, mit Leitweg-ID, das XML. Ein PDF überschreibt es nur, wenn `ersetzen` gesetzt ist.
/// Ein XML ohne PDF ist ein Rest und wird immer ersetzt. Vorher fragen: [`nur_reste_vorhanden`]
pub fn speichern(ordner: &Path, s: &Stammdaten, e: &Eingabe, ersetzen: bool) -> Result<Vec<PathBuf>, String> {
    let m = maengel(s, e);
    if !m.is_empty() {
        return Err(m.join("\n"));
    }
    let r = berechne(e)?;
    let name = dateiname(&e.nummer);
    let (pdf, xml_datei) = (ordner.join(format!("{name}.pdf")), ordner.join(format!("{name}.xml")));
    let pdf_inhalt = crate::pdf::pdf(s, e, &r)?;
    let xml_inhalt = ist_xrechnung(e).then(|| xml(s, e, &r).into_bytes());
    std::fs::create_dir_all(ordner)
        .map_err(|f| format!("Der Ordner {} lässt sich nicht anlegen. {}", ordner.display(), grund(f)))?;
    let mut dateien = vec![pdf.clone()];
    dateien.extend(xml_inhalt.is_some().then(|| xml_datei.clone()));
    if !ersetzen && pdf.exists() {
        return Err(format!(
            "{} gibt es schon. Bitte eine neue Rechnungsnummer wählen oder die Rechnung unter „Meine Rechnungen“ ändern.",
            pdf.display()
        ));
    }
    // Das PDF kommt zuletzt: Nie liegt ein neues neben einem alten XML. Klappt es nicht, kommt das bisherige XML zurück.
    let bisher = geduldig(|| std::fs::read(&xml_datei))
        .map_err(|f| format!("{} lässt sich nicht lesen. {}", xml_datei.display(), grund(f)))?;
    xml_ablegen(&xml_datei, xml_inhalt.as_deref())?;
    schreiben(&pdf, &pdf_inhalt).map_err(|fehler| zuruecknehmen(&xml_datei, bisher.as_deref(), fehler))?;
    Ok(dateien)
}

fn schreiben(p: &Path, inhalt: &[u8]) -> Result<(), String> {
    settings::write(p, inhalt).map_err(|f| format!("{} lässt sich nicht speichern. {}", p.display(), grund(f)))
}

/// Ohne Inhalt soll danach kein XML da sein.
fn xml_ablegen(p: &Path, inhalt: Option<&[u8]>) -> Result<(), String> {
    match inhalt {
        Some(x) => schreiben(p, x),
        None => geduldig(|| std::fs::remove_file(p))
            .map(|_| ())
            .map_err(|f| format!("{} lässt sich nicht löschen. {}", p.display(), grund(f))),
    }
}

/// Die Meldung zum gescheiterten PDF. Geht auch das nicht, steckt das bisherige XML noch im bisherigen PDF.
fn zuruecknehmen(p: &Path, bisher: Option<&[u8]>, fehler: String) -> String {
    match xml_ablegen(p, bisher) {
        Ok(()) => fehler,
        Err(f) => {
            format!("{fehler}\n\nPDF und XML passen jetzt nicht zusammen. Bitte unbedingt noch einmal speichern. {f}")
        }
    }
}

/// So geduldig wie `settings::write`: Ein Virenscanner hält eine Datei nur kurz fest. `None`, wenn es sie nicht gibt.
fn geduldig<T>(mut versuch: impl FnMut() -> std::io::Result<T>) -> std::io::Result<Option<T>> {
    let mut weitere = 4;
    loop {
        match versuch() {
            Err(f) if f.kind() == ErrorKind::NotFound => return Ok(None),
            Err(_) if weitere > 0 => weitere -= 1,
            ergebnis => return ergebnis.map(Some),
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

pub struct Statistik {
    pub gesamt: Summe,
    /// Nach Monaten oder Jahren, das älteste zuerst
    pub zeiten: Vec<(String, Summe)>,
    /// Die mit dem höchsten Betrag zuerst, der Rest zusammengefasst
    pub empfaenger: Vec<(String, Summe)>,
}

/// Rechnungen ohne lesbaren Betrag zählen nicht mit.
pub fn statistik(liste: &[(usize, &Eintrag)], nach_jahren: bool) -> Statistik {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rechnung::beispiel;

    /// Ein Ordner je Test, denn jeder läuft in einem eigenen Faden. Danach ist er wieder weg.
    pub fn datenordner() -> PathBuf {
        struct Ordner(PathBuf);
        impl Drop for Ordner {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        thread_local! {
            static ORDNER: Ordner = {
                let name = format!("justizbeleg-daten-{}-{:?}", std::process::id(), std::thread::current().id());
                let ordner = std::env::temp_dir().join(name);
                // Von einem abgebrochenen Lauf mit derselben Prozessnummer
                let _ = std::fs::remove_dir_all(&ordner);
                Ordner(ordner)
            };
        }
        ORDNER.with(|o| o.0.clone())
    }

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
        let datei = ordner.join("entwurf.json");
        assert!(matches!(entwurf_lesen(&datei), Ok(None)));
        std::fs::write(&datei, "[{ kaputt").unwrap();
        assert!(entwurf_lesen(&datei).err().unwrap().contains("entwurf.damaged.json"));
        assert_eq!(std::fs::read_to_string(ordner.join("entwurf.damaged.json")).unwrap(), "[{ kaputt");
        let _ = std::fs::remove_dir_all(&ordner);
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
        let _ = std::fs::remove_dir_all(&ordner);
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
    fn speicherfehler_auf_deutsch() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-fehler-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        // Ein Ordner an der Stelle der Datei lässt sich nicht lesen, danach verweigert die Bibliothek das Speichern.
        std::fs::create_dir_all(&ordner).unwrap();
        assert!(matches!(settings::load::<Eingabe>(&ordner), Err(Problem::Unreadable(_))));
        let text = grund(settings::write(&ordner, b"").unwrap_err());
        assert!(text.contains("vorher nicht lesen") && text.contains("could not be read"), "{text}");
        let voll = grund(ErrorKind::StorageFull.into());
        assert!(voll.starts_with("Der Speicherplatz reicht nicht aus. (Technischer Grund: "), "{voll}");
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            let (s, e) = beispiel();
            let pdf = speichern(&ordner, &s, &e, false).unwrap().remove(0);
            // Wie Adobe Reader: Andere dürfen lesen, aber nicht ersetzen.
            let offen = std::fs::OpenOptions::new().read(true).share_mode(1).open(&pdf).unwrap();
            let text = speichern(&ordner, &s, &e, true).unwrap_err();
            drop(offen);
            assert!(text.contains("in einem anderen Programm geöffnet"), "{text}");
        }
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    /// Name und Inhalt aller Dateien
    fn inhalt(ordner: &Path) -> BTreeMap<String, Vec<u8>> {
        let alle = std::fs::read_dir(ordner).unwrap().map(|d| d.unwrap());
        let alle = alle.filter(|d| d.path().is_file());
        alle.map(|d| (d.file_name().into_string().unwrap(), std::fs::read(d.path()).unwrap())).collect()
    }

    #[test]
    fn halbe_rechnung_bleibt_nicht_liegen() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-halb-{}", std::process::id()));
        let (pdf, xml) = (ordner.join("Rechnung_2027-001.pdf"), ordner.join("Rechnung_2027-001.xml"));
        let (s, e) = beispiel();
        // Ein Ordner an der Stelle einer Datei lässt nur diese scheitern. Was vorher da war, bleibt, wie es ist.
        for (gesperrt, andere) in [(&xml, &pdf), (&pdf, &xml)] {
            let _ = std::fs::remove_dir_all(&ordner);
            std::fs::create_dir_all(gesperrt).unwrap();
            assert!(speichern(&ordner, &s, &e, true).is_err());
            assert!(inhalt(&ordner).is_empty(), "{:?}", inhalt(&ordner).keys());
            std::fs::write(andere, "alt").unwrap();
            let vorher = inhalt(&ordner);
            assert!(speichern(&ordner, &s, &e, true).is_err());
            assert!(inhalt(&ordner) == vorher, "{:?}", inhalt(&ordner).keys());
        }
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn gesperrte_datei_laesst_die_bisherige_rechnung_ganz() {
        use std::os::windows::fs::OpenOptionsExt;
        // Wie in einem anderen Programm geöffnet: lesen ja, ersetzen und löschen nein
        let sperren = |p: &Path| std::fs::OpenOptions::new().read(true).share_mode(1).open(p);
        let ordner = std::env::temp_dir().join(format!("justizbeleg-gesperrt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
        let (s, alt) = beispiel();
        let dateien = speichern(&ordner, &s, &alt, false).unwrap();
        let vorher = inhalt(&ordner);
        let mit_xml = Eingabe { stundensatz: "130,00".into(), ..alt.clone() };
        let mut ohne_xml = mit_xml.clone();
        ohne_xml.gericht.leitweg_id.clear();
        for e in [&mit_xml, &ohne_xml] {
            for p in &dateien {
                let offen = sperren(p).unwrap();
                let text = speichern(&ordner, &s, e, true).unwrap_err();
                drop(offen);
                assert!(text.contains(&p.display().to_string()) && !text.contains("noch einmal"), "{text}");
                assert!(inhalt(&ordner) == vorher, "{:?}", inhalt(&ordner).keys());
            }
        }
        // Lässt sich auch das bisherige XML nicht zurücklegen, sagt die Meldung, was zu tun ist.
        let xml = &dateien[1];
        std::fs::write(xml, "neu").unwrap();
        let offen = sperren(xml).unwrap();
        let text = zuruecknehmen(xml, Some(b"alt"), "PDF gesperrt".into());
        drop(offen);
        assert!(text.starts_with("PDF gesperrt\n\n") && text.contains("noch einmal speichern"), "{text}");
        // Danach passt wieder alles zusammen, auch mit der bisherigen Fassung.
        speichern(&ordner, &s, &alt, true).unwrap();
        assert_eq!(inhalt(&ordner)["Rechnung_2027-001.xml"], vorher["Rechnung_2027-001.xml"]);
        std::fs::remove_dir_all(&ordner).unwrap();
    }

    #[test]
    fn kurz_gesperrte_datei_scheitert_nicht() {
        let nach = |fehler: ErrorKind, n: u32| {
            let mut versuche = 0;
            geduldig(|| {
                versuche += 1;
                if versuche > n { Ok(versuche) } else { Err(fehler.into()) }
            })
        };
        assert_eq!(nach(ErrorKind::PermissionDenied, 4).unwrap(), Some(5));
        assert!(nach(ErrorKind::PermissionDenied, 5).is_err());
        assert_eq!(nach(ErrorKind::NotFound, 1).unwrap(), None);
    }

    #[test]
    fn ersetzen_nur_ausdruecklich() {
        let ordner = std::env::temp_dir().join(format!("justizbeleg-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&ordner);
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
