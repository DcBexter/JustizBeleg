## Neu in 1.14.3

- **Setup für alle Benutzer (Windows):** Es fragt nicht mehr nach dem Ordner, das Programm kommt immer in den Programmordner von Windows. Bestehende Installationen bleiben, wo sie sind. Wer nur für das eigene Konto installiert, wählt den Ordner weiter selbst.
- **Updates:** Suchen und Laden enden sofort mit „Abbrechen“ oder Esc. In kleinen Fenstern bleiben alle Knöpfe sichtbar, nur der Text rollt.
- **Alles sortieren:** Bei Ordnern, Dateien, Dateitypen und Duplikaten sortiert jetzt jede Spalte. Im Terminal wechselt die Taste t die Spalte, und ein großes T dreht die Reihenfolge um.
- **Esc bricht ab:** Einlesen, Vergleichen und Löschen enden damit wie mit dem Knopf „Abbrechen“.
- **Duplikate sicherer löschen:** Kurz vor dem Löschen sieht das Programm nach, ob die Datei, die bleiben soll, noch da und unverändert ist. Sonst bleiben auch die anderen.
- **Duplikate suchen:** Das braucht weniger Speicher, und das Fenster stockt nicht mehr, wenn ein Ordner neu eingelesen wurde.
- **Bildschirmleser und Tastatur:** Fenster, Fortschritt und Spaltenköpfe haben einen Namen, Ergebnisse werden angesagt. Ein Rahmen oder eine farbige Linie zeigt, welcher Spaltenkopf oder welche Trennlinie gerade gewählt ist. Auf farbigen Knöpfen ist der Rahmen deutlicher.
- **Schmale Terminals:** Namen von Laufwerken und Ordnern bleiben lesbar, Meldungen enden nicht mehr mitten im Wort.
- **Cloud-Dateien und Verknüpfungen (Windows):** Das Programm erkennt sie jetzt auch dann immer, wenn es mit Administratorrechten ein ganzes Laufwerk einliest.
- **Kein endloses Warten:** Geht im Hintergrund etwas schief, sagt die Ansicht das und bleibt bedienbar.
- **Ungewöhnliche Namen:** Zeilenumbrüche und unsichtbare Zeichen für die Schreibrichtung erscheinen im Fenster als Ersatzzeichen.
- **Pakete installieren (Linux):** Wer die Frage nach dem Passwort schließt, bekommt keine Fehlermeldung mehr.
- **Einstellungen:** Sind sie ein Link auf eine Datei, die gerade fehlt, bleibt der Link beim Speichern erhalten.
- **Bildschirmleser:** Bei Kästchen, Knöpfen und Auswahlpunkten neben einer Beschriftung wird jetzt beides vorgelesen, die Beschriftung und der eigene Text. Ein Knopf, der ein Tastenkürzel zeigt, nennt also auch das Kürzel.

## New in 1.14.3

- **Setup for all users (Windows):** It no longer asks for the folder, the program always goes into the program folder of Windows. Existing installations stay where they are. If you install only for your own account, you still choose the folder.
- **Updates:** Searching and downloading stop at once with “Cancel” or Esc. In small windows all buttons stay visible, only the text scrolls.
- **Sort everything:** For folders, files, file types and duplicates every column can now be sorted. In the terminal the key t changes the column, and a capital T reverses the order.
- **Esc cancels:** It stops reading, comparing and deleting, just like the “Cancel” button.
- **Delete duplicates more safely:** Right before deleting, the program checks that the file you keep is still there and unchanged. If not, the others stay as well.
- **Look for duplicates:** This needs less memory, and the window no longer stalls after a folder was read again.
- **Screen readers and keyboard:** Windows, progress and column titles have a name, results are announced. A frame or a coloured line shows which column title or dividing line is chosen at the moment. On coloured buttons the frame is easier to see.
- **Narrow terminals:** Names of drives and folders stay readable, messages no longer end in the middle of a word.
- **Cloud files and links (Windows):** The program now always recognises them, also when it reads a whole drive with administrator rights.
- **No endless waiting:** If something goes wrong in the background, the view says so and still reacts.
- **Unusual names:** Line breaks and invisible characters for the writing direction appear as a substitute character in the window.
- **Installing packages (Linux):** Closing the question for the password no longer leads to an error message.
- **Settings:** If they are a link to a file that is missing at the moment, the link is kept when saving.
- **Screen readers:** For checkboxes, buttons and options beside a label, both are now read aloud: the label and their own text. So a button that shows a shortcut also says which one it is.

