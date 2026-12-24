//! Updates und das Über-Fenster kommen aus rust-bausteine. Hier steht, was dieses Programm dazu angibt.

use rust_bausteine::update::{Program, TEXTS};

pub const PROGRAMM: Program = Program {
    name: "JustizBeleg",
    about: "Schreibt E-Rechnungen im Format ZUGFeRD und XRechnung.",
    repo: env!("CARGO_PKG_REPOSITORY"),
    version: env!("CARGO_PKG_VERSION"),
    licence: concat!(
        include_str!("../LICENSE"),
        "\n\nSchrift Liberation Sans\n\n",
        include_str!("../assets/LiberationSans-LICENSE.txt"),
        "\n\nSymbole Phosphor\n\n",
        include_str!("../assets/Phosphor-LICENSE.txt")
    ),
    exe: "JustizBeleg.exe",
    tar_gz: "JustizBeleg-linux-x86_64.tar.gz",
    deb: "JustizBeleg-linux-amd64.deb",
    rpm: "JustizBeleg-linux-x86_64.rpm",
    licences: "LIZENZEN-DRITTER.txt",
    in_archive: "justizbeleg",
    packaged: "/usr/bin/justizbeleg",
    companions: &[],
    start_args: &[],
    terminal: false,
    special: || None,
    translate: deutsch,
};

fn deutsch(englisch: &'static str) -> &'static str {
    match englisch {
        "The program loads the new version and then starts again by itself. All settings are kept." => {
            "Das Programm lädt die neue Version und startet dann von selbst neu. Alle Rechnungen und Angaben bleiben erhalten, auch eine angefangene Rechnung."
        }
        "If a new version causes trouble, an earlier one can be installed here. All settings are kept." => {
            "Falls eine neue Version Probleme macht, lässt sich hier eine frühere installieren. Alle Rechnungen und Angaben bleiben erhalten."
        }
        _ => TEXTS.iter().find(|t| t.0 == englisch).map_or(englisch, |t| t.1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eigene_texte_ersetzen_die_der_bibliothek() {
        // Ändert die Bibliothek einen englischen Text, käme sonst unbemerkt wieder ihr eigener.
        assert_eq!(TEXTS.iter().filter(|t| deutsch(t.0) != t.1).count(), 2);
    }
}
