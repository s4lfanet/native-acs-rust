# Changelog

## 0.29.25

- **Klien WiFi**: nama, MAC, kecepatan, dan mode kini terbaca dari lebih banyak ejaan firmware (mis. `X_ZTE-COM_Name`, `X_ZTE-COM_RXRate`, `ClientStandard`).
- **Akun web modem**: dikenali juga di objek `X_…UserInterface` (TDTC dan sebagian ZTE); `superAdmin`/`userAdmin` membaca TDTC. Daftar parameter virtual yang sudah pernah disimpan tidak diubah.
- **VLAN TDTC** (`X_TDTC_VLAN`) tampil di daftar WAN.
- **Buka/tutup web modem dari WAN** (ZTE dan FiberHome) per modem, di kartu Workflow. Hanya manual. Menutup tidak menyentuh aturan yang juga mengatur LAN atau layanan lain.
- **Redaman Nokia TR-181**: `X_ALU-COM_RxPower` dibaca bila node standar kosong (satuan ditebak).
- Semua ejaan lama tetap didahulukan. Belum dibuktikan pada modem TDTC asli.

## 0.29.24

- **Pusat panduan dilengkapi**: topik **Pekerjaan harian**, **Pasang di server**, dan **Cadangan dan perawatan** (cadangkan, pulihkan, pindah server, copot).

## 0.29.23

- **Pusat panduan disesuaikan dengan isi tiap halaman.** Ditambah cara memakai **Modem sampai ke ACS lewat NAT**, **IP yang boleh mengakses NBI**, arti IP "lewat …" di halaman modem, dan isi halaman Pengaturan.
- Label dan pilihan yang tertinggal dilengkapi (urutan daftar, event preset, status aturan, tombol operasi massal, firmware tersimpan, tugas otomatis, tombol tunnel).

## 0.29.22

- **Bisa dipasang di STB Armbian ARM 32-bit (armv7)**, selain x86_64 dan ARM64.
- **Pemasang lebih tahan di sistem minimal**: curl dan sertifikat dipasang otomatis, jam sistem yang salah diberi tahu.
- Pemasangan diuji otomatis di Debian 11, 12, 13 dan Ubuntu 20.04, 22.04, 24.04.

## 0.29.21

- **Batasi IP yang boleh mengakses NBI** (Pengaturan > NBI), seperti "Akses NBI" di GenieACS Multitab. Bawaan mati, jadi aplikasi yang sudah tersambung tidak terputus. Alamat yang baru mengakses tampil dengan tombol Izinkan. Web admin tidak ikut dibatasi.

## 0.29.20

- **Database lebih lancar** (mode mandiri, SQLite): mode WAL dinyalakan otomatis, sehingga halaman web dan penyimpanan laporan modem tidak saling menunggu.
- **IP asli modem**: yang tampil adalah IP TR-069 modem, bukan IP router bila lewat NAT.
- **Modem di balik NAT bisa dipanggil**: pilihan baru di Pengaturan (bawaan mati). Server ACS harus punya rute ke IP TR-069 modem.

## 0.29.19

- **Perbaikan modem online terbaca Terlambat/Offline**: batas Inform sekarang dihitung per modem, bukan per IP. Sebelumnya ratusan modem di balik NAT berbagi jatah 20 Inform per menit dan sisanya ditolak.
- Penolakan karena batas ini sekarang tercatat di log.
- Keterangan status di Dashboard dan panduan disesuaikan dengan interval lapor modem.

## 0.29.18

- **NBI**: kata sandi (token) bisa ditampilkan lagi setelah memasukkan kata sandi login admin. Token yang dibuat sebelum versi ini perlu diganti sekali.

## 0.29.17

- **Bot Telegram**: penerima peringatan terpisah, ambang redaman, jumlah baris tiap daftar, teks tambahan `/help`, dan indikator status.
- **Asisten AI**: pilihan Gemini dan Ollama, tombol Tes koneksi, instruksi tambahan, batas panjang jawaban, dan tautan membuat API key. API key dihapus bila penyedia atau alamat diganti.

## 0.29.16

