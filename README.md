<h1 align="center"><img src="packaging/logo.png" alt="JustizBeleg" width="800"></h1>

<p align="center">
<a href="../../releases/latest"><img src="https://img.shields.io/github/v/release/DcBexter/JustizBeleg?label=Version" alt="Version"></a>
<a href="../../actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/DcBexter/JustizBeleg/ci.yml?branch=main&amp;label=Build" alt="Build"></a>
<a href="https://sonarcloud.io/summary/overall?id=DcBexter_JustizBeleg"><img src="https://sonarcloud.io/api/project_badges/measure?project=DcBexter_JustizBeleg&amp;metric=security_rating" alt="Sicherheit"></a>
<a href="../../releases"><img src="https://img.shields.io/github/downloads/DcBexter/JustizBeleg/total?label=Downloads" alt="Downloads"></a>
<a href="https://ko-fi.com/DcBexter"><img src="https://img.shields.io/badge/Ko--fi-unterst%C3%BCtzen-FF5E5B?logo=kofi&amp;logoColor=white" alt="Ko-fi"></a>
</p>

<p align="center"><b><a href="https://www.ferd-net.de/standards/zugferd">ZUGFeRD</a> und <a href="https://xeinkauf.de/xrechnung/">XRechnung</a> einfach erstellen, inklusive Abrechnung nach <a href="https://www.gesetze-im-internet.de/jveg/">JVEG</a></b><br>
Für Windows und Linux, kostenlos und ohne Anmeldung</p>

Schreibt [E-Rechnungen](https://e-rechnung-bund.de/e-rechnung/) für Sachverständige, Dolmetscher und alle anderen, die nach Zeit abrechnen.

## Herunterladen

- **Windows 10/11:** [JustizBeleg-Setup.exe](../../releases/latest/download/JustizBeleg-Setup.exe) herunterladen, starten und auf **Installieren** klicken. Danach liegt das Programm auf dem Desktop und im Startmenü. Warnt Windows vorher: „Weitere Informationen“ → „Trotzdem ausführen“.
- **Windows ohne Installation:** [JustizBeleg.exe](../../releases/latest/download/JustizBeleg.exe) herunterladen und starten.
- **Ubuntu ab 22.04, Debian ab 12:** [JustizBeleg-linux-amd64.deb](../../releases/latest/download/JustizBeleg-linux-amd64.deb) herunterladen und mit `sudo apt install ./JustizBeleg-linux-amd64.deb` installieren.
- **Fedora, openSUSE:** [JustizBeleg-linux-x86_64.rpm](../../releases/latest/download/JustizBeleg-linux-x86_64.rpm) herunterladen und mit `sudo dnf install ./JustizBeleg-linux-x86_64.rpm` installieren, in openSUSE mit `sudo zypper install --allow-unsigned-rpm ./JustizBeleg-linux-x86_64.rpm`.
- **Anderes Linux:** [JustizBeleg-linux-x86_64.tar.gz](../../releases/latest/download/JustizBeleg-linux-x86_64.tar.gz) entpacken und `./justizbeleg` starten.

## So geht’s

1. Beim ersten Start die eigenen Angaben eintragen.
2. Empfänger, Art der Rechnung, Tätigkeiten und Auslagen eintragen.
3. Auf **Rechnung erstellen** klicken und die PDF-Datei verschicken. Sie ist bereits eine vollständige E-Rechnung.

Verlangt eine Behörde eine reine XRechnung, beim Empfänger die Leitweg-ID eintragen. Dann entsteht zusätzlich eine XML-Datei, und nur diese wird verschickt.

## Abrechnung nach JVEG

Abgerechnet wird auf die Minute genau. Nur der letzte Termin in einer Sache wird auf halbe Stunden aufgerundet.

Zum Nachlesen: [§ 8](https://www.gesetze-im-internet.de/jveg/__8.html) Rundung, Reise- und Wartezeit · [§ 9](https://www.gesetze-im-internet.de/jveg/__9.html) Stundensätze · [§ 5](https://www.gesetze-im-internet.de/jveg/__5.html) Fahrtkosten · [§ 7](https://www.gesetze-im-internet.de/jveg/__7.html) und [§ 12](https://www.gesetze-im-internet.de/jveg/__12.html) Auslagen, Schreibgebühr und Umsatzsteuer

## Gut zu wissen

- **Nicht möglich:** Rechnungen ohne Umsatzsteuer (etwa Kleinunternehmer), ins Ausland oder in anderen Währungen, Gutschriften und Anzahlungen.
- **Statistik:** **Meine Rechnungen** zeigt für jedes Jahr die Summen, auf Wunsch auch nach Monaten und Empfängern.
- **Dunkle Darstellung:** richtet sich nach dem System und lässt sich unter **Meine Daten → Darstellung** fest einstellen.
- **Datenschutz:** Alle Angaben und Rechnungen bleiben auf dem eigenen Computer. Ins Internet geht das Programm nur, um bei GitHub nach Updates zu suchen. Das lässt sich unter **Über** abschalten.
- **Entfernen:** in Windows unter **Einstellungen → Apps**, in Ubuntu und Debian mit `sudo apt remove justizbeleg`, in Fedora mit `sudo dnf remove justizbeleg`, in openSUSE mit `sudo zypper remove justizbeleg`, sonst die Programmdatei löschen. Die eigenen Angaben bleiben erhalten, sie liegen alle in einem Ordner: `%APPDATA%\JustizBeleg`, unter Linux in `~/.config/JustizBeleg`.
- Privates Projekt, kein Angebot der Justiz und kein Ersatz für eine Steuerberatung.

## Einblicke

<table>
<tr>
<td width="50%" align="center"><img src="packaging/bildschirm.png" alt="Meine Rechnungen: Summen für 2026 und Balken nach Monaten und Empfängern"><br><b>Statistik</b><br>Auf einen Blick sehen, wie viel in welchem Monat und für wen abgerechnet wurde.</td>
<td width="50%" align="center"><img src="packaging/bildschirm-rechnung.png" alt="Eine Rechnung schreiben: Empfänger, Angaben zur Rechnung und Tätigkeiten"><br><b>Rechnung schreiben</b><br>Schritt für Schritt ausfüllen, der Betrag rechnet sich dabei von selbst aus.</td>
</tr>
<tr>
<td width="50%" align="center"><img src="packaging/bildschirm-pdf.png" alt="Ausschnitt einer fertigen Rechnung mit Zeitaufwand, Honorar, Fahrtkosten und Umsatzsteuer"><br><b>Fertige Rechnung</b><br>Ein sauberes PDF zum Verschicken, das die E-Rechnung schon enthält.</td>
<td width="50%" align="center"><img src="packaging/bildschirm-dunkel.png" alt="Dasselbe Formular in der dunklen Darstellung"><br><b>Dunkle Darstellung</b><br>Schont abends die Augen, und die Schrift lässt sich mit einem Klick vergrößern.</td>
</tr>
</table>

---

[MIT-Lizenz](LICENSE) · [Lizenzen der Bibliotheken](../../releases/latest/download/LIZENZEN.txt) · [Fehler melden](../../issues) · [Sicherheitslücke melden](SECURITY.md) · [Mitentwickeln](CONTRIBUTING.md) · [Weitere Programme](https://dcbexter.github.io)
