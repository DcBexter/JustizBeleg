#!/bin/sh
# Baut .deb, .rpm und .tar.gz aus target/release/justizbeleg und dist/LIZENZEN-DRITTER.txt (.github/lizenzen.py).
# Die Dateinamen bleiben von Version zu Version gleich: README und Update-Funktion verweisen darauf.
set -eu
cd "$(dirname "$0")/.."
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
bin=${BIN:-target/release/justizbeleg}
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"

# Ältere Versionen suchen beim Update genau diese Datei mit dem Programm auf oberster Ebene.
tar -czf dist/JustizBeleg-linux-x86_64.tar.gz --owner=0 --group=0 -C "$(dirname "$bin")" justizbeleg

install -Dm755 "$bin" "$root/usr/bin/justizbeleg"
install -Dm644 packaging/icon.png "$root/usr/share/icons/hicolor/256x256/apps/justizbeleg.png"
install -Dm644 LICENSE "$root/usr/share/doc/justizbeleg/copyright"
install -Dm644 dist/LIZENZEN-DRITTER.txt "$root/usr/share/doc/justizbeleg/LIZENZEN-DRITTER.txt"
mkdir -p "$root/usr/share/applications"
cat > "$root/usr/share/applications/justizbeleg.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=JustizBeleg
Comment=E-Rechnungen schreiben (ZUGFeRD und XRechnung)
Exec=justizbeleg
Icon=justizbeleg
Categories=Office;Finance;
Keywords=Rechnung;E-Rechnung;ZUGFeRD;XRechnung;JVEG;
Terminal=false
StartupNotify=true
DESKTOP
chmod 644 "$root/usr/share/applications/justizbeleg.desktop"
# die jüngste Fassung der C-Bibliothek, die das Programm verlangt
glibc=$(objdump -T "$bin" | sed -n 's/.*GLIBC_\([0-9.]*\)).*/\1/p' | sort -Vu | tail -1)
echo "glibc $glibc"

# Fenster- und Grafikbibliotheken lädt das Programm erst beim Start, ldd zeigt sie nicht.
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<CONTROL
Package: justizbeleg
Version: $version
Architecture: amd64
Maintainer: DcBexter <2346602+DcBexter@users.noreply.github.com>
Section: utils
Priority: optional
Homepage: https://github.com/DcBexter/JustizBeleg
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Depends: libc6 (>= $glibc), libgcc-s1, libwayland-client0, libwayland-cursor0, libwayland-egl1, libxkbcommon0, libxkbcommon-x11-0, libx11-6, libx11-xcb1, libxcursor1, libxi6, libegl1, libvulkan1
Recommends: mesa-vulkan-drivers, dbus, xdg-utils, xdg-user-dirs, xdg-desktop-portal | zenity, pkexec | policykit-1
Description: E-Rechnungen (ZUGFeRD und XRechnung) schreiben
CONTROL
dpkg-deb --root-owner-group --build "$root" dist/JustizBeleg-linux-amd64.deb

# Fedora, openSUSE und Verwandte. Namen von Bibliotheken statt Paketen: die heißen überall gleich.
rm -r "$root/DEBIAN"
spec="$root/justizbeleg.spec"
cat > "$spec" <<SPEC
Name: justizbeleg
Version: $version
Release: 1
Summary: E-Rechnungen (ZUGFeRD und XRechnung) schreiben
License: MIT
URL: https://github.com/DcBexter/JustizBeleg
Requires: libwayland-client.so.0()(64bit), libwayland-cursor.so.0()(64bit), libwayland-egl.so.1()(64bit)
Requires: libxkbcommon.so.0()(64bit), libxkbcommon-x11.so.0()(64bit), libX11.so.6()(64bit), libX11-xcb.so.1()(64bit)
Requires: libXcursor.so.1()(64bit), libXi.so.6()(64bit), libEGL.so.1()(64bit), libvulkan.so.1()(64bit)
Recommends: mesa-vulkan-drivers, xdg-utils, xdg-user-dirs, xdg-desktop-portal, polkit
%description
E-Rechnungen (ZUGFeRD und XRechnung) schreiben
%install
cp -a $root/usr %{buildroot}/
%files
/usr/bin/justizbeleg
/usr/share/applications/justizbeleg.desktop
/usr/share/icons/hicolor/256x256/apps/justizbeleg.png
%dir /usr/share/doc/justizbeleg
%license /usr/share/doc/justizbeleg/copyright
%doc /usr/share/doc/justizbeleg/LIZENZEN-DRITTER.txt
SPEC
rpmbuild -bb --quiet --target x86_64 --define "_topdir $root/top" \
  --define "_rpmdir $root/out" --define "_rpmfilename JustizBeleg-linux-x86_64.rpm" \
  --define "__os_install_post %{nil}" --define "_build_id_links none" "$spec"
cp "$root/out/JustizBeleg-linux-x86_64.rpm" dist/