- **Bot Telegram**: cek dan cari modem, ringkasan, daftar offline, redaman buruk, fault, peringatan otomatis; ambil data dan restart modem dengan konfirmasi (mati secara bawaan).
- **Asisten AI**: tanya kondisi modem lewat web atau `/tanya` di Telegram (Anthropic, OpenAI, OpenRouter, atau layanan berformat OpenAI); hanya membaca data.
- **Menu samping** disusun ulang: Perangkat (termasuk Operasi massal), Konfigurasi, Bot & AI, dan Sistem.

## 0.29.15

- **Menu samping**: logo tampil lebih besar dan nama perusahaan dekat di bawahnya; pinggiran kosong pada logo yang sudah tersimpan dipangkas otomatis.

## 0.29.14

- **Daftar perangkat**: jumlah modem per halaman bisa dipilih 50, 100, 200, 500, atau 1000; pilihan diingat di peramban.

## 0.29.13

- Bagian bawah menu samping diringkas: Akun saya, tema, dan Keluar jadi satu baris; Telegram dan Saweria sejajar.

## 0.29.12

- Logo perusahaan naik ke paling atas menu dan rapat dengan nama; ruang kosong di sekeliling berkas logo dipotong otomatis saat diunggah.

## 0.29.11

- Logo perusahaan di menu samping jauh lebih besar, dengan nama di bawahnya; unggahan baru disimpan lebih tajam.

## 0.29.10

- **Identitas perusahaan**: admin bisa mengisi nama dan mengunggah logo di Pengaturan; keduanya tampil di menu samping.

## 0.29.9

- **Operasi massal**: modem dipilih langsung dari daftar semua perangkat, dengan saringan Merek, Model, Jenis PON (GPON/EPON/XPON), Tag, dan pencarian. Tiap pilihan menampilkan jumlah modemnya; ada tombol Pilih semua.
- Batas operasi massal naik dari 500 menjadi 2000 modem.

## 0.29.8

- Perbaikan: setelah menghapus modem, preset tidak lagi melewatkan event berikutnya (SQLite memakai ulang `id` event yang terhapus).

## 0.29.7

- **Hapus modem dari ACS** (admin): satu modem, beberapa yang dicentang, atau semua hasil saringan. Yang dihapus hanya data di server; modem yang URL ACS-nya masih mengarah ke sini terdaftar lagi saat melapor. `id` modem diingat supaya tautan ONU di Salfanet NMS tidak tertukar.
- API: `DELETE /api/v1/devices/{device_key}` dan `POST /api/v1/devices/delete`.

## 0.29.6

- **Pusat panduan** di menu samping: 19 topik berisi cara memakai setiap halaman, arti status dan kode, pemecahan masalah, serta istilah, lengkap dengan pencarian.
- Tombol tanda tanya di kanan atas setiap halaman membuka panduan halaman itu di panel samping.

## 0.29.5

- Provisioning **Akses web remote** dan **User & super admin modem** kini membaca sendiri parameter yang dibutuhkannya (`X_HW_Security`, `Firewall`, `X_FH_*`, akun web). Sebelumnya aturan bisa tertahan sampai "Segarkan parameter" ditekan di tiap modem.
- Akses web remote Huawei: WAN kedua ikut dibuka (`WanAccess.2`) bila modem punya dua WAN ber-IP, sama seperti genieacs-multitab. Aturan bawaan yang belum diubah dilengkapi otomatis; status dan modenya tetap.
- Tautan **Buka web modem** di halaman modem dan menu daftar perangkat; Nokia (ALCL) memakai https.

## 0.29.4

- Tautan grup Telegram Salfanet dan dukungan Saweria di bagian bawah menu samping dan di README, sama seperti Salfanet NMS.

## 0.29.4

- Dokumentasi: README diringkas dengan bagian yang bisa dibuka-tutup, ditambah panduan lengkap REST API dan NBI. Isi `docs/NBI_API.md` yang sudah usang diganti.

## 0.29.3

- Lewat Cloudflare Tunnel, console browser tidak lagi menampilkan "Executing inline script violates..." dari skrip sisipan Cloudflare.

## 0.29.2

- Menu Pembaruan dan installer tidak lagi memakai API GitHub, sehingga tidak gagal "403" karena batas permintaan per IP.

## 0.29.1

- Cloudflare Tunnel: unduhan `cloudflared` tidak lagi gagal saat API GitHub menolak (403); SHA-256 tetap diperiksa. Petunjuk di halaman disesuaikan dengan menu Cloudflare sekarang.

## 0.29.0

