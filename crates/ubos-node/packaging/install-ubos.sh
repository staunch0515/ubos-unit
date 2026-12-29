#!/usr/bin/env bash
# install-ubos.sh — one-command installation of a single-node UBOS Server in the `production`
# preset on a fresh, dedicated Ubuntu host: sections 2 to 7 of INSTALL.md, in that order.
#
# Usage (as root, beside the package and its SHA256SUMS):
#   install-ubos.sh --package ubos-server-<v>-x86_64-linux.tar.gz --sums SHA256SUMS \
#       --domain ubos.example.com  (--certbot you@example.com | --cert fullchain.pem --key privkey.pem) \
#       [--port 443] [--backup-dir /var/backups/ubos] [--retention-days 35] [--archive-timeout 60]
#   install-ubos.sh --check-only --domain ubos.example.com [--port 443]   # checks only, changes nothing
#
# Secrets: the database password and the two keys are generated here and written only to the
# files INSTALL.md names (/etc/ubos, mode 0640 root:ubos); nothing secret is printed, and the
# invitation link of `bootstrap` is not shown. The administrator types the password at the end
# (printable ASCII only: an input method that types full-width characters in a terminal makes
# a password that a browser cannot type). The script can run again: what exists — the keys, the
# roles, the database, the tenant, ubos.toml — is kept.
set -euo pipefail

PACKAGE="" SUMS="" DOMAIN="" PORT=443 EMAIL="" CERT="" KEY="" CHECK_ONLY=0
BACKUP_DIR=/var/backups/ubos RETENTION=35 ARCHIVE_TIMEOUT=60
while [ $# -gt 0 ]; do
  case "$1" in
    --package) PACKAGE="$2"; shift 2 ;;
    --sums) SUMS="$2"; shift 2 ;;
    --domain) DOMAIN="$2"; shift 2 ;;
    --port) PORT="$2"; shift 2 ;;
    --certbot) EMAIL="$2"; shift 2 ;;
    --cert) CERT="$2"; shift 2 ;;
    --key) KEY="$2"; shift 2 ;;
    --backup-dir) BACKUP_DIR="$2"; shift 2 ;;
    --retention-days) RETENTION="$2"; shift 2 ;;
    --archive-timeout) ARCHIVE_TIMEOUT="$2"; shift 2 ;;
    --check-only) CHECK_ONLY=1; shift ;;
    -h|--help) sed -n '2,17p' "$0"; exit 0 ;;
    *) echo "unknown option $1 (--help for the usage)" >&2; exit 2 ;;
  esac
done

ok()   { printf '  \033[32mok\033[0m    %s\n' "$*"; }
warn() { printf '  \033[33mnote\033[0m  %s\n' "$*"; WARNINGS=$((WARNINGS+1)); }
bad()  { printf '  \033[31mFAIL\033[0m  %s\n' "$*"; ERRORS=$((ERRORS+1)); }
step() { printf '\n== %s ==\n' "$*"; }
die()  { printf '\n\033[31mstopped: %s\033[0m\n' "$*" >&2; exit 1; }
WARNINGS=0 ERRORS=0

[ "$(id -u)" = 0 ] || die "run as root"
[ -n "$DOMAIN" ] || die "--domain is missing"

# ---------------------------------------------------------------------------------------------
step "0. The host (read only)"
. /etc/os-release
case "$VERSION_ID" in
  24.04) ok "system $PRETTY_NAME" ;;
  2[4-9].*) warn "system $PRETTY_NAME (INSTALL.md is written for 24.04; later releases work but are not verified)" ;;
  *) bad "system $PRETTY_NAME: Ubuntu 24.04 or later is needed" ;;
