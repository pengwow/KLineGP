#!/usr/bin/env bash
# Publish the KLineGP crates for one version in dependency order.
#
# Skips crates whose version is already on crates.io so a release that failed
# after bumping/pushing can be resumed with bump=keep.
#
# Usage: scripts/publish_crates.sh <version>
# Requires CARGO_REGISTRY_TOKEN (or a cargo login credential).
#
# klinegp-agg and klinegp-tui must each be published once with an API token
# before crates.io can configure Trusted Publishing for them. Once those
# one-time publishes exist, later releases use the same OIDC flow as the others.
# klinegp-agg sits right after klinegp-core: if its first publish is still
# missing, the run stops at klinegp-agg; finish the manual publish and re-run
# with bump=keep. klinegp-tui stays last for the same reason.
set -euo pipefail

version="${1:?usage: publish_crates.sh <version>}"
if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]; then
  echo "publish_crates: invalid version '$version'" >&2
  exit 2
fi

for crate in klinegp-core klinegp-agg klinegp-gpui klinegp klinegp-tui; do
  status="$(curl -sS -A 'klinegp-release-workflow' -o /dev/null -w '%{http_code}' \
    "https://crates.io/api/v1/crates/${crate}/${version}")"
  case "$status" in
    200)
      echo "skip ${crate} ${version}: already on crates.io"
      ;;
    404)
      echo "publish ${crate} ${version}"
      cargo publish -p "$crate"
      ;;
    *)
      echo "publish_crates: crates.io lookup for ${crate} ${version} returned HTTP ${status}" >&2
      exit 1
      ;;
  esac
done
