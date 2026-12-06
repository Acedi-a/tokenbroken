#!/usr/bin/env bash
set -euo pipefail

project_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
app_id=app.tokenbroken.Tokenbroken
if (( $# > 1 )); then
    printf 'Uso: %s [ruta al ejecutable compilado]\n' "$0" >&2
    exit 2
fi

if (( $# == 0 )); then
    cargo build --locked --release --manifest-path "$project_dir/Cargo.toml" --target-dir "$project_dir/target"
    source_binary="$project_dir/target/release/tokenbroken"
else
    source_binary=$1
fi
if [[ ! -f "$source_binary" || ! -x "$source_binary" ]]; then
    printf 'No se encontró un ejecutable en %s\n' "$source_binary" >&2
    exit 1
fi

binary="$HOME/.local/bin/tokenbroken"
data_dir="${XDG_DATA_HOME:-$HOME/.local/share}"
launcher="$data_dir/applications/$app_id.desktop"
icon="$data_dir/icons/hicolor/scalable/apps/$app_id.svg"

staging=$(mktemp -d)
staged_launcher="$staging/$app_id.desktop"
trap 'rm -f -- "$staged_launcher"; rmdir -- "$staging"' EXIT

# Escape the absolute executable path for both the desktop entry and its quoted argument.
escaped_binary=$(printf '%s' "$binary" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')
while IFS= read -r line; do
    case "$line" in
        Exec=*) printf 'Exec="%s"\n' "$escaped_binary" ;;
        *) printf '%s\n' "$line" ;;
    esac
done < "$project_dir/packaging/$app_id.desktop" > "$staged_launcher"

if command -v desktop-file-validate >/dev/null; then
    desktop-file-validate "$staged_launcher"
fi
install -D -m 0755 -- "$source_binary" "$binary"
install -D -m 0644 -- "$project_dir/assets/tokenbroken.svg" "$icon"
install -D -m 0644 -- "$staged_launcher" "$launcher"

printf 'Ejecutable: %s\nLanzador: %s\nIcono SVG: %s\n' "$binary" "$launcher" "$icon"
