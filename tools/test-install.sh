#!/usr/bin/env bash
# Uji pemasang di kontainer bersih (dipakai CI). Repo terpasang di /w, biner hasil build di /w/dl.
# Pemasang sungguhan dijalankan tanpa systemd, lalu layanan dinyalakan sebagai user-nya sendiri.
set -euo pipefail

# Debian 11 sudah lewat masa dukungan: berkas debian-security-nya 404. Cukup repo utama.
if grep -q '^VERSION_CODENAME=bullseye' /etc/os-release; then sed -i '/security/d' /etc/apt/sources.list; fi

v=$(grep -m1 '^version' /w/Cargo.toml | cut -d'"' -f2)
mkdir -p "/tmp/dl/v$v" && cp /w/dl/* "/tmp/dl/v$v/"
export NATIVE_ACS_SKIP_SYSTEMD=1 NATIVE_ACS_DL=file:///tmp/dl NATIVE_ACS_RAW=file:///w
bash /w/deploy/install.sh --version "$v"

runuser -u native-acs -- sh -c 'set -a; . /etc/native-acs/native-acs.env; exec /opt/native-acs/bin/native-acs' >/tmp/acs.log 2>&1 &
for _ in $(seq 1 60); do
  if curl -fsS --max-time 3 http://127.0.0.1:7549/readyz; then
    echo; echo "OK: $(uname -m), $(. /etc/os-release && echo "$PRETTY_NAME")"
    exit 0
  fi
  sleep 1
done
cat /tmp/acs.log
exit 1
