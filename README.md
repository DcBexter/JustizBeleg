<h1><img src="assets/logo.svg" alt="JustizBeleg" width="420"></h1>

**[ZUGFeRD](https://www.ferd-net.de/standards/zugferd) und [XRechnung](https://xeinkauf.de/xrechnung/) einfach erstellen, inklusive Abrechnung nach [JVEG](https://www.gesetze-im-internet.de/jveg/)**

[E-Rechnungen](https://e-rechnung-bund.de/e-rechnung/) schreiben, ohne Buchhaltungsprogramm und ohne Abo: Tätigkeiten, Zeiten und Auslagen eintragen, auf „Rechnung erstellen“ klicken, fertig.

Gedacht für alle, die **nach Zeit abrechnen**: Sachverständige, Dolmetscher, Berater, Freiberufler, Dozenten, Handwerker. Wer für Gerichte arbeitet, bekommt die Rundungsregeln des JVEG gleich dazu.

## Herunterladen

Unter [Releases](../../releases/latest), eine Installation ist nicht nötig:

- **Windows:** `JustizBeleg.exe` starten. Solange das Programm nicht signiert ist, warnt Windows beim ersten Start: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Linux:** `JustizBeleg-linux-x86_64.tar.gz` entpacken und `./justizbeleg` starten.

## So geht’s

1. Beim ersten Start führt ein kurzer Assistent durch Anschrift, Steuernummer, IBAN, Stundensatz und Rechnungsordner. Er lässt sich überspringen, alles steht später unter **Meine Daten**.
2. **Rechnung schreiben:** Empfänger auswählen oder neu anlegen. Unter **Empfänger** stehen alle gespeicherten.
3. **Datum des Termins** aus dem Kalender wählen oder eintippen, dann die **Tätigkeiten** mit Dauer eintragen, auf die Minute genau.
4. **Fahrt und Auslagen** hinzufügen, jeweils mit Dauer, Preis oder beidem. Die Dauer zählt zum Honorar.
5. Mit JVEG angeben, ob es der letzte Termin in der Sache ist.
6. Unten steht laufend der Betrag. **Rechnung erstellen** speichert die Rechnung und bietet an, sie anzusehen.

Die Schriftgröße lässt sich oben im Menüband ändern.

Die Rechnungsnummer zählt von selbst weiter, etwa 2027-001, 2027-002, und beginnt im neuen Jahr wieder bei 1. Sie lässt sich überschreiben, danach geht es mit der eigenen Nummer weiter.

Fehlt beim Erstellen noch etwas, sind die Felder rot markiert.

Unter **Meine Rechnungen** stehen alle Rechnungen aus dem Rechnungsordner, mit einer Suche nach Nummer, Datum, Empfänger und Betrag. Welcher Ordner das ist, lässt sich unter **Meine Daten** auswählen. Dort lässt sich jede ansehen, als **Vorlage** für eine neue übernehmen oder **ändern**. Ändern ersetzt die vorhandenen Dateien und ist deshalb nur für Rechnungen gedacht, die noch nicht verschickt sind.

## Welche Datei verschicken?

| Datei | Format | Wofür |
|---|---|---|
| `Rechnung_….pdf` | ZUGFeRD | Der Normalfall: ein lesbares PDF, in dem die Rechnungsdaten als XML stecken. Für sich allein eine vollständige E-Rechnung. |
| `Rechnung_….xml` | XRechnung | Für Behörden, die nur reine XRechnung annehmen. Entsteht, sobald eine Leitweg-ID eingetragen ist. |

Es wird immer nur **eine** der beiden Dateien eingereicht. Welche und auf welchem Weg, sagt der Empfänger. Bei Gerichten ist das je nach Bundesland verschieden.

## Wie gerechnet wird

- **Umsatzsteuer:** Das Honorar hat 19 %. Bei Auslagen ist der Satz je Zeile wählbar (19 % oder 7 %), und im Preis enthaltene USt lässt sich herausrechnen, etwa die 7 % einer Fahrkarte.
- **Zeit:** Abgerechnet wird auf die Minute genau.
- **Mit JVEG:** Ist der letzte Termin dabei, wird die *Gesamtzeit* nach [§ 8 Abs. 2 JVEG](https://www.gesetze-im-internet.de/jveg/__8.html) gerundet: die letzte angefangene Stunde zählt bis 30 Minuten halb, darüber voll. Kommen noch weitere Termine, bleibt es bei der genauen Zeit. Beim letzten Termin sucht das Programm die früheren Rechnungen zum selben Aktenzeichen im Rechnungsordner und rechnet deren Zeit mit ein.
- **Wo es im JVEG steht:** [§ 8](https://www.gesetze-im-internet.de/jveg/__8.html) Grundsatz und Rundung, auch Reise- und Wartezeit zählt zum Honorar; [§ 9](https://www.gesetze-im-internet.de/jveg/__9.html) Stundensätze; [§ 5](https://www.gesetze-im-internet.de/jveg/__5.html) Fahrtkosten; [§ 7](https://www.gesetze-im-internet.de/jveg/__7.html) und [§ 12](https://www.gesetze-im-internet.de/jveg/__12.html) Auslagen und Umsatzsteuer.

## Was es nicht kann

- Rechnungen ohne Umsatzsteuer, also Kleinunternehmer, Steuerbefreiungen und Reverse Charge
- Rechnungen ins Ausland oder in anderen Währungen
- Gutschriften, Rabatte, Anzahlungen und förmliche Korrekturen schon verschickter Rechnungen

Das Programm ersetzt keine Steuerberatung. Es ist ein privates Projekt und kein Angebot der Justiz.

## Updates

Das Programm sucht beim Start nach einer neuen Version, höchstens alle sechs Stunden. Gibt es eine, steht oben **Update installieren**: Ein Klick lädt sie, prüft sie, tauscht die Programmdatei aus und startet neu. Eine angefangene Rechnung bleibt dabei erhalten.

## Datenschutz

Alle Angaben und Rechnungen bleiben auf dem eigenen Computer. Ins Internet geht das Programm nur für Updates: Dabei fragt es GitHub nach der neuesten Version und übermittelt keine Rechnungsdaten. Die Suche beim Start lässt sich unter **Über** abschalten. Die eigenen Angaben und die Eingaben zu jeder Rechnung liegen unter Windows in `%APPDATA%\JustizBeleg`, unter Linux in `~/.config/JustizBeleg`.

---

Open Source unter der [MIT-Lizenz](LICENSE). Lizenzen der verwendeten Bibliotheken und Schriften: [LIZENZEN-DRITTER.txt](../../releases/latest/download/LIZENZEN-DRITTER.txt)
