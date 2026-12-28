#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export PATH="$HOME/.blood/bin:$PATH"
prefix="$PWD/.blood/wgpu"
if [[ ! -f "$prefix/include/webgpu/wgpu.h" || ! -f "$prefix/include/webgpu/webgpu.h" || ! -f "$prefix/lib/libwgpu_native.so" ]]; then
    mkdir -p "$prefix"
    archive=$(mktemp)
    trap 'rm -- "$archive"' EXIT
    curl -fsSL https://github.com/gfx-rs/wgpu-native/releases/download/v29.0.1.1/wgpu-linux-x86_64-release.zip -o "$archive"
    echo "95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a  $archive" | sha256sum -c
    unzip -oq "$archive" 'include/webgpu/*' 'lib/libwgpu_native.so' -d "$prefix"
fi
# Blood 0.0.25 only accepts external UI headers under system include paths.
# Mount them for this build alone, without changing /usr/local.
export BLOOD_CC="$PWD/scripts/wgpu-cc"
bwrap --bind / / --dev-bind /dev /dev --ro-bind "$prefix/include" /usr/local/include -- \
    blood build tokenbroken.gui.main -o .blood/panel "$@"
