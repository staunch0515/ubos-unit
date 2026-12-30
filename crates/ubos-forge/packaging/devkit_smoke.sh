#!/usr/bin/env bash
# The quickstart smoke test of the Forge developer kit: unpack a kit into a fresh
# directory and follow its QUICKSTART.md step by step, with a clean environment — only
# the kit's bin/ and the system directories on the PATH, a HOME of its own, no repository,
# no cargo. It also checks that the kit holds the Buk developer reference and runs
# `forge check` and `forge test` on one of its example Buks.
#
# Usage: crates/ubos-forge/packaging/devkit_smoke.sh <kit archive> [--out <dir>]
#          [--port <port>] [--screenshot] [--keep]
#   --out         where the transcript (transcript.txt), the summary (result.txt) and the
#                 screenshots go; default: a temporary directory, named at the end
#   --port        the port of the development Server; default 8080, the one of the
#                 quickstart (another port adds the documented --listen and --server)
#   --screenshot  also open the web client in headless Chromium and save screenshots at
#                 deviceScaleFactor 2 (needs node and Playwright: NODE, PLAYWRIGHT and
#                 CHROME of devkit_shot.mjs)
#   --keep        keep the working directory
#
# A kit without bin/ubos-server (the Windows kit) is tested up to step 4.
# Exit status 0 when every step did what QUICKSTART.md says.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
archive=""
out=""
port=8080
shot=no
keep=no
while [ $# -gt 0 ]; do
  case "$1" in
    --out) out="$2"; shift 2 ;;
    --port) port="$2"; shift 2 ;;
    --screenshot) shot=yes; shift ;;
    --keep) keep=yes; shift ;;
    -*) echo "unknown option $1" >&2; exit 2 ;;
    *) archive="$1"; shift ;;
  esac
done
[ -f "$archive" ] || { echo "usage: devkit_smoke.sh <kit archive> [--out <dir>] [--port <port>] [--screenshot] [--keep]" >&2; exit 2; }
archive="$(cd "$(dirname "$archive")" && pwd)/$(basename "$archive")"
node_bin="${NODE:-$(command -v node || true)}"
work="$(mktemp -d)"
[ -n "$out" ] || out="$(mktemp -d)"
mkdir -p "$out"
out="$(cd "$out" && pwd)"
log="$out/transcript.txt"
: > "$log"
server_pid=""
cleanup() {
  if [ -n "$server_pid" ]; then kill "$server_pid" 2>/dev/null || true; wait "$server_pid" 2>/dev/null || true; fi
  if [ "$keep" = no ]; then rm -rf "$work"; fi
}
trap cleanup EXIT

steps=0
failed=0
results=""
note() { echo "$1" | tee -a "$log"; }
# ok <what> <0|1>: one line of the summary
ok() {
  steps=$((steps + 1))
  if [ "$2" = 0 ]; then results="$results
ok    $1"; echo "  ok    $1"; else failed=$((failed + 1)); results="$results
FAIL  $1"; echo "  FAIL  $1"; fi
}
# run <directory> <command line>: a command of the quickstart, in the clean environment;
# the output is appended to the transcript and left in $work/last
clean_path="/usr/local/bin:/usr/bin:/bin"
run() {
  echo "\$ $2" | sed 's/acme\.[A-Za-z0-9_-]\{20,\}/<token>/g' >> "$log"
  set +e
  (cd "$1" && env -i HOME="$work/home" KIT="$kit" PATH="$kit/bin:$clean_path" ${SYSTEMROOT:+SYSTEMROOT="$SYSTEMROOT"} sh -c "$2") > "$work/last" 2>&1
  rc=$?
  set -e
  # the bearer token of the development Server is left out of the transcript
  sed 's/acme\.[A-Za-z0-9_-]\{20,\}/<token>/g' "$work/last" >> "$log"
  echo "[exit $rc]" >> "$log"
  return 0
}
has() { grep -q -- "$1" "$work/last"; }
both() { if [ "$rc" = 0 ] && has "$1"; then echo 0; else echo 1; fi; }

started=$(date +%s)
note "== 0. unpack =="
mkdir -p "$work/home" "$work/unpack"
case "$archive" in
  *.zip) (cd "$work/unpack" && { unzip -q "$archive" 2>/dev/null || 7z x -bd "$archive" >/dev/null; }) ;;
  *) tar -xzf "$archive" -C "$work/unpack" ;;
