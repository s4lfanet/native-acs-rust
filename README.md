# Native ACS (salfanet-acs)

ACS TR-069/CWMP berbasis Rust untuk mengelola ONT/modem, lengkap dengan web admin, REST API, dan NBI kompatibel GenieACS.

![License](https://img.shields.io/badge/license-MIT-blue)
![Rust](https://img.shields.io/badge/rust-stable-orange?logo=rust)
[![Telegram](https://img.shields.io/badge/Telegram-Grup%20Salfanet-26A5E4?logo=telegram&logoColor=white)](https://t.me/+WLSqwbXk59UxM2I1)
[![Saweria](https://img.shields.io/badge/Saweria-Dukung%20Project-faae2b)](https://saweria.co/salfanetradius)

💬 **Komunitas:** diskusi, update rilis, lapor bug dan usul fitur di [grup Telegram Salfanet](https://t.me/+WLSqwbXk59UxM2I1) (Native ACS, Salfanet NMS, dan Salfanet Radius).

❤️ **Dukung project:** [Saweria](https://saweria.co/salfanetradius)

**Poin penting**

| | |
|---|---|
| Web admin, API, NBI | `http://IP-SERVER:7549/` |
| URL ACS di modem/OLT | `http://IP-SERVER:7547/` |
| Login awal | `admin` / `admin12345` (**segera ganti**) |
| Integrasi | REST API (`/api/v1`) atau NBI GenieACS (`/nbi`) |

**Pasang** (Debian, Ubuntu, atau Armbian; x86_64, ARM64, ARMv7; jalankan sebagai root):

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash
```

**Spek minimum**: 1 inti, RAM 512 MB, ruang kosong 2 GB, systemd. Layanannya sendiri memakai puluhan MB; ruang disk dipakai database dan cadangannya (3 salinan).

**STB bekas (misalnya B860H)**: firmware Android bawaan tidak didukung. Pasang Armbian yang sesuai tipe dan chip STB-nya lebih dulu, sambungkan lewat kabel LAN, beri IP tetap, pastikan jam benar (`timedatectl`), lalu jalankan perintah di atas. Sebaiknya database ada di eMMC atau SSD/flashdisk yang baik, bukan kartu SD murah.

Klik judul di bawah untuk membuka penjelasannya. Cara memakai tiap halaman ada di dalam aplikasi: menu **Pusat panduan**, atau tombol tanda tanya di kanan atas.

## Integrasi

<details>
<summary><b>REST API</b>: token, baca data modem, kirim perintah</summary>
<br>

#### Alamat dan autentikasi

Alamat dasar `http://IP-SERVER:7549/api/v1` (atau domain Cloudflare Tunnel Anda, `https://acs.contoh.id/api/v1`). Kirim `Authorization: Bearer <token>` di setiap permintaan.

| Token | Cara mendapatkan | Hak | Cocok untuk |
|---|---|---|---|
| Token mesin | `ACS_INTERNAL_TOKEN` di `/etc/native-acs/native-acs.env` | admin penuh | billing, NMS, skrip server |
| Token akun | `POST /api/v1/auth/login` | sesuai peran akun | aplikasi yang dipakai orang |

```bash
ACS=http://IP-SERVER:7549
TOKEN=$(grep ^ACS_INTERNAL_TOKEN= /etc/native-acs/native-acs.env | cut -d= -f2-)

# token akun: balasan berisi "token", berlaku 7 hari
curl -X POST $ACS/api/v1/auth/login -H 'Content-Type: application/json' \
  -d '{"username":"operator1","password":"..."}'
```

> Token mesin bisa melakukan **apa saja**, termasuk factory reset. Simpan hanya di server, jangan di aplikasi HP atau halaman web.

#### Membaca data

| Endpoint | Isi |
|---|---|
| `GET /status` | versi, database, CWMP, antrean |
| `GET /overview` | jumlah modem online/offline, redaman, vendor |
| `GET /devices` | daftar modem (filter di bawah) |
| `GET /devices/{device_key}?prefix=` | detail dan parameter |
| `GET /devices/{device_key}/state` | nilai siap pakai (IP WAN, optik, dll.) |
| `GET /devices/{device_key}/events?limit=` | riwayat Inform |
| `GET /parameters?paths=a,b&device_keys=k1,k2` | parameter tertentu untuk banyak modem |
| `GET /faults?device_key=&code=` | galat dari modem |
| `GET /profiles`, `GET /profiles/{key}` | profil vendor |

Filter `GET /devices`: `q`, `online`, `presence` (`active|stale|offline`), `tag`, `rx` (`strong|good|weak|critical|none`), `vendor`, `model`, `version`, `page`, `per_page` (maks 1000).

`device_key` berbentuk `OUI-ProductClass-Serial`, misalnya `F46D04-F670L-ZTEG16C4C1DD`. Nilai parameter rahasia (password, PSK) tidak pernah dikembalikan.

```bash
curl -H "Authorization: Bearer $TOKEN" "$ACS/api/v1/devices?online=false&per_page=20"
curl -H "Authorization: Bearer $TOKEN" "$ACS/api/v1/devices/$KEY/state"
```

#### Mengirim perintah (tugas)

`POST /tasks` memasukkan perintah ke antrean. ACS meminta modem segera tersambung bila Connection Request bisa dipakai; bila tidak, menunggu Inform berikutnya.

```bash
KEY=F46D04-F670L-ZTEG16C4C1DD

# baca ulang informasi modem
curl -X POST $ACS/api/v1/tasks -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' -d '{
  "device_key": "'$KEY'",
  "request": {"rpc": "GetParameterValues", "names": ["InternetGatewayDevice.DeviceInfo."]},
  "idempotency_key": "tiket-123"
}'

# reboot
curl -X POST $ACS/api/v1/tasks -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' -d '{
  "device_key": "'$KEY'",
  "request": {"rpc": "Reboot", "command_key": "billing-1"}
}'

# ganti nama WiFi
curl -X POST $ACS/api/v1/tasks -H "Authorization: Bearer $TOKEN" -H 'Content-Type: application/json' -d '{
  "device_key": "'$KEY'",
  "request": {"rpc": "SetParameterValues", "parameter_key": "billing-2", "params": [
    {"name": "InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.SSID", "value": "WiFi-Baru", "xsd_type": "string"}
  ]}
}'
```

Balasan `201` berisi `id` dan `status`. Mengirim ulang dengan `idempotency_key` yang sama tidak membuat tugas ganda (balasan `200`).

| Status | Arti |
|---|---|
| `queued` / `running` | menunggu atau sedang dikerjakan |
| `completed` | berhasil |
| `failed` | modem menolak; lihat `fault_code` dan `fault_string` |
| `unknown` | hasil tidak diketahui |
| `expired` / `cancelled` | kedaluwarsa (bawaan 7 hari) atau dibatalkan |

| Endpoint | Fungsi |
|---|---|
| `GET /tasks?device_key=&status=&limit=` | daftar tugas |
| `GET /tasks/{id}` | detail dan hasil |
| `POST /tasks/{id}/cancel` | batalkan tugas yang masih `queued` |
| `DELETE /devices/{device_key}` | hapus data modem dari ACS (admin). Modem terdaftar lagi bila URL ACS-nya tidak diganti |
| `POST /devices/{id}/connection-request` | minta modem tersambung sekarang. Di sini memakai `id` **angka**, bukan `device_key` |

#### Endpoint lain

`/devices/{device_key}/config`, `/devices/{device_key}/wans`, `/devices/{device_key}/port-forwards`, `/tags`, `/enrolment`, `/bulk`, `/firmware`, `/system/info`, `/system/update`, `/users`, `/sync/{tabel}`.

Hak akses: **viewer** hanya membaca, **operator** boleh mengirim tugas, **admin** untuk akun, pengaturan, otomasi, aksi massal, firmware, WAN, factory reset, dan pembaruan. Integrasi Salfanet NMS: [docs/NMS_INTEGRATION.md](docs/NMS_INTEGRATION.md).

</details>

<details>
<summary><b>NBI (kompatibel GenieACS)</b>: sambungkan billing atau aplikasi GenieACS</summary>
<br>

Untuk aplikasi yang sudah bisa bicara dengan GenieACS (billing, Salfanet Radius, dashboard). Cukup ganti alamatnya.

#### Mengaktifkan

1. Buka **Pengaturan → Umum**, bagian **NBI**, lalu aktifkan.
2. **Salin kata sandinya saat itu juga** (hanya tampil sekali). Membuat ulang mencabut yang lama.
3. Di aplikasi klien isi:

| Isian | Nilai |
|---|---|
| URL | `http://IP-SERVER:7549/nbi` (port sama dengan web, bukan 7557) |
| Autentikasi | HTTP Basic, nama pengguna bebas, kata sandi NBI. Atau `Authorization: Bearer <kata sandi>` |

NBI nonaktif secara bawaan dan hanya ada di mode mandiri.

**Batasi IP** (opsional, bawaan mati): di bagian NBI, centang **Batasi ke daftar ini**. Isi alamat atau jaringan paling lebar /16. Alamat di luar daftar mendapat HTTP 403; program di server ACS sendiri selalu boleh. Daftar "Yang belakangan mengakses" menunjukkan alamat yang dilihat ACS, lengkap dengan tombol **Izinkan**. Bila lewat NAT, yang terlihat adalah alamat router, sehingga mengizinkannya berarti mengizinkan semua yang lewat router itu.

#### Yang didukung

| Permintaan | Keterangan |
|---|---|
| `GET /nbi/devices?query=&projection=&limit=&skip=` | dokumen berbentuk GenieACS; `limit` bawaan 1000, maks 5000 |
| `POST /nbi/devices/{id}/tasks?connection_request` | `getParameterValues`, `refreshObject`, `setParameterValues`, `reboot`, `addObject`, `deleteObject` |
| `POST` / `DELETE /nbi/devices/{id}/tags/{tag}` | tambah atau hapus tag |
| `GET /nbi/tasks?query=`, `DELETE /nbi/tasks/{id}` | daftar dan batalkan tugas |
| `GET /nbi/faults` | dari tugas yang gagal |
| `GET /nbi/virtual_parameters` | daftar virtual parameter |

`{id}` adalah `_id` perangkat (sama dengan `device_key`). Query mendukung `_id`, `_tags`, `_deviceId.*`, `_lastInform`, path parameter, `VirtualParameters.*`, operator `$eq $ne $in $nin $regex $gt $gte $lt $lte`, serta `$or` dan `$and`.

#### Contoh

```bash
NBI=http://IP-SERVER:7549/nbi
AUTH=radius:KATA_SANDI_NBI

# daftar modem, hanya identitas dan waktu Inform
curl -u $AUTH "$NBI/devices?projection=_id,_deviceId,_lastInform&limit=20"

# cari berdasarkan nomor seri
curl -u $AUTH -G $NBI/devices \
  --data-urlencode 'query={"_deviceId._SerialNumber":{"$regex":"C1DD$","$options":"i"}}'

# reboot, langsung minta modem tersambung
curl -u $AUTH -H 'Content-Type: application/json' -d '{"name":"reboot"}' \
  "$NBI/devices/$KEY/tasks?connection_request"

# ganti nama WiFi
curl -u $AUTH -H 'Content-Type: application/json' "$NBI/devices/$KEY/tasks?connection_request" \
  -d '{"name":"setParameterValues","parameterValues":[["InternetGatewayDevice.LANDevice.1.WLANConfiguration.1.SSID","WiFi-Baru","xsd:string"]]}'

# tandai modem
curl -u $AUTH -X POST $NBI/devices/$KEY/tags/lantai-2
```

Perintah yang diterima dibalas `202`. Tugas dari NBI kedaluwarsa setelah 1 jam.

#### Perbedaan dengan GenieACS

- `setParameterValues` maksimal 20 parameter, **hanya** yang bisa diubah dari halaman konfigurasi modem (WiFi, WAN/PPPoE, admin web, LAN). Bila ditolak "tidak boleh diubah" padahal termasuk daftar itu, kirim `refreshObject` dulu agar parameternya terbaca.
- Factory reset (`403`) dan download firmware (`501`) tidak bisa lewat NBI.
- Hapus perangkat serta tulis preset, provision, file, dan virtual parameter ditolak (`501`). Atur di web ACS.

</details>

<details>
<summary><b>Kode galat API/NBI</b>: arti 401, 403, 404, dan lainnya</summary>
<br>

| Kode | Arti | Yang dicek |
|---|---|---|
| `400` | isi permintaan salah | pesan di badan balasan |
| `401` | token atau kata sandi salah | header `Authorization` |
| `403` | peran tidak cukup, atau factory reset lewat NBI | pakai akun atau token yang sesuai |
| `404` | perangkat tidak ada, atau NBI nonaktif | `device_key`, **Pengaturan → NBI** |
| `409` | tugas sudah tidak bisa dibatalkan | status tugas |
| `501` | fitur NBI tidak didukung | tabel perbedaan di atas |
| `503` | database tidak siap | `GET /readyz`, `journalctl -u native-acs -n 50` |

Koneksi lewat `http://` tidak terenkripsi. Dari luar jaringan sendiri, gunakan HTTPS (Cloudflare Tunnel atau reverse proxy).

</details>

## Bot Telegram dan asisten AI

Diatur dari web (**Bot & AI**, khusus admin). Bot menjawab cek modem, redaman, offline, dan fault; asisten AI hanya membaca data. Langkahnya ada di **Pusat panduan**.

## Pemasangan dan perawatan

<details>
<summary><b>Installer</b>: opsi, yang dilakukan, lokasi berkas</summary>
<br>

**Syarat:** Linux x86_64 atau aarch64 (ARM64) dengan systemd, `curl`, dan akses ke GitHub.

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash
```

Bila bukan root, ganti `| bash` dengan `| sudo bash`.

**Opsi** (ditulis setelah `bash -s --`):

```bash
curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash -s -- --cwmp-port 7547 --admin-bind 0.0.0.0:7549
```

| Opsi | Bawaan | Fungsi |
|---|---|---|
| `--version X.Y.Z` | rilis terbaru | Pasang versi tertentu |
| `--cwmp-port PORT` | `7547` | Port yang dipakai modem |
| `--admin-bind IP:PORT` | `0.0.0.0:7549` | Alamat web admin dan API |
| `--repo owner/repo` | `s4lfanet/native-acs-rust` | Ambil rilis dari repo lain |

**Yang dilakukan installer:**

1. Mengunduh biner rilis, memeriksa SHA-256, dan menguji bahwa biner bisa jalan.
2. Membuat user layanan `native-acs`.
3. Membuat konfigurasi `/etc/native-acs/native-acs.env` berisi token mesin, kata sandi CWMP, dan kunci enkripsi acak.
4. Memasang layanan systemd `native-acs`, menjalankannya, dan menunggu sampai siap.
5. Menampilkan URL dan kredensial. **Catat saat itu juga.**

| Isi | Lokasi |
|---|---|
| Biner dan skrip | `/opt/native-acs/bin/` |
| Konfigurasi | `/etc/native-acs/native-acs.env` |
| Database, cadangan, firmware | `/var/lib/native-acs/` |

Database SQLite memakai mode WAL, jadi data terbaru bisa berada di `acs.db-wal`. Untuk memindahkan database, hentikan layanan dulu lalu salin seluruh isi `/var/lib/native-acs/`, bukan `acs.db` saja.

**Dijalankan ulang:** aman. Konfigurasi dan data tidak ditimpa; biner, skrip, dan unit layanan diperbarui. `--cwmp-port` dan `--admin-bind` hanya berlaku saat konfigurasi pertama dibuat; setelah itu ubah di berkas konfigurasi lalu `systemctl restart native-acs`.

</details>

<details>
<summary><b>Login web admin</b>: password awal, lupa password</summary>
<br>

Buka `http://IP-SERVER:7549/`.

| | |
|---|---|
| Username | `admin` |
| Password | `admin12345` |

**Segera ganti** di menu **Akun saya**; peringatan tampil sampai diganti. Password baru minimal 10 karakter.

- Akun bawaan hanya dibuat bila belum ada akun sama sekali. Menjalankan installer lagi atau update tidak mengubah akun dan password yang sudah ada.
- Lima kali salah password berturut-turut mengunci login 15 menit.
- Akun tambahan (admin, operator, viewer) dibuat dari web, lihat bagian **Akun & peran** di bawah.

**Lupa password**, jalankan di server. Akun `admin` aktif lagi dengan password bawaan:

```bash
runuser -u native-acs -- sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --reset-admin'
```

Login web berbeda dengan dua kredensial lain yang dibuat installer:

| Kredensial | Dipakai untuk |
|---|---|
| `admin` + password | masuk web admin |
| `acs` + password CWMP | diisi di modem/OLT |
| Token mesin | integrasi API, mis. Salfanet NMS |

Password CWMP dan token mesin ditampilkan saat instalasi pertama dan tersimpan di `/etc/native-acs/native-acs.env` (`ACS_CWMP_PASSWORD`, `ACS_INTERNAL_TOKEN`).

</details>

<details>
<summary><b>Setelah terpasang</b>: URL ACS, cek layanan, keamanan</summary>
<br>

- **Web admin:** lihat bagian **Login web admin**.
- **URL ACS untuk modem/OLT:** `http://IP-SERVER:7547/` dengan user `acs` dan kata sandi dari installer.
- **Cek layanan:** `systemctl status native-acs` dan `journalctl -u native-acs -n 50`.
- **Keamanan:** batasi port admin (7549) hanya untuk IP tepercaya atau taruh di belakang reverse proxy TLS. CWMP (7547) memakai HTTP + Basic auth tanpa TLS kecuali ada proxy TLS di depannya.

Variabel tambahan mode mandiri: `ACS_AUTO_SCHEMA=1` (buat file DB dan tabel bila belum ada; versi skema dicatat di `acs_schema_meta`) dan `ACS_UPDATE_SCRIPT` (jalur skrip pembaruan; tanpa ini tombol pembaruan di web nonaktif).

Rilis: *Actions → Release → Run workflow*, isi versi sama dengan `Cargo.toml`.

</details>

<details>
<summary><b>Update dan rollback</b>: dari web atau terminal</summary>
<br>

#### Dari web (disarankan)

Menu **Pembaruan** → **Perbarui sekarang**. Layanan restart sendiri setelah selesai.

#### Dari terminal

```bash
# cek apakah ada versi baru
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --check

# pasang versi terbaru, lalu jalankan ulang layanan
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --apply
systemctl restart native-acs
```

**Yang dilakukan updater:** mengunduh rilis terbaru, memeriksa SHA-256, menguji biner baru, mencadangkan database SQLite ke `/var/lib/native-acs/backups` (3 terbaru), lalu mengganti biner secara atomik. Bila salah satu langkah gagal, versi lama tetap dipakai. Untuk PostgreSQL, cadangkan sendiri dengan `pg_dump`.

Updater hanya mengganti **biner**. Untuk memperbarui skrip update, uninstaller, atau unit layanan, jalankan ulang installer.

#### Kembali ke versi sebelumnya

```bash
runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --rollback
systemctl restart native-acs
```

Rollback mengembalikan biner saja, database tidak diubah.

</details>

<details>
<summary><b>Uninstaller</b>: copot dengan atau tanpa data</summary>
<br>

Ada dua pilihan. Skrip meminta konfirmasi sebelum berjalan.

#### Copot, data disimpan

```bash
/opt/native-acs/bin/native-acs-uninstall
```

Menghentikan layanan serta menghapus biner dan unit systemd. Konfigurasi (`/etc/native-acs`), data (`/var/lib/native-acs`), dan user `native-acs` tetap ada, sehingga pasang ulang akan memakainya lagi.

#### Hapus semuanya

```bash
/opt/native-acs/bin/native-acs-uninstall --purge
```

Selain langkah di atas, menghapus konfigurasi, database, **cadangan**, firmware, dan user layanan. **Tidak bisa dibatalkan.** Salin dulu `/var/lib/native-acs` dan `/etc/native-acs` bila masih diperlukan.

| Opsi | Fungsi |
|---|---|
| `--purge` | Hapus juga konfigurasi, data, dan user layanan |
| `--yes` atau `-y` | Tanpa pertanyaan konfirmasi |

</details>

<details>
<summary><b>Cloudflare Tunnel</b>: akses dari luar tanpa IP publik</summary>
<br>

Menu **Pengaturan > Cloudflare Tunnel** (admin, mode mandiri):

1. Di Cloudflare Zero Trust buat tunnel jenis *Cloudflared*, salin tokennya.
2. Tempel token di halaman itu lalu klik **Hubungkan**.
3. Di tunnel tersebut tambahkan *public hostname* dengan service `http://localhost:7549` (port admin ACS).

ACS mengunduh `cloudflared` resmi (dicek SHA-256) ke folder biner ACS, menjalankannya, dan menyalakannya lagi setelah restart. Token disimpan terenkripsi. Yang dibuka hanya web/API, bukan CWMP. Untuk memakai biner `cloudflared` sendiri, isi `ACS_CLOUDFLARED=/jalur/cloudflared`. Disarankan menambah Cloudflare Access di depan hostname tersebut.

</details>

## Fitur

<details>
<summary><b>Akun dan peran</b>: admin, operator, viewer</summary>
<br>

Masuk pertama kali dengan nama pengguna `admin` dan kata sandi `admin12345`, lalu ganti di menu **Akun saya** (peringatan tampil sampai diganti). Akun bawaan hanya dibuat bila belum ada akun sama sekali. Karena sandinya umum, batasi port admin sejak awal.

Lupa sandi: jalankan di server (ganti `PREFIX` bila pemasangan Anda lain), lalu masuk lagi dengan sandi bawaan:

```
sudo -u native-acs sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --reset-admin'
```

`ACS_INTERNAL_TOKEN` tetap ada hanya untuk integrasi mesin (API/NMS), bukan untuk login web.

| Peran | Boleh |
| --- | --- |
| admin | semua: akun, pembaruan, data sinkronisasi |
| operator | melihat + aksi operasional (tugas, reboot, bersihkan antrean, connection request) |
| viewer | hanya melihat |

Kata sandi minimal 10 karakter (Argon2id). Sesi berakhir setelah 7 hari tidak dipakai. Lima kali salah berturut-turut mengunci login 15 menit untuk kombinasi IP + nama pengguna (lewat Cloudflare Tunnel dipakai IP asli pengunjung; di belakang reverse proxy lain, IP yang terlihat adalah IP proxy). Mengubah peran, status, atau kata sandi mengakhiri semua sesi akun tersebut. Akun hanya ada di mode mandiri (`ACS_AUTO_SCHEMA=1`); pada mode terpadu dengan NMS hanya token admin yang dipakai. Pasang TLS (reverse proxy) sebelum membuka port admin ke jaringan yang tidak tepercaya.

</details>

<details>
<summary><b>Otomasi</b>: provision dan preset</summary>
<br>

| Yang diatur | Tempat mengisi |
|---|---|
| URL ACS (TR069) | **Pengaturan → Umum**, kolom **URL ACS untuk modem** |
| Pasang URL ACS ke modem | **Otomasi → Provisioning**, aturan **ACS & Connection Request** |
| Akun admin dan super admin web modem | aturan **User & super admin modem**, bagian **Nilai variabel** |
| Buka web modem dari WAN | aturan **Akses web remote (WAN)** |

Untuk setiap aturan: **Atur** → Status **Aktif**, mode **Uji coba** → **Pratinjau** → bila sudah benar, mode **Terapkan ke modem**.

- **Provision** menentukan nilai yang harus dimiliki modem. Variabel: `{root}`, `{acs_url}` (halaman Pengaturan), `{acs_user}`/`{acs_pass}`, `{cr_user}`/`{cr_pass}` (konfigurasi server), `{wan_name}`, dan variabel buatan sendiri.
- **Preset** menjalankan aksi saat modem mengirim event. Riwayat event lama tidak diputar ulang.
- Aturan dan preset baru **nonaktif** dan mode `dry_run`. Tidak ada yang ditulis ke modem sebelum diaktifkan dengan mode `apply`.
- Putaran berjalan tiap 60 detik. Ambil parameter otomatis bawaan tiap 6 jam (0 = mati).

</details>

<details>
<summary><b>Firmware dan aksi massal</b>: unggah dan jalankan</summary>
<br>

1. Isi **Pengaturan → URL ACS untuk modem** (alamat server dan port CWMP, mis. `http://10.0.0.1:7547`).
2. Unggah berkas di **Firmware**; isi model persis seperti product class modem.
3. Jalankan dari **Aksi massal** atau kartu **Pemeliharaan** di halaman modem.

Berkas disimpan di subfolder `firmware` pada folder database (ubah dengan `ACS_DATA_DIR`). "Selesai" berarti modem sudah melaporkan TransferComplete tanpa galat.

</details>

<details>
<summary><b>Pindah dari GenieACS</b>: impor perangkat</summary>
<br>

1. Di server GenieACS: `curl http://127.0.0.1:7557/devices -o devices.json`
2. Di Native ACS: **Pengaturan → Impor dari GenieACS**.
3. Ubah URL ACS di modem ke server ini. Preset dan provision GenieACS dibuat ulang lewat **Provision** dan **Preset**.

</details>

## Teknis dan pengembangan

<details>
<summary><b>Konfigurasi</b>: seluruh variabel lingkungan</summary>
<br>

| Variabel | Bawaan | Keterangan |
|---|---|---|
| `ACS_INTERNAL_TOKEN` | — (wajib, ≥24 karakter) | Token Bearer untuk `/api/v1/*` dan `/metrics` |
| `ACS_DATABASE_URL` / `DATABASE_URL` | — (wajib) | `sqlite:////abs/path.db` atau `postgresql://…` |
| `ACS_INTERNAL_BIND` | `127.0.0.1:7549` | Hanya loopback, kecuali `ACS_INTERNAL_ALLOW_NON_LOOPBACK=1` |
| `ACS_DB_MAX_CONNECTIONS` | 5 | 1–64 |
| `ACS_REQUEST_TIMEOUT_SECS` | 30 | 1–600 |
| `ACS_MAX_CONCURRENT` | 256 | Batas permintaan bersamaan |
| `ACS_MAX_BODY_BYTES` | 1048576 | Batas ukuran body |
| `ACS_SHUTDOWN_GRACE_SECS` | 20 | Waktu tunggu penutupan pool saat berhenti |
| `ACS_LOG_FORMAT` | teks | `json` untuk log terstruktur |
| `ACS_LOG` | `info` | Filter `tracing` (mis. `debug`) |
| `CREDENTIAL_ENCRYPTION_KEY` / `SECRET_KEY` | — | Kunci yang sama dengan NMS; untuk mengenkripsi password/PSK di payload tugas. Tanpa ini, tugas berisi rahasia ditolak. |
| `ACS_CWMP_BIND` | — (nonaktif) | Alamat endpoint CWMP untuk modem, mis. `0.0.0.0:7547` |
| `ACS_CWMP_USERNAME` / `ACS_CWMP_PASSWORD` | — | Basic auth CPE → ACS (isi keduanya atau tidak sama sekali) |
| `ACS_CWMP_SESSION_TIMEOUT_SECS` | 30 | Sesi idle ditutup (5–600) |
| `ACS_CWMP_MAX_SESSIONS` | 10000 | Inform baru ditolak 503 bila penuh |
| `ACS_CWMP_MAX_RPCS_PER_SESSION` | 256 | Batas permintaan ACS per sesi |
| `ACS_ENROLMENT` | `open` | `known_only` = hanya perangkat yang sudah ada/disetujui; yang baru ditolak 403 dan masuk daftar tunggu |
| `ACS_CWMP_INFORMS_PER_MIN` | 20 | Inform (awal sesi) per menit per modem; lebih → 429. `0` = mati |
| `ACS_CWMP_AUTH_FAIL_MAX` | 10 | Kredensial salah sebanyak ini dalam 10 menit → IP diblokir. `0` = mati |
| `ACS_CWMP_AUTH_BLOCK_SECS` | 600 | Lama blokir (10–86400) |
| `ACS_CR_USERNAME` / `ACS_CR_PASSWORD` | — | Satu akun Connection Request untuk semua modem (isi keduanya). Kosong: pakai akun milik modem; bila ditolak, ACS memasang akunnya sendiri |
| `ACS_CR_ENABLED` | `1` | `0` mematikan Connection Request; tugas menunggu Inform |
| `ACS_CR_ALLOW_CIDRS` | — | Bila diisi, tujuan CR WAJIB di salah satu CIDR (mis. jaringan manajemen) |
| `ACS_CR_DENY_CIDRS` | — | CIDR yang selalu ditolak |
| `ACS_CR_REQUIRE_PEER_MATCH` | `1` | IP di URL CR harus sama dengan IP asal Inform terakhir; `0` untuk mematikan. Untuk modem di balik NAT tidak perlu diubah: centang **Modem sampai ke ACS lewat NAT** di Pengaturan |
| `ACS_CR_TIMEOUT_SECS` | 5 | 1–30 |
| `ACS_CR_MIN_INTERVAL_SECS` | 3 | Jeda minimum CR ke perangkat yang sama |

Konfigurasi tidak valid → keluar kode 2 dengan pesan yang jelas.

</details>

<details>
<summary><b>Endpoint layanan</b>: health, metrics, enrolment, CWMP</summary>
<br>

| Path | Auth | Isi |
|---|---|---|
| `GET /healthz` | — | `ok` bila proses hidup |
| `GET /readyz` | — | 200 bila `SELECT 1` ke DB berhasil, 503 bila tidak (detail error hanya di log) |
| `GET /metrics` | Bearer | Format teks Prometheus |
| `GET /api/v1/status` | Bearer | Versi, uptime, status DB, status endpoint CWMP |
| `POST /api/v1/tasks` | Bearer | Buat tugas: `{"device_key", "request": {"rpc": "GetParameterValues", "names": [...]}, "priority", "expires_in_secs", "max_attempts", "idempotency_key", "created_by"}` |
| `GET /api/v1/tasks?device_key=&status=&limit=` | Bearer | Daftar tugas (rahasia disamarkan) |
| `GET /api/v1/tasks/{id}` | Bearer | Detail + hasil RPC |
| `POST /api/v1/tasks/{id}/cancel` | Bearer | Hanya untuk status `queued` (409 bila tidak) |
| `POST /api/v1/devices/{id}/connection-request` | Bearer | Minta modem segera membuka sesi; hasil `sent/auth_failed/unreachable/http_error/blocked/throttled/no_url/not_configured` |
| `GET /api/v1/enrolment` | Bearer | Kebijakan + daftar tunggu `known_only` |
| `POST /api/v1/enrolment/approve` | Bearer | `{"device_key"}` dari daftar tunggu, atau `{"oui","product_class","serial_number"}` untuk mendaftarkan lebih dulu |
| `POST /api/v1/enrolment/dismiss` | Bearer | Hapus entri daftar tunggu |
| `POST /` (port CWMP) | Basic opsional | Endpoint TR-069 untuk modem |

Keamanan: lihat `docs/SECURITY_AUDIT.md`.

</details>

<details>
<summary><b>Mode terpadu dengan NMS</b>: jalankan memakai database NMS</summary>
<br>

```bash
cargo build --release
ACS_INTERNAL_TOKEN=$(openssl rand -hex 16) \
DATABASE_URL=sqlite:////opt/salfanet-nms/backend/instance/nms.db \
./target/release/salfanet-acs
```

`DATABASE_URL` memakai format yang sama dengan NMS (SQLAlchemy). SQLite dibuka
`mode=rw` — layanan tidak pernah membuat file DB baru dan tidak menjalankan
migrasi. Tabel `acs_*` dibuat NMS (`db.create_all()` saat start, atau Alembic);
`/readyz` melapor `reason: schema` bila belum ada. Setelah mengubah model ACS di
`backend/models.py`, perbarui DDL uji: `cd backend && python acs_schema.py`.

</details>

<details>
<summary><b>Web admin (front end)</b>: React + Vite</summary>
<br>

Front end terpisah dari back end: sumbernya di `frontend/` (React + TypeScript + Vite), aturan tampilan di [DESIGN.md](DESIGN.md).

```sh
cd frontend && npm ci
ACS_API=http://127.0.0.1:7549 npm run dev   # pengembangan, /api diteruskan ke back end
npm run build                                # wajib sebelum commit: frontend/dist ditanam ke binary
```
Server produksi tidak memerlukan Node: `frontend/dist` sudah ikut di dalam binary.

</details>

<details>
<summary><b>Pemeriksaan sebelum rilis</b>: sama dengan CI</summary>
<br>

```bash
cargo fmt --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked          # tes PostgreSQL aktif bila ACS_TEST_POSTGRES_URL diset
cargo build --release --locked
cargo audit
```

Rilis: *Actions → Release → Run workflow*, isi versi sama dengan `Cargo.toml`.

</details>
