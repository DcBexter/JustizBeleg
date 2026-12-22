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
    pub zahlungsziel: String,
    pub ordner: String,
    pub letzte_nummer: String,
    /// Freie Abrechnung statt Vergütung nach JVEG.
    pub ohne_jveg: bool,
    pub gerichte: Vec<Gericht>,
    /// Schriftgröße als Faktor, 0 = noch nie geändert.
    pub zoom: f32,
    /// Zeitpunkt der letzten Update-Suche (Unix-Sekunden) und die dabei gefundene neue Version.
    pub update_geprueft: i64,
    pub update_version: String,
    pub ohne_update_suche: bool,
    /// Die Einrichtung beim ersten Start ist durchlaufen oder übersprungen.
    pub eingerichtet: bool,
}

#[derive(Serialize, Deserialize, Clone, Default, PartialEq)]
#[serde(default)]
pub struct Gericht {
    pub name: String,
    pub strasse: String,
    pub plz: String,
    pub ort: String,
    pub leitweg_id: String,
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
    pub fn neu(jveg: bool) -> Self {
        let text = if jveg { "Gerichtstermin" } else { "Termin" };
        Self { datum: heute(), text: text.into(), arbeit: String::new() }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Auslage {
    pub text: String,
    /// Etwa die Fahrzeit, zählt wie Arbeitszeit.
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
    pub stundensatz: String,
    pub termine: Vec<Termin>,
    /// Letzter Termin in der Sache: Gesamtzeit nach § 8 Abs. 2 JVEG aufrunden. `None` = noch nicht beantwortet.
    pub schluss: Option<bool>,
    /// In früheren Rechnungen zu dieser Sache schon abgerechnete Zeit.
    pub bisher: String,
    pub auslagen: Vec<Auslage>,
}

impl Auslage {
    /// Die leere Zeile, mit der jede Rechnung beginnt.
    pub fn leer(&self) -> bool {
        [&self.text, &self.zeit, &self.preis].iter().all(|w| w.trim().is_empty())
    }
}

impl Default for Auslage {
    fn default() -> Self {
        Self { text: String::new(), zeit: String::new(), preis: String::new(), enthalten: 7, ust: 19 }
    }
}

impl Eingabe {
    pub fn rundet(&self) -> bool {
        self.jveg && self.schluss == Some(true)
    }

    /// Alle Tätigkeiten am selben Tag? Dann steht das Datum nur einmal da.
    pub fn ein_tag(&self) -> bool {
        self.termine.windows(2).all(|t| t[0].datum.trim() == t[1].datum.trim())
    }

    pub fn hat_zeit(&self) -> bool {
        !self.termine.is_empty() || self.auslagen.iter().any(|a| minuten(&a.zeit) != Ok(0))
    }
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct Zeit {
    pub erfasst: u32,
    pub bisher: u32,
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

pub struct Steuer {
    pub satz: u32,
    pub basis: Decimal,
    pub betrag: Decimal,
}

pub struct Rechnung {
    pub datum: NaiveDate,
    pub von: NaiveDate,
    pub bis: NaiveDate,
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
        if t.is_empty() { Some(0) } else { t.parse::<u32>().ok().filter(|_| t.len() <= 3 && t.bytes().all(|b| b.is_ascii_digit())) }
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
    if !gruppen_ok || gruppen.iter().any(|g| g.is_empty() || !ziffern(g)) || !ziffern(dezimal) || dezimal.len() > 4 || ganz.len() > 11 {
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

/// § 8 Abs. 2 JVEG: Nur die letzte angefangene Stunde der *gesamten* Zeit wird gerundet:
/// bis 30 Minuten halbe, darüber volle Stunde. Schon abgerechnete Zeit wird danach abgezogen.
pub fn abrechnen(erfasst: u32, bisher: u32, schluss: bool) -> Zeit {
    let abgerechnet = if schluss { (bisher + erfasst).div_ceil(30) * 30 - bisher } else { erfasst };
    Zeit { erfasst, bisher, abgerechnet }
}

/// Frühere Rechnungen zum selben Aktenzeichen mit der dort abgerechneten Zeit: Nummer und Minuten.
pub fn fruehere<'a>(alle: impl Iterator<Item = &'a Eingabe>, e: &Eingabe) -> Vec<(String, u32)> {
    // Ohne Zwischentext: Das läuft beim Schreiben der Rechnung ständig über alle bisherigen.
    fn az(e: &Eingabe) -> impl Iterator<Item = char> {
        e.aktenzeichen.chars().filter(|c| !c.is_whitespace()).flat_map(char::to_lowercase)
    }
    let bis = |e: &Eingabe| e.termine.iter().filter_map(|t| datum(&t.datum).ok()).max();
    let ende = bis(e);
    if az(e).next().is_none() {
        return vec![];
    }
    let mut treffer: Vec<_> = alle
        .filter(|x| az(x).eq(az(e)) && x.nummer.trim() != e.nummer.trim() && (ende.is_none() || bis(x) <= ende))
        .filter_map(|x| Some((x.nummer.trim().to_string(), berechne(x).ok()?.zeit?.abgerechnet)))
        .collect();
    treffer.sort();
    treffer
}

/// Alle Tätigkeiten und Fahrzeiten zusammen als eine Position. Die Tage der Termine kommen nach `tage`.
fn honorar(e: &Eingabe, tage: &mut Vec<NaiveDate>) -> Result<(Position, Zeit), String> {
    let satz = zahl(&e.stundensatz).map_err(|f| format!("Stundensatz: {f}"))?;
    let mut erfasst = 0;
    let mut details = vec![];
    for (i, t) in e.termine.iter().enumerate() {
        let hier = |f| format!("Tätigkeit {}: {f}", i + 1);
        let tag = datum(&t.datum).map_err(|f| format!("Datum des Termins: {f}"))?;
        if t.text.trim().is_empty() {
            return Err(hier("Es fehlt die Beschreibung".into()));
        }
        let arbeit = minuten(&t.arbeit).map_err(hier)?;
        if arbeit == 0 {
            return Err(hier("Es fehlt noch die Zeit".into()));
        }
        tage.push(tag);
        erfasst += arbeit;
        details.push(format!("{} {}: {} Std.", datum_text(tag), t.text.trim(), zeit_text(arbeit)));
    }
    for (i, a) in e.auslagen.iter().enumerate() {
        let zeit = minuten(&a.zeit).map_err(|f| format!("Fahrt und Auslagen, Zeile {}: {f}", i + 1))?;
        if zeit > 0 {
            erfasst += zeit;
            details.push(format!("{}: {} Std.", a.text.trim(), zeit_text(zeit)));
        }
    }
    let bisher = minuten(&e.bisher).map_err(|f| format!("Bereits abgerechnete Zeit: {f}"))?;
    let z = abrechnen(erfasst, bisher, e.rundet());
    details.push(format!("Zeitaufwand gesamt {} Std.", zeit_text(erfasst)));
    if e.rundet() {
        if bisher > 0 {
            details.push(format!("bereits abgerechnet {} Std.", zeit_text(bisher)));
        }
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
        ust: 19,
        netto: cent(min * satz / Decimal::from(60)),
    };
    // Mit z.abgerechnet == 0 (alles schon in Vorrechnungen enthalten) bliebe eine leere Position.
    if z.abgerechnet == 0 {
        return Err("Es bleibt keine abzurechnende Zeit übrig".into());
    }
    Ok((position, z))
}

/// Position aus einer Zeile bei „Fahrt und Auslagen“, falls dort ein Preis steht.
fn auslage(i: usize, a: &Auslage) -> Result<Option<Position>, String> {
    let hier = |f: String| format!("Fahrt und Auslagen, Zeile {}: {f}", i + 1);
    if a.leer() {
        return Ok(None);
    }
    if a.text.trim().is_empty() {
        return Err(hier("Es fehlt die Bezeichnung".into()));
    }
    if a.preis.trim().is_empty() {
        if minuten(&a.zeit) == Ok(0) {
            return Err(hier("Es fehlt die Dauer oder der Preis".into()));
        }
        // Nur Zeit, etwa die Fahrt mit dem eigenen Auto: steckt schon im Honorar.
        return Ok(None);
    }
    let brutto = cent(zahl(&a.preis).map_err(|f| hier(format!("Preis: {f}")))?);
    let netto = cent(brutto * Decimal::from(100) / Decimal::from(100 + a.enthalten));
    let detail = if a.enthalten == 0 {
        String::new()
    } else {
        format!("{} brutto, abzüglich {} enthaltener USt ({} %)", euro(brutto), euro(brutto - netto), a.enthalten)
    };
    let p = Position {
        name: a.text.trim().into(), detail, menge: Decimal::ONE, menge_text: "1".into(), einheit: "C62",
        preis: netto, preis_je: 1, ust: a.ust, netto,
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
    for (i, a) in e.auslagen.iter().enumerate() {
        positionen.extend(auslage(i, a)?);
    }
    if positionen.is_empty() {
        return Err("Bitte mindestens eine Tätigkeit oder eine Auslage eintragen".into());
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
        von: tage.iter().min().copied().unwrap_or(rdatum),
        bis: tage.iter().max().copied().unwrap_or(rdatum),
        zeit, positionen, steuern, netto, steuer,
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
    s.is_ascii() && (15..=34).contains(&s.len()) && (!s.starts_with("DE") || s.len() == 22)
        && mod97_ok(&format!("{}{}", &s[4..], &s[..4]))
}

pub fn leitweg_ok(s: &str) -> bool {
    let s = kompakt(s);
    let teile: Vec<&str> = s.split('-').collect();
    (2..=3).contains(&teile.len()) && teile.last().is_some_and(|p| p.len() == 2) && mod97_ok(&s.replace('-', ""))
}

pub fn mail_ok(s: &str) -> bool {
    let mail = s.trim();
    mail.split_once('@').is_some_and(|(a, b)| !a.is_empty() && b.contains('.') && !b.contains('@') && !mail.contains(' '))
}

pub fn telefon_ok(s: &str) -> bool {
    s.chars().filter(char::is_ascii_digit).count() >= 3
}

/// Alles, was außer den Beträgen für eine gültige E-Rechnung fehlt oder falsch ist.
pub fn maengel(s: &Stammdaten, e: &Eingabe) -> Vec<String> {
    let mut m = vec![];
    let g = &e.gericht;
    for (wert, was) in [
        (&s.name, "Meine Daten: Name"), (&s.strasse, "Meine Daten: Straße"), (&s.plz, "Meine Daten: PLZ"),
        (&s.ort, "Meine Daten: Ort"), (&s.telefon, "Meine Daten: Telefon"), (&s.email, "Meine Daten: E-Mail"),
        (&s.iban, "Meine Daten: IBAN"), (&e.nummer, "Rechnungsnummer"),
    ] {
        if wert.trim().is_empty() {
            m.push(format!("{was} fehlt"));
        }
    }
    if [&g.name, &g.strasse, &g.plz, &g.ort].iter().any(|w| w.trim().is_empty()) {
        m.push("Bitte einen Empfänger mit vollständiger Anschrift auswählen".into());
    }
    if e.jveg && e.schluss.is_none() && e.hat_zeit() {
        m.push("Bitte auswählen, ob es der letzte Termin in dieser Sache ist".into());
    }
    if e.jveg && e.aktenzeichen.trim().is_empty() {
        m.push("Aktenzeichen fehlt".into());
    }
    if s.steuernummer.trim().is_empty() && s.ust_id.trim().is_empty() {
        m.push("Meine Daten: Steuernummer oder USt-IdNr. fehlt".into());
    }
    if !s.iban.trim().is_empty() && !iban_ok(&s.iban) {
        m.push("Meine Daten: Die IBAN enthält einen Tippfehler".into());
    }
    if !s.email.trim().is_empty() && !mail_ok(&s.email) {
        m.push("Meine Daten: Die E-Mail-Adresse ist ungültig".into());
    }
    if !s.telefon.trim().is_empty() && !telefon_ok(&s.telefon) {
        m.push("Meine Daten: Die Telefonnummer ist ungültig".into());
    }
    if s.zahlungsziel.trim().parse::<u16>().is_err() {
        m.push("Meine Daten: Zahlungsziel bitte als ganze Tage eingeben".into());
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
    let az = esc(&e.aktenzeichen);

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

    // BR-CO-26 verlangt ohne USt-IdNr. eine andere Verkäuferkennung: dafür dient die Steuernummer.
    let (kennung, ust_id) = if s.ust_id.trim().is_empty() {
        (format!("<ram:ID>{}</ram:ID>", esc(&s.steuernummer)), String::new())
    } else {
        (String::new(), format!(r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="VA">{}</ram:ID></ram:SpecifiedTaxRegistration>"#, esc(&kompakt(&s.ust_id))))
    };
    let steuernr = if s.steuernummer.trim().is_empty() { String::new() } else {
        format!(r#"<ram:SpecifiedTaxRegistration><ram:ID schemeID="FC">{}</ram:ID></ram:SpecifiedTaxRegistration>"#, esc(&s.steuernummer))
    };

    format!(r#"<?xml version="1.0" encoding="UTF-8"?>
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
        <ram:PostalTradeAddress><ram:PostcodeCode>{k_plz}</ram:PostcodeCode><ram:LineOne>{k_str}</ram:LineOne><ram:CityName>{k_ort}</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress>{k_adresse}
      </ram:BuyerTradeParty>{bezug}
    </ram:ApplicableHeaderTradeAgreement>
    <ram:ApplicableHeaderTradeDelivery>
      <ram:ActualDeliverySupplyChainEvent><ram:OccurrenceDateTime>{bis}</ram:OccurrenceDateTime></ram:ActualDeliverySupplyChainEvent>
    </ram:ApplicableHeaderTradeDelivery>
    <ram:ApplicableHeaderTradeSettlement>
      <ram:PaymentReference>{nummer}</ram:PaymentReference>
      <ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>
      <ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>58</ram:TypeCode><ram:PayeePartyCreditorFinancialAccount><ram:IBANID>{iban}</ram:IBANID><ram:AccountName>{v_name}</ram:AccountName></ram:PayeePartyCreditorFinancialAccount></ram:SpecifiedTradeSettlementPaymentMeans>{steuern}
      <ram:BillingSpecifiedPeriod><ram:StartDateTime>{von}</ram:StartDateTime><ram:EndDateTime>{bis}</ram:EndDateTime></ram:BillingSpecifiedPeriod>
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
        prozess = if xr { "\n    <ram:BusinessProcessSpecifiedDocumentContextParameter><ram:ID>urn:fdc:peppol.eu:2017:poacc:billing:01:1.0</ram:ID></ram:BusinessProcessSpecifiedDocumentContextParameter>" } else { "" },
        profil = if xr { "urn:cen.eu:en16931:2017#compliant#urn:xeinkauf.de:kosit:xrechnung_3.0" } else { "urn:cen.eu:en16931:2017" },
        referenz = if xr { format!("<ram:BuyerReference>{leitweg}</ram:BuyerReference>") } else { String::new() },
        k_adresse = if xr { format!(r#"<ram:URIUniversalCommunication><ram:URIID schemeID="0204">{leitweg}</ram:URIID></ram:URIUniversalCommunication>"#) } else { String::new() },
        notiz = if e.jveg { format!("\n    <ram:IncludedNote><ram:Content>Vergütung nach JVEG, Aktenzeichen {az}</ram:Content></ram:IncludedNote>") } else { String::new() },
        bezug = if az.is_empty() { String::new() } else { format!("\n      <ram:BuyerOrderReferencedDocument><ram:IssuerAssignedID>{az}</ram:IssuerAssignedID></ram:BuyerOrderReferencedDocument>") },
        nummer = esc(&e.nummer), datum = tag(r.datum),
        v_name = esc(&s.name), tel = esc(&s.telefon), mail = esc(&s.email),
        v_plz = esc(&s.plz), v_str = esc(&s.strasse), v_ort = esc(&s.ort),
        k_name = esc(&g.name), k_plz = esc(&g.plz), k_str = esc(&g.strasse), k_ort = esc(&g.ort),
        iban = kompakt(&s.iban), von = tag(r.von), bis = tag(r.bis), faellig = tag(faellig(s, r)),
        netto = r.netto, steuer = r.steuer, brutto = r.brutto)
}

/// Erhöht die letzte Zahl: „2027-009“ → „2027-010“. Beginnt die Nummer mit einem vergangenen Jahr,
/// geht es im neuen Jahr wieder bei 1 los. Ohne brauchbare Vorgabe: „2027-001“.
pub fn naechste_nummer(s: &str, jahr: i32) -> String {
    let s = s.trim();
    let start = s.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    match s[start..].parse::<u64>() {
        Ok(n) => {
            let breite = s.len() - start;
            let altes_jahr = s[..start].get(..4).and_then(|j| j.parse::<i32>().ok()).filter(|j| (2000..jahr).contains(j));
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
        name: t("Dr. Erika Mustermann"), zusatz: t("Sachverständige für Prüfwesen & Übungsfälle"),
        strasse: t("Beispielstraße 1"), plz: t("12345"), ort: t("Musterstädt"),
        telefon: t("+49 30 1234567"), email: t("erika@example.org"), steuernummer: t("12/345/67890"),
        iban: t("DE02 1203 0000 0000 2020 51"), stundensatz: t("120,00"), zahlungsziel: t("30"),
        ..Default::default()
    };
    let termin = |datum: &str, arbeit: &str| Termin {
        datum: t(datum), text: t("Gerichtstermin"), arbeit: t(arbeit),
    };
    let e = Eingabe {
        jveg: true,
        nummer: t("2027-001"), datum: t("20.01.2027"), aktenzeichen: t("12 O 345/26"),
        gericht: Gericht {
            name: t("Landgericht Musterstädt"), strasse: t("Gerichtsplatz 1"), plz: t("12345"),
            ort: t("Musterstädt"), leitweg_id: t("04011000-1234512345-06"),
        },
        stundensatz: t("120,00"),
        termine: vec![termin("12.01.2027", "0:35"), termin("19.01.2027", "0:45")],
        schluss: Some(true), bisher: String::new(),
        auslagen: vec![
            Auslage { text: t("Bahnfahrt Hin- und Rückfahrt"), zeit: t("0:40"), preis: t("53,50"), enthalten: 7, ust: 19 },
            Auslage { text: t("Parkgebühr"), zeit: String::new(), preis: t("35,70"), enthalten: 0, ust: 19 },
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
    fn rundung_nur_auf_gesamtzeit() {
        let ab = |erfasst, bisher, schluss| abrechnen(erfasst, bisher, schluss).abgerechnet;
        assert_eq!(ab(55, 0, false), 55); // erster Termin: minutengenau
        assert_eq!(ab(55, 0, true), 60);
        assert_eq!(ab(55 + 55, 0, true), 120); // 1:50 → 2:00, nicht 2 × 1:00 gerundet
        assert_eq!(ab(55 + 65, 0, true), 120);
        assert_eq!(ab(35 + 35, 0, true), 90); // je Termin gerundet wären es 2:00
        assert_eq!(ab(55, 55, true), 65); // Schlussrechnung nach Teilrechnung
        assert_eq!((ab(60, 0, true), ab(61, 0, true), ab(90, 0, true), ab(91, 0, true)), (60, 90, 90, 120));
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
        // Eine Zeile nur mit Zeit zählt zum Honorar und wird keine eigene Position.
        let mut nur_zeit = e.clone();
        (nur_zeit.auslagen[2].text, nur_zeit.auslagen[2].zeit) = ("Rückfahrt".into(), "0:10".into());
        let r = berechne(&nur_zeit).unwrap();
        assert_eq!((r.zeit.unwrap().erfasst, r.positionen.len()), (35 + 40 + 10, 3));
        nur_zeit.auslagen[2].zeit.clear();
        assert!(berechne(&nur_zeit).is_err());
        e.auslagen[0].zeit = "0:20".into();
        e.auslagen[0].ust = 7;
        let r = berechne(&e).unwrap();
        assert_eq!((r.positionen[0].menge, r.positionen[0].einheit, r.positionen[0].netto), (dez("55"), "MIN", dez("110.00")));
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
    fn eine_rechnung_je_termin() {
        let (s, vorlage) = beispiel();
        let rechnung = |nummer: &str, tag: &str, arbeit: &str| {
            let mut e = vorlage.clone();
            e.nummer = nummer.into();
            e.termine.truncate(1);
            (e.termine[0].datum, e.termine[0].arbeit, e.auslagen[0].zeit) = (tag.into(), arbeit.into(), "0:20".into());
            e
        };
        // Erster Termin: 55 Minuten bleiben 55 Minuten.
        let mut erste = rechnung("2027-001", "12.01.2027", "0:35");
        erste.schluss = None;
        assert_eq!(maengel(&s, &erste).len(), 1);
        erste.schluss = Some(false);
        assert_eq!(berechne(&erste).unwrap().zeit.unwrap().abgerechnet, 55);
        // Letzter Termin: 0:55 + 0:40 = 1:35, gerundet 2:00, davon sind 0:55 schon abgerechnet.
        let mut letzte = rechnung("2027-003", "19.01.2027", "0:20");
        letzte.aktenzeichen = letzte.aktenzeichen.to_lowercase().replace(' ', "  ");
        let mut fremd = rechnung("2027-002", "13.01.2027", "3:00");
        fremd.aktenzeichen = "9 O 1/26".into();
        let spaeter = rechnung("2027-004", "20.02.2027", "1:00");
        let alle = [erste.clone(), fremd, letzte.clone(), spaeter];
        assert_eq!(fruehere(alle.iter(), &letzte), [("2027-001".to_string(), 55)]);
        assert!(fruehere(alle.iter(), &erste).is_empty());
        letzte.bisher = "0:55".into();
        assert_eq!(berechne(&letzte).unwrap().zeit.unwrap().abgerechnet, 65);
        letzte.aktenzeichen.clear();
        assert!(fruehere(alle.iter(), &letzte).is_empty());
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
        assert!(datum("31.02.2027").is_err() && datum("1.1.277").is_err() && datum("1.1.2027") == datum("01.01.27") && datum("1.1.27").is_ok());
        assert_eq!([euro(dez("1234567.5")), euro(dez("120.1250")), euro(dez("85"))], ["1.234.567,50 €", "120,125 €", "85,00 €"]);
        for (alt, neu) in [("2027-009", "2027-010"), ("2026-117", "2027-001"), ("2026/R-9", "2027/R-1"), ("117", "118"), ("G 2026-99", "G 2026-100"), ("", "2027-001"), ("abc", "2027-001")] {
            assert_eq!(naechste_nummer(alt, 2027), neu, "{alt}");
        }
    }

    #[test]
    fn pruefziffern_und_pflichtfelder() {
        let (mut s, mut e) = beispiel();
        assert_eq!(maengel(&s, &e), Vec::<String>::new());
        s.iban = "DE03 1203 0000 0000 2020 51".into();
        e.gericht.leitweg_id = "04011000-1234512345-07".into();
        e.aktenzeichen.clear();
        assert_eq!(maengel(&s, &e).len(), 3);
        assert!(!iban_ok("ÄÖÜ") && !iban_ok("DE"));
    }

    #[test]
    fn xml_maskiert_sonderzeichen() {
        let (s, mut e) = beispiel();
        e.gericht.name = "A & B <Kammer>".into();
        assert!(xml(&s, &e, &berechne(&e).unwrap()).contains("A &amp; B &lt;Kammer&gt;"));
    }
}