esac
kit="$(echo "$work"/unpack/ubos-devkit-*)"
[ -d "$kit" ] || { echo "the archive holds no ubos-devkit-* directory" >&2; exit 1; }
cat "$kit/VERSION" >> "$log"
# the clean PATH decides which tool there is (macOS: shasum; sha256sum may be Homebrew's only)
run "$kit" "if command -v sha256sum >/dev/null 2>&1; then sha256sum -c SHA256SUMS --quiet; else shasum -a 256 -c SHA256SUMS --quiet; fi"
ok "the kit unpacks and its SHA256SUMS hold" "$rc"
rc=0
for f in QUICKSTART.md QUICKSTART.zh.md LICENSE.txt VERSION examples/rooms/v1.0/forge.toml \
         examples/rooms/keys/demo-publisher.key examples/rooms/keys/demo-verifier.key \
         reference/README.md reference/templates/CLAUDE.md reference/templates/AGENTS.md \
         reference/zh/README.zh.md reference/appendix-b-keyword-index.md \
         reference/examples/c-request/forge.toml; do
  [ -f "$kit/$f" ] || { note "missing: $f"; rc=1; }
done
# binaries and the example only: no source of the kernel, the Server or Forge, and no
# licence text other than the placeholder
if [ -n "$(find "$kit" -name '*.rs' -o -name 'Cargo.toml' -o -name 'LICENSE' -o -name 'LICENSE-*' | head -n 1)" ] \
   || grep -rqiE "AGPL|Affero|open edition" "$kit/LICENSE.txt" "$kit/QUICKSTART.md" "$kit/QUICKSTART.zh.md" "$kit/VERSION" "$kit/examples" "$kit/reference"; then
  note "the kit holds source or licence wording it must not hold"; rc=1
fi
grep -q "evaluation use only, not for redistribution; all" "$kit/LICENSE.txt" || rc=1
# the working agreement is shipped under both names, with the same text; the tools of the
# reference are not shipped
cmp -s "$kit/reference/templates/CLAUDE.md" "$kit/reference/templates/AGENTS.md" || { note "CLAUDE.md and AGENTS.md differ"; rc=1; }
if [ -e "$kit/reference/tools" ]; then note "the kit holds reference/tools"; rc=1; fi
ok "the documents, the placeholder licence, the example and the reference (README, the working agreement as CLAUDE.md and AGENTS.md) are there; no kernel or Server source, no open-licence wording" "$rc"
full=yes
if [ ! -f "$kit/bin/ubos-server" ]; then full=no; fi
if [ "$full" = yes ] && command -v file >/dev/null 2>&1 && grep -q "linux-musl" "$kit/VERSION"; then
  file "$kit/bin/forge" "$kit/bin/ubos-server" >> "$log"
  n="$(file "$kit/bin/forge" "$kit/bin/ubos-server" | grep -c "statically linked\|static-pie linked" || true)"
  ok "forge and ubos-server are static binaries" "$([ "$n" = 2 ] && echo 0 || echo 1)"
fi

note "== 1. create a Buk =="
home="$work/home/ubos-quickstart"
run "$kit" 'mkdir -p "$HOME/ubos-quickstart" && cd "$HOME/ubos-quickstart" && forge new acme.notes'
ok "forge new acme.notes writes 5 files" "$(both "5 files written")"
buk="$home/acme.notes"
n=0
for f in forge.toml model/notes.yaml seed/sample.yaml tests/notes.yaml docs/README.md; do
  [ -f "$buk/$f" ] || n=1
done
ok "the five files of the scaffold are those QUICKSTART.md names" "$n"

note "== 2. edit the model =="
# the two edits of QUICKSTART.md, as an editor would make them
awk '{print} /name: quantity,/ {print "      - {name: note, label: Note, description: A free remark, type: text}"}' \
  "$buk/model/notes.yaml" > "$work/model" && cp "$work/model" "$buk/model/notes.yaml"
sed 's/^    body: {title: Sample, quantity: 1}$/    body: {title: Sample, quantity: 1, note: Hello from my first Buk}/' \
  "$buk/seed/sample.yaml" > "$work/seed" && cp "$work/seed" "$buk/seed/sample.yaml"
{ echo "model/notes.yaml:"; cat "$buk/model/notes.yaml"; echo "seed/sample.yaml:"; cat "$buk/seed/sample.yaml"; } >> "$log"
n=1
if grep -q "name: note" "$buk/model/notes.yaml" && grep -q "note: Hello from my first Buk" "$buk/seed/sample.yaml"; then n=0; fi
ok "the field note is added to the model and to the shipped object" "$n"

