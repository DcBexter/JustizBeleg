//! Sichtbare Rechnung als PDF/A-3 mit eingebettetem XML (ZUGFeRD).

use crate::rechnung::{
    Eingabe, Rechnung, Stammdaten, Zeit, datum, datum_text, euro, faellig, ist_xrechnung, minuten, xml, zeit_text,
};
use chrono::{Datelike, Local, Timelike};
use harfrust::{Buffer, Direction, ShapeOptions, ShaperFont};
use krilla::color::rgb;
use krilla::configure::{Archival, ConfigurationBuilder};
use krilla::embed::{AssociationKind, EmbeddedFile, MimeType};
use krilla::geom::{PathBuilder, Point};
use krilla::metadata::xmp::{Namespace, PropertyDescription, Schema, SimpleType};
use krilla::metadata::{DateTime, Metadata};
use krilla::page::PageSettings;
use krilla::paint::{Fill, Stroke};
use krilla::text::{Font, TextDirection};
use krilla::{Document, SerializeSettings};

const NORMAL: &[u8] = include_bytes!("../assets/LiberationSans-Regular.ttf");
const FETT: &[u8] = include_bytes!("../assets/LiberationSans-Bold.ttf");

const BREITE: f32 = 595.0;
const HOEHE: f32 = 842.0;
const LINKS: f32 = 62.0;
const RECHTS: f32 = 540.0;
const UNTEN: f32 = 775.0;

/// Spalten der Tabellen. Zahlen stehen rechtsbündig, dort ist es der rechte Rand.
const TAETIGKEIT: f32 = 125.0;
const MENGE: f32 = 355.0;
const EINZELPREIS: f32 = 430.0;
const UST: f32 = 465.0;
/// Rechnungsdaten und Summen stehen in der rechten Hälfte. Text in einer Hälfte ist höchstens `HALBE_BREITE` breit.
const RECHTE_HAELFTE: f32 = 320.0;
const HALBE_BREITE: f32 = 230.0;

enum Element {
    Text { x: f32, y: f32, gr: f32, fett: bool, text: String },
    Linie { y: f32 },
}

struct Blatt {
    fonts: [harfrust::Font; 2],
    seiten: Vec<Vec<Element>>,
    y: f32,
}

impl Blatt {
    fn neu() -> Result<Self, String> {
        let font = |d: &'static [u8]| harfrust::Font::new(d, 0).ok_or("Schrift defekt");
        Ok(Self { fonts: [font(NORMAL)?, font(FETT)?], seiten: vec![vec![]], y: 60.0 })
    }

    fn breite(&self, text: &str, gr: f32, fett: bool) -> f32 {
        let font = &self.fonts[fett as usize];
        let mut b = Buffer::new();
        b.push_str(text);
        b.guess_segment_properties();
        // Wie beim Zeichnen in krilla, sonst passen Breite und Schrift nicht zusammen.
        b.set_direction(Direction::LeftToRight);
        harfrust::shape(&ShaperFont::new(font), &mut b, ShapeOptions::default()).expect("Richtung ist gesetzt");
        b.glyph_positions().iter().map(|p| p.x_advance).sum::<i32>() as f32 * gr / f32::from(font.units_per_em())
    }

    fn text(&mut self, x: f32, gr: f32, fett: bool, text: &str) {
        if !text.is_empty() {
            let e = Element::Text { x, y: self.y, gr, fett, text: text.into() };
            self.seiten.last_mut().unwrap().push(e);
        }
    }

    fn rechts(&mut self, x: f32, gr: f32, fett: bool, text: &str) {
        self.text(x - self.breite(text, gr, fett), gr, fett, text);
    }

    fn linie(&mut self) {
        let e = Element::Linie { y: self.y };
        self.seiten.last_mut().unwrap().push(e);
    }

