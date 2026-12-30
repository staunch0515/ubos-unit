#!/usr/bin/env bash
# Build the Forge developer kit: a preview for private hand-out, for evaluation only and
# not for redistribution. It holds binaries, the example Buk and the Buk developer
# reference — no source of the kernel, the Server or Forge — and a placeholder licence (kit/LICENSE.txt) until the licence
# terms are settled:
#
#   ubos-devkit-<version>-<target>.tar.gz   (.zip for a Windows target)
#   SHA256SUMS                              its checksum
#
# The kit holds
#   bin/forge             the Forge command line
#   bin/ubos-server       the Server, for the development node (not for a Windows target)
#   bin/ubos-dev-install  the helper that installs a Buk on a development Server
#   web/                  the built web client, served by the Server at /app
#   examples/rooms/       the sources and tests of the `rooms` Buk 1.0 with its
#                         demonstration keys (published on purpose; not secrets)
#   reference/            the Buk developer reference (docs/buk-reference, DEC-147): the
#                         chapters and appendices, zh/, templates/ (the working agreement
#                         for AI as CLAUDE.md and, the same text, AGENTS.md) and
#                         examples/ (the example Buks and their scripts); not its tools/
#   QUICKSTART.md, QUICKSTART.zh.md, LICENSE.txt (evaluation only, all rights reserved),
#   VERSION (the kit version, the commit and the target) and SHA256SUMS (every file)
#
# Usage: crates/ubos-forge/packaging/make_devkit.sh [--target <triple>] [--out <dir>]
#          [--web | --no-web] [--no-server] [--no-build]
#   --target     default: the host; on Linux the static target <arch>-unknown-linux-musl
#                (rustup target add <target>; the C parts need musl-gcc of musl-tools, or
#                the compiler named by CC_MUSL)
#   --out        default: target/devkit
#   --web        build the web client first (npm ci && npm run build in clients/web);
#                without it clients/web/dist is packed as it is and must exist
#   --no-web     pack no web client (the default for a Windows target, which has no Server)
#   --no-server  pack no Server (the default for a Windows target)
#   --no-build   pack the binaries cargo built before
#
# The build is reproducible like crates/ubos-node/packaging/build.sh: with the same
# toolchain the same commit gives the same tar archive (sorted names, the file times of
# the commit, no owner, `gzip -n`). GNU tar is needed (on macOS: gtar of `brew install
# gnu-tar`). The zip of a Windows target is not claimed to be reproducible.
set -euo pipefail
KIT_VERSION="0.2.0"
STANDARD="BPA 1.0"
here="$(cd "$(dirname "$0")" && pwd)"
root="$(cd "$here/../../.." && pwd)"
host="$(rustc -vV | sed -n 's/^host: //p')"
case "$host" in
  *-linux-*) target="${host%%-*}-unknown-linux-musl" ;;
  *) target="$host" ;;
esac
out="$root/target/devkit"
web=pack
server=yes
build=yes
while [ $# -gt 0 ]; do
  case "$1" in
    --target) target="$2"; shift 2 ;;
    --out) out="$2"; shift 2 ;;
    --web) web=build; shift ;;
    --no-web) web=no; shift ;;
    --no-server) server=no; shift ;;
    --no-build) build=no; shift ;;
    *) echo "unknown option $1" >&2; exit 2 ;;
  esac
done
exe=""
case "$target" in
  *-windows-*) exe=".exe"; server=no; web=no ;;
esac
[ "$server" = yes ] || web=no

# ---- build -------------------------------------------------------------------------------
case "$target" in
  *-linux-musl)
    # the C parts of the dependencies build with musl-gcc (musl-tools)
    cc_var="CC_${target//-/_}"
    if [ -z "${!cc_var:-}" ]; then export "$cc_var=${CC_MUSL:-musl-gcc}"; fi ;;
esac
packages=(-p ubos-forge --bin forge)
if [ "$server" = yes ]; then packages+=(-p ubos-node --bin ubos-server); fi
if [ "$build" = yes ]; then
  (cd "$root" && cargo build --release --locked --target "$target" "${packages[@]}")
