#!/bin/bash
# Run the fuzz targets side by side, each in two processes at low priority.
#
#   fuzz.sh <seconds> [target]...
#
# Needs a nightly compiler and cargo-fuzz. What is found is in fuzz/artifacts/<target>; to see it again:
#   fuzz/target/*/release/<target> fuzz/artifacts/<target>/<file>
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../fuzz" || exit 1

seconds=${1:?usage: fuzz.sh <seconds> [target]...}
shift
targets=("$@")
((${#targets[@]})) || targets=(layout draw png import hub kernel handover editor)
nightly=${NIGHTLY:-$(rustup toolchain list | grep -m1 -o '^nightly[^ ]*')}
[[ -n $nightly ]] || { echo "no nightly compiler; see rustup toolchain install" >&2; exit 1; }
cargo "+$nightly" fuzz build || exit 1

logs=$(mktemp -d)
pids=()
trap 'kill "${pids[@]}" 2>/dev/null' INT TERM
for target in "${targets[@]}"; do
  mkdir -p "corpus/$target" "artifacts/$target"
  options=(-fork=2 "-max_total_time=$seconds" -timeout=10 -rss_limit_mb=4096 -max_len=8192 "-artifact_prefix=artifacts/$target/")
  case $target in layout | draw) options+=(-dict=layout.dict) ;; esac
  folders=("corpus/$target")
  [[ ! -d seeds/$target ]] || folders+=("seeds/$target")
  nice -n 15 target/*/release/"$target" "${options[@]}" "${folders[@]}" > "$logs/$target" 2>&1 &
  pids+=($!)
done
failed=0
for at in "${!targets[@]}"; do
  target=${targets[$at]}
  if wait "${pids[$at]}"; then
    echo "OK    $target: $(grep -oE '^#[0-9]+: cov: [0-9]+' "$logs/$target" | tail -n 1 | tr -d '#' | sed 's/: cov:/ inputs, coverage/')"
  else
    echo "FOUND $target: see fuzz/artifacts/$target and $logs/$target"
    failed=1
  fi
done
exit "$failed"
