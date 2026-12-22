<h1><img src="assets/logo.svg" alt="JustizBeleg" width="420"></h1>

[![Version](https://img.shields.io/github/v/release/DcBexter/JustizBeleg?label=Version)](../../releases/latest)
[![Build](https://img.shields.io/github/actions/workflow/status/DcBexter/JustizBeleg/release.yml?branch=main&label=Build)](../../actions/workflows/release.yml)
[![Sicherheit](https://sonarcloud.io/api/project_badges/measure?project=DcBexter_JustizBeleg&metric=security_rating)](https://sonarcloud.io/summary/overall?id=DcBexter_JustizBeleg)
[![Downloads](https://img.shields.io/github/downloads/DcBexter/JustizBeleg/total?label=Downloads)](../../releases)
[![Ko-fi](https://img.shields.io/badge/Ko--fi-unterst%C3%BCtzen-FF5E5B?logo=kofi&logoColor=white)](https://ko-fi.com/DcBexter)

**[ZUGFeRD](https://www.ferd-net.de/standards/zugferd) und [XRechnung](https://xeinkauf.de/xrechnung/) einfach erstellen, inklusive Abrechnung nach [JVEG](https://www.gesetze-im-internet.de/jveg/)**

Schreibt [E-Rechnungen](https://e-rechnung-bund.de/e-rechnung/) für Sachverständige, Dolmetscher und alle anderen, die nach Zeit abrechnen. Kostenlos und ohne Anmeldung.

## Herunterladen

- **Windows:** [JustizBeleg-Setup.exe](../../releases/latest/download/JustizBeleg-Setup.exe) herunterladen, starten und auf **Installieren** klicken. Danach liegt das Programm auf dem Desktop und im Startmenü. Warnt Windows vorher: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Windows ohne Installation:** [JustizBeleg.exe](../../releases/latest/download/JustizBeleg.exe) herunterladen und starten.
- **Linux:** [JustizBeleg-linux-x86_64.tar.gz](../../releases/latest/download/JustizBeleg-linux-x86_64.tar.gz) entpacken und `./justizbeleg` starten.

## So geht’s

1. Beim ersten Start die eigenen Angaben eintragen.
2. Empfänger, Termin, Tätigkeiten und Auslagen eintragen.
3. Auf **Rechnung erstellen** klicken und die PDF-Datei verschicken. Sie ist bereits eine vollständige E-Rechnung.

Verlangt eine Behörde eine reine XRechnung, beim Empfänger die Leitweg-ID eintragen. Dann entsteht zusätzlich eine XML-Datei, und nur diese wird verschickt.

## Abrechnung nach JVEG

Abgerechnet wird auf die Minute genau. Erst beim letzten Termin wird die Gesamtzeit gerundet, die Zeit aus früheren Rechnungen zum selben Aktenzeichen zählt dabei mit.

Zum Nachlesen: [§ 8](https://www.gesetze-im-internet.de/jveg/__8.html) Rundung, Reise- und Wartezeit · [§ 9](https://www.gesetze-im-internet.de/jveg/__9.html) Stundensätze · [§ 5](https://www.gesetze-im-internet.de/jveg/__5.html) Fahrtkosten · [§ 7](https://www.gesetze-im-internet.de/jveg/__7.html) und [§ 12](https://www.gesetze-im-internet.de/jveg/__12.html) Auslagen und Umsatzsteuer

## Gut zu wissen

- **Nicht möglich:** Rechnungen ohne Umsatzsteuer (etwa Kleinunternehmer), ins Ausland oder in anderen Währungen, Gutschriften und Anzahlungen.
- **Datenschutz:** Alle Angaben und Rechnungen bleiben auf dem eigenen Computer. Ins Internet geht das Programm nur, um bei GitHub nach Updates zu suchen. Das lässt sich unter **Über** abschalten.
- **Entfernen:** in Windows unter **Einstellungen → Apps**, sonst die Programmdatei löschen. Die eigenen Angaben bleiben erhalten, sie liegen in `%APPDATA%\JustizBeleg`, unter Linux in `~/.config/JustizBeleg`.
- Privates Projekt, kein Angebot der Justiz und kein Ersatz für eine Steuerberatung.

---

[MIT-Lizenz](LICENSE) · [Lizenzen der Bibliotheken](../../releases/latest/download/LIZENZEN-DRITTER.txt) · [Fehler melden](../../issues)