    fn umbruch(&self, text: &str, gr: f32, fett: bool, max: f32) -> Vec<String> {
        let mut zeilen = vec![String::new()];
        for wort in text.split_whitespace() {
            let z = zeilen.last_mut().unwrap();
            let versuch = if z.is_empty() { wort.to_string() } else { format!("{z} {wort}") };
            if self.breite(&versuch, gr, fett) <= max {
                *z = versuch;
                continue;
            }
            if !z.is_empty() {
                zeilen.push(String::new());
            }
            // Überlange Wörter hart trennen, damit nichts über den Rand läuft.
            for c in wort.chars() {
                let z = zeilen.last().unwrap();
                if !z.is_empty() && self.breite(&format!("{z}{c}"), gr, fett) > max {
                    zeilen.push(String::new());
                }
                zeilen.last_mut().unwrap().push(c);
            }
        }
        zeilen
    }

    /// Neue Seite, falls `hoehe` nicht mehr passt.
    fn platz(&mut self, hoehe: f32) -> bool {
        let voll = self.y + hoehe > UNTEN;
        if voll {
            self.seiten.push(vec![]);
            self.y = 70.0;
        }
        voll
    }

    /// Setzt umbrochene Zeilen untereinander, notfalls auf der nächsten Seite weiter.
    fn zeilen(&mut self, x: f32, gr: f32, fett: bool, zeilen: &[String], abstand: f32) {
        for zeile in zeilen {
            self.platz(0.0);
            self.text(x, gr, fett, zeile);
            self.y += abstand;
        }
    }
}

fn posten_kopf(b: &mut Blatt) {
    b.text(LINKS, 9.0, true, "Leistung");
    b.rechts(MENGE, 9.0, true, "Menge");
    b.rechts(EINZELPREIS, 9.0, true, "Einzelpreis");
    b.rechts(UST, 9.0, true, "USt");
    b.rechts(RECHTS, 9.0, true, "Netto");
    b.y += 5.0;
    b.linie();
    b.y += 14.0;
}

fn zeiten_kopf(b: &mut Blatt, ein_tag: bool) {
    if !ein_tag {
        b.text(LINKS, 9.0, true, "Datum");
    }
    b.text(if ein_tag { LINKS } else { TAETIGKEIT }, 9.0, true, "Tätigkeit");
    b.rechts(RECHTS, 9.0, true, "Std.:Min.");
    b.y += 5.0;
    b.linie();
    b.y += 14.0;
}

