#!/usr/bin/env bash
# Pasang Native ACS (biner statis + systemd). Jalankan sebagai root:
#   curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | sudo bash
# Opsi (env atau argumen): --version X.Y.Z  --cwmp-port 7547  --admin-bind 0.0.0.0:7549  --repo owner/repo
# Aman dijalankan ulang: konfigurasi dan data yang ada TIDAK ditimpa; hanya biner/unit diperbarui.
set -euo pipefail

REPO="${NATIVE_ACS_REPO:-s4lfanet/native-acs-rust}"
VERSION=""
CWMP_PORT="7547"
ADMIN_BIND="0.0.0.0:7549"
PREFIX="${NATIVE_ACS_PREFIX:-/opt/native-acs}"
CONF_DIR="${NATIVE_ACS_CONF:-/etc/native-acs}"
DATA_DIR="${NATIVE_ACS_DATA:-/var/lib/native-acs}"
SVC_USER="native-acs"
DL="${NATIVE_ACS_DL:-https://github.com/$REPO/releases/download}"
RAW="${NATIVE_ACS_RAW:-https://raw.githubusercontent.com/$REPO/main}"
LATEST="${NATIVE_ACS_LATEST:-https://github.com/$REPO/releases/latest}"
SKIP_SYSTEMD="${NATIVE_ACS_SKIP_SYSTEMD:-0}"   # untuk uji/kontainer

while [ $# -gt 0 ]; do
  case "$1" in
    --version) VERSION="${2:-}"; shift 2 ;;
    --cwmp-port) CWMP_PORT="${2:-}"; shift 2 ;;
    --admin-bind) ADMIN_BIND="${2:-}"; shift 2 ;;
    --repo) REPO="${2:-}"; shift 2 ;;
    -h|--help) sed -n '2,6p' "$0"; exit 0 ;;
    *) echo "opsi tidak dikenal: $1" >&2; exit 2 ;;
  esac
done

say() { printf '\033[1;32m==>\033[0m %s\n' "$*"; }
die() { printf '\033[1;31mGAGAL:\033[0m %s\n' "$*" >&2; exit 1; }

[ "$(id -u)" = 0 ] || die "jalankan sebagai root (sudo)"
[ "$(uname -s)" = Linux ] || die "hanya Linux"
case "$(uname -m)" in
  x86_64|amd64) ARCH=x86_64 ;;
  aarch64|arm64) ARCH=aarch64 ;;
  armv7l|armv8l) ARCH=armv7 ;;   # ARM 32-bit (STB/Armbian armhf)
  *) die "arsitektur $(uname -m) belum didukung (x86_64, aarch64, armv7)" ;;
esac
ASSET="native-acs-linux-$ARCH"
if [ "$SKIP_SYSTEMD" != 1 ]; then command -v systemctl >/dev/null || die "systemd tidak ditemukan"; fi
# Sistem minimal (Armbian, Debian netinst, kontainer) sering belum punya curl atau sertifikat CA.
if command -v apt-get >/dev/null && { ! command -v curl >/dev/null || [ ! -s /etc/ssl/certs/ca-certificates.crt ]; }; then
  say "Memasang curl dan ca-certificates"
  { apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq curl ca-certificates >/dev/null; } || die "gagal memasang curl; periksa apt dan jam sistem"
