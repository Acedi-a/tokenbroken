#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
./build.sh
data="${XDG_DATA_HOME:-$HOME/.local/share}"
app="$data/tokenbroken-blood"
id=app.tokenbroken.Blood
bin="$HOME/.local/bin/tokenbroken-blood"
install -d "$HOME/.local/bin" "$app" "$data/applications" "$data/icons/hicolor/scalable/apps"
install -m755 .blood/native "$app/native.new"
install -m755 tokenbroken "$app/summary.new"
install -d "$app/assets/providers"
install -m644 ../assets/*.png ../assets/tokenbroken.svg ../assets/T3-LICENSE "$app/assets/"
install -m644 ../assets/providers/*.svg ../assets/providers/LOBE-LICENSE "$app/assets/providers/"
install -m644 ../assets/rates.json "$app/rates.json.new"
for f in native summary rates.json; do mv -fT "$app/$f.new" "$app/$f"; done
install -m644 ../assets/tokenbroken.svg "$data/icons/hicolor/scalable/apps/$id.svg"
{
    printf '#!/usr/bin/env bash\nset -eu\napp=%q\n' "$app"
    cat <<'LAUNCH'
export TOKENBROKEN_ASSETS="$app/assets"
export TOKENBROKEN_RATES="$app/rates.json"
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export MALLOC_TRIM_THRESHOLD_="${MALLOC_TRIM_THRESHOLD_:-0}"
export MALLOC_MMAP_THRESHOLD_="${MALLOC_MMAP_THRESHOLD_:-131072}"
case "${1:-}" in
    --summary|--help|-h) exec "$app/summary" "$@" ;;
    *) exec "$app/native" "$@" ;;
esac
LAUNCH
} > "$app/launcher"
install -m755 "$app/launcher" "$bin"
escaped=$(printf '%s' "$bin" | sed -e 's/\\/\\\\\\\\/g' -e 's/["`$]/\\\\&/g' -e 's/%/%%/g')
cat > "$data/applications/$id.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Tokenbroken Blood
Comment=Consumo local de tokens y costes por agente
Exec="$escaped"
Icon=$id
Terminal=false
Categories=Development;
DESKTOP
printf 'Instalado en %s\n' "$bin"
