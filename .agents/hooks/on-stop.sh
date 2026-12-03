#!/usr/bin/env bash
# Stop: if Antigravity edited Rust code this turn, run the CI lint gate before handing back.
#   cargo fmt  ->  cargo clippy --fix  ->  cargo clippy --all-targets -- -D warnings
# Warnings that clippy cannot fix by itself are sent back to the agent via {"decision":"continue","reason":...} (once per turn).
set -u

input=$(cat)
script_root="$(cd "$(dirname "$0")/../.." && pwd)"
root=$(printf '%s' "$input" | jq -r '.workspacePaths[0] // .cwd // empty' 2>/dev/null || true)
[[ -n "$root" && -d "$root" ]] || root="$script_root"

mark="$root/target/.antigravity-rust-edited"
if [[ ! -f "$mark" ]]; then
  echo '{"decision":"allow"}'
  exit 0
fi

term_reason=$(printf '%s' "$input" | jq -r '.terminationReason // empty' 2>/dev/null || true)
case "$term_reason" in
  USER_CANCELED|ERROR)
    echo '{"decision":"allow"}'
    exit 0 ;;
esac

active=$(printf '%s' "$input" | jq -r '.continuationActive // false' 2>/dev/null || echo false)
cd "$root" || { echo '{"decision":"allow"}'; exit 0; }

cargo fmt --all >/dev/null 2>&1
cargo clippy --all-targets --fix --allow-dirty --allow-staged --quiet >/dev/null 2>&1
if out=$(cargo clippy --all-targets --quiet -- -D warnings 2>&1); then
  rm -f "$mark"
  echo '{"decision":"allow"}'
  exit 0
fi

if [[ "$active" = "true" ]]; then
  # Already continued once this turn: do not loop; leave the mark for the next turn.
  echo '{"decision":"allow"}'
  exit 0
fi

filtered=$(printf '%s\n' "$out" | grep -vE '^\s*(Checking|Compiling|Finished)' | head -60)
reason=$(printf 'cargo clippy --all-targets -- -D warnings fails (CI runs the same check). Fix these:\n%s' "$filtered")
jq -n --arg reason "$reason" '{"decision":"continue","reason":$reason}'
exit 0