## Für Entwickler

- rust-bausteine v0.5.0.

## Neu in 1.14.2

- **Vorlesen unter Linux:** Fehlerhafte Nachrichten anderer Programme trennen nicht mehr die Verbindung zum Bildschirmvorleser und belegen nicht mehr übermäßig viel Speicher.
- Kleine Verbesserungen im Hintergrund

## New in 1.14.2

- **Screen readers on Linux:** Faulty messages from other programs no longer cut the connection to the screen reader or use up large amounts of memory.
- Small improvements behind the scenes

## Für Entwickler

- rust-bausteine v0.4.19.
- `zbus` 5.19.2 und `zvariant` 5.15.2 gegen RUSTSEC-2026-0740 und RUSTSEC-2026-0741.

## Neu in 1.14.1

- **Vorlesen unter Linux:** Eine ungewöhnliche Nachricht eines anderen Programms trennt nicht mehr die Verbindung zum Bildschirmvorleser.
- **Gesperrte Ordner in Linux:** Verrät ein Ordner nur die Namen seiner Dateien, gilt er selbst als nicht lesbar. Bisher zählte jede Datei darin als eigener Ordner.
- **Duplikate gezielter suchen:** Die Suche lässt sich auf den gewählten Ordner beschränken, und die Funde lassen sich nach jeder Spalte sortieren.
- **Duplikate schneller markieren:** Im Fenster gibt es dafür ein Menü: alle bis auf die neueste oder die älteste, oder alle in einem bestimmten Ordner. Von jeder Datei bleibt eine übrig. Darüber steht, wie viele Dateien zu viel sind.
- **Gesperrte Ordner:** Die Ansicht sagt, wie viele Ordner sich nicht lesen ließen.
- **Löschfrage im Terminal:** Ein Ja zählt erst, wenn die ganze Frage zu sehen war. Ist das Terminal dafür zu klein, steht das da.
- **Netzlaufwerke:** Antwortet eines nicht, bleibt das Programm beim Einlesen trotzdem bedienbar.
- Wird beim Löschen inzwischen bekannt, dass von weiteren Duplikaten keines übrig bliebe, kommt die Frage noch einmal.

## New in 1.14.1

- **Screen readers on Linux:** An unusual message from another program no longer cuts the connection to the screen reader.
- **Locked folders on Linux:** If a folder only tells the names of its files, the folder itself counts as not readable. So far every file in it counted as a folder of its own.
- **Look for duplicates where it matters:** The search can be limited to the chosen folder, and what it finds can be sorted by every column.
- **Mark duplicates faster:** The window has a menu for it: all but the newest or the oldest, or all in a certain folder. One of each file stays. Above the list you see how many files are superfluous.
- **Locked folders:** The view says how many folders could not be read.
- **Question before deleting in the terminal:** A yes only counts once the whole question was on the screen. If the terminal is too small for that, it says so.
- **Network drives:** If one does not answer, the program still reacts while reading it.
- If it turns out in the meantime that none would be left of further duplicates, the question comes once more.

## Für Entwickler

- rust-bausteine v0.4.17.
- `zbus` 5.19.1 gegen RUSTSEC-2026-0724.

## Neu in 1.14.0

- „Meine Rechnungen“ lässt sich mit einem Klick auf Nummer, Datum, Empfänger oder Betrag sortieren. Ein zweiter Klick dreht die Reihenfolge um