/// Absender, Anschrift, Rechnungsdaten und Überschrift.
fn kopf(b: &mut Blatt, s: &Stammdaten, e: &Eingabe, r: &Rechnung) {
    let g = &e.gericht;
    // Absender: links Name und Zusatz, rechts die Anschrift. Links bleibt der Platz neben ihrer längsten Zeile.
    let anschrift: Vec<String> = [
        s.strasse.trim(),
        &format!("{} {}", s.plz.trim(), s.ort.trim()),
        &format!("Tel. {}", s.telefon.trim()),
        s.email.trim(),
    ]
    .iter()
    .flat_map(|z| b.umbruch(z, 9.0, false, HALBE_BREITE))
    .collect();
    let breite = anschrift.iter().map(|z| b.breite(z, 9.0, false)).fold(0.0, f32::max);
    let max = RECHTS - LINKS - breite - 12.0;
    b.zeilen(LINKS, 14.0, true, &b.umbruch(&s.name, 14.0, true, max), 14.0);
    b.zeilen(LINKS, 9.0, false, &b.umbruch(&s.zusatz, 9.0, false, max), 11.0);
    let ende_links = b.y;
    b.y = 60.0;
    for z in anschrift {
        b.rechts(RECHTS, 9.0, false, &z);
        b.y += 12.0;
    }

    // Anschrift (Sichtfenster) und Rechnungsdaten, nur bei sehr langen Angaben im Absender weiter unten
    b.y = b.y.max(ende_links).max(140.0);
    let absender = format!("{} · {} · {} {}", s.name.trim(), s.strasse.trim(), s.plz.trim(), s.ort.trim());
    b.zeilen(LINKS, 7.0, false, &b.umbruch(&absender, 7.0, false, RECHTS - LINKS), 9.0);
    b.y += 9.0;
    let oben = b.y;
    let ort = format!("{} {}", g.plz.trim(), g.ort.trim());
    for zeile in [vec![g.name.clone()], g.zeilen(), vec![ort]].concat() {
        b.zeilen(LINKS, 11.0, false, &b.umbruch(&zeile, 11.0, false, HALBE_BREITE), 14.0);
    }
    let ende_anschrift = b.y - 14.0;

    let mut daten = vec![("Rechnungsnummer", e.nummer.trim().to_string()), ("Rechnungsdatum", datum_text(r.datum))];
    // Der Tag der Leistung ist Pflicht (§ 14 UStG). Sonst steht er bei den Tätigkeiten.
    if let (None, Some((_, bis))) = (r.zeit, r.zeitraum) {
        daten.push(("Leistungsdatum", datum_text(bis)));
    }
    let bezug = e.aktenzeichen.trim();
    if !bezug.is_empty() {
        daten.push((if e.jveg { "Aktenzeichen" } else { "Auftrag" }, bezug.into()));
    }
    if !g.leitweg_id.trim().is_empty() {
        daten.push(("Leitweg-ID", g.leitweg_id.trim().into()));
    }
    if !s.steuernummer.trim().is_empty() {
        daten.push(("Steuernummer", s.steuernummer.trim().into()));
    }
    if !s.ust_id.trim().is_empty() {
        daten.push(("USt-IdNr.", s.ust_id.trim().into()));
    }
    b.y = oben;
    for (k, v) in daten {
        b.text(RECHTE_HAELFTE, 9.0, false, k);
        b.zeilen(410.0, 9.0, false, &b.umbruch(&v, 9.0, false, 130.0), 13.0);
    }

    b.y = b.y.max(ende_anschrift).max(245.0) + 30.0;
    b.text(LINKS, 15.0, true, "Rechnung");
    b.y += 17.0;
    if e.jveg {
        let sache = format!("Vergütung nach dem JVEG in der Sache {bezug}");
        b.zeilen(LINKS, 10.0, false, &b.umbruch(&sache, 10.0, false, RECHTS - LINKS), 13.0);
    }
    let einleitung = e.einleitungstext();
    if !einleitung.is_empty() {
        b.y += 12.0;
        b.zeilen(LINKS, 10.0, false, &b.umbruch(&einleitung, 10.0, false, RECHTS - LINKS), 13.0);
    }
    b.y += 15.0;
}

fn zeitaufstellung(b: &mut Blatt, e: &Eingabe, z: Zeit) -> Result<(), String> {
    // Ein gemeinsames Datum steht in der Überschrift statt in jeder Zeile.
    let ein_tag = e.jveg || e.ein_tag();
    let links = if ein_tag { LINKS } else { TAETIGKEIT };
    let titel = match e.termine.first() {
        Some(t) if !e.jveg && ein_tag => format!("Tätigkeiten am {}", datum_text(datum(&t.datum)?)),
        _ => "Tätigkeiten und Zeitaufwand".into(),
    };
    b.platz(70.0);
    b.text(LINKS, 11.0, true, &titel);
    b.y += 18.0;
    zeiten_kopf(b, ein_tag);
    for t in &e.termine {
        let zeilen = b.umbruch(&t.text, 9.0, false, 340.0);
        if b.platz(zeilen.len() as f32 * 12.0) {
            zeiten_kopf(b, ein_tag);
        }
        if !ein_tag {
            b.text(LINKS, 9.0, false, &datum_text(datum(&t.datum)?));
        }
        b.rechts(RECHTS, 9.0, false, &zeit_text(minuten(&t.arbeit)?));
        b.zeilen(links, 9.0, false, &zeilen, 12.0);
        b.y += 2.0;
    }
    b.platz(60.0);
    b.y -= 6.0;
    b.linie();
    b.y += 14.0;
    let mut summen = vec![("Zeitaufwand gesamt", z.erfasst)];
    if e.rundet() {
        summen.push(("Abgerechnet, letzte Stunde gerundet nach § 8 Abs. 2 JVEG", z.abgerechnet));
    }
    let letzte = summen.len() - 1;
    for (i, (k, v)) in summen.into_iter().enumerate() {
        b.text(LINKS, 9.0, i == letzte, k);
        b.rechts(RECHTS, 9.0, i == letzte, &zeit_text(v));
        b.y += 13.0;
    }
    b.y += 20.0;
    Ok(())
}

