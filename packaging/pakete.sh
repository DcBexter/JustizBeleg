#!/bin/sh
# Installierte Versionen suchen beim Update genau nach diesen Dateinamen, im Archiv mit dem Programm auf oberster Ebene.
# Beide Schreibweisen zugleich nimmt GitHub nicht an. Ruft rust-pakete.yml aus DcBexter/rust-bausteine nach dem Bauen auf.
set -eu
if [ "$1" != Linux ]; then exit; fi
mv dist/JustizBeleg-Linux-amd64.deb dist/JustizBeleg-linux-amd64.deb
mv dist/JustizBeleg-Linux-x86_64.rpm dist/JustizBeleg-linux-x86_64.rpm
cp dist/LIZENZEN.txt dist/LIZENZEN-DRITTER.txt
inhalt=$(mktemp -d)
tar -xzf dist/JustizBeleg-Linux-x86_64.tar.gz -C "$inhalt"
mv "$inhalt/bin/justizbeleg" "$inhalt/"
ln -s ../justizbeleg "$inhalt/bin/justizbeleg"
rm dist/JustizBeleg-Linux-x86_64.tar.gz
# shellcheck disable=SC2046 # die Ordner einzeln, ohne ./ davor
tar -czf dist/JustizBeleg-linux-x86_64.tar.gz --owner=0 --group=0 -C "$inhalt" $(ls "$inhalt")
