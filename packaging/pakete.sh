#!/bin/sh
# Die Dateinamen bis 1.7.0. Installierte Versionen und die Update-Funktion suchen genau danach, auch beim Zurückgehen,
# im Archiv mit dem Programm auf oberster Ebene. Ruft rust-pakete.yml aus DcBexter/rust-bausteine nach dem Bauen auf.
set -eu
if [ "$1" != Linux ]; then exit; fi
cp dist/JustizBeleg-Linux-amd64.deb dist/JustizBeleg-linux-amd64.deb
cp dist/JustizBeleg-Linux-x86_64.rpm dist/JustizBeleg-linux-x86_64.rpm
cp dist/LIZENZEN.txt dist/LIZENZEN-DRITTER.txt
tar -czf dist/JustizBeleg-linux-x86_64.tar.gz --owner=0 --group=0 -C target/release justizbeleg
