#!/usr/bin/env bash
# Compile changelog fragments (changes/*.md) into one Keep a Changelog body,
# grouped by section, and print it. Every bullet must end with the issue it
# comes from, "(#123)" or "(#123, #124)", which is printed as a link: only
# release pages link a bare #123, not CHANGELOG.md or the website. Exits 1 if
# a fragment is malformed or a bullet has no issue.
#   scripts/changelog.sh            # preview the next release's notes
#   scripts/changelog.sh FILE...    # compile these files instead
# Each PR adds its own fragment, so parallel PRs never edit the same lines of
# CHANGELOG.md. scripts/prepare-release.sh folds them in. Format:
# changes/README.md.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ $# -gt 0 ]]; then
  files=("$@")
else
  shopt -s nullglob
  files=()
  for f in changes/*.md; do
    [[ "$(basename "$f")" == README.md ]] || files+=("$f")
  done
fi
[[ ${#files[@]} -gt 0 ]] || exit 0
awk -v issues="https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/" '
  BEGIN {
    n = split("Added Changed Deprecated Removed Fixed Security", order, " ")
    for (i = 1; i <= n; i++) known[order[i]] = 1
  }
  FNR == 1 { flush(); sec = ""; name = FILENAME }
  /^### / {
    flush()
    sec = substr($0, 5); sub(/[ \t]+$/, "", sec)
    if (!(sec in known)) {
      printf "%s:%d: unknown section \"### %s\" (use one of: Added Changed Deprecated Removed Fixed Security)\n", FILENAME, FNR, sec > "/dev/stderr"
      bad = 1
    }
    next
  }
  /^#/ {
    printf "%s:%d: only \"### <Section>\" headings are allowed in a fragment\n", FILENAME, FNR > "/dev/stderr"
    bad = 1; next
  }
  {
    if (sec == "") {
      if ($0 ~ /[^ \t]/) {
        printf "%s:%d: text before the first \"### <Section>\" heading\n", FILENAME, FNR > "/dev/stderr"
        bad = 1
      }
      next
    }
    if (/^- /) { end_bullet(); bullet = FNR }
    if (/[^ \t]/) last = $0
    chunk = chunk $0 "\n"
  }
  END {
    flush()
    if (bad) exit 1
    first = 1
    for (i = 1; i <= n; i++) {
      s = order[i]
      if (body[s] == "") continue
      if (!first) printf "\n"
      printf "### %s\n\n%s", s, body[s]
      first = 0
    }
  }
  # Append the current chunk, trimmed of blank lines at both ends, to its section.
  function flush() {
    end_bullet()
    if (sec != "" && (sec in known)) {
      sub(/^([ \t]*\n)+/, "", chunk)
      sub(/(\n[ \t]*)+$/, "", chunk)
      if (chunk != "") body[sec] = body[sec] chunk "\n"
    }
    chunk = ""
  }
  # The bullet being read is complete: check its issue reference and link it.
  function end_bullet(    ref, linked, num) {
    if (!bullet) return
    sub(/[ \t]+$/, "", last)
    if (match(last, /\(#[0-9]+(, #[0-9]+)*\)$/)) {
      ref = substr(last, RSTART)
      while (match(ref, /#[0-9]+/)) {
        num = substr(ref, RSTART + 1, RLENGTH - 1)
        linked = linked substr(ref, 1, RSTART - 1) "[#" num "](" issues num ")"
        ref = substr(ref, RSTART + RLENGTH)
      }
      sub(/\(#[0-9]+(, #[0-9]+)*\)[ \t\n]*$/, linked ref "\n", chunk)
    } else if (last !~ /\(\[#[0-9]+\]\([^)]*\)(, \[#[0-9]+\]\([^)]*\))*\)$/) {
      printf "%s:%d: this entry must end with its GitHub issue, e.g. \"(#123)\" (see changes/README.md)\n", name, bullet > "/dev/stderr"
      bad = 1
    }
    bullet = 0
  }
' "${files[@]}"