- Menu samping dikelompokkan dengan submenu yang bisa dibuka-tutup: Dashboard, Perangkat, Otomasi, Sistem, Pengaturan.
- Halaman baru **Pengaturan > Cloudflare Tunnel** (admin): tempel token tunnel, ACS mengunduh dan menjalankan `cloudflared` sendiri, tanpa langkah di server. Ditolak selama masih ada akun dengan sandi bawaan.
- Lewat tunnel, kunci login salah-sandi dihitung per IP asli pengunjung, bukan IP lokal tunnel.

## 0.28.0

- Redaman dan suhu dicari di lebih banyak node vendor untuk semua merek (ZTE, Huawei, FiberHome, Nokia, CDTC, CIOT/CMCC/VSOL/CDATA, dan merek lain).
- Daftar perangkat WiFi menampilkan nama, mode, laju, dan SNR bila modem melaporkannya.

## 0.27.0

- Profil khusus ONT ZICG (GPON): redaman dan suhu dibaca dari node ZTE, CT-COM, CMCC, atau generik; "Ambil parameter" mengambil seluruh pohon parameter.

## 0.26.0

- Tampilan web diperbarui: sidebar putih, tiap bagian menu punya warna sendiri, ikon di kepala halaman, kartu status berwarna, dan mode gelap grafit.

## 0.25.0

- **Preset baru "Interval lapor (status realtime)"**: mengatur modem melapor tiap 5 menit (bisa diubah) tanpa menyentuh URL ACS atau akun. Bawaannya mati: buka Provisioning, tekan "Pulihkan bawaan", lalu aktifkan dan pilih Terapkan
- Status lebih cepat berubah. Interval 5 menit: Terlambat setelah 11 menit, Offline setelah 33 menit. Interval 1 menit: 3 menit dan 10 menit
- Modem terlambat dipanggil ulang tiap 10 menit (sebelumnya 30 menit)
- Riwayat Inform berkala disimpan 1 hari (sebelumnya 7) agar database tidak membengkak saat interval dipendekkan

## 0.24.0

- **Status mengikuti jadwal lapor tiap modem.** Aktif: lapor dalam dua kali interval + 5 menit (minimal 15 menit). Offline: diam empat kali batas itu (minimal 1 jam). Contoh interval 5 menit: Terlambat setelah 15 menit, Offline setelah 1 jam. Sebelumnya selalu 2 jam dan 24 jam. Modem tanpa data interval tetap memakai batas lama
- **Modem terlambat dipanggil otomatis** (20 per menit, paling sering tiap 30 menit per modem). Yang ternyata hidup kembali Aktif; yang tidak, tampil alasannya, misalnya "tidak menjawab panggilan"
- PPPoE dan IP modem yang tidak Aktif ditandai "data terakhir"

## 0.23.1

- Daftar perangkat di HP tidak lagi berantakan saat nama WiFi panjang: nomor seri dan produsen tidak terpotong per huruf, dan redaman tidak tertimpa nama WiFi.

## 0.23.0
- **Saringan daftar perangkat**: redaman, merek, model, firmware, tag, dan kondisi (tugas antre, tugas gagal, reboot, modem baru, suhu 60 °C atau lebih, PPPoE tidak terbaca). Bisa digabung dengan status dan pencarian
- **Atur tag dari daftar**: untuk satu modem, beberapa modem yang dicentang, atau semua hasil saringan sekaligus
- Angka redaman dan produsen di dashboard bisa diklik untuk membuka daftar modemnya

## 0.22.4
- **Database lebih kecil pada jaringan dengan ratusan modem**: laporan berkala modem disimpan 7 hari (sebelumnya 30), dan pembacaan otomatis yang berhasil 14 hari (sebelumnya 90)
- Kejadian lain seperti boot tetap 30 hari. Tugas buatan pengguna dan tugas yang gagal tetap 90 hari
- Cadangan sebelum pembaruan disimpan 3 terakhir (sebelumnya 5)

## 0.22.3
- **Informasi sistem** menampilkan batas RAM dan swap container Proxmox (LXC) yang sebenarnya. Pada pemasangan lama, jalankan ulang perintah pasang satu kali; konfigurasi dan data tidak berubah. Tanpa itu tampilannya tetap seperti v0.22.2

