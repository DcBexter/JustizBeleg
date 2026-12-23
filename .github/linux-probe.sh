#!/bin/sh
# Läuft als root in einem frischen Container, die Pakete liegen in /p: installieren, starten, wie ein Update darüber
# installieren, entfernen.
set -eux
export HOME=/root MESA_SHADER_CACHE_DISABLE=true DEBIAN_FRONTEND=noninteractive
if command -v apt-get; then
  apt-get update -q
  apt-get install -qy xvfb xauth xdotool /p/*.deb >/dev/null
  update='apt-get install -qy --allow-downgrades --reinstall /p/JustizBeleg-linux-amd64.deb'
  weg='apt-get remove -qy justizbeleg'
else
  dnf install -qy xorg-x11-server-Xvfb xorg-x11-xauth xdotool /p/*.rpm
  update='rpm -U --oldpackage --replacepkgs --nosignature /p/JustizBeleg-linux-x86_64.rpm'
  weg='dnf remove -qy justizbeleg'
fi

daten=$HOME/.config/JustizBeleg
mkdir -p "$daten/rechnungen"
echo '{}' > "$daten/rechnungen/probe.json"
touch /tmp/vorher
xvfb-run -a sh -exc '
  justizbeleg & app=$!
  timeout 60 xdotool search --sync --onlyvisible --name "^JustizBeleg$"
  sleep 5
  kill $app' # schlägt fehl, wenn das Programm inzwischen abgestürzt ist
# Alles Eigene gehört in einen einzigen Ordner.
fremd=$(find "$HOME" -newer /tmp/vorher -type f ! -path "$daten/*")
test -z "$fremd"

$update
test -x /usr/bin/justizbeleg
$weg
test -z "$(find /usr /opt /etc -iname '*justizbeleg*')"
test -f "$daten/rechnungen/probe.json" # die Rechnungen bleiben