## New in 1.14.0

- “Meine Rechnungen” can be sorted with a click on number, date, recipient or amount. A second click reverses the order

## Neu in 1.13.1

- Kleine Verbesserungen im Hintergrund

## New in 1.13.1

- Small improvements behind the scenes

## Für Entwickler

- `jiff` statt `chrono`, das nicht mehr gepflegt wird (RUSTSEC-2026-0543).

## Neu in 1.13.0

- Kleine Verbesserungen im Hintergrund
- **Updates über das Setup:** Wurde das Programm in Windows mit dem Setup installiert, bringt ein Update jetzt alles mit, auch neue Menüpunkte und Verknüpfungen, und in den Windows-Einstellungen steht die richtige Version. Ihre Antworten von der ersten Installation gelten weiter. Gefragt wird nur, wenn eine Option neu dazukommt.
- **Für alle Benutzer:** Das Setup fragt beim ersten Mal, ob es nur für Sie oder für alle Benutzer dieses Computers installiert. Für alle braucht es Administratorrechte, auch bei jedem Update.

## New in 1.13.0

- Small improvements behind the scenes
- **Updates through the setup:** If the program was installed with the setup on Windows, an update now brings everything along, including new menu items and shortcuts, and the Windows settings show the right version. Your answers from the first installation still apply. You are only asked when there is a new option.
- **For all users:** The first time, the setup asks whether to install just for you or for all users of this computer. For all users it needs administrator rights, also for every update.

## Für Entwickler

- rust-bausteine v0.4.15.

## Neu in 1.12.0

- **Linux:** Das Programm läuft jetzt auch auf Red Hat Enterprise Linux, AlmaLinux und Rocky Linux ab Version 9.
- Kleine Verbesserungen im Hintergrund

## New in 1.12.0

- **Linux:** The program now also runs on Red Hat Enterprise Linux, AlmaLinux and Rocky Linux from version 9 on.
- Small improvements behind the scenes

## Neu in 1.11.0

- **Menüband:** Die geöffnete Seite und die Schaltfläche, die mit der Tastatur ausgewählt ist, sind deutlicher zu erkennen.
- **Fenster „Über“:** In kleinen Programmfenstern stehen die Knöpfe zum Schließen und zum Suchen nach Updates immer unten im Blick. Nur der Text darüber wird gescrollt.
- **Menüs:** Häkchen und Punkte sind deutlich zu erkennen. Was eingeschaltet ist, ist farbig gefüllt.
- **Dialoge mit der Tastatur:** Ein Dialog öffnet im ersten Eingabefeld oder auf seinem Hauptknopf, und die Eingabetaste drückt ihn. Fragt er, ob etwas endgültig gelöscht werden soll, liegt sie auf „Abbrechen“. Danach ist man wieder bei dem Knopf, von dem man kam.
- **Menüs mit der Tastatur:** Nach Eingabetaste oder Esc geht es mit Tab beim Menü weiter statt oben im Fenster.
- **Besser zu sehen und zu hören:** Eine geöffnete Auswahl behält ihren Rand, in Menüs ist Ausgewähltes deutlich hervorgehoben, der Balken beim Herunterladen zeigt auch, wie weit es noch ist, und Bildschirmleser nennen auch Kästchen in Zeilen ohne Beschriftung.
- **Klarere Hinweise beim Update:** Ist die Seite gestört, von der die Updates kommen, steht das jetzt da, statt nach der Internetverbindung zu fragen. Bricht eine Suche oder ein Update unerwartet ab, sagt das Fenster es verständlich.
- **Fenster „Über“, „Was ist neu?“ und „Andere Version installieren“:** Sie zeigen immer einen Scrollbalken, wenn es noch mehr zu sehen gibt, und ragen in sehr kleinen Programmfenstern nicht mehr über den Rand.
- **Einstellungen:** Sie werden auch dann gespeichert, wenn mehrere Fenster zugleich speichern und der Rechner stark ausgelastet ist.
- **Update bei mehreren Fenstern:** Lässt es sich nicht einspielen, weil noch ein anderes Fenster des Programms offen ist, steht das jetzt da, mit dem nächsten Schritt. Installieren zwei Fenster gleichzeitig, kommen sie sich nicht mehr in die Quere.
- **Update und Virenscanner:** Hält ein Virenscanner die neue Version kurz fest, wartet das Update, statt abzubrechen. Klappt es am Ende nicht, kommt die bisherige Version zurück, und wenn selbst das nicht geht, sagt das Fenster, dass man das Programm neu herunterladen muss.
- **„Über“ und „Was ist neu?“:** Sie bleiben offen, wenn man sie mit gehaltener Eingabetaste aus dem Menü öffnet. Schließt man sie mit der Tastatur, geht es dort weiter, wo man vorher war.
- **Update-Fenster mit der Tastatur:** Wer „Was ist neu?“ mit der Eingabetaste schließt und sie noch einmal drückt, installiert nicht mehr versehentlich die neue Version, deren Fenster gerade erschienen ist. Geht dieses Fenster nach dem Start auf, während man noch tippt, löst das ebenfalls nichts mehr aus: Außer Esc wirkt darin erst dann eine Taste, wenn man eine Sekunde lang nichts gedrückt hat.
- **Tastatur besser zu sehen:** Knöpfe und Kästchen, die man mit Tab oder den Pfeiltasten erreicht hat, haben jetzt einen deutlichen Rand, ebenso Einträge in aufgeklappten Auswahllisten und „Lizenztext anzeigen“ im Fenster „Über“. Links werden wie bisher unterstrichen.