## 0.22.2
- **Perbaikan login web yang sering keluar sendiri**: sesi tetap ada setelah tab atau browser ditutup, dan tidak hilang saat server dimulai ulang, diperbarui, atau jaringan putus
- Sesi berakhir setelah 7 hari tidak dipakai (sebelumnya selalu 12 jam sejak masuk). Tombol Keluar tetap mengakhirinya saat itu juga, di semua tab
- **Informasi sistem**: bila batas RAM container tidak terbaca dari dalam, pemakaiannya dibandingkan dengan RAM server fisik dan ditandai jelas

## 0.22.1
- **Perbaikan Informasi sistem di container (Proxmox LXC, Docker)**: CPU, RAM, swap, dan lama menyala kini milik container itu sendiri. Sebelumnya bisa menampilkan angka seluruh server fisik
- Bila batas RAM atau swap container tidak terbaca dari dalam, yang tampil hanya pemakaiannya

## 0.22.0
- **Operasi massal, mode uplink Huawei**: GPON, EPON, atau Auto (`X_HW_UpPortMode`). Berlaku setelah reboot; reboot dijalankan terpisah dari riwayat. Bila mode tidak cocok dengan link yang sedang dipakai, harus mengetik UBAH
- **Operasi massal, ganti URL ACS**, opsional beserta akun ACS. Harus mengetik PINDAH
- **Operasi massal, ganti akun web modem**: super admin atau pengguna biasa. Hanya ke parameter yang dilaporkan modem; kata sandi disimpan terenkripsi selama antre
- **Pratinjau** menampilkan peringatan, termasuk modem yang akan dilewati dan aturan provision yang bisa mengembalikan nilainya
- **Dashboard**: sebaran redaman, jumlah per produsen, daftar redaman terlemah, jumlah modem yang punya tugas antre, dan lama layanan berjalan
- Saringan Produsen di operasi massal kini cocok sebagian, misalnya "huawei" untuk "Huawei Technologies Co., Ltd"

## 0.21.0
- **Tambah WAN lebih lengkap**: PPPoE, DHCP, IP statis, bridge PPPoE, atau bridge IP; VLAN tag atau tanpa tag; prioritas 802.1p; layanan; NAT; mode IP; MTU; dan ikatan ke port LAN atau WiFi. Pelengkap yang ditolak modem dilewati dan disebut di hasil, WAN-nya tetap jadi
- **Daftar WAN** menampilkan tipe, VLAN dan tag, prioritas, layanan, NAT, mode IP, dan port yang terikat, termasuk nama parameter khas Huawei, ZTE, FiberHome, CT-COM, dan CMCC
- **WiFi dan WAN diringkas**: satu baris per SSID atau WAN, pengaturannya muncul saat diklik
- **Perangkat terhubung** tampil di Ringkasan modem: nama, WiFi atau kabel, IP, MAC, dan sinyal, dengan tombol baca ulang. Perangkat yang sudah pergi tidak lagi ikut terdaftar
- VLAN dan status aktif WAN yang membawa TR-069 tidak bisa diubah dari halaman Konfigurasi, agar modem tidak terputus dari ACS

## 0.20.0
- **Perubahan langsung diterapkan.** Modem dipanggil otomatis (Connection Request) begitu ada tugas dari web: WiFi, parameter, WAN, reboot, workflow, dan operasi massal. Sebelumnya sebagian besar menunggu Inform berikutnya
- **Tambah WAN dan workflow selesai dalam satu sesi**, tidak lagi satu langkah per menit
- Bila modem menolak akun Connection Request yang dikenal, ACS memasang akunnya sendiri pada Inform berikutnya. Tidak dilakukan bila `ACS_CR_USERNAME` diisi atau aturan provision sudah mengaturnya
- Halaman modem menampilkan apakah modem sudah dipanggil, sedang menjalankan perintah, atau alasan belum bisa dipanggil
- Perintah teknisi didahulukan dari pembacaan parameter berkala; jeda antar panggilan ke modem yang sama 3 detik (sebelumnya 10)

## 0.19.0
- **Tampilan baru Nordic Blue** terang dan gelap, dengan sidebar di kiri yang bisa diciutkan dan menjadi laci di HP
- **Bilah atas**: lokasi halaman, waktu data terakhir, dan satu tombol muat ulang untuk semua halaman
- **Dashboard**: empat statistik, distribusi status, Inform terbaru, dan tabel perangkat yang perlu diperiksa
- **Parameter**: tiga panel di desktop; di HP rincian dibuka satu per satu
- Tab detail perangkat menjadi pilihan tarik-turun di HP; daftar perangkat lebih ringkas
- Halaman khusus admin memberi penjelasan bila dibuka peran lain

