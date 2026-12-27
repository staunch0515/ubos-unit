#!/usr/bin/env bash
# Build the single-binary Server package (DSN-NOD-601, FR-OPS-011; PH-1 step 16f):
#   ubos-server-<version>-<arch>-linux.tar.gz  a static (musl) binary, the systemd units,
#                                              the example configurations, INSTALL.md and
#                                              the monitoring files (catalogue, dashboard,
#                                              alert rules, runbooks; PH-3 step 6, DEC-124)
#   SHA256SUMS                                 its checksum
# Usage: crates/ubos-node/packaging/build.sh [--target x86_64-unknown-linux-musl] [--out dist]
#                                            [--web] [--buks]
#   --web    build the web client first (npm ci && npm run build in clients/web); without
#            it the directory web/ is packed only when clients/web/dist exists already
#   --buks   build the Buks (buks/leave/build.sh, buks/rooms/build.sh) and pack the released
#            archives with their publisher, verifier and verification documents as
#            buks/leave/dist/ (1.0, 1.1, 2.0) and buks/rooms/dist/ (1.0): the layout of the
#            checkout, into which the host copies them
# The package also carries VERSION (the version, the commit and the target of the build)
# and its own SHA256SUMS (every file of the package). With the same toolchain the same
# commit gives the same package: the file times are those of the commit.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
target="$(uname -m)-unknown-linux-musl"
out="$root/dist"
with_web=0
with_buks=0
while [ $# -gt 0 ]; do
  case "$1" in
    --target) target="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --web) with_web=1; shift ;;
    --buks) with_buks=1; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
arch="${target%%-*}"
# the C parts of the dependencies build with musl-gcc (musl-tools)
export "CC_${target//-/_}=${CC_MUSL:-musl-gcc}"
(cd "$root" && cargo build --release --locked --target "$target" -p ubos-node --bin ubos-server)
if [ "$with_web" = 1 ]; then (cd "$root/clients/web" && npm ci && npm run build); fi
if [ "$with_buks" = 1 ]; then
  # forge runs on the build machine only: the debug build of the workspace
  (cd "$root" && CARGO_PROFILE_DEV_DEBUG=0 cargo build --locked -p ubos-forge --bin forge)
  FORGE="$root/target/debug/forge" bash "$root/buks/leave/build.sh"
  FORGE="$root/target/debug/forge" bash "$root/buks/rooms/build.sh"
fi
bin="$root/target/$target/release/ubos-server"
version="$("$bin" version | awk '{print $2}')"
name="ubos-server-$version-$arch-linux"
stage="$(mktemp -d)"
mkdir -p "$stage/$name/bin" "$stage/$name/systemd"
cp "$bin" "$stage/$name/bin/ubos-server"
strip "$stage/$name/bin/ubos-server" 2>/dev/null || true
cp "$here"/systemd/*.service "$here"/systemd/*.timer "$stage/$name/systemd/"
cp "$here/ubos.toml.example" "$here/ubos.production.toml.example" "$here/INSTALL.md" "$stage/$name/"
mkdir -p "$stage/$name/monitoring"
cp "$here"/monitoring/* "$stage/$name/monitoring/"
# the built web client, when it was built (cd clients/web && npm ci && npm run build)
web="$here/../../../clients/web/dist"
if [ -f "$web/index.html" ]; then cp -r "$web" "$stage/$name/web"; fi
if [ "$with_buks" = 1 ]; then
  mkdir -p "$stage/$name/buks/leave/dist" "$stage/$name/buks/rooms/dist"
  for f in publisher.json verifier.json leave-1.0.0.buk leave-1.1.0.buk leave-2.0.0.buk \
           leave-1.0.0.verification.json leave-1.1.0.verification.json leave-2.0.0.verification.json \
           leave-1.1.0.upgrade.verification.json leave-2.0.0.upgrade.verification.json; do
    cp "$root/buks/leave/dist/$f" "$stage/$name/buks/leave/dist/"
  done
  cp "$root"/buks/rooms/dist/* "$stage/$name/buks/rooms/dist/"
fi
commit="$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)"
epoch="${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || date +%s)}"
dirty=no
if [ -n "$(git -C "$root" status --porcelain 2>/dev/null)" ]; then dirty=yes; fi
{
  echo "package: $name"
  echo "version: $version"
  echo "commit: $commit"
  echo "commit_time: $(date -u -d "@$epoch" +%Y-%m-%dT%H:%M:%SZ)"
  echo "uncommitted_changes: $dirty"
  echo "target: $target"
  echo "rustc: $(rustc --version)"
} > "$stage/$name/VERSION"
(cd "$stage/$name" && find . -type f ! -name SHA256SUMS -printf '%P\n' | LC_ALL=C sort | xargs -d '\n' sha256sum > SHA256SUMS)
mkdir -p "$out"
tar -C "$stage" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -cf - "$name" | gzip -n > "$out/$name.tar.gz"
rm -rf "$stage"
(cd "$out" && { grep -v "  $name.tar.gz\$" SHA256SUMS 2>/dev/null || true; sha256sum "$name.tar.gz"; } | sort -u -k2 > SHA256SUMS.new \
  && mv SHA256SUMS.new SHA256SUMS)
echo "$out/$name.tar.gz"