fn posten(b: &mut Blatt, r: &Rechnung) {
    b.platz(70.0);
    b.text(LINKS, 11.0, true, "Honorar, Fahrtkosten und Auslagen");
    b.y += 18.0;
    posten_kopf(b);
    for p in &r.positionen {
        let name = b.umbruch(&p.name, 9.0, false, HALBE_BREITE);
        // Die Termine stehen schon in der Zeitaufstellung.
        let detail =
            if p.detail.is_empty() || p.nach_zeit() { vec![] } else { b.umbruch(&p.detail, 7.5, false, HALBE_BREITE) };
        if b.platz(name.len() as f32 * 12.0 + detail.len() as f32 * 10.0) {
            posten_kopf(b);
        }
        b.rechts(MENGE, 9.0, false, &p.menge_text);
        b.rechts(EINZELPREIS, 9.0, false, &euro(p.preis));
        b.rechts(UST, 9.0, false, &format!("{} %", p.ust));
        b.rechts(RECHTS, 9.0, false, &euro(p.netto));
        b.zeilen(LINKS, 9.0, false, &name, 12.0);
        b.y -= 1.0;
        b.zeilen(LINKS, 7.5, false, &detail, 9.0);
        b.y += 5.0;
    }
}

fn summen(b: &mut Blatt, s: &Stammdaten, r: &Rechnung) {
    // Summen und Zahlung bleiben zusammen auf einer Seite.
    b.platz(110.0 + 14.0 * r.steuern.len() as f32);
    b.y -= 6.0;
    b.linie();
    b.y += 15.0;
    b.text(RECHTE_HAELFTE, 9.0, false, "Summe netto");
    b.rechts(RECHTS, 9.0, false, &euro(r.netto));
    for t in &r.steuern {
        b.y += 14.0;
        b.text(RECHTE_HAELFTE, 9.0, false, &format!("zzgl. {} % USt auf {}", t.satz, euro(t.basis)));
        b.rechts(RECHTS, 9.0, false, &euro(t.betrag));
    }
    b.y += 18.0;
    b.text(RECHTE_HAELFTE, 11.0, true, "Rechnungsbetrag");
    b.rechts(RECHTS, 11.0, true, &euro(r.brutto));
    b.y += 34.0;
    b.text(
        LINKS,
        9.0,
        false,
        &format!(
            "Bitte überweisen Sie den Betrag bis zum {} unter Angabe der Rechnungsnummer auf folgendes Konto:",
            datum_text(faellig(s, r))
        ),
    );
    b.y += 14.0;
    let konto = format!("{} · IBAN {}", s.name.trim(), iban_text(&s.iban));
    b.zeilen(LINKS, 9.0, true, &b.umbruch(&konto, 9.0, true, RECHTS - LINKS), 12.0);
}

/// Verteilt den Inhalt auf Seiten, noch ohne PDF.
fn setze(s: &Stammdaten, e: &Eingabe, r: &Rechnung) -> Result<Blatt, String> {
    let mut b = Blatt::neu()?;
    kopf(&mut b, s, e, r);
    if let Some(z) = r.zeit {
        zeitaufstellung(&mut b, e, z)?;
    }
    posten(&mut b, r);
    summen(&mut b, s, r);
    Ok(b)
}

pub fn pdf(s: &Stammdaten, e: &Eingabe, r: &Rechnung) -> Result<Vec<u8>, String> {
    zeichne(setze(s, e, r)?.seiten, s, e, r)
}

fn iban_text(s: &str) -> String {
    let c: Vec<char> = s.chars().filter(|c| !c.is_whitespace()).collect();
    c.chunks(4).map(|t| t.iter().collect::<String>()).collect::<Vec<_>>().join(" ").to_uppercase()
}