## 0.18.0
- **Tambah dan hapus WAN** di tab Konfigurasi (khusus admin, TR-098): PPPoE, DHCP, atau bridge dengan VLAN. WAN pembawa TR-069, WAN yang dipakai modem menuju ACS, dan satu-satunya WAN tidak bisa dihapus
- **Informasi sistem** (menu Sistem): CPU, RAM, disk, swap, proses ACS, ukuran database, pekerjaan terjadwal beserta hasil terakhirnya, dan tugas otomatis terbaru

## 0.17.0
- **Perbaikan:** pengambilan parameter otomatis tidak lagi tertunda terus oleh pembacaan kredensial Connection Request (modem baru tampak kosong)
- **Pengaturan WiFi lengkap:** jenis keamanan dan enkripsi, kanal otomatis, daya pancar, judul per band, dan daftar perangkat WiFi beserta sinyal. Peringatan sebelum membuat WiFi terbuka
- **Daftar perangkat:** PPPoE/IP, redaman, suhu, WiFi, lama menyala, tag, tugas antre; cari lewat PPPoE/SSID; urutkan redaman terburuk
- **Detail perangkat:** OUI, hardware, MAC WAN, VLAN, interval Inform, URL Connection Request

## 0.16.1
- **Akun modem (CWMP) bisa diatur dari web** di Pengaturan (admin). Langsung berlaku tanpa restart, blokir IP dilepas, kata sandi disimpan terenkripsi dan mengalahkan `ACS_CWMP_USERNAME/PASSWORD`

## 0.16.0
- **Modem yang ditolak masuk tampil di Beranda**: alamat IP, nama pengguna yang dicoba, jumlah percobaan, dan waktunya. Kata sandi tidak disimpan; daftar kosong lagi setelah layanan dijalankan ulang

## 0.15.0
- **Tampilan baru Ocean Teal** terang dan gelap, dengan pilihan ikuti sistem; navigasi pindah ke atas
- **Ringkasan** menampilkan kesehatan jaringan dan perangkat yang perlu diperiksa
- **Detail perangkat** dibagi per tab, dengan penjelajah parameter berbentuk pohon dan tombol salin
- Daftar perangkat: menu aksi per baris, saringan dan posisi gulir tetap saat kembali dari detail
- Muat ulang yang gagal tidak lagi mengosongkan layar

## 0.14.0
- **Login web cukup nama pengguna dan kata sandi.** Pilihan "Masuk dengan token admin" dihapus; token hanya untuk integrasi mesin
- **Akun awal** `admin` / `admin12345` dibuat otomatis bila belum ada akun (termasuk setelah pembaruan pada server yang selama ini memakai token). Segera ganti sandinya
- Peringatan di web selama masih memakai sandi bawaan; `--reset-admin` untuk lupa sandi

## 0.13.0
- **Parameter virtual genieacs-multitab** di NBI: redaman, getponmode/PonMode, WanIP, WanMac, WanType, PonMac, pppMac, IPTR069, WlanSSID, ssidActive, activedevices, uptime terformat, serial, username admin modem, dan lainnya. Daftar yang pernah Anda ubah hanya ditambah, tidak ditimpa
- Sumber baru: `sum:`, `duration:`, dan `calc:`; alamat `0.0.0.0` dan MAC nol dianggap kosong
- Tidak dipindahkan: parameter berisi kata sandi (PPPoE, WiFi, admin modem). Parameter virtual juga hanya membaca; tulis lewat halaman modem

## 0.12.0
- **Port forwarding** per modem: lihat, tambah (bertahap dengan verifikasi), dan hapus
- **Impor dari GenieACS**: perangkat, parameter terakhir, dan tag dari `GET /devices` (maks 64 MB). Perangkat yang sudah ada tidak ditimpa; preset/provision JavaScript tidak ikut
- Objek yang dihapus di modem (DeleteObject) tidak lagi tertinggal di daftar parameter

