# ERechnung

Kleines Programm für Gerichtssachverständige: Termine, Zeiten und Fahrtkosten eintragen, E-Rechnung bekommen.

## Installation

Unter [Releases](../../releases/latest) herunterladen, eine Installation ist nicht nötig:

- **Windows:** `ERechnung.exe` starten. Das Programm ist nicht signiert, daher warnt Windows beim ersten Start: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Linux:** `ERechnung-linux-x86_64.tar.gz` entpacken und `./erechnung` starten.

## Was es erzeugt

- `Rechnung_<Nummer>.pdf`: ZUGFeRD, also ein normales PDF mit eingebetteten Rechnungsdaten
- `Rechnung_<Nummer>.xml`: dieselben Daten als XRechnung, sobald eine Leitweg-ID eingetragen ist

Welches Format und welchen Einreichungsweg das Gericht annimmt, bitte dort erfragen. Das ist je nach Bundesland verschieden.

## Wie gerechnet wird

- **Zeit:** Alle Termine werden minutengenau addiert. Nur wenn der letzte Termin dabei ist, wird die *Gesamtzeit* gerundet (§ 8 Abs. 2 JVEG): eine angefangene Stunde zählt bis 30 Minuten halb, darüber voll.
- **Teilrechnungen:** Häkchen „Der letzte Termin ist dabei“ entfernen, dann wird nichts gerundet. In der Schlussrechnung die schon abgerechnete Zeit eintragen.
- **Umsatzsteuer:** Bei Auslagen lässt sich die im Preis enthaltene USt (7 % oder 19 %) herausrechnen. Der Satz auf der Rechnung ist je Auslage wählbar (19 % oder 7 %), das Honorar hat immer 19 %.

Das Programm prüft Rechenweg und Format, ersetzt aber keine Steuerberatung.

## Daten

Alles bleibt auf dem eigenen Computer: unter Windows in `%APPDATA%\ERechnung`, unter Linux in `~/.config/ERechnung`.

## Entwicklung

```
cargo test
cargo run
cargo run -- --selftest beispiele   # Beispielrechnungen für Validatoren
```

Renovate sammelt alle Updates und mergt sie einmal im Monat automatisch, sofern der Build grün ist.

Ein Tag `v*` baut und veröffentlicht ein Release. Die Schrift Liberation Sans steht unter der SIL Open Font License (`assets/`).
