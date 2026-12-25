## Neu in 1.10.0

- **Nichts geht still verloren:** Beim Empfänger fragt das Programm nach, bevor Esc oder das Schließen des Fensters angefangene Eingaben verwirft. Entfernte Tätigkeiten und Auslagen holt „Rückgängig“ zurück.
- **Rechnungen ersetzen:** Ist eine Nummer schon vergeben, ihr PDF aber gelöscht oder in einem anderen Ordner, fragt das Programm nach, bevor es die alten Eingaben überschreibt. Ein übriges XML bleibt nicht mehr neben dem neuen PDF liegen. Die Eingabetaste wählt „Abbrechen“.
- **Ordner gewechselt:** Eine geänderte Rechnung bleibt in dem Ordner, in dem sie liegt.
- **Fehler gleich verstehen:** Der Grund steht jetzt unter jedem roten Feld. „Meine Daten“ prüft auch E-Mail, Telefon und USt-IdNr. und sagt beim Speichern, was noch fehlt.
- **Große Schrift im kleinen Fenster:** Betrag und „Rechnung erstellen“ bleiben sichtbar, das Menüband wird zu drei kurzen Menüs. Empfängerliste und Kalender bleiben im Fenster und verdecken wie „Weiter nach unten“ nicht mehr das Feld, in dem man schreibt.
- **Lange Texte und große Beträge:** Lange Namen und Anschriften brechen im PDF um, statt über den Rand zu laufen. Im Formular sind auch Beträge ab 1.000 € ganz zu lesen.
- **Rechnungsordner nicht da:** Liegt er auf einem abgezogenen USB-Stick oder im Netzwerk, sagt das Programm das, statt eine leere Liste zu zeigen.
- **Speichern klappt nicht:** Häufige Gründe stehen auf Deutsch da, etwa eine noch geöffnete Datei. Eine halbe Rechnung bleibt nicht mehr liegen, und beim Ändern bleibt dann die bisherige Fassung ganz erhalten.
- **Tastatur und Vorlesen:** Die Tabulatortaste führt erst durch die Felder und dann zu „Rechnung erstellen“. Das Feld, in dem man gerade ist, und die gewählte Seite fallen mehr auf. Beim Vorlesen nennen gleiche Knöpfe und Felder ihre Zeile. Strg+S speichert auch „Meine Daten“.

## New in 1.10.0

- **Nothing gets lost silently:** For a recipient, the program asks before Esc or closing the window throws away what you have typed. “Rückgängig” brings back removed activities and expenses.
- **Replacing invoices:** If a number is already taken, but its PDF is deleted or in another folder, the program asks before it overwrites the old entries. A leftover XML file no longer stays next to the new PDF. Enter chooses “Abbrechen” (cancel).
- **Changed folder:** An invoice you change stays in the folder it is in.
- **Errors explained at once:** The reason now stands below every red field. “Meine Daten” also checks email, phone and VAT number, and says on saving what is still missing.
- **Large text in a small window:** The amount and “Rechnung erstellen” stay visible, and the ribbon turns into three short menus. The list of recipients and the calendar stay inside the window and, like “Weiter nach unten”, no longer cover the field you are typing in.
- **Long texts and large amounts:** Long names and addresses wrap in the PDF instead of running over the edge. In the form, amounts of 1,000 € and more can be read in full.
- **Invoice folder not there:** If it is on an unplugged USB stick or on the network, the program says so instead of showing an empty list.
- **Saving fails:** Common reasons are given in German, such as a file that is still open. No half-written invoice is left behind, and when changing one fails, the previous version stays complete.
- **Keyboard and screen readers:** The Tab key goes through the fields first and then to “Rechnung erstellen”. The field you are in and the chosen page stand out more. Screen readers say which row a button or field belongs to. Ctrl+S also saves “Meine Daten”.

## Für Entwickler

- Neue Schalter `--version` und `--help`. Unbekannte Schalter enden mit einer Meldung statt mit einem Fenster. Startet das Programm nicht, steht der Grund auch im Terminal.

## Neu in 1.9.0

- Kleine Verbesserungen im Hintergrund

## New in 1.9.0

- Small improvements behind the scenes

## Für Entwickler

- Der Menüpunkt „Was ist neu?“ öffnet das Fenster aus `rust_bausteine::update` statt der Seite auf GitHub.

## Neu in 1.8.5

- Kleine Verbesserungen im Hintergrund

## New in 1.8.5

- Small improvements behind the scenes

## Für Entwickler

- Das Menü am Knopf für Updates kommt aus `rust_bausteine::look::menu_rows` und passt damit in jedes Fenster.

## Neu in 1.8.4