## 0.11.0
Skema database naik ke versi 5 secara otomatis.
- **Firmware**: unggah dari web (maks 256 MB), diunduh modem lewat port CWMP dengan URL bertoken. Hanya bisa dikirim ke product class yang sama. Butuh "URL ACS untuk modem" di Pengaturan
- **Aksi massal** (refresh, reboot, firmware): saring per tag/model/produsen/aktif, pratinjau, konfirmasi jumlah, maks 500 modem, status per modem, batalkan antrean
- **Factory reset** per modem dengan konfirmasi ketik "FACTORY RESET"
- **Berubah:** factory reset, download, dan upload lewat API tugas sekarang hanya untuk admin (sebelumnya operator)

## 0.10.0
Skema database naik ke versi 4 secara otomatis.
- **NBI kompatibel GenieACS** di `/nbi` (dipindahkan dari Salfanet NMS): Salfanet Radius bisa diarahkan ke ACS ini. **Mati** sampai admin membuat kata sandi NBI di halaman Pengaturan. Factory reset lewat NBI ditolak; preset/provision GenieACS tidak didukung
- **Parameter virtual**: satu nama untuk banyak path vendor, dengan bawaan yang dibaca Radius (pppUsername, pppIP, RXPower, dll.). Tanpa skrip
- **Workflow** dipindahkan dari Salfanet NMS: WAN PPPoE Nokia, ACL FiberHome, web modem ZTE dari WAN; bisa dijalankan dari halaman modem atau aksi preset
- Preset bawaan `remoteweb` dilengkapi workflow ACL FiberHome dan web ZTE (tetap nonaktif)

## 0.9.0
Dipindahkan dari Salfanet NMS (mode mandiri). Skema database naik ke versi 3 secara otomatis saat server dijalankan.
- **Konfigurasi modem** di halaman perangkat: WiFi, WAN, LAN/DHCP, admin web, manajemen, dan daftar klien LAN. Hanya parameter yang dilaporkan modem yang bisa diubah; nilai rahasia hanya bisa ditulis
- **Provision**: aturan nilai yang harus dimiliki modem, dengan variabel, saringan produsen/model, pratinjau, dan mode uji coba
- **Preset**: aksi saat modem mengirim event (tambah/hapus tag, ambil parameter, periksa aturan)
- 6 aturan dan 6 preset bawaan dipasang sekali, semuanya **nonaktif** dan mode uji coba
- **Tag** modem dan saringan tag pada daftar perangkat
- **Pengaturan**: URL ACS dan jeda ambil parameter otomatis. Ambil parameter otomatis **aktif, tiap 6 jam** (hanya membaca; isi 0 untuk mematikan)
- Hak akses: aturan, preset, dan pengaturan hanya admin; konfigurasi dan tag satu modem boleh operator
- Belum dipindahkan: workflow (PPPoE Nokia, ACL FiberHome, WAN HTTP ZTE) dan aksi preset yang menjalankannya
- Bila Salfanet NMS juga mengelola ACS ini, aktifkan aturan yang sama di salah satu saja

## 0.8.0
- **Kondisi layanan** di halaman modem: redaman RX (berwarna sesuai ambang), TX, suhu optik, PPPoE, IP/status WAN, SSID, jumlah klien, lama menyala
- **Ganti WiFi**: nama dan kata sandi per pita; kata sandi hanya bila modem melaporkan parameternya dan kunci enkripsi server diatur
- **Ping & traceroute dari modem**: hasil dibaca otomatis saat modem mengirim "8 DIAGNOSTICS COMPLETE"
- Perbaikan: tombol "Ubah" pada daftar parameter tidak muncul di server mandiri (status "writable" tidak diketahui kini dianggap bisa dicoba)
- API: detail perangkat menyertakan `secret_paths` (nama parameter rahasia, tanpa nilai)

## 0.7.0
- **Front end dan back end dipisah**: web admin kini proyek React + TypeScript sendiri di `frontend/`; Rust hanya menyediakan API dan menyajikan hasil build. Update tetap satu binary
- Sidebar baru berikon dan berkelompok, bisa diciutkan; di HP menjadi laci
- Halaman masuk baru, dan Ringkasan dengan kartu angka, kondisi armada, daftar yang perlu dicek, serta status layanan

