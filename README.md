# ERechnung

E-Rechnungen schreiben, ohne Buchhaltungsprogramm und ohne Abo: Termine, Zeiten und Auslagen eintragen, auf „Rechnung erstellen“ klicken, fertig.

Gedacht für alle, die **nach Zeit abrechnen**: Sachverständige, Dolmetscher, Berater, Freiberufler, Dozenten, Handwerker. Wer für Gerichte arbeitet, bekommt die Rundungsregeln des JVEG gleich dazu.

## Herunterladen

Unter [Releases](../../releases/latest), eine Installation ist nicht nötig:

- **Windows:** `ERechnung.exe` starten. Solange das Programm nicht signiert ist, warnt Windows beim ersten Start: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Linux:** `ERechnung-linux-x86_64.tar.gz` entpacken und `./erechnung` starten.

## So geht’s

1. **Meine Daten** einmal ausfüllen: Anschrift, Steuernummer, IBAN, Stundensatz. Dort steht auch, ob nach JVEG abgerechnet wird.
2. **Rechnung schreiben:** Empfänger auswählen oder neu anlegen. Unter **Empfänger** stehen alle gespeicherten.
3. **Termine** mit Fahrzeit und Arbeitszeit eintragen, auf die Minute genau.
4. **Fahrtkosten und Auslagen** hinzufügen: Kilometergeld, Fahrkarten, Sonstiges.
5. Unten steht laufend der Betrag. **Rechnung erstellen** speichert die Rechnung und bietet an, sie anzusehen.

Die Schriftgröße lässt sich oben im Menüband ändern.

Die nächste Rechnungsnummer schlägt das Programm selbst vor.

Unter **Meine Rechnungen** stehen alle Rechnungen aus dem Rechnungsordner. Welcher Ordner das ist, lässt sich unter **Meine Daten** auswählen. Dort lässt sich jede ansehen, als **Vorlage** für eine neue übernehmen oder **ändern**. Ändern ersetzt die vorhandenen Dateien und ist deshalb nur für Rechnungen gedacht, die noch nicht verschickt sind.

## Welche Datei verschicken?

| Datei | Format | Wofür |
|---|---|---|
| `Rechnung_….pdf` | ZUGFeRD | Der Normalfall: ein lesbares PDF, in dem die Rechnungsdaten als XML stecken. Für sich allein eine vollständige E-Rechnung. |
| `Rechnung_….xml` | XRechnung | Für Behörden, die nur reine XRechnung annehmen. Entsteht, sobald eine Leitweg-ID eingetragen ist. |

Es wird immer nur **eine** der beiden Dateien eingereicht. Welche und auf welchem Weg, sagt der Empfänger. Bei Gerichten ist das je nach Bundesland verschieden.

## Wie gerechnet wird

- **Umsatzsteuer:** Das Honorar hat 19 %. Bei Auslagen ist der Satz je Zeile wählbar (19 % oder 7 %), und im Preis enthaltene USt lässt sich herausrechnen, etwa die 7 % einer Fahrkarte.
- **Zeit:** Abgerechnet wird auf die Minute genau.
- **Mit JVEG:** Ist der letzte Termin dabei, wird die *Gesamtzeit* nach § 8 Abs. 2 JVEG gerundet: die letzte angefangene Stunde zählt bis 30 Minuten halb, darüber voll. Bei Teilrechnungen das Häkchen entfernen und in der Schlussrechnung die schon abgerechnete Zeit eintragen.

## Was es nicht kann

- Rechnungen ohne Umsatzsteuer, also Kleinunternehmer, Steuerbefreiungen und Reverse Charge
- Rechnungen ins Ausland oder in anderen Währungen
- Gutschriften, Rabatte, Anzahlungen und förmliche Korrekturen schon verschickter Rechnungen

Das Programm ersetzt keine Steuerberatung.

## Datenschutz

Alles bleibt auf dem eigenen Computer, das Programm geht nicht ins Internet. Die eigenen Angaben und die Eingaben zu jeder Rechnung liegen unter Windows in `%APPDATA%\ERechnung`, unter Linux in `~/.config/ERechnung`.

---

Mitentwickeln: [CONTRIBUTING.md](CONTRIBUTING.md)
