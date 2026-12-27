#!/bin/sh
set -eu
base=$(dirname "$0")
# Keep GTK and glibc settings local to this process. Allow overrides for comparisons.
export GSK_RENDERER="${GSK_RENDERER:-cairo}"
export MALLOC_TRIM_THRESHOLD_="${MALLOC_TRIM_THRESHOLD_:-0}"
export MALLOC_MMAP_THRESHOLD_="${MALLOC_MMAP_THRESHOLD_:-131072}"
exec "$base/.blood/native" "$@"