## New in 1.11.0

- **Ribbon:** The open page and the button reached with the keyboard are easier to see.
- **The window "About":** In small program windows the buttons to close it and to look for updates always stay in sight at the bottom. Only the text above them scrolls.
- **Menus:** Check marks and dots are easy to see. What is on is filled with colour.
- **Dialogs with the keyboard:** A dialog opens in its first field or on its main button, and Enter presses that button. When it asks whether to delete something for good, Enter means "Cancel". Afterwards you are back at the button you came from.
- **Menus with the keyboard:** After Enter or Esc, Tab goes on from the menu instead of from the top of the window.
- **Easier to see and hear:** An open choice keeps its border, what is selected in a menu stands out clearly, the bar of a download also shows how far it still has to go, and screen readers also name checkboxes in rows without a label.
- **Clearer messages when updating:** When the site the updates come from has a problem, the notice now says so instead of asking about the internet connection. If a search or an update breaks off unexpectedly, the window says so in plain words.
- **The windows "About", "What is new?" and "Install another version":** They always show a scroll bar when there is more to see, and in very small program windows they no longer reach beyond the edge.
- **Settings:** They are saved even when several windows save at once on a very busy computer.
- **Updating with several windows:** If an update cannot be installed because another window of the program is still open, the message now says so and names the next step. Two windows installing at the same time no longer get in each other's way.
- **Updates and virus scanners:** If a virus scanner holds the new version for a moment, the update waits instead of giving up. If it does not work out in the end, the version before comes back, and if even that fails, the window says that the program has to be downloaded again.
- **"About" and "What is new?":** They stay open when opened from the menu with Enter held down. Closed with the keyboard, they take you back to where you were.
- **Update windows with the keyboard:** Closing "What is new?" with Enter and pressing it once more no longer installs by accident the new version whose window has just appeared. If that window comes up after the start while you are still typing, this no longer sets anything off either: apart from Esc, no key works in it until you have pressed nothing for a second.
- **Keyboard easier to follow:** Buttons and checkboxes you reach with Tab or the arrow keys now have a clear border, and so do entries in open choice lists and "Show the licence text" in the window "About". Links are underlined as before.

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
