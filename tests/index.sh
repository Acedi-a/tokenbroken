#!/usr/bin/env bash
# Exercise the release binary with an isolated home and no personal history.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -r -- "$work"' EXIT
export HOME="$work" XDG_CACHE_HOME="$work/cache" XDG_DATA_HOME="$work/share"
unset PI_CODING_AGENT_DIR PI_CODING_AGENT_SESSION_DIR TOKENBROKEN_OMP_SESSION_DIR CODEX_HOME T3CODE_HOME HERMES_HOME OPENCODE_DATA_DIR ANTIGRAVITY_DATA_DIR
mkdir -p "$work/.pi/agent/sessions" "$work/.codex/sessions"
dir="$work/.pi/agent/sessions"
printf '%s\n' '{"type":"session","id":"s"}' '{"type":"message","timestamp":1760000000,"message":{"role":"assistant","content":"PRIVATE_TEXT","model":"demo","usage":{"input":10,"output":7}}}' > "$work/source.jsonl"
ln -s "$work/source.jsonl" "$dir/a.jsonl"
ln -s "$work/source.jsonl" "$dir/b.jsonl"
run() { ./tokenbroken --summary >"$work/result" 2>"$work/status"; }
run
grep -q '^17 tokens' "$work/result"
grep -q 'leídos: 1' "$work/status"
index="$work/cache/tokenbroken-blood/history-v1.sqlite"
if grep -aq 'PRIVATE_TEXT' "$index"; then exit 1; fi
run
grep -q 'reutilizados: 1' "$work/status"
printf '%s\n' '{"type":"message","timestamp":1760000001,"usage":{"input":4}}' >> "$work/source.jsonl"
run
grep -q '^21 tokens' "$work/result"
rm "$dir/a.jsonl" "$dir/b.jsonl"
run
grep -q '^0 tokens' "$work/result"
if command -v zstd >/dev/null; then
    printf '%s\n' '{"type":"turn_context","payload":{"model":"demo"}}' '{"type":"token_usage_record","timestamp":1760000001,"payload":{"response_id":"test","usage":{"input_tokens":3,"output_tokens":2}}}' | zstd -q -o "$work/.codex/sessions/test.jsonl.zst"
    run
    grep -q '^5 tokens' "$work/result"
fi
echo 'OK: caché incremental, enlaces, privacidad, actualización y eliminación'
