# Entwicklung

Rust-Programm mit [egui](https://github.com/emilk/egui) als Oberfläche.

| Datei | Inhalt |
|---|---|
| `src/rechnung.rs` | Eingaben prüfen, rechnen, XML nach EN 16931 (Syntax CII) |
| `src/pdf.rs` | sichtbare Rechnung als PDF/A-3b mit eingebettetem XML |
| `src/oberflaeche.rs` | Fenster und gespeicherte Daten |
| `src/update.rs` | Updates suchen, prüfen und installieren (Namen der Dateien wie in `release.yml`) |

```
cargo test
cargo run
cargo run -- --selftest beispiele   # Beispielrechnungen für Validatoren
```

Mit der Umgebungsvariable `ERECHNUNG_DATEN` lässt sich zum Ausprobieren ein anderer Datenordner verwenden.

## Prüfung

Der Build erzeugt mit dem fertigen Programm Beispielrechnungen und prüft sie mit [Mustang](https://github.com/ZUGFeRD/mustangproject) (ZUGFeRD, XRechnung, PDF/A-3). Für XRechnung ist der [KoSIT-Validator](https://github.com/itplr-kosit/validator) maßgeblich.

## Updates und Releases

Renovate sammelt alle Updates und mergt sie einmal im Monat automatisch, sofern der Build grün ist.

Für ein Release die Version in `Cargo.toml` erhöhen und einen Tag `v*` pushen. Der Build veröffentlicht es dann.

## Signatur der Windows-Version

Der Release-Build kann `ERechnung.exe` über [SignPath](https://signpath.org) signieren lassen, kostenlos für Open-Source-Projekte. Der Schritt läuft erst, wenn unter *Settings → Secrets and variables → Actions* Folgendes eingetragen ist:

| Art | Name | Wert |
|---|---|---|
| Variable | `SIGNPATH_ORGANIZATION_ID` | ID der Organisation bei SignPath |
| Variable | `SIGNPATH_PROJECT_SLUG` | Kurzname des Projekts |
| Variable | `SIGNPATH_POLICY_SLUG` | Kurzname der Signing Policy |
| Secret | `SIGNPATH_API_TOKEN` | Token eines Benutzers mit dem Recht „Submitter“ |

SignPath verlangt bei jedem Release eine Freigabe von Hand. Der Build wartet darauf bis zu fünf Stunden.

## Mitgelieferte Schriften

Liberation Sans steht unter der SIL Open Font License, die Symbole von [Phosphor](https://phosphoricons.com) unter der MIT-Lizenz (`assets/`).
