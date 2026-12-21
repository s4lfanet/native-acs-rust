#!/usr/bin/env bash
# Copot Native ACS. Bawaan: hentikan layanan dan hapus biner + unit, TAPI simpan konfigurasi dan data.
#   native-acs-uninstall            copot, simpan config/data
#   native-acs-uninstall --purge    hapus juga config, database, dan user layanan (tidak bisa dibatalkan)
#   native-acs-uninstall --yes      tanpa pertanyaan konfirmasi
set -euo pipefail

PREFIX="${NATIVE_ACS_PREFIX:-/opt/native-acs}"
CONF_DIR="${NATIVE_ACS_CONF:-/etc/native-acs}"
DATA_DIR="${NATIVE_ACS_DATA:-/var/lib/native-acs}"
SVC_USER="native-acs"
SKIP_SYSTEMD="${NATIVE_ACS_SKIP_SYSTEMD:-0}"
PURGE=0; YES=0
for a in "$@"; do
  case "$a" in --purge) PURGE=1 ;; --yes|-y) YES=1 ;; -h|--help) sed -n '2,6p' "$0"; exit 0 ;; *) echo "opsi tidak dikenal: $a" >&2; exit 2 ;; esac
done
[ "$(id -u)" = 0 ] || { echo "jalankan sebagai root (sudo)" >&2; exit 1; }

if [ "$YES" != 1 ]; then
  if [ "$PURGE" = 1 ]; then msg="HAPUS Native ACS beserta konfigurasi dan SEMUA data ($DATA_DIR)"; else msg="Copot Native ACS (konfigurasi dan data disimpan)"; fi
  read -r -p "$msg. Lanjut? [y/N] " ans </dev/tty || ans=n
  [ "$ans" = y ] || [ "$ans" = Y ] || { echo "dibatalkan"; exit 1; }
fi

if [ "$SKIP_SYSTEMD" != 1 ] && command -v systemctl >/dev/null; then
  systemctl disable --now native-acs >/dev/null 2>&1 || true
  rm -f /etc/systemd/system/native-acs.service
  systemctl daemon-reload || true
fi
# Aman menghapus skrip yang sedang berjalan (Linux menjaga inode sampai selesai).
rm -rf "$PREFIX"
echo "biner dan unit layanan dihapus"
if [ "$PURGE" = 1 ]; then
  rm -rf "$CONF_DIR" "$DATA_DIR"
  id "$SVC_USER" >/dev/null 2>&1 && userdel "$SVC_USER" || true
  echo "konfigurasi, data, dan user layanan dihapus"
else
  echo "disimpan: $CONF_DIR dan $DATA_DIR (hapus manual atau jalankan ulang dengan --purge)"
fi
