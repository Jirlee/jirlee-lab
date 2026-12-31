#!/bin/sh
# Installs Jirlee Lab for this user, or with `--remove` takes it away again. Needs no administrator.
# Models, settings and history are never touched.
set -eu
cd "$(dirname "$0")"
to=${PREFIX:-$HOME/.local}

if [ "${1:-}" = --remove ]; then
    find bin share -type f | while read -r file; do rm -f "$to/$file"; done
    echo "Jirlee Lab has been removed from $to"
    exit
fi

for part in bin share; do
    mkdir -p "$to/$part"
    # an update may arrive while the program is running, and a running file cannot be overwritten, only replaced
    cp -r --remove-destination "$part/." "$to/$part/"
done
# the menu of some desktops does not look for programs in ~/.local/bin
sed -i "s|^Exec=jirlee-lab|Exec=\"$to/bin/jirlee-lab\"|" "$to/share/applications/io.github.jirlee.JirleeLab.desktop"
echo "Jirlee Lab is installed in $to. Start it from the menu or with: $to/bin/jirlee-lab"
