#!/bin/sh
set -eu
base=$(dirname "$0")
export TOKENBROKEN_ASSETS="${TOKENBROKEN_ASSETS:-$base/../assets}"
export TOKENBROKEN_RATES="${TOKENBROKEN_RATES:-$base/../assets/rates.json}"
# Keep GTK and glibc settings local to this process. Allow overrides for comparisons.
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export MALLOC_TRIM_THRESHOLD_="${MALLOC_TRIM_THRESHOLD_:-0}"
export MALLOC_MMAP_THRESHOLD_="${MALLOC_MMAP_THRESHOLD_:-131072}"
exec "$base/.blood/native" "$@"