fi
if [ "$web" = build ]; then (cd "$root/clients/web" && npm ci && npm run build); fi
tdir="${CARGO_TARGET_DIR:-$root/target}"
case "$tdir" in /*|?:*) ;; *) tdir="$root/$tdir" ;; esac
bin="$tdir/$target/release"
[ -f "$bin/forge$exe" ] || { echo "$bin/forge$exe is missing" >&2; exit 1; }

# ---- stage -------------------------------------------------------------------------------
name="ubos-devkit-$KIT_VERSION-$target"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT
kit="$stage/$name"
mkdir -p "$kit/bin" "$kit/examples/rooms"
cp "$bin/forge$exe" "$kit/bin/"
if [ "$server" = yes ]; then
  cp "$bin/ubos-server" "$kit/bin/"
  cp "$here/kit/bin/ubos-dev-install" "$kit/bin/"
  chmod 0755 "$kit/bin/ubos-dev-install"
fi
case "$target" in
  *-linux-*|*-apple-*)
    # a binary of another architecture is stripped by llvm-strip, when there is one
    for f in "$kit/bin/forge" "$kit/bin/ubos-server"; do
      [ -f "$f" ] || continue
      strip "$f" 2>/dev/null || llvm-strip "$f" 2>/dev/null || true
    done ;;
esac
if [ "$web" != no ]; then
  [ -f "$root/clients/web/dist/index.html" ] || {
    echo "clients/web/dist is missing: pass --web to build it, or --no-web" >&2; exit 1; }
  cp -R "$root/clients/web/dist" "$kit/web"
fi
# the example: the Forge project of rooms 1.0 (sources and tests) and its demonstration keys
cp -R "$root/buks/rooms/v1.0" "$kit/examples/rooms/v1.0"
rm -rf "$kit/examples/rooms/v1.0/dist" "$kit/examples/rooms/v1.0/generated"
mkdir -p "$kit/examples/rooms/keys"
cp "$root/buks/rooms/keys/demo-publisher.key" "$root/buks/rooms/keys/demo-verifier.key" \
   "$kit/examples/rooms/keys/"
cp "$here/kit/examples-rooms-keys.md" "$kit/examples/rooms/keys/README.md"
cp "$here/kit/examples-rooms.md" "$kit/examples/rooms/README.md"
cp "$here/kit/LICENSE.txt" "$here/kit/QUICKSTART.md" "$here/kit/QUICKSTART.zh.md" "$kit/"
# the Buk developer reference: the chapters, zh/, templates/ and examples/; its tools read
# the source of Forge and the kernel and stay in the repository
ref="$root/docs/buk-reference"
mkdir -p "$kit/reference"
cp "$ref"/*.md "$kit/reference/"
cp -R "$ref/zh" "$ref/templates" "$ref/examples" "$kit/reference/"
# the pictures of chapter 14 (the links of the chapters are relative: img/…)
if [ -d "$ref/img" ]; then cp -R "$ref/img" "$kit/reference/"; fi
cp "$ref/templates/CLAUDE.md" "$kit/reference/templates/AGENTS.md"
# no build output and no dot files of the repository
find "$kit/reference" \( -name dist -o -name generated -o -name node_modules \) -type d -prune -exec rm -rf {} +
find "$kit/reference" -name '.gitignore' -type f -delete
[ -f "$kit/reference/README.md" ] && [ -f "$kit/reference/templates/AGENTS.md" ] || {
  echo "the reference was not staged" >&2; exit 1; }

commit="$(git -C "$root" rev-parse HEAD 2>/dev/null || echo unknown)"
epoch="${SOURCE_DATE_EPOCH:-$(git -C "$root" log -1 --format=%ct 2>/dev/null || date +%s)}"
dirty=no
if [ -n "$(git -C "$root" status --porcelain 2>/dev/null)" ]; then dirty=yes; fi
stamp="$(date -u -d "@$epoch" +%Y-%m-%dT%H:%M:%SZ 2>/dev/null || date -u -r "$epoch" +%Y-%m-%dT%H:%M:%SZ)"
{
  echo "package: $name"
  echo "version: $KIT_VERSION"
  echo "status: preview — based on $STANDARD; interfaces may change; evaluation use only, not for redistribution"
  echo "standard: $STANDARD"
  echo "commit: $commit"
  echo "commit_time: $stamp"
  echo "uncommitted_changes: $dirty"
  echo "target: $target"
  echo "rustc: $(rustc --version)"
  echo "server: $(if [ "$server" = yes ]; then echo included; else echo "not included"; fi)"
  echo "web_client: $(if [ "$web" != no ]; then echo included; else echo "not included"; fi)"
} > "$kit/VERSION"

sum() { if command -v sha256sum >/dev/null 2>&1; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }
(cd "$kit" && find . -type f ! -name SHA256SUMS | sed 's|^\./||' | LC_ALL=C sort | while IFS= read -r f; do sum "$f"; done > SHA256SUMS)

chmod -R u=rwX,go=rX "$kit"

# ---- archive -----------------------------------------------------------------------------
mkdir -p "$out"
out="$(cd "$out" && pwd)"   # the zip tools below run in $stage: a relative --out would land there
case "$target" in
  *-windows-*)
    archive="$name.zip"
    rm -f "$out/$archive"
    find "$kit" -exec touch -d "@$epoch" {} + 2>/dev/null || true
    if command -v 7z >/dev/null 2>&1; then
      dest="$out/$archive"; if command -v cygpath >/dev/null 2>&1; then dest="$(cygpath -w "$dest")"; fi
      (cd "$stage" && 7z a -tzip -bd "$dest" "$name" >/dev/null)
    elif command -v zip >/dev/null 2>&1; then (cd "$stage" && zip -q -r -X "$out/$archive" "$name")
    else echo "7z or zip is needed for a Windows kit" >&2; exit 1; fi ;;
  *)
    archive="$name.tar.gz"
    tar=tar
    if ! tar --version 2>/dev/null | grep -q "GNU tar"; then
      command -v gtar >/dev/null 2>&1 || { echo "GNU tar is needed (gtar)" >&2; exit 1; }
      tar=gtar
    fi
    "$tar" -C "$stage" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$epoch" -cf - "$name" \
      | gzip -n > "$out/$archive" ;;
esac
(cd "$out" && { grep -v "  $archive\$" SHA256SUMS 2>/dev/null || true; sum "$archive"; } | LC_ALL=C sort -u -k2 > SHA256SUMS.new \
  && mv SHA256SUMS.new SHA256SUMS)
echo "$out/$archive"
