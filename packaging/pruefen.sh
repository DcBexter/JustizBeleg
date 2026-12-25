#!/bin/sh
# Rechnungen bleiben beim Entfernen erhalten, und alles Eigene liegt in einem Ordner.
# Ruft rust-pakete.yml aus DcBexter/rust-bausteine im Container nach dem Installieren und nach dem Entfernen auf.
daten=$HOME/.config/JustizBeleg
if [ "$1" = installiert ]; then
  mkdir -p "$daten/rechnungen"
  echo '{}' > "$daten/rechnungen/probe.json"
  touch /tmp/vorher
else
  test -f "$daten/rechnungen/probe.json"
  # Zwischenspeicher von Grafik und Schriften legt das System an, die Sitzung der Fenstermanager Mutter, der auf RHEL 10 das Bild macht
  test -z "$(find "$HOME" -newer /tmp/vorher -type f ! -path "$daten/*" ! -path "$HOME/.cache/*" ! -path "$HOME/.local/share/mutter/*")"
  test -z "$(find /usr /opt /etc -iname '*justizbeleg*')"
fi