note "== 3. check and test =="
run "$buk" "forge check"
ok "forge check: 0 findings, 0 errors" "$(both "0 findings, 0 errors")"
run "$buk" "forge test"
ok "forge test: 1 of 1 tests passed on memory" "$(both "1 of 1 tests passed on memory")"
cp "$buk/seed/sample.yaml" "$work/seed.good"
sed 's/quantity: 1,/quantity: 0,/' "$work/seed.good" > "$buk/seed/sample.yaml"
run "$buk" "forge check; forge test"
ok "a quantity of 0 in the seed is refused" "$([ "$rc" != 0 ] && echo 0 || echo 1)"
cp "$work/seed.good" "$buk/seed/sample.yaml"

note "== 4. pack, sign and verify =="
run "$buk" "forge pack"
ok "forge pack writes dist/acme.notes-0.1.0.buk" "$(both "written to")"
run "$buk" 'forge sign dist/acme.notes-0.1.0.buk --key "$KIT/examples/rooms/keys/demo-publisher.key" \
    --publisher dist/publisher.json'
ok "forge sign with the demonstration publisher key" "$(both "signed by did:web:acme.example")"
run "$buk" 'forge verify dist/acme.notes-0.1.0.buk --publishers dist/publisher.json \
    --key "$KIT/examples/rooms/keys/demo-verifier.key" --did did:web:verifier.acme.example \
    --verifier dist/verifier.json'
ok "forge verify: verified, the ten checks pass" "$([ "$rc" = 0 ] && has "acme.notes 0.1.0 verified by did:web:verifier.acme.example" && [ "$(grep -c '^ok ' "$work/last")" = 10 ] && echo 0 || echo 1)"
n=0
for f in acme.notes-0.1.0.buk acme.notes-0.1.0.verification.json publisher.json verifier.json; do
  [ -f "$buk/dist/$f" ] || n=1
done
ok "dist/ holds the archive, the record and the two DID documents" "$n"
run "$work/home" "head -c 32 /dev/urandom | od -An -v -tx1 | tr -d ' \n' > my-publisher.key && wc -c < my-publisher.key"
ok "the command for a key of one's own writes 64 hexadecimal characters" "$([ "$rc" = 0 ] && [ "$(tr -d ' \n' < "$work/last")" = 64 ] && echo 0 || echo 1)"

note "== the example =="
run "$kit/examples/rooms" "forge check v1.0 && forge test v1.0"
ok "examples/rooms: forge check and forge test (11 of 11)" "$(both "11 of 11 tests passed on memory")"

note "== the reference =="
# an example Buk of the reference, in the clean environment of the kit: a recipe with
# access policies, an approval and a workflow (reference/13-recipes.md, recipe 1)
run "$kit/reference/examples/c-request" "forge check && forge test"
ok "reference/examples/c-request: forge check (0 findings, 0 errors) and forge test (3 of 3)" \
  "$([ "$rc" = 0 ] && has "0 findings, 0 errors" && has "3 of 3 tests passed on memory" && echo 0 || echo 1)"