- **Titelleiste:** Sie behält unter Windows ihre Farbe, auch wenn sich in Windows eine Einstellung ändert.
- **Updates:** Reißt die Verbindung ab, meldet das Programm es nach 15 Sekunden, statt bis zu einer halben Stunde zu warten.
- **Kleine Fenster:** Die Knöpfe im Über-Fenster werden nicht mehr abgeschnitten.
- **Ränder:** Leere Kästchen, Felder und Knöpfe heben sich deutlicher vom Hintergrund ab.
- **Schneller da, weniger Arbeitsspeicher:** Das Fenster öffnet sich schneller, und das Programm braucht deutlich weniger Arbeitsspeicher.
- Kleine Verbesserungen im Hintergrund
- **Neuerungen:** Die Stichworte im Update-Fenster sind fett und so schneller zu finden.
- **Vorlesen:** Wird das Fenster mit allen Versionen vorgelesen, nennt jeder Knopf seine Version.
- **Kleine Fenster:** Die Knöpfe im Über-Fenster werden nicht mehr abgeschnitten, und die Tabulatortaste rollt dort zu allem, was sie erreicht.
- **Fedora, openSUSE und Arch:** Dateinamen in weiteren Schriften, etwa Georgisch, erscheinen auch dort, wenn DejaVu installiert ist.

## New in 1.8.4

- **Title bar:** On Windows it keeps its colour, even when a setting changes in Windows.
- **Updates:** When the connection breaks off, the program says so after 15 seconds instead of waiting for up to half an hour.
- **Small windows:** The buttons of the About window are no longer cut off.
- **Borders:** Empty checkboxes, fields and buttons stand out more clearly from the background.
- **Opens faster, less memory:** The window opens faster, and the program needs much less memory.
- Small improvements behind the scenes
- **What is new:** The key words in the update window are bold and quicker to find.
- **Screen readers:** In the window with all versions, every button says which version it installs.
- **Small windows:** The buttons of the About window are no longer cut off, and the Tab key scrolls to everything it reaches there.
- **Fedora, openSUSE and Arch:** File names in further scripts such as Georgian show there too when DejaVu is installed.

## Neu in 1.8.3

- **Große Schrift und kleine Fenster:** Passt ein Dialog nicht ins Fenster, lässt er sich rollen und folgt beim Weiterschalten mit Tab. Beim Empfänger war „Speichern“ sonst nicht zu erreichen.
- **Ordner mit Komma im Namen:** „Ordner öffnen“ und „Ansehen“ zeigen jetzt auch dort das Richtige statt „Dokumente“.
- **Sicherer beim Öffnen:** Unter Windows startet dabei immer der Explorer von Windows, nie ein gleichnamiges Programm aus dem Download-Ordner.
- **Rechnungen speichern:** Hält ein Virenscanner die Datei kurz fest, versucht es das Programm noch einmal. Ein Stromausfall hinterlässt keine leere Datei mehr.
- **Linux:** Neue Rechnungen kann nur noch lesen, wer sie geschrieben hat.

## New in 1.8.3

- **Large text and small windows:** A dialog that does not fit into the window can be scrolled and follows Tab. “Speichern” for a recipient was out of reach before.
- **Folders with a comma in their name:** “Ordner öffnen” and “Ansehen” now show the right place there instead of “Documents”.
- **Safer opening:** On Windows this always starts the Explorer of Windows, never a program of the same name from the download folder.
- **Saving invoices:** If a virus scanner holds the file for a moment, the program tries again. A power cut no longer leaves an empty file.
- **Linux:** New invoices can only be read by the person who wrote them.

## Neu in 1.8.2

- **Gespeicherte Angaben gehen nicht mehr verloren:** Ist die Datei beim Start gesperrt, bleibt sie unverändert und das Programm sagt Bescheid.
- **Kästchen in Menüs:** Leere Kästchen und Auswahlpunkte sind in Menüs wieder zu sehen.
- Kleine Verbesserungen im Hintergrund

## New in 1.8.2

- **Saved details no longer get lost:** If the file is locked at the start, it stays unchanged and the program tells you.
- **Checkboxes in menus:** Empty checkboxes and option buttons can be seen in menus again.
- Small improvements behind the scenes

## Neu in 1.8.1

- **Installation:** Beim ersten Mal lässt sich der Ordner wählen. Danach bleibt es bei diesem Ordner.
- **Hinweis auf neue Versionen:** Gibt es eine neue Version, öffnet sich nach dem Start einmal ein Fenster dazu.

## New in 1.8.1

- **Installation:** The first time you can choose the folder. After that it stays the same.
- **Notice about new versions:** When there is a new version, a window about it opens once after the start.