esac
[ "$(uname -m)" = x86_64 ] && ok "architecture x86_64" || warn "architecture $(uname -m): the package must be built for it"
CPUS=$(nproc); MEM_GB=$(awk '/MemTotal/{printf "%d", $2/1024/1024+0.5}' /proc/meminfo)
DISK_GB=$(df -BG --output=avail / | tail -1 | tr -dc 0-9)
[ "$CPUS" -ge 4 ] && ok "$CPUS vCPU" || warn "$CPUS vCPU (4 required)"
[ "$MEM_GB" -ge 8 ] && ok "memory ${MEM_GB} GB" || warn "memory ${MEM_GB} GB (8 GB required; add swap at least)"
[ "$DISK_GB" -ge 50 ] && ok "${DISK_GB} GB free on /" || warn "${DISK_GB} GB free on / (50 GB required)"
command -v systemctl >/dev/null && ok "systemd" || bad "no systemd"
timedatectl 2>/dev/null | grep -q 'synchronized: yes' && ok "clock synchronised" || bad "clock not synchronised (timedatectl)"
if ss -ltnH "sport = :$PORT" | grep -q .; then
  if ss -ltnpH "sport = :$PORT" | grep -q ubos-server; then ok "port $PORT is served by ubos-server (a second run)"
  else bad "port $PORT is taken by $(ss -ltnpH "sport = :$PORT" | grep -o 'users:(("[^"]*' | head -1 | cut -d'"' -f2)"; fi
else ok "port $PORT is free"; fi
if [ -n "$EMAIL" ] && ss -ltnH 'sport = :80' | grep -q .; then bad "--certbot needs port 80 free (it is taken)"; fi
MYIP=$(curl -4 -s -m 5 https://api.ipify.org || true)
DNSIP=$(getent ahostsv4 "$DOMAIN" | awk 'NR==1{print $1}' || true)
if [ -z "$DNSIP" ]; then bad "$DOMAIN has no DNS record (an A record to ${MYIP:-the public address of this host} is needed)"
elif [ -n "$MYIP" ] && [ "$DNSIP" != "$MYIP" ]; then warn "$DOMAIN resolves to $DNSIP, this host is $MYIP (a CDN proxy must be set to DNS only)"
else ok "$DOMAIN resolves to this host ($DNSIP)"; fi
BPARENT=$BACKUP_DIR; while [ ! -e "$BPARENT" ]; do BPARENT=$(dirname "$BPARENT"); done
if [ "$(df --output=source "$BPARENT" | tail -1)" = "$(df --output=source / | tail -1)" ]; then
  warn "the backup directory $BACKUP_DIR is on the system disk: it does not survive the loss of that disk (INSTALL.md section 1)"
fi
echo "  note  the port must also be open at the firewall of the cloud provider: a check on this host does not see it"
if [ "$CHECK_ONLY" = 1 ]; then
  printf '\nchecked: %d FAIL, %d note (--check-only: nothing was changed)\n' "$ERRORS" "$WARNINGS"
  exit $((ERRORS > 0))
fi
[ "$ERRORS" = 0 ] || die "$ERRORS check(s) failed: fix them first"
[ -n "$PACKAGE" ] && [ -n "$SUMS" ] || die "--package or --sums is missing"
if [ -z "$EMAIL" ] && { [ -z "$CERT" ] || [ -z "$KEY" ]; }; then die "the certificate: --certbot EMAIL, or --cert and --key"; fi

# ---------------------------------------------------------------------------------------------
step "1. Verify and unpack the package"
PKG_DIR=$(cd "$(dirname "$PACKAGE")" && pwd); PKG_NAME=$(basename "$PACKAGE")
SUMS_ABS="$(cd "$(dirname "$SUMS")" && pwd)/$(basename "$SUMS")"
(cd "$PKG_DIR" && grep "  $PKG_NAME\$" "$SUMS_ABS" | sha256sum -c -) >/dev/null \
  && ok "SHA-256 of $PKG_NAME verified" || die "SHA-256 does not match: the package is damaged or not the one of SHA256SUMS"
WORK=$(mktemp -d)
tar -xzf "$PACKAGE" -C "$WORK"; SRC=$(echo "$WORK"/ubos-server-*-linux)
(cd "$SRC" && sha256sum -c --quiet SHA256SUMS) && ok "the $(wc -l < "$SRC/SHA256SUMS") files of the package verified" \
  || die "a file of the package does not match its SHA256SUMS"
grep -q '^uncommitted_changes: no' "$SRC/VERSION" && ok "$(grep -E '^(version|commit):' "$SRC/VERSION" | tr '\n' ' ')" \
  || warn "the package was built from a checkout with uncommitted changes"
[ -f "$SRC/web/index.html" ] || die "the package has no web/ (build it with --web)"

# ---------------------------------------------------------------------------------------------
step "2. PostgreSQL 16 and tools"
export DEBIAN_FRONTEND=noninteractive
if ! dpkg -s postgresql-16 >/dev/null 2>&1; then
  if ! apt-cache show postgresql-16 >/dev/null 2>&1; then
    # not in the release's own archive (Ubuntu 26.04 ships 18): the PostgreSQL project's archive
    install -d /usr/share/postgresql-common/pgdg
    curl -fsS -o /usr/share/postgresql-common/pgdg/apt.postgresql.org.asc https://www.postgresql.org/media/keys/ACCC4CF8.asc
    echo "deb [signed-by=/usr/share/postgresql-common/pgdg/apt.postgresql.org.asc] https://apt.postgresql.org/pub/repos/apt ${VERSION_CODENAME}-pgdg main" \
      > /etc/apt/sources.list.d/pgdg.list
    apt-get update -q >/dev/null
  fi
  apt-get install -y -q postgresql-16 openssl jq python3 >/dev/null
fi
ok "$(sudo -u postgres psql -qtAc 'select version()' | cut -d, -f1)"

# ---------------------------------------------------------------------------------------------
step "3. The UBOS Server (INSTALL.md section 2)"
install -m 0755 "$SRC/bin/ubos-server" /usr/local/bin/ubos-server
install -d /usr/local/share/doc/ubos-server/monitoring /usr/local/share/ubos
install -m 0644 "$SRC"/INSTALL.md "$SRC"/ubos.toml.example "$SRC"/ubos.production.toml.example /usr/local/share/doc/ubos-server/
install -m 0644 "$SRC"/monitoring/* /usr/local/share/doc/ubos-server/monitoring/
rm -rf /usr/local/share/ubos/web.new && cp -r "$SRC/web" /usr/local/share/ubos/web.new
if [ -d /usr/local/share/ubos/web ]; then
  rm -rf /usr/local/share/ubos/web.previous && mv /usr/local/share/ubos/web /usr/local/share/ubos/web.previous
fi
mv /usr/local/share/ubos/web.new /usr/local/share/ubos/web
id ubos >/dev/null 2>&1 || useradd --system --home-dir /var/lib/ubos --shell /usr/sbin/nologin ubos
install -d -o ubos -g ubos -m 0750 /var/lib/ubos
install -d -o root -g ubos -m 0750 /etc/ubos /etc/ubos/tls
install -d -o ubos -g ubos -m 2770 "$BACKUP_DIR"
usermod -a -G ubos postgres
ok "$(ubos-server version), user ubos, /etc/ubos, $BACKUP_DIR"

# ---------------------------------------------------------------------------------------------
step "4. Database roles and keys (sections 3 and 4; nothing secret is shown)"
umask 027
if [ ! -s /etc/ubos/database.url ]; then
  PW=$(openssl rand -hex 24)
  sudo -u postgres psql -q -v ON_ERROR_STOP=1 -v pw="$PW" >/dev/null <<'SQL'
DO $$BEGIN IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname='ubos_app') THEN CREATE ROLE ubos_app NOLOGIN; END IF; END$$;
SELECT 'CREATE ROLE ubos LOGIN REPLICATION' WHERE NOT EXISTS (SELECT FROM pg_roles WHERE rolname='ubos') \gexec
ALTER ROLE ubos PASSWORD :'pw';
SQL
  printf 'host=127.0.0.1 user=ubos dbname=ubos password=%s\n' "$PW" > /etc/ubos/database.url
  unset PW
fi
sudo -u postgres psql -q -v ON_ERROR_STOP=1 >/dev/null <<'SQL'
GRANT ubos_app TO ubos;
SELECT 'CREATE DATABASE ubos OWNER ubos' WHERE NOT EXISTS (SELECT FROM pg_database WHERE datname='ubos') \gexec
\c ubos
GRANT EXECUTE ON FUNCTION pg_create_restore_point(text) TO ubos;
GRANT EXECUTE ON FUNCTION pg_switch_wal() TO ubos;
SQL
[ -s /etc/ubos/root.key ] || openssl rand -hex 32 > /etc/ubos/root.key
[ -s /etc/ubos/backup.key ] || openssl rand -hex 32 > /etc/ubos/backup.key
cmp -s /etc/ubos/root.key /etc/ubos/backup.key && die "the root key and the backup key are equal"
chgrp ubos /etc/ubos/*.key /etc/ubos/database.url; chmod 0640 /etc/ubos/*.key /etc/ubos/database.url
ok "roles ubos and ubos_app, database ubos, root.key and backup.key in place (different)"
umask 022

# ---------------------------------------------------------------------------------------------
step "5. The certificate"
if [ -n "$EMAIL" ]; then
  command -v certbot >/dev/null || apt-get install -y -q certbot >/dev/null
  install -d /etc/letsencrypt/renewal-hooks/deploy
  cat > /etc/letsencrypt/renewal-hooks/deploy/ubos.sh <<EOF
#!/bin/sh
# copy the renewed certificate of $DOMAIN to the UBOS Server and reload it (INSTALL.md section 12)
install -m 0644 -o root -g ubos /etc/letsencrypt/live/$DOMAIN/fullchain.pem /etc/ubos/tls/fullchain.pem
install -m 0640 -o root -g ubos /etc/letsencrypt/live/$DOMAIN/privkey.pem /etc/ubos/tls/privkey.pem
systemctl is-active --quiet ubos-server && systemctl reload ubos-server || true
EOF
  chmod 0755 /etc/letsencrypt/renewal-hooks/deploy/ubos.sh
  [ -s "/etc/letsencrypt/live/$DOMAIN/fullchain.pem" ] || \
    certbot certonly --standalone -n --agree-tos -m "$EMAIL" -d "$DOMAIN" >/dev/null \
    || die "certbot failed (port 80 must be reachable from the Internet)"
  /etc/letsencrypt/renewal-hooks/deploy/ubos.sh
  ok "Let's Encrypt certificate obtained; certbot.timer renews it, the hook copies it and reloads the Server"
else
  install -m 0644 -o root -g ubos "$CERT" /etc/ubos/tls/fullchain.pem
  install -m 0640 -o root -g ubos "$KEY" /etc/ubos/tls/privkey.pem
  warn "your certificate is used: after a renewal replace the files in /etc/ubos/tls/ and systemctl reload ubos-server"
fi
ok "$(openssl x509 -in /etc/ubos/tls/fullchain.pem -noout -subject -enddate | tr '\n' ' ')"

# ---------------------------------------------------------------------------------------------
step "6. Configuration and the WAL archive"
URL="https://$DOMAIN"; [ "$PORT" = 443 ] || URL="https://$DOMAIN:$PORT"
if [ ! -f /etc/ubos/ubos.toml ]; then
  sed -e "s|^listen = \"0.0.0.0:443\"|listen = \"0.0.0.0:$PORT\"|" \
      -e "s|^public_url = \"https://ubos.example.com\"|public_url = \"$URL\"|" \
      -e "s|^dir = \"/var/backups/ubos\"|dir = \"$BACKUP_DIR\"|" \
      -e "s|^retention_days = 35|retention_days = $RETENTION|" \
      /usr/local/share/doc/ubos-server/ubos.production.toml.example > /etc/ubos/ubos.toml
  chgrp ubos /etc/ubos/ubos.toml; chmod 0640 /etc/ubos/ubos.toml
else
  warn "/etc/ubos/ubos.toml exists: kept as it is"
fi
if ubos-server check-config /etc/ubos/ubos.toml >/dev/null; then ok "check-config accepts it ($URL)"
else ubos-server check-config /etc/ubos/ubos.toml || true; die "the configuration is refused"; fi
C=/etc/postgresql/16/main
cat > $C/conf.d/ubos.conf <<EOF
# UBOS (INSTALL.md section 3)
listen_addresses = 'localhost'
wal_level = replica
archive_mode = on
archive_command = '/usr/local/bin/ubos-server backup wal-push %p %f --config /etc/ubos/ubos.toml'
archive_timeout = $ARCHIVE_TIMEOUT
EOF
if ! grep -q '^host  ubos         ubos' $C/pg_hba.conf; then
  cp $C/pg_hba.conf $C/pg_hba.conf.bak-ubos
  printf '%s\n' '# UBOS (INSTALL.md section 3)' 'host  ubos         ubos  127.0.0.1/32  scram-sha-256' \
    'host  replication  ubos  127.0.0.1/32  scram-sha-256' >> $C/pg_hba.conf
fi
systemctl restart postgresql@16-main
ok "WAL archiving on (archive_timeout = ${ARCHIVE_TIMEOUT}s: an idle node archives a 16 MB segment per interval)"

# ---------------------------------------------------------------------------------------------
step "7. Bootstrap the tenant (section 5)"
OUT=$(cd /var/lib/ubos && sudo -u ubos ubos-server bootstrap --config /etc/ubos/ubos.toml 2>&1) \
  || { echo "$OUT" | sed -E 's#https://[^ ]*#<link hidden>#g'; die "bootstrap failed"; }
echo "$OUT" | sed -E 's#https://[^ ]*#<link hidden>#g' | grep -E '^(ok|fail)' | sed 's/^/  /'
LINK=$(echo "$OUT" | grep -oE "https://[^ ']+/invitations/[^ ']+" | head -1 || true); unset OUT

# ---------------------------------------------------------------------------------------------
step "8. The service and the backups (section 6)"
cp "$SRC"/systemd/*.service "$SRC"/systemd/*.timer /etc/systemd/system/
sed -i "s|ReadWritePaths=/var/backups/ubos |ReadWritePaths=$BACKUP_DIR |" /etc/systemd/system/ubos-server.service
systemctl daemon-reload
systemctl enable --now ubos-server ubos-backup.timer ubos-drill.timer >/dev/null 2>&1
for _ in $(seq 30); do curl -s -m 3 "$URL/readyz" | grep -q '"status":"ready"' && break; sleep 2; done
curl -s -m 5 "$URL/readyz" | grep -q '"status":"ready"' && ok "ready: $URL/readyz" \
  || die "the Server is not ready: journalctl -u ubos-server -n 50"
(cd /var/lib/ubos && sudo -u ubos ubos-server backup base --config /etc/ubos/ubos.toml >/dev/null) \
  && ok "the first base backup is taken" || warn "the base backup failed: INSTALL.md section 15"

# ---------------------------------------------------------------------------------------------
step "9. The password of the administrator admin"
if [ -n "$LINK" ]; then
  UBOS_LINK="$LINK" python3 - <<'PY'
import getpass, json, os, urllib.error, urllib.request
link = os.environ.pop("UBOS_LINK")
print("  Switch the keyboard to an English (ASCII) input source first: printable ASCII without spaces, at least 12 characters.")
while True:
    a = getpass.getpass("  password of admin (hidden): ")
    if any(not 33 <= ord(c) <= 126 for c in a):
        print("  it holds characters outside printable ASCII (an input method?): type it again"); continue
    if len(a) < 12:
        print("  at least 12 characters"); continue
    if getpass.getpass("  again: ") != a:
        print("  the two differ"); continue
    req = urllib.request.Request(link, json.dumps({"password": a}).encode(), {"content-type": "application/json"}, method="POST")
    try:
        urllib.request.urlopen(req, timeout=30)
        print("  \033[32mok\033[0m    the password of admin is set: keep it in a password manager"); break
    except urllib.error.HTTPError as e:
        print("  refused:", e.read().decode()[:200])
PY
else
  ok "an administrator exists (a second run): no password changed"
fi
unset LINK

rm -rf "$WORK"
cat <<EOF

Done.
  The web client:  $URL/app/   (user name admin)
  Check:           python3 verify/acceptance/ph3/run_host.py --out <a directory outside the checkout> verify-install
  Buks (a trial):  python3 verify/acceptance/trial/trial_setup.py --url $URL   (or INSTALL.md section 8)
Do now: copy /etc/ubos/root.key and /etc/ubos/backup.key to a safe place offline.
EOF
