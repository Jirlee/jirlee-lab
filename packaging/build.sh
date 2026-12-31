#!/bin/sh
# Builds the programs and packs them into dist/: a .deb for Debian and Ubuntu, and a .tar.gz with an
# installer for every other Linux. Needs Rust, dpkg-deb, objdump and gzip.
set -eu
cd "$(dirname "$0")/.."

id=io.github.jirlee.JirleeLab
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
architecture=$(dpkg --print-architecture)
name=jirlee-lab_${version}_$architecture

cargo build --release --locked

# the oldest C library these two run with; it depends on the computer they are built on
glibc=$(objdump -T target/release/jirlee-lab target/release/jirlee-cli | sed -n 's/.*GLIBC_\([0-9.]*\).*/\1/p' | sort -Vu | tail -n 1)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p dist

# $1 is the folder that becomes /usr
fill() {
    for program in jirlee-lab jirlee-cli; do
        install -Dm755 "target/release/$program" "$1/bin/$program"
    done
    install -Dm644 "packaging/$id.desktop" "$1/share/applications/$id.desktop"
    install -Dm644 "packaging/$id.metainfo.xml" "$1/share/metainfo/$id.metainfo.xml"
    install -Dm644 crates/app/assets/icon.svg "$1/share/icons/hicolor/scalable/apps/$id.svg"
    install -Dm644 NOTICE "$1/share/doc/jirlee-lab/NOTICE"
    install -Dm644 LICENSE "$1/share/doc/jirlee-lab/copyright"
    install -Dm644 vendor/tinyasr/LICENSE "$1/share/doc/jirlee-lab/tinyasr-LICENSE"
    install -Dm644 crates/core/assets/fonts/OFL.txt "$1/share/doc/jirlee-lab/Vazirmatn-OFL.txt"
}

fill "$work/deb/usr"
mkdir "$work/deb/DEBIAN"
cat > "$work/deb/DEBIAN/control" <<CONTROL
Package: jirlee-lab
Version: $version
Architecture: $architecture
Maintainer: Team Jirlee
Homepage: https://jirlee.com
Installed-Size: $(du -sk "$work/deb/usr" | cut -f 1)
Depends: libc6 (>= $glibc), libfontconfig1, libx11-6, libx11-xcb1, libxcb1, libxcursor1, libxi6, libxkbcommon0, libxkbcommon-x11-0
Recommends: xdg-desktop-portal, xdg-utils
Suggests: ffmpeg
Section: utils
Priority: optional
Description: Voice typing in Kurdish, on your own computer
 Press a key, speak Sorani or Kurmanji, and the text appears where your
 cursor is, in any program. It also writes down recordings and makes
 subtitles. Everything runs on your computer.
CONTROL
dpkg-deb --root-owner-group --build "$work/deb" "dist/$name.deb" > /dev/null

fill "$work/$name"
install -m755 packaging/install.sh "$work/$name/install.sh"
tar -C "$work" --owner=0 --group=0 -czf "dist/$name.tar.gz" "$name"

(cd dist && sha256sum "$name.deb" "$name.tar.gz" > "$name.sha256")
ls -l dist
