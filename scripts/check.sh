#!/usr/bin/env bash
# The single quality gate. Humans, CI and automation agents all run this.
# Exit 0 = safe to merge.
set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n\033[1m==> %s\033[0m\n' "$*"; }

step "format";   cargo fmt --all -- --check
step "lint";     cargo clippy --workspace --all-targets -- -D warnings
step "test";     cargo test --workspace --quiet
step "build polsim"; cargo build --profile gate -p polsim --quiet
POLSIM=target/gate/polsim  # profile in Cargo.toml: fast to rebuild, same results
step "validate content"; "$POLSIM" validate
# docs/DECISION_TREE.md is regenerated at release, not in PRs (they would all
# conflict on it), so only check that the graph still builds.
step "decision tree builds"; "$POLSIM" graph > /dev/null
step "changelog fragments"; scripts/changelog.sh > /dev/null
# The rollback runs on Linux; Windows' jq ends its lines with CRLF, so skip it there.
if [[ "$(uname -s)" != MINGW* ]] && command -v jq >/dev/null; then step "release scripts"; scripts/test-release-scripts.sh > /dev/null; step "idea picker"; scripts/test-next-idea.sh > /dev/null; fi
step "website feature cards"; scripts/check-site-features.sh > /dev/null
step "balance";  "$POLSIM" balance --runs "${BALANCE_RUNS:-3000}" --check > /dev/null
step "balance, nothing unlocked"; "$POLSIM" balance --locked --runs "${BALANCE_RUNS:-3000}" --check > /dev/null
step "balance, inherited countries"; "$POLSIM" balance --chain --policies greedy --runs "${BALANCE_RUNS:-3000}" --check > /dev/null
step "balance, every background"; "$POLSIM" balance --backgrounds --policies greedy --runs "${BALANCE_RUNS:-3000}" --check > /dev/null
# The website needs zola; skip it where zola isn't installed (the palette
# drift test above runs either way).
if command -v zola >/dev/null; then step "website"; scripts/build-site.sh > /dev/null; fi
echo -e "\n\033[32mall checks passed\033[0m"
