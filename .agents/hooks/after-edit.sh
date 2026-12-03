#!/usr/bin/env bash
# PostToolUse (edit_file|write_file): format or check the file Antigravity just changed.
#  - .rs   : rustfmt (rustfmt.toml), and mark the tree for clippy at the end of the turn
#  - .js   : syntax check with node (no reformatting: the renderer's JS keeps its compact style)
#  - .json : must parse
#  - .sh   : bash -n
# A problem is reported back with exit code 2 (stderr), so it can be fixed right away.
set -u

input=$(cat)
script_root="$(cd "$(dirname "$0")/../.." && pwd)"
root=$(printf '%s' "$input" | jq -r '.workspacePaths[0] // .cwd // empty' 2>/dev/null || true)
[[ -n "$root" && -d "$root" ]] || root="$script_root"

err=$(printf '%s' "$input" | jq -r '.error // empty' 2>/dev/null || true)
if [[ -n "$err" ]]; then
  echo '{}'
  exit 0
fi

f=$(printf '%s' "$input" | jq -r '.toolCall.args.Path // .toolCall.args.path // empty' 2>/dev/null || true)
if [[ -n "$f" && "$f" != /* ]]; then
  f="$root/$f"
fi

if [[ -z "$f" || ! -f "$f" ]]; then
  echo '{}'
  exit 0
fi

case "$f" in "$root"/*) ;; *) echo '{}'; exit 0 ;; esac
case "$f" in */target/*|*/.claude/worktrees/*) echo '{}'; exit 0 ;; esac

case "$f" in
  *.rs)
    mkdir -p "$root/target" && touch "$root/target/.antigravity-rust-edited"
    if ! out=$(cd "$root" && rustfmt --edition 2024 "$f" 2>&1); then
      echo "rustfmt failed on $f:" >&2
      echo "$out" | head -40 >&2
      exit 2
    fi ;;
  *.js)
    if ! out=$(node --check "$f" 2>&1); then
      echo "JavaScript syntax error in $f:" >&2
      echo "$out" | head -20 >&2
      exit 2
    fi ;;
  *.json)
    if ! out=$(jq empty "$f" 2>&1); then
      echo "Invalid JSON in $f: $out" >&2
      exit 2
    fi ;;
  *.sh)
    if ! out=$(bash -n "$f" 2>&1); then
      echo "Shell syntax error in $f:" >&2
      echo "$out" >&2
      exit 2
    fi ;;
esac

echo '{}'
exit 0
