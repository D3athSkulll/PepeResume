#!/bin/sh
# Installs PepeResume for the current user. No root needed.
#   ./install.sh             install
#   ./install.sh --remove    uninstall (resumes, backups and settings stay)
set -eu
bin="$HOME/.local/bin"
share="${XDG_DATA_HOME:-$HOME/.local/share}"
icon="$share/icons/hicolor/256x256/apps/pepe-resume.png"
entry="$share/applications/pepe-resume.desktop"
if [ "${1:-}" = "--remove" ]; then
    rm -f "$bin/pepe-resume" "$bin/pepe-resume-tui" "$icon" "$entry"
    echo "PepeResume was removed."
    exit 0
fi
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$bin" "$(dirname "$icon")" "$(dirname "$entry")"
install -m 755 "$here/pepe-resume" "$here/pepe-resume-tui" "$bin/"
install -m 644 "$here/pepe-resume.png" "$icon"
sed "s|^Exec=.*|Exec=\"$bin/pepe-resume\"|" "$here/pepe-resume.desktop" > "$entry"
echo "Installed. Open “PepeResume” from your applications menu."
case ":$PATH:" in *":$bin:"*) echo "In a terminal: pepe-resume-tui" ;; *) echo "In a terminal: $bin/pepe-resume-tui" ;; esac