## 0.6.0
- **Web admin dirombak**: tema terang (mode gelap mengikuti perangkat, bisa diubah), Ringkasan dengan bar kondisi modem dan daftar yang perlu dicek, menu bawah di HP
- Setiap halaman punya alamat sendiri: muat ulang dan tombol kembali tetap di halaman yang sama
- Waktu tampil di zona perangkat (mis. WIB); sebelumnya jam UTC tampil mentah
- Perangkat, tugas, dan gangguan bisa dibuka semua per halaman (sebelumnya berhenti di 100); parameter bisa disaring dan diisi ke form lewat tombol "Ubah"
- Muat ulang otomatis tiap 15 detik (bisa dimatikan; berhenti saat sedang mengetik)
- Keamanan: ganti sandi memakai isian tersembunyi (sebelumnya tampil terang), CSP tanpa `unsafe-inline`
- API: `GET /api/v1/tasks` menerima `offset` dan mengembalikan `total`

## 0.5.0
- **Akun web multi-pengguna** (mode mandiri): peran `admin` (semua), `operator` (aksi operasional) dan `viewer` (hanya baca); halaman login nama pengguna + kata sandi, tab **Pengguna** (tambah, ubah peran, nonaktifkan, ganti sandi, hapus) dan **Akun saya** (ganti sandi sendiri)
- Keamanan: kata sandi Argon2id (min. 10 karakter), sesi token acak 256-bit (hanya hash SHA-256 disimpan, berlaku 12 jam), **5 login gagal → terkunci 15 menit** (per IP + nama pengguna), mengubah peran/status/sandi mencabut semua sesi akun itu, waktu respons login disamakan agar tak membocorkan keberadaan akun
- Token admin `ACS_INTERNAL_TOKEN` tetap berlaku sebagai akses mesin (NMS) dengan peran admin; data mentah (`/sync`), akun, dan pembaruan hanya untuk admin
- Skema database naik ke versi 2 (tabel `acs_users`, `acs_sessions`); DB lama dimigrasi otomatis saat start
- Perbaikan: halaman web admin v0.2.0–v0.4.0 punya kesalahan sintaks JavaScript pada tampilan Tugas sehingga seluruh halaman tidak berjalan; kini diperbaiki dan diuji di Chrome sungguhan

## 0.4.0
- Biner **ARM64 (aarch64)** untuk Armbian/STB/Raspberry Pi 64-bit; installer dan updater memilih biner sesuai arsitektur (CI membangun dan menjalankan `--version` di bawah QEMU)
- Updater: **cadangan database SQLite otomatis** sebelum mengganti biner (`VACUUM INTO`, 5 terbaru di `/var/lib/native-acs/backups`, izin 0600; pembaruan dibatalkan bila cadangan gagal) dan **uji biner baru** (`--version`) sebelum dipasang; installer menolak biner yang tidak bisa jalan dan port CWMP yang sudah terpakai
- Perintah baru: `salfanet-acs --version`, `salfanet-acs --backup DIR`
- Status perangkat **Aktif / Stale / Offline** (≤2 jam / 2–24 jam / >24 jam): kolom `presence`, filter `?presence=`, hitungan di `/overview`
- `GET /api/v1/faults` (tugas gagal/tak diketahui, filter `device_key`, `code`) dan tab **Gangguan** di web
- `POST /api/v1/devices/{key}/tasks/clear` dan tombol **Bersihkan antrean** di halaman perangkat

## 0.3.0
- API sinkronisasi untuk klien yang menyimpan salinan data (NMS di server terpisah): ekspor bertahap `GET /api/v1/sync/{devices,parameters,state,events,tasks,attempts}` dan impor idempoten ber-`id` `POST /api/v1/sync/{tabel}` (dipakai memindahkan data dari DB NMS lama tanpa mengubah `device_id`)

## 0.2.0
- Web admin: aksi di halaman perangkat (segarkan parameter, reboot, minta koneksi, ubah parameter) dan tombol batalkan tugas
- API baru untuk klien seperti NMS: `GET /api/v1/devices/{key}/state` (nilai ternormalisasi) dan `GET /api/v1/parameters?paths=&device_keys=` (nilai path tertentu untuk banyak perangkat; tanpa rahasia)
- Dokumen kontrak integrasi: `docs/NMS_INTEGRATION.md`

## 0.1.0
- Impor Native ACS dari Salfanet NMS; mode mandiri (DB dan skema sendiri), API data perangkat, web admin, installer/uninstaller/updater, pembaruan dari web
