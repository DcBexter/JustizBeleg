# Entwickeln

Rust kommt über [rustup](https://rustup.rs), die Version steht in `rust-toolchain.toml`.

```
cargo run            # starten
cargo test           # Tests
cargo fmt
cargo clippy --all-targets -- -D warnings
```

Für Bilder der Oberfläche: `justizbeleg --screenshot bild.png`. Beispielrechnungen schreibt `cargo run -- --selftest Ordner`.

## Prüfungen

- **CI** (`.github/workflows/ci.yml`): Format, Clippy und Tests auf Windows und Linux, dazu Beispielrechnungen mit [Mustang](https://www.mustangproject.org), bei jedem PR und auf `main`.
- **Gemeinsamer Ablauf**: Die Schritte von CI und Release stehen in [rust-bausteine](https://github.com/DcBexter/rust-bausteine/tree/main/ablauf), auch der gemeinsame Teil des Setups. Hier steht nur, was JustizBeleg eigen ist, der Rest wird dort geändert.
- **Renovate** sammelt Updates einmal im Monat. Sicherheitsupdates kommen sofort.

## Release

Änderungen sammeln sich auf `main`. Ein Release entsteht nur auf Zuruf, dabei vergibt der Ablauf die Nummer und den Tag:

```
gh workflow run release.yml -f veroeffentlichen=true
```

Was in einen PR gehört, steht in [AGENTS.md](AGENTS.md) und gilt für alle, nicht nur für Agenten. Nach dem Release wandern die Texte aus `neuerungen` nach `NEUERUNGEN.md`.

`release.yml` testet, baut, installiert und entfernt jedes Paket und veröffentlicht. Ohne `veroeffentlichen` macht der Workflow dasselbe zur Probe: `gh workflow run release.yml --ref <Branch>`.