fn zeichne(seiten: Vec<Vec<Element>>, s: &Stammdaten, e: &Eingabe, r: &Rechnung) -> Result<Vec<u8>, String> {
    let mut doc = Document::new_with(SerializeSettings {
        configuration: ConfigurationBuilder::new()
            .with_archival_validator(Archival::A3_B)
            .finish()
            .map_err(|f| format!("{f:?}"))?,
        enable_tagging: false,
        ..Default::default()
    });
    let font = |d: &'static [u8]| Font::new(d.to_vec().into(), 0).ok_or("Schrift defekt");
    let fonts = [font(NORMAL)?, font(FETT)?];
    let anzahl = seiten.len();
    for (i, mut elemente) in seiten.into_iter().enumerate() {
        elemente.push(Element::Text {
            x: LINKS,
            y: 812.0,
            gr: 7.5,
            fett: false,
            text: format!("Rechnung {} · Seite {} von {anzahl}", e.nummer.trim(), i + 1),
        });
        let mut seite = doc.start_page_with(PageSettings::from_wh(BREITE, HOEHE).unwrap());
        let mut f = seite.surface();
        for el in elemente {
            match el {
                Element::Text { x, y, gr, fett, text } => {
                    f.set_stroke(None);
                    f.set_fill(Some(Fill { paint: rgb::Color::new(0, 0, 0).into(), ..Default::default() }));
                    f.draw_text(
                        Point::from_xy(x, y),
                        fonts[fett as usize].clone(),
                        gr,
                        &text,
                        false,
                        TextDirection::LeftToRight,
                    );
                }
                Element::Linie { y } => {
                    let mut p = PathBuilder::new();
                    p.move_to(LINKS, y);
                    p.line_to(RECHTS, y);
                    f.set_fill(None);
                    f.set_stroke(Some(Stroke {
                        paint: rgb::Color::new(120, 120, 120).into(),
                        width: 0.6,
                        ..Default::default()
                    }));
                    f.draw_path(&p.finish().unwrap());
                }
            }
        }
        f.finish();
        seite.finish();
    }

    let jetzt = Local::now();
    let versatz = jetzt.offset().local_minus_utc() / 60;
    let zeitpunkt = DateTime::new(jetzt.year() as u16)
        .month(jetzt.month() as u8)
        .day(jetzt.day() as u8)
        .hour(jetzt.hour() as u8)
        .minute(jetzt.minute() as u8)
        .second(jetzt.second() as u8)
        .utc_offset_hour((versatz / 60) as i8)
        .utc_offset_minute((versatz % 60).unsigned_abs() as u8);
    let (datei, profil, version) =
        if ist_xrechnung(e) { ("xrechnung.xml", "XRECHNUNG", "3.0") } else { ("factur-x.xml", "EN 16931", "1.0") };
    let fx = Namespace::new("fx", "urn:factur-x:pdfa:CrossIndustryDocument:invoice:1p0#");
    let mut schema = Schema::new(fx.clone()).name("Factur-X PDFA Extension Schema");
    let mut meta = Metadata::new()
        .title(format!("Rechnung {}", e.nummer.trim()))
        .authors(vec![s.name.trim().into()])
        .creator("JustizBeleg".into())
        .language("de".into())
        .creation_date(zeitpunkt);
    for (feld, wert, text) in [
        ("DocumentType", "INVOICE", "Type of the embedded XML"),
        ("DocumentFileName", datei, "File name of the embedded XML"),
        ("Version", version, "Version of the Factur-X profile"),
        ("ConformanceLevel", profil, "Conformance level of the invoice"),
    ] {
        schema = schema.property(PropertyDescription::new(feld, SimpleType::Text, text));
        meta = meta.custom_xmp_property(fx.property(feld, wert));
    }
    doc.set_metadata(meta.custom_xmp_schema(schema));
    doc.embed_file(EmbeddedFile {
        path: datei.into(),
        mime_type: MimeType::new("text/xml"),
        description: Some("Rechnungsdaten (EN 16931)".into()),
        association_kind: AssociationKind::Alternative,
        data: xml(s, e, r).into_bytes().into(),
        modification_date: Some(zeitpunkt),
        compress: None,
        location: None,
    });
    doc.finish().map_err(|f| {
        format!("Das PDF konnte nicht erstellt werden. Enthält ein Feld ungewöhnliche Zeichen, z. B. Emojis? ({f:?})")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rechnung::{ARTEN, beispiel, berechne};

    #[test]
    fn umbruch_passt_und_verliert_nichts() {
        let b = Blatt::neu().unwrap();
        for text in ["", "kurz", "Für das Erstellen eines vorläufigen Gutachtens", &"Übungsfall".repeat(30), "a  b\nc"]
        {
            for max in [40.0, 130.0, 478.0] {
                let zeilen = b.umbruch(text, 9.0, false, max);
                assert!(zeilen.iter().all(|z| b.breite(z, 9.0, false) <= max), "{text} {max}");
                let ohne_leer = |s: &str| s.split_whitespace().collect::<String>();
                assert_eq!(ohne_leer(&zeilen.concat()), ohne_leer(text));
            }
        }
        assert_eq!(b.umbruch("ein Wort", 9.0, false, 25.0), ["ein", "Wort"]);
    }

    /// Alle Texte liegen zwischen den Rändern und keine zwei übereinander.
    fn pruefe(fall: &str, s: &Stammdaten, e: &Eingabe) {
        let b = setze(s, e, &berechne(e).unwrap()).unwrap();
        for (nr, seite) in b.seiten.iter().enumerate() {
            let mut kaesten: Vec<(f32, f32, f32, f32, &str)> = vec![];
            for el in seite {
                let (Element::Text { y, .. } | Element::Linie { y }) = el;
                assert!((60.0..=UNTEN).contains(y), "{fall}, Seite {}: y {y}", nr + 1);
                if let Element::Text { x, y, gr, fett, text } = el {
                    let ende = x + b.breite(text, *gr, *fett);
                    assert!(
                        *x >= LINKS - 0.01 && ende <= RECHTS + 0.01,
                        "{fall}, Seite {}: {x} bis {ende} {text}",
                        nr + 1
                    );
                    // Etwa die Höhe eines Großbuchstabens
                    let oben = y - 0.7 * gr;
                    let stoert = kaesten.iter().find(|k| *x < k.1 && k.0 < ende && oben < k.3 && k.2 < *y);
                    assert!(stoert.is_none(), "{fall}, Seite {}: {text} liegt auf {stoert:?}", nr + 1);
                    kaesten.push((*x, ende, oben, *y, text));
                }
            }
        }
    }

    #[test]
    fn nichts_liegt_ausserhalb_oder_uebereinander() {
        let lang = |n: usize| "Sachverständige für besonders lange Bezeichnungen ".repeat(n);
        let (s, e) = beispiel();
        pruefe("Beispiel", &s, &e);
        type Aenderung = fn(&mut Stammdaten, &mut Eingabe, String);
        let faelle: [(&str, Aenderung); 7] = [
            ("Name", |s, _, t| s.name = t),
            ("Zusatz", |s, _, t| s.zusatz = t),
            ("Straße", |s, _, t| s.strasse = t),
            ("E-Mail", |s, _, t| s.email = t.replace(' ', "")),
            ("Gericht", |_, e, t| {
                (e.gericht.geschaeftsstelle, e.gericht.strasse, e.gericht.ort) = (t.clone(), t.clone(), t)
            }),
            ("Aktenzeichen", |_, e, t| e.aktenzeichen = t),
            ("Bezeichnungen", |_, e, t| (e.termine[0].text, e.auslagen[0].text) = (t.clone(), t)),
        ];
        for (fall, setze_text) in faelle {
            let (mut s, mut e) = (s.clone(), e.clone());
            setze_text(&mut s, &mut e, lang(4));
            pruefe(fall, &s, &e);
        }
        // Hier endet jeder Abschnitt einmal knapp vor, auf und nach dem unteren Rand.
        for n in 26..42 {
            let mut e = e.clone();
            e.einleitung = "lang ".repeat(n * 20);
            pruefe(&format!("Einleitung {n}"), &s, &e);
            e.einleitung = ARTEN[2].text.into();
            e.termine = vec![e.termine[0].clone(); n];
            pruefe(&format!("{n} Tätigkeiten"), &s, &e);
            e.jveg = false;
            e.auslagen = vec![e.auslagen[0].clone(); n];
            pruefe(&format!("{n} Auslagen"), &s, &e);
        }
        let mut e = e.clone();
        (e.termine[0].text, e.auslagen[0].text) = (lang(100), lang(100));
        pruefe("Zeile länger als eine Seite", &s, &e);
    }
}