fi
# STB tanpa baterai jam bisa menyala dengan tanggal lama: unduhan HTTPS gagal dan waktu di ACS salah.
[ "$(date +%Y)" -ge 2026 ] || die "jam sistem salah ($(date)); betulkan dulu: timedatectl set-ntp true"
for c in curl sha256sum awk sed useradd; do command -v "$c" >/dev/null || die "perintah '$c' tidak ada (apt install curl coreutils)"; done
[[ "$CWMP_PORT" =~ ^[0-9]+$ ]] && [ "$CWMP_PORT" -ge 1 ] && [ "$CWMP_PORT" -le 65535 ] || die "port CWMP tidak valid"
[[ "$ADMIN_BIND" =~ ^[0-9.]+:[0-9]+$ ]] || die "--admin-bind harus berbentuk IP:PORT"
[[ "$REPO" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || die "--repo tidak valid"

if [ -z "$VERSION" ]; then
  say "Mencari rilis terbaru"
  url=$(curl -fsS --max-time 20 -o /dev/null -w '%{redirect_url}' "$LATEST") || die "gagal menghubungi GitHub"
  tag="${url##*/}"
  [[ "${tag:-}" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "belum ada rilis di GitHub ($REPO). Terbitkan rilis dulu (Actions → Release)."
  VERSION="${tag#v}"
fi
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "versi tidak valid: $VERSION"

say "Mengunduh Native ACS v$VERSION"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
curl -fsSL --max-time 300 -o "$tmp/$ASSET" "$DL/v$VERSION/$ASSET" || die "unduhan biner gagal"
curl -fsSL --max-time 30 -o "$tmp/$ASSET.sha256" "$DL/v$VERSION/$ASSET.sha256" || die "unduhan checksum gagal"
want=$(awk '{print $1; exit}' "$tmp/$ASSET.sha256"); got=$(sha256sum "$tmp/$ASSET" | awk '{print $1}')
[ "$want" = "$got" ] || die "checksum tidak cocok — dibatalkan"
chmod 0755 "$tmp/$ASSET"
# Uji biner (rilis ≥ 0.4.0 mengerti --version): jangan pasang biner yang tidak bisa jalan di mesin ini.
if [ "$(printf '%s\n0.4.0\n' "$VERSION" | sort -V | head -n1)" = 0.4.0 ]; then
  "$tmp/$ASSET" --version 2>/dev/null | grep -q "salfanet-acs $VERSION" || die "biner tidak bisa dijalankan di mesin ini ($(uname -m)); dibatalkan"
fi
# Port CWMP harus bebas pada instalasi baru (pada upgrade, layanan lama yang memakainya).
if [ ! -x "$PREFIX/bin/native-acs" ] && command -v ss >/dev/null && ss -lnt 2>/dev/null | awk '{print $4}' | grep -Eq "[:.]$CWMP_PORT$"; then
  die "port $CWMP_PORT sudah dipakai proses lain (cek: ss -lntp | grep :$CWMP_PORT); pakai --cwmp-port lain"
fi
curl -fsSL --max-time 30 -o "$tmp/native-acs-update" "$RAW/deploy/native-acs-update.sh" || die "unduhan skrip pembaruan gagal"
curl -fsSL --max-time 30 -o "$tmp/uninstall.sh" "$RAW/deploy/uninstall.sh" || die "unduhan skrip uninstall gagal"

if ! id "$SVC_USER" >/dev/null 2>&1; then
  say "Membuat user layanan $SVC_USER"
  useradd --system --home-dir "$DATA_DIR" --shell /usr/sbin/nologin "$SVC_USER"
fi
install -d -m 0755 -o root -g root "$PREFIX"
install -d -m 0755 -o "$SVC_USER" -g "$SVC_USER" "$PREFIX/bin"   # user layanan boleh mengganti biner (pembaruan dari web)
install -d -m 0750 -o root -g "$SVC_USER" "$CONF_DIR"
install -d -m 0750 -o "$SVC_USER" -g "$SVC_USER" "$DATA_DIR"

[ -f "$PREFIX/bin/native-acs" ] && cp -p "$PREFIX/bin/native-acs" "$PREFIX/bin/native-acs.prev"
install -m 0755 -o "$SVC_USER" -g "$SVC_USER" "$tmp/$ASSET" "$PREFIX/bin/native-acs"
install -m 0755 -o root -g root "$tmp/native-acs-update" "$PREFIX/bin/native-acs-update"
install -m 0755 -o root -g root "$tmp/uninstall.sh" "$PREFIX/bin/native-acs-uninstall"
echo "$VERSION" > "$PREFIX/bin/VERSION"; chown "$SVC_USER:$SVC_USER" "$PREFIX/bin/VERSION"

ENV_FILE="$CONF_DIR/native-acs.env"
NEW_CONF=0
if [ ! -f "$ENV_FILE" ]; then
  NEW_CONF=1
  say "Membuat konfigurasi baru: $ENV_FILE"
  rnd() { head -c 32 /dev/urandom | od -An -tx1 | tr -d ' \n' | head -c "$1"; }
  ADMIN_TOKEN="$(rnd 48)"; CWMP_PASS="$(rnd 24)"; ENC_KEY="$(rnd 48)"
  umask 077
  cat > "$ENV_FILE" <<EOF
# Konfigurasi Native ACS. Ubah lalu: systemctl restart native-acs
ACS_AUTO_SCHEMA=1
DATABASE_URL=sqlite:///$DATA_DIR/acs.db
ACS_INTERNAL_TOKEN=$ADMIN_TOKEN
ACS_INTERNAL_BIND=$ADMIN_BIND
ACS_INTERNAL_ALLOW_NON_LOOPBACK=1
ACS_CWMP_BIND=0.0.0.0:$CWMP_PORT
ACS_CWMP_USERNAME=acs
ACS_CWMP_PASSWORD=$CWMP_PASS
CREDENTIAL_ENCRYPTION_KEY=$ENC_KEY
ACS_ENROLMENT=open
ACS_UPDATE_SCRIPT=$PREFIX/bin/native-acs-update
ACS_LOG_FORMAT=text
EOF
  chown "root:$SVC_USER" "$ENV_FILE"; chmod 0640 "$ENV_FILE"
else
  say "Konfigurasi yang ada dipertahankan ($ENV_FILE)"
  grep -q '^ACS_UPDATE_SCRIPT=' "$ENV_FILE" || echo "ACS_UPDATE_SCRIPT=$PREFIX/bin/native-acs-update" >> "$ENV_FILE"
  grep -q '^ACS_AUTO_SCHEMA=' "$ENV_FILE" || echo "ACS_AUTO_SCHEMA=1" >> "$ENV_FILE"
fi

if [ "$SKIP_SYSTEMD" != 1 ]; then
  cat > /etc/systemd/system/native-acs.service <<EOF
[Unit]
Description=Native ACS (TR-069/CWMP)
After=network-online.target
Wants=network-online.target

[Service]
User=$SVC_USER
Group=$SVC_USER
EnvironmentFile=$ENV_FILE
# Di LXC, /proc/meminfo dari dalam layanan bisa berisi RAM server fisik. "+" membacanya di luar
# pembatasan layanan, tempat batas container terlihat; "-" agar kegagalannya tidak menahan layanan.
Environment=ACS_MEMINFO=/run/native-acs.meminfo
ExecStartPre=-+/bin/sh -c 'cat /proc/meminfo > /run/native-acs.meminfo'
ExecStart=$PREFIX/bin/native-acs
# Selalu dijalankan ulang, termasuk setelah keluar bersih karena pembaruan dari web.
Restart=always
RestartSec=3
LimitNOFILE=65536
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ProtectHome=true
ReadWritePaths=$DATA_DIR $PREFIX/bin $PREFIX
ProtectKernelTunables=true
ProtectControlGroups=true
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX

[Install]
WantedBy=multi-user.target
EOF
  systemctl daemon-reload
  systemctl enable native-acs >/dev/null 2>&1
  systemctl restart native-acs
  say "Menunggu layanan siap"
  port="${ADMIN_BIND##*:}"; ok=0
  for _ in $(seq 1 20); do
    if curl -fsS --max-time 2 "http://127.0.0.1:$port/readyz" >/dev/null 2>&1; then ok=1; break; fi
    sleep 1
  done
  [ "$ok" = 1 ] || { journalctl -u native-acs -n 20 --no-pager || true; die "layanan tidak siap — lihat log di atas"; }
fi

echo
say "Native ACS v$VERSION terpasang"
echo "  Web admin     : http://<IP-SERVER>:${ADMIN_BIND##*:}/"
echo "  URL ACS modem : http://<IP-SERVER>:$CWMP_PORT/"
# Akun web disimpan di database. Bawaan admin/admin12345 hanya dibuat bila belum ada akun sama sekali.
if [ -f "$DATA_DIR/acs.db" ] && [ "$NEW_CONF" = 0 ]; then
  echo "  Login web     : akun yang sudah ada tetap berlaku (bawaan admin / admin12345 bila belum pernah diganti)"
else
  echo "  Login web     : username admin, password admin12345"
  echo "                  SEGERA ganti di menu Akun saya (minimal 10 karakter)"
fi
echo "  Lupa password : runuser -u $SVC_USER -- sh -c 'set -a; . $ENV_FILE; $PREFIX/bin/native-acs --reset-admin'"
if [ "$NEW_CONF" = 1 ]; then
  echo "  Token mesin   : $ADMIN_TOKEN   (hanya untuk integrasi API/NMS)"
  echo "  CWMP user/pass: acs / $CWMP_PASS    (isi di modem/OLT sebagai kredensial ACS)"
  echo "  (catat sekarang; tersimpan juga di $ENV_FILE, hanya bisa dibaca root/layanan)"
fi
echo "  Perbarui      : dari web (menu Pembaruan) atau  $PREFIX/bin/native-acs-update --apply  (lalu: systemctl restart native-acs)"
echo "  Copot         : $PREFIX/bin/native-acs-uninstall   (tambah --purge untuk hapus data)"
echo "  Penting       : batasi port ${ADMIN_BIND##*:} (admin) hanya untuk IP tepercaya (firewall/VPN/reverse proxy TLS)."
