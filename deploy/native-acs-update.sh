#!/usr/bin/env bash
# Pembaruan Native ACS dari GitHub Releases (dipasang oleh install.sh di $PREFIX/bin/native-acs-update).
#   native-acs-update --check      JSON: {"current","latest","update_available"}
#   native-acs-update --apply      unduh rilis terbaru, verifikasi SHA-256, ganti biner secara atomik
#   native-acs-update --rollback   kembalikan biner sebelumnya
# Dipanggil juga oleh layanan (tombol "Perbarui" di web) sebagai user layanan — tidak butuh root.
# Setelah --apply sukses, layanan keluar sendiri dan systemd (Restart=always) menjalankan biner baru.
set -euo pipefail

PREFIX="${NATIVE_ACS_PREFIX:-/opt/native-acs}"
REPO="${NATIVE_ACS_REPO:-s4lfanet/native-acs-rust}"
# Halaman ini mengalihkan ke tag rilis terbaru. Bukan API, jadi tidak kena batas permintaan per IP (403).
LATEST="${NATIVE_ACS_LATEST:-https://github.com/$REPO/releases/latest}"
DL="${NATIVE_ACS_DL:-https://github.com/$REPO/releases/download}"
case "$(uname -m)" in
  x86_64|amd64) ARCH=x86_64 ;;
  aarch64|arm64) ARCH=aarch64 ;;
  armv7l|armv8l) ARCH=armv7 ;;
  *) echo "native-acs-update: arsitektur $(uname -m) tidak didukung" >&2; exit 1 ;;
esac
ASSET="native-acs-linux-$ARCH"
DATA_DIR="${NATIVE_ACS_DATA:-/var/lib/native-acs}"
CONF_FILE="${NATIVE_ACS_CONF:-/etc/native-acs}/native-acs.env"
BACKUP_DIR="$DATA_DIR/backups"
BIN="$PREFIX/bin/native-acs"
VERSION_FILE="$PREFIX/bin/VERSION"   # di bin/ agar bisa ditulis user layanan

die() { echo "native-acs-update: $*" >&2; exit 1; }
current() { cat "$VERSION_FILE" 2>/dev/null || echo "0.0.0"; }

latest() {
  local url tag
  url=$(curl -fsS --max-time 20 -o /dev/null -w '%{redirect_url}' "$LATEST") || die "gagal menghubungi GitHub"
  tag="${url##*/}"
  [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "tag rilis tidak dikenali: ${tag:0:40}"
  echo "${tag#v}"
}

newer() { # $1 > $2 ?
  [ "$1" != "$2" ] && [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n1)" = "$1" ]
}

cmd_check() {
  local cur lat avail=false
  cur=$(current); lat=$(latest)
  newer "$lat" "$cur" && avail=true
  printf '{"current":"%s","latest":"%s","update_available":%s}\n' "$cur" "$lat" "$avail"
}

# Konfigurasi layanan (untuk --backup) bila skrip dijalankan manual sebagai root, bukan oleh layanan.
load_env() {
  [ -n "${ACS_INTERNAL_TOKEN:-}" ] && return 0
  [ -r "$CONF_FILE" ] || return 0
  local k v
  while IFS='=' read -r k v; do
    case "$k" in ACS_*|DATABASE_URL|CREDENTIAL_ENCRYPTION_KEY|SECRET_KEY) export "$k=$v" ;; esac
  done < "$CONF_FILE"
}

tmp=""
cleanup() { [ -n "$tmp" ] && rm -rf "$tmp"; return 0; }
trap cleanup EXIT

cmd_apply() {
  local cur lat
  cur=$(current); lat=$(latest)
  newer "$lat" "$cur" || { echo "sudah versi terbaru ($cur)"; exit 0; }
  [ -w "$PREFIX/bin" ] || die "$PREFIX/bin tidak bisa ditulis oleh user ini"
  tmp=$(mktemp -d "$PREFIX/bin/.upd.XXXXXX")
  touch "$VERSION_FILE.tmp" || die "berkas versi tidak bisa ditulis"; rm -f "$VERSION_FILE.tmp"
  curl -fsSL --max-time 300 -o "$tmp/$ASSET" "$DL/v$lat/$ASSET" || die "gagal mengunduh biner v$lat"
  curl -fsSL --max-time 30 -o "$tmp/$ASSET.sha256" "$DL/v$lat/$ASSET.sha256" || die "gagal mengunduh checksum v$lat"
  local want got
  want=$(awk '{print $1; exit}' "$tmp/$ASSET.sha256")
  got=$(sha256sum "$tmp/$ASSET" | awk '{print $1}')
  [[ "$want" =~ ^[0-9a-f]{64}$ ]] || die "checksum tidak valid"
  [ "$want" = "$got" ] || die "checksum tidak cocok — pembaruan dibatalkan"
  [ "$(stat -c %s "$tmp/$ASSET")" -gt 1000000 ] || die "biner terlalu kecil — dibatalkan"
  chmod 0755 "$tmp/$ASSET"
  # Uji biner baru di mesin ini, lalu cadangkan database (SQLite) dengan biner baru sebelum mengganti apa pun.
  "$tmp/$ASSET" --version 2>/dev/null | grep -q "salfanet-acs $lat" || die "biner v$lat tidak bisa dijalankan di mesin ini — dibatalkan"
  load_env
  if [ "$(printf '%s\n0.4.0\n' "$lat" | sort -V | head -n1)" = 0.4.0 ]; then
    "$tmp/$ASSET" --backup "$BACKUP_DIR" || die "cadangan database gagal — pembaruan dibatalkan"
    if [ "$(id -u)" = 0 ] && id native-acs >/dev/null 2>&1; then chown -R native-acs:native-acs "$BACKUP_DIR" 2>/dev/null || true; fi
  fi
  if [ -f "$BIN" ]; then cp -p "$BIN" "$BIN.prev"; echo "$cur" > "$VERSION_FILE.prev"; fi
  mv -f "$tmp/$ASSET" "$BIN.new" && mv -f "$BIN.new" "$BIN"   # rename atomik di filesystem yang sama
  echo "$lat" > "$VERSION_FILE.tmp" && mv -f "$VERSION_FILE.tmp" "$VERSION_FILE"
  echo "diperbarui $cur -> $lat"
}

cmd_rollback() {
  [ -f "$BIN.prev" ] || die "tidak ada biner sebelumnya"
  mv -f "$BIN.prev" "$BIN"
  if [ -f "$VERSION_FILE.prev" ]; then mv -f "$VERSION_FILE.prev" "$VERSION_FILE"; fi
  echo "dikembalikan ke biner sebelumnya; mulai ulang layanan: systemctl restart native-acs"
}

case "${1:-}" in
  --check) cmd_check ;;
  --apply) cmd_apply ;;
  --rollback) cmd_rollback ;;
  *) echo "pakai: $0 --check | --apply | --rollback" >&2; exit 2 ;;
esac