if [ "$full" = yes ]; then
  base="http://127.0.0.1:$port"
  listen=""
  target=""
  if [ "$port" != 8080 ]; then listen=" --listen 127.0.0.1:$port"; target=" --server $base"; fi
  note "== 5. start a development Server =="
  cmd="\"\$KIT/bin/ubos-server\" --memory --preset dev --admin admin:dev-password --web \"\$KIT/web\"$listen"
  echo "\$ $cmd &" >> "$log"
  (cd "$buk" && exec env -i HOME="$work/home" KIT="$kit" PATH="$kit/bin:$clean_path" ${SYSTEMROOT:+SYSTEMROOT="$SYSTEMROOT"} sh -c "exec $cmd") > "$work/server.log" 2>&1 &
  server_pid=$!
  n=1
  for _ in $(seq 1 100); do
    if curl -s "$base/readyz" 2>/dev/null | grep -q '"status":"ready"'; then n=0; break; fi
    kill -0 "$server_pid" 2>/dev/null || break
    sleep 0.2
  done
  cat "$work/server.log" >> "$log"
  ok "the Server starts and listens on $base" "$n"
  run "$buk" "curl -s $base/readyz"
  ok "/readyz: status ready, preset dev" "$([ "$rc" = 0 ] && has '"status":"ready"' && has '"preset":"dev"' && echo 0 || echo 1)"
  run "$buk" "curl -s -X POST $base/api/v1/identity/sign-in \\
    -H 'content-type: application/json' \\
    -d '{\"username\":\"admin\",\"password\":\"dev-password\"}'"
  token="$(sed -n 's/.*"token":"\([^"]*\)".*/\1/p' "$work/last")"
  ok "sign-in answers a bearer token" "$([ -n "$token" ] && echo 0 || echo 1)"

  note "== 6. install the Buk =="
  run "$buk" "ubos-dev-install dist/acme.notes-0.1.0.buk$target"
  ok "ubos-dev-install: acme.notes 0.1.0 is installed" "$(both "acme.notes 0.1.0 is installed")"
  run "$buk" "curl -s $base/api/v1/acme/NotesItem/sample -H \"Authorization: Bearer $token\""
  ok "the shipped object is read over the REST facade, with the new field" "$([ "$rc" = 0 ] && has '"note":"Hello from my first Buk"' && echo 0 || echo 1)"

  note "== 7. the generated user interface =="
  run "$buk" "curl -s -o /dev/null -w '%{http_code}' $base/app/"
  ok "the web client is served at /app/" "$(both "200")"
  if [ "$shot" = yes ]; then
    echo "\$ node devkit_shot.mjs $base admin dev-password NotesItem <out>" >> "$log"
    set +e
    "$node_bin" "$here/devkit_shot.mjs" "$base" admin dev-password NotesItem "$out" > "$work/last" 2>&1
    rc=$?
    set -e
    cat "$work/last" >> "$log"
    ok "the browser: sign-in, NotesItem in the navigation, the list with the shipped object and the Note column" \
      "$([ "$rc" = 0 ] && grep -qi 'Sample' "$work/last" && grep -qi 'Hello from my first Buk' "$work/last" && grep -qi 'note' "$work/last" && echo 0 || echo 1)"
    ok "the browser: New opens the generated form with Title, Quantity and Note" \
      "$([ "$rc" = 0 ] && grep -q '"form":"[^"]*Title[^"]*Quantity[^"]*Note' "$work/last" && echo 0 || echo 1)"
  fi

  note "== the example on the Server =="
  run "$kit/examples/rooms" 'forge pack v1.0 --out dist/rooms-1.0.0.buk && forge sign dist/rooms-1.0.0.buk --key keys/demo-publisher.key --publisher dist/publisher.json && forge verify dist/rooms-1.0.0.buk --publishers dist/publisher.json \
    --key keys/demo-verifier.key --did did:web:verifier.rooms.ubos.example \
    --verifier dist/verifier.json'
  ok "examples/rooms: pack, sign and verify" "$(both "rooms 1.0.0 verified by")"
  run "$kit/examples/rooms" "ubos-dev-install dist/rooms-1.0.0.buk$target"
  ok "examples/rooms: installed beside acme.notes" "$(both "rooms 1.0.0 is installed")"

  # the three commands of examples/rooms/README.md, as they are written there
  awk '/^TOKEN=/,/rooms-admin/' "$kit/examples/rooms/README.md" | sed "s|http://127.0.0.1:8080|$base|g" > "$work/role.sh"
  run "$kit/examples/rooms" ". '$work/role.sh'; echo; curl -s -X POST $base/api/v1/identity/sign-in -H 'content-type: application/json' -d '{\"username\":\"rooms-admin\",\"password\":\"dev-password\"}'"
  role_token="$(sed -n 's/.*"token":"\([^"]*\)".*/\1/p' "$work/last")"
  run "$kit/examples/rooms" "curl -s $base/api/v1/ui/acme/navigation -H \"Authorization: Bearer $role_token\""
  ok "examples/rooms: a person with the role rooms.admin signs in and is shown the classes of the Buk" \
    "$([ -n "$role_token" ] && has '"RoomsPolicy"' && has '"Booking"' && echo 0 || echo 1)"

  kill "$server_pid" 2>/dev/null || true
  wait "$server_pid" 2>/dev/null || true
  server_pid=""
  n=0
  if curl -s -o /dev/null "$base/readyz" 2>/dev/null; then n=1; fi
  ok "the Server stops" "$n"
fi

seconds=$(( $(date +%s) - started ))
{
  echo "kit: $(basename "$archive")"
  sed -n 's/^commit: /commit: /p; s/^target: /target: /p' "$kit/VERSION"
  echo "path: $(if [ "$full" = yes ]; then echo "full (steps 0 to 7, with the Server)"; else echo "forge only (steps 0 to 4)"; fi)"
  echo "screenshot: $shot"
  echo "steps: $steps, failed: $failed, seconds: $seconds"
  echo "$results"
} > "$out/result.txt"
echo "steps: $steps, failed: $failed, seconds: $seconds — $out/result.txt"
[ "$failed" = 0 ]
