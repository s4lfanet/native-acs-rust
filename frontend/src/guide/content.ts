/**
 * Isi Pusat Panduan. Sebut tombol dan kolom persis seperti di layar; ubah di sini bila labelnya berubah.
 * Penanda di dalam teks: **tebal** dan `kode`.
 */
export type Block =
  | string
  | { steps: string[] }
  | { list: string[] }
  | { rows: [string, string][] }
  | { warn: string }
  | { code: string };
export type Section = { title: string; body: Block[] };
export type Topic = { id: string; title: string; summary: string; route?: string; admin?: boolean; sections: Section[] };

export const TOPICS: Topic[] = [
  {
    id: 'mulai', title: 'Mulai di sini', summary: 'Dari server baru sampai modem pertama muncul.',
    sections: [
      { title: 'Urutan pemasangan yang disarankan', body: [
        { steps: [
          'Masuk dengan akun `admin`, lalu buka **Akun saya** dan ganti kata sandi bawaan.',
          'Buka **Sistem > Pengaturan umum**. Isi **URL ACS untuk modem**, misalnya `http://192.168.54.137:7547`, lalu **Simpan**.',
          'Di halaman yang sama, bagian **Akun modem (CWMP)**, lihat Username ACS. Isi Password ACS baru bila yang lama tidak dicatat.',
          'Hubungkan satu modem untuk uji coba (lihat bagian berikutnya).',
          'Setelah modem muncul di **Perangkat**, buka modemnya dan tekan **Segarkan parameter**.',
          'Baru atur otomasi: **Provisioning** dalam mode uji coba, lalu terapkan ke satu model dulu.',
        ] },
      ] },
      { title: 'Menghubungkan modem ke ACS', body: [
        'Isi menu TR-069 (kadang bernama CWMP atau Remote Management) di halaman web modem, atau lewat OLT:',
        { rows: [
          ['ACS URL', 'sama dengan **URL ACS untuk modem**, misalnya `http://192.168.54.137:7547`'],
          ['ACS Username dan Password', 'sama dengan **Akun modem (CWMP)** di Pengaturan'],
          ['Periodic Inform', 'aktif'],
          ['Periodic Inform Interval', '`300` detik (5 menit)'],
          ['Connection Request Username dan Password', 'boleh dikosongkan, ACS bisa memasangnya sendiri'],
        ] },
        'Simpan, lalu tunggu satu kali jadwal Inform atau reboot modem. Port modem `7547` berbeda dengan port halaman ini `7549`.',
        { warn: 'Modem harus bisa menjangkau alamat ACS dari WAN TR-069 miliknya. Alamat lokal hanya bisa dipakai bila jaringan modem punya rute ke sana.' },
        'Bila semua modem terbaca dengan IP yang sama (IP router), mereka lewat NAT. Lihat **Modem di balik NAT** pada panduan **Pengaturan umum**.',
      ] },
      { title: 'Cara kerja ACS secara singkat', body: [
        'Modem yang menghubungi ACS, bukan sebaliknya. Setiap laporan modem disebut **Inform**. Perintah dari halaman ini menjadi **tugas** yang antre, lalu dikirim saat modem membuka sesi.',
        'Agar tidak menunggu Inform berikutnya, ACS mencoba memanggil modem (**Connection Request**). Bila panggilan tidak sampai, misalnya karena NAT, tugas tetap antre dan jalan saat modem melapor sendiri.',
        'Data yang tampil adalah **pembacaan terakhir**, bukan keadaan detik ini. Tekan **Segarkan parameter** bila butuh yang terbaru.',
      ] },
      { title: 'Peran akun: siapa boleh apa', body: [
        { rows: [
          ['viewer', 'hanya melihat'],
          ['operator', 'melihat, segarkan parameter, ubah WiFi dan konfigurasi, reboot, tag, diagnostik, port forwarding, bersihkan antrean'],
          ['admin', 'semuanya, termasuk hapus modem, WAN, factory reset, firmware, otomasi, operasi massal, pengguna, pengaturan, tunnel, dan pembaruan'],
        ] },
      ] },
      { title: 'Tombol di bagian atas setiap halaman', body: [
        { rows: [
          ['Tanda tanya', 'panduan untuk halaman yang sedang dibuka'],
          ['Jam', 'muat ulang otomatis tiap 15 detik, bisa dimatikan. Di HP ada di menu pengguna'],
          ['Panah melingkar', 'muat ulang data di layar sekarang. Ini tidak meminta data baru dari modem'],
          ['Huruf awal nama', 'menu pengguna: versi, Akun saya, Keluar'],
        ] },
        'Tema terang atau gelap ada di bagian bawah menu samping.',
      ] },
    ],
  },
  {
    id: 'harian', title: 'Pekerjaan harian', summary: 'Langkah untuk kejadian yang paling sering.',
    sections: [
      { title: 'Pelanggan baru', body: [
        { steps: [
          'Pasang TR-069 di modem (lihat **Mulai di sini**), lalu tunggu modem muncul di **Perangkat**.',
          'Buka modemnya, tekan **Segarkan parameter**.',
          'Periksa **Kondisi layanan** di tab Ringkasan: redaman, akun PPPoE, dan IP WAN.',
          'Beri tag, misalnya nama ODP, agar mudah dicari.',
        ] },
      ] },
      { title: 'Pelanggan lapor internet mati atau lambat', body: [
        { steps: [
          'Cari dengan akun PPPoE atau nomor seri di **Perangkat**.',
          'Lihat status. Offline: periksa listrik dan kabel optik di lokasi, tetapi ingat modem bisa Offline di ACS walaupun internetnya jalan.',
          'Lihat redaman. Di bawah -27 dBm: periksa konektor, sambungan, dan ODP.',
          'Lihat **Perangkat terhubung** (tekan **Baca dari modem**), lalu jalankan **Ping** di tab Diagnostik.',
        ] },
      ] },
      { title: 'Pelanggan minta ganti nama atau sandi WiFi', body: [
        'Buka modem, tab **Konfigurasi**, bagian **WiFi**, klik SSID, isi, lalu **Kirim perubahan**. Beri tahu pelanggan bahwa semua perangkatnya harus menyambung ulang.',
      ] },
      { title: 'Modem diganti', body: [
        { steps: [
          'Pasang TR-069 pada modem pengganti dan beri tag yang sama.',
          'Hapus modem lama: menu titik tiga, **Hapus dari ACS**.',
        ] },
      ] },
    ],
  },
  {
    id: 'dashboard', title: 'Dashboard', route: '/', summary: 'Ringkasan jaringan dan modem yang perlu diperiksa.',
    sections: [
      { title: 'Arti status modem', body: [
        { rows: [
          ['Aktif', 'melapor dalam dua kali interval Inform + 1 menit (interval 5 menit: 11 menit)'],
          ['Terlambat', 'lewat batas Aktif (interval 5 menit: 11 sampai 33 menit)'],
          ['Offline', 'diam lebih lama lagi (interval 5 menit: lebih dari 33 menit). Tanpa data interval: batasnya 2 jam dan 24 jam'],
        ] },
        'Klik angkanya untuk membuka daftar modem dengan status itu.',
        { warn: 'Status ini menunjukkan modem melapor ke ACS atau tidak. Internet pelanggan bisa saja normal walaupun modem berstatus Offline, misalnya karena URL ACS di modem salah.' },
      ] },
      { title: 'Redaman terima (RX)', body: [
        { rows: [
          ['Kuat', 'di atas -20 dBm'], ['Baik', '-20 sampai -25 dBm'], ['Lemah', '-25 sampai -27 dBm, perlu dijadwalkan'],
          ['Kritis', 'di bawah -27 dBm, periksa konektor, sambungan, dan ODP'], ['Belum terbaca', 'modem tidak melaporkan nilai optik'],
        ] },
        'Klik barisnya untuk melihat modemnya. Kartu **Redaman terlemah** muncul hanya bila ada modem lemah atau kritis.',
      ] },
      { title: 'Kartu "Modem yang ditolak masuk"', body: [
        'Muncul bila ada modem yang mengirim akun ACS yang salah. Tertulis alamat IP, nama pengguna yang dicoba, dan berapa kali.',
        { steps: ['Buka modem itu dari alamat IP yang tertulis.', 'Samakan ACS Username dan Password dengan **Sistem > Pengaturan umum > Akun modem (CWMP)**.', 'Tunggu Inform berikutnya.'] },
        'Satu alamat IP yang salah berulang kali diblokir sementara, bawaannya 10 menit.',
      ] },
      { title: 'Kartu lainnya', body: [
        { rows: [
          ['Aktivitas', 'tugas antre, tugas gagal, gangguan, dan Inform terbaru'],
          ['Produsen', 'jumlah modem per merek, klik untuk menyaring'],
          ['Perangkat perlu diperiksa', 'modem Offline dan Terlambat'],
          ['Gangguan terbaru', 'tugas terakhir yang ditolak modem'],
          ['Layanan', 'kondisi server ACS. Database dan Skema harus `ok`'],
        ] },
      ] },
    ],
  },
  {
    id: 'perangkat', title: 'Daftar perangkat', route: '/perangkat', summary: 'Mencari, menyaring, dan memberi tag modem.',
    sections: [
      { title: 'Mencari modem', body: [
        'Ketik serial, MAC, model, IP, akun PPPoE, atau SSID di kotak pencarian, lalu Enter. Sebagian kata sudah cukup.',
        'Tombol **Semua, Aktif, Terlambat, Offline** menyaring menurut status. Pilihan urutan: **Urutan daftar**, **Inform terbaru**, atau **Redaman terburuk**.',
      ] },
      { title: 'Menyaring', body: [
        'Tekan **Saringan**. Semua saringan bisa digabung:',
        { rows: [
          ['Redaman', 'kuat, baik, lemah, kritis, belum terbaca'],
          ['Merek, Model, Firmware', 'daftar model mengikuti merek yang dipilih, firmware mengikuti keduanya'],
          ['Kondisi', 'punya tugas antre; tugas gagal, reboot, atau baru masuk dalam 24 jam; suhu 60 °C atau lebih; PPPoE tidak terbaca'],
          ['Tag', 'modem dengan tag tertentu, atau tanpa tag'],
        ] },
        'Di bawah daftar, pilih **Tampilkan** 50, 100, 200, 500, atau 1000 modem per halaman. Pilihan ini diingat di peramban Anda.',
        'Saringan aktif tampil sebagai label. Klik tanda silang untuk melepas satu, atau **Reset saringan** untuk semuanya. Saringan tetap ada saat Anda kembali dari halaman modem.',
      ] },
      { title: 'Memberi tag ke banyak modem', body: [
        'Tag adalah label bebas, misalnya `odp-12` atau `prioritas`. Tag dipakai untuk menyaring, memilih target Operasi massal, dan syarat Preset.',
        { steps: [
          'Centang modem yang diinginkan, atau saring dulu lalu pilih **Atur tag … hasil saringan**.',
          'Isi **Tambah tag** (pisahkan dengan koma), atau centang tag yang akan dihapus.',
          'Tekan **Simpan**.',
        ] },
        'Huruf besar diubah menjadi kecil. Maksimal 32 karakter per tag dan 20 tag per modem.',
      ] },
      { title: 'Menghapus modem dari ACS (admin)', body: [
        'Untuk modem yang sudah tidak dipakai, diganti, atau pindah ke ACS lain. Yang dihapus hanya datanya di server ini: parameter, riwayat, tag, dan tugas. Pengaturan modem dan internet pelanggan tidak berubah.',
        { steps: [
          'Satu modem: menu titik tiga di barisnya, **Hapus dari ACS**. Bisa juga dari halaman modem, tab **Pemeliharaan**.',
          'Banyak modem: centang modemnya lalu tekan **Hapus**, atau saring dulu lalu tekan **Hapus … hasil saringan**. Ketik `HAPUS` untuk melanjutkan.',
        ] },
        'Bila URL ACS di modem masih mengarah ke server ini, modem **muncul lagi** saat melapor berikutnya, seperti modem baru. Parameternya dibaca ulang otomatis dan aturan provisioning yang aktif berlaku lagi. Tag lamanya tidak ikut kembali.',
        'Tidak perlu mengatur apa pun di modem. Ingin lebih cepat, tekan **Segarkan parameter** setelah modemnya muncul. Bila **Ambil parameter otomatis** di Pengaturan diisi `0`, tombol itu wajib ditekan.',
        'Agar tidak kembali, ganti URL ACS di modem lebih dulu, misalnya lewat **Operasi massal > Ganti URL ACS**, atau matikan TR-069 di modem.',
        { warn: 'Data yang dihapus tidak bisa dikembalikan dari web. Periksa jumlah modem di dialog sebelum menyetujui.' },
      ] },
      { title: 'Menu titik tiga di tiap baris', body: [
        { list: ['**Buka detail**: halaman lengkap modem.', '**Buka web modem**: halaman web modem di tab baru. Nokia dibuka lewat https.', '**Atur tag**, **Salin serial**, **Salin alamat IP**, **Salin MAC**.', '**Hapus dari ACS**: khusus admin.'] },
        'Web modem hanya terbuka bila komputer Anda bisa menjangkau IP itu dan akses web dari WAN sudah dibuka. Lihat panduan **Provisioning**, bagian remote web.',
      ] },
    ],
  },
  {
    id: 'detail', title: 'Halaman modem', route: '/perangkat', summary: 'Semua yang bisa dilakukan pada satu modem.',
    sections: [
      { title: 'Tombol di bagian atas', body: [
        { rows: [
          ['Minta koneksi', 'memanggil modem agar segera membuka sesi dan mengerjakan antrean'],
          ['Segarkan parameter', 'membaca ulang seluruh parameter. Tekan ini bila data kosong atau lama'],
          ['Buka web', 'halaman web modem lewat IP yang dipakai melapor'],
          ['Tambah tag', 'ketik lalu Enter'],
        ] },
        'Setelah menekan tombol, status pengiriman tampil di bawah kepala halaman.',
        '**Alamat IP** adalah IP TR-069 yang dilaporkan modem. Tulisan **lewat** diikuti alamat lain berarti modem sampai ke ACS melalui router atau NAT dengan alamat itu.',
        'Akun **viewer** tidak melihat tombol aksi, tab **Diagnostik**, dan tab **Pemeliharaan**.',
      ] },
      { title: 'Tab Ringkasan', body: [
        'Kartu **Kondisi layanan** (redaman, akun PPPoE, IP WAN, WiFi, lama menyala), **Perangkat terhubung**, dan **Informasi perangkat** (product class, hardware, VLAN, interval Inform, jumlah Inform, dan lainnya).',
        'Tekan **Baca dari modem** di kartu **Perangkat terhubung** untuk memperbarui daftar HP dan laptop pelanggan. Sinyal dan laju hanya tampil bila modem melaporkannya.',
      ] },
      { title: 'Mengganti nama dan sandi WiFi', body: [
        { steps: [
          'Buka tab **Konfigurasi**, bagian **WiFi**.',
          'Klik SSID yang akan diubah.',
          'Isi **Nama WiFi** dan **Kunci WiFi**. Kunci lama tidak ditampilkan; kosongkan bila tidak diganti.',
          'Tekan **Kirim perubahan**, lalu setujui.',
        ] },
        'Beberapa perubahan bisa dikirim sekaligus. Yang belum dikirim bertanda **belum dikirim**.',
        { warn: 'Perangkat pelanggan akan terputus dan harus menyambung ulang. Memilih keamanan "Terbuka" membuat WiFi bisa dipakai siapa saja.' },
      ] },
      { title: 'Mengubah WAN, LAN, dan akun web modem', body: [
        'Masih di tab **Konfigurasi**: **WAN** berisi PPPoE dan VLAN, **LAN** berisi IP dan DHCP, **Admin web** berisi akun halaman modem, **Manajemen** berisi jadwal Inform, **Klien LAN** berisi daftar perangkat di LAN.',
        'Hanya parameter yang dilaporkan modem yang tampil. Bila bagiannya tidak ada, tekan **Segarkan parameter** dulu.',
        { warn: 'Salah mengubah WAN yang dipakai TR-069 bisa membuat modem hilang dari ACS dan harus dipulihkan di lokasi.' },
      ] },
      { title: 'Menambah atau menghapus WAN (admin)', body: [
        { steps: [
          'Tab **Konfigurasi**, kartu **Koneksi WAN**, tekan **Tambah WAN**.',
          'Pilih tipe: PPPoE, IP DHCP, IP statis, atau bridge.',
          'Isi VLAN sama dengan service-port di OLT, dan akun PPPoE bila perlu.',
          'Pilih port LAN atau WiFi yang memakai WAN ini, boleh dikosongkan.',
          'Tekan **Tambah WAN**. Hasil akhirnya ada di tab **Otomasi**.',
        ] },
        'Pembuatan WAN berjalan bertahap dan bisa butuh beberapa menit. WAN yang dipakai untuk TR-069 dikunci supaya tidak terhapus.',
      ] },
      { title: 'Tab Parameter', body: [
        'Pohon seluruh parameter TR-069 modem. Cari menurut path atau nilai, misalnya `SSID`.',
        'Klik parameter untuk melihat nilai lengkap, lalu **Ubah nilai** atau **Baca ulang dari modem**. Nilai rahasia seperti kata sandi tidak pernah ditampilkan.',
        { warn: 'Ubah parameter di sini tidak diperiksa artinya. Pakai tab Konfigurasi bila tersedia.' },
      ] },
      { title: 'Tab Diagnostik: ping dan traceroute', body: [
        'Tes dijalankan **oleh modem**, jadi hasilnya menggambarkan jalur dari rumah pelanggan. Isi alamat tujuan, tekan **Ping** atau **Traceroute**, tunggu sampai 2 menit. Tidak semua modem mendukungnya.',
      ] },
      { title: 'Tab Otomasi: port forwarding dan workflow', body: [
        '**Port forwarding**: isi port luar, IP tujuan di LAN, port tujuan, dan protokol. Layanan itu jadi bisa dijangkau dari sisi WAN.',
        '**Workflow** hanya muncul untuk merek tertentu: WAN PPPoE (Nokia), aturan ACL (FiberHome), dan web modem dari WAN (ZTE).',
      ] },
      { title: 'Tab Tugas dan Pemeliharaan', body: [
        '**Tugas & gangguan** berisi riwayat perintah dan penolakan modem ini.',
        { rows: [
          ['Reboot modem', 'memutus layanan sebentar'],
          ['Bersihkan antrean', 'membatalkan semua tugas yang belum dikirim'],
          ['Pasang firmware', 'admin, pilihannya muncul bila ada firmware untuk model ini'],
          ['Factory reset', 'admin, ketik `FACTORY RESET`'],
          ['Hapus dari ACS', 'admin, menghapus data modem ini di server. Modemnya tidak diubah'],
        ] },
        { warn: 'Factory reset menghapus PPPoE, WiFi, dan sering juga alamat ACS. Modem bisa hilang dari ACS dan harus diatur ulang di lokasi.' },
      ] },
    ],
  },
  {
    id: 'gangguan', title: 'Gangguan', route: '/gangguan', summary: 'Perintah yang ditolak modem atau tidak jelas hasilnya.',
    sections: [
      { title: 'Membaca halaman ini', body: [
        'Setiap baris adalah satu tugas yang gagal, bukan gangguan jaringan pelanggan. Klik perangkatnya untuk membuka modem. Isi **Kode fault** lalu **Saring** untuk mencari satu jenis kesalahan.',
        'Status **Tidak pasti** berarti perintah sudah dikirim, tetapi sesi terputus sebelum modem menjawab. Periksa nilainya di modem sebelum mengulang.',
      ] },
      { title: 'Arti kode yang sering muncul', body: [
        { rows: [
          ['9001', 'modem menolak permintaan'],
          ['9002', 'kesalahan di dalam modem. Dicoba ulang otomatis'],
          ['9003', 'ada isi permintaan yang salah, biasanya salah satu parameter'],
          ['9004', 'modem kehabisan sumber daya. Dicoba ulang otomatis'],
          ['9005', 'nama parameter tidak ada di modem ini'],
          ['9006', 'tipe nilai salah'],
          ['9007', 'nilai tidak diterima, misalnya kata sandi terlalu sederhana'],
          ['9008', 'parameter hanya bisa dibaca'],
          ['9010, 9015, 9016', 'berkas firmware gagal diunduh atau server tidak terjangkau dari modem'],
          ['9018', 'berkas firmware rusak atau tidak cocok'],
        ] },
      ] },
      { title: 'Yang perlu dilakukan', body: [
        { list: [
          'Kode 9005: tekan **Segarkan parameter** di modem itu, lalu lihat nama yang benar di tab **Parameter**.',
          'Kode 9007 pada akun web Nokia: pakai kata sandi dengan huruf besar, huruf kecil, angka, dan simbol.',
          'Gagal berulang dari aturan otomatis: kecualikan modelnya di aturan itu.',
        ] },
      ] },
    ],
  },
  {
    id: 'tugas', title: 'Tugas', route: '/tugas', summary: 'Antrean dan riwayat perintah ke modem.',
    sections: [
      { title: 'Arti status tugas', body: [
        { rows: [
          ['Antre', 'menunggu modem terhubung'], ['Berjalan', 'sudah dikirim, menunggu jawaban'], ['Menunggu transfer', 'modem sedang mengunduh berkas'],
          ['Selesai', 'modem menerima perintah'], ['Gagal', 'modem menolak, alasannya di kolom Hasil'], ['Tidak pasti', 'sesi putus sebelum ada jawaban'],
          ['Dibatalkan', 'dibatalkan pengguna'], ['Kedaluwarsa', 'modem tidak terhubung sampai batas waktunya'],
        ] },
      ] },
      { title: 'Tugas lama tertahan di Antre', body: [
        { steps: [
          'Lihat status modemnya. Bila Offline, tugas memang menunggu modem menyala.',
          'Bila Aktif, buka modemnya dan tekan **Minta koneksi**.',
          'Bila panggilan gagal, tugas jalan pada Inform berikutnya. Perpendek jadwalnya lewat aturan **Interval lapor**.',
        ] },
        'Tekan **Batalkan** untuk menarik tugas yang masih antre. Yang sudah dikirim tidak bisa ditarik.',
      ] },
      { title: 'Nama operasi', body: [
        { rows: [['GetParameterValues', 'membaca nilai'], ['SetParameterValues', 'mengubah nilai'], ['AddObject, DeleteObject', 'menambah atau menghapus entri, misalnya WAN'], ['Download', 'memasang firmware'], ['Reboot, FactoryReset', 'sesuai namanya']] },
        'Riwayat disimpan 90 hari, tugas otomatis 14 hari.',
      ] },
    ],
  },
  {
    id: 'provision', title: 'Provisioning', route: '/provision', summary: 'Nilai yang harus dimiliki modem dan dijaga otomatis oleh ACS.',
    sections: [
      { title: 'Cara kerja', body: [
        'Satu **aturan** berisi daftar parameter dan nilainya. Selama aturan aktif, ACS memeriksa modem yang cocok secara bergilir tiap menit. Hanya nilai yang berbeda yang dikirim, dan hanya parameter yang memang ada di modem.',
        { rows: [
          ['Nonaktif', 'tidak diperiksa sama sekali'],
          ['Aktif, Uji coba', 'diperiksa dan dihitung, tidak ada yang ditulis'],
          ['Aktif, Terapkan ke modem', 'perbedaan langsung ditulis ke modem'],
        ] },
        'Di daftar aturan, labelnya tertulis **Nonaktif**, **Uji coba**, atau **Menerapkan**. Hanya admin yang bisa mengubah; peran lain menekan **Lihat**.',
      ] },
      { title: 'Mengaktifkan aturan dengan aman', body: [
        { steps: [
          'Tekan **Atur** pada aturan.',
          'Isi **Nilai variabel** bila ada.',
          'Batasi dulu di kolom **Hanya model**, misalnya `F670L`.',
          'Status **Aktif**, mode **Uji coba**, tekan **Simpan**.',
          'Buka lagi aturannya, tekan **Pratinjau**, dan periksa nilai yang akan diubah.',
          'Bila benar, ganti mode ke **Terapkan ke modem** dan simpan.',
          'Setelah beberapa modem berhasil, longgarkan saringan modelnya.',
        ] },
        'Produsen dan model cocok dengan sebagian kata. Pisahkan beberapa nilai dengan koma.',
      ] },
      { title: 'Mengisi URL ACS (TR-069) otomatis', body: [
        { steps: [
          'Isi **URL ACS untuk modem** di **Sistem > Pengaturan umum**.',
          'Buka aturan **ACS & Connection Request**. Atur `inform_interval`, bawaannya 300 detik.',
          'Aktifkan dengan langkah aman di atas.',
        ] },
        'Aturan ini mengisi URL, akun ACS, akun Connection Request, dan jadwal Inform. Bila hanya ingin mengatur jadwal lapor, pakai **Interval lapor (status realtime)**.',
        { warn: 'URL yang salah membuat modem hilang dari ACS ini. Uji pada satu modem yang bisa Anda datangi.' },
      ] },
      { title: 'Mengganti akun admin web modem otomatis', body: [
        { steps: [
          'Buka aturan **User & super admin modem**.',
          'Isi `{admin_user}` dan `{admin_pass}` untuk pengguna biasa, `{super_user}` dan `{super_pass}` untuk super admin.',
          'Aktifkan dengan langkah aman di atas.',
        ] },
        'Variabel yang dikosongkan dilewati. Kata sandi disimpan terenkripsi dan tidak bisa dibaca lagi. Karena modem tidak menampilkan kata sandinya, nilai itu dikirim sekali, lalu diulang hanya bila Anda menggantinya atau modem direset.',
        'Nokia mewajibkan kata sandi dengan huruf besar, huruf kecil, angka, dan simbol. Pakai pola itu agar satu kata sandi diterima semua merek.',
      ] },
      { title: 'Membuka web modem dari WAN (remote web)', body: [
        { steps: [
          'Ganti dulu akun admin web modem (bagian sebelumnya).',
          'Buka aturan **Akses web remote (WAN)** dan aktifkan dengan langkah aman.',
          'ZTE dan FiberHome kadang perlu entri baru di tabel aksesnya. Aktifkan juga preset **remoteweb** di halaman **Preset**, atau jalankan workflow di tab Otomasi modem.',
          'Setelah status aturan "sesuai", tekan **Buka web modem** di daftar perangkat.',
        ] },
        { warn: 'Halaman login modem jadi bisa dijangkau dari sisi WAN. Pada Huawei, SSH dan Telnet ikut terbuka. Batasi lewat firewall jaringan Anda, terutama bila pelanggan memakai IP publik.' },
      ] },
      { title: 'Membuat aturan sendiri', body: [
        { steps: [
          'Cari path parameter di tab **Parameter** pada halaman modem, lalu salin.',
          'Tekan **Aturan baru**, isi nama, path, nilai, dan tipe.',
          'Simpan. Aturan baru selalu mulai nonaktif dan uji coba.',
        ] },
        'Nilai boleh memakai variabel. Nama baru dalam kurung kurawal, misalnya `{ssid_kantor}`, otomatis menjadi kolom isian setelah disimpan. Kata sandi wajib memakai variabel. Variabel bawaan:',
        { rows: [
          ['{root}', '`InternetGatewayDevice` atau `Device`, mengikuti modem'], ['{acs_url}', 'URL ACS di Pengaturan'],
          ['{acs_user}, {acs_pass}', 'akun modem (CWMP)'], ['{cr_user}, {cr_pass}', 'akun Connection Request server'],
          ['{wan_name}, {wan_name_2}', 'nama WAN pertama dan kedua yang punya IP (format Huawei)'],
        ] },
      ] },
      { title: 'Arti hitungan di bawah nama aturan', body: [
        { rows: [
          ['sesuai', 'nilai modem sudah benar'], ['akan berubah', 'berbeda, menunggu giliran atau masih uji coba'], ['diterapkan', 'perubahan sudah dikirim'],
          ['tertahan', 'variabel belum diisi, parameter tidak ada di modem, atau sedang dibaca dulu'], ['gagal', 'nilai tidak berubah setelah 3 kali dicoba, lalu berhenti'],
        ] },
        'Setelah aturan baru diaktifkan, hitungan **tertahan** bisa tinggi dulu karena ACS membaca parameter tiap modem satu kali.',
        '**Pulihkan bawaan** mengembalikan aturan dan preset bawaan yang pernah dihapus. Yang masih ada tidak diubah.',
      ] },
    ],
  },
  {
    id: 'preset', title: 'Preset', route: '/preset', summary: 'Tindakan otomatis saat modem mengirim event tertentu.',
    sections: [
      { title: 'Beda Preset dan Provisioning', body: [
        '**Provisioning** menjaga nilai parameter terus-menerus. **Preset** menjalankan tindakan saat ada kejadian, misalnya modem baru pertama kali masuk.',
        'Aturan provisioning yang aktif sudah berjalan tanpa preset. Preset hanya mempercepat giliran pemeriksaannya dan tetap mengikuti mode aturan itu.',
      ] },
      { title: 'Event yang bisa dipilih', body: [
        { rows: [
          ['0 BOOTSTRAP', 'pertama kali ke ACS ini, atau setelah factory reset'], ['1 BOOT', 'modem baru menyala'], ['2 PERIODIC', 'laporan berkala'], ['3 SCHEDULED', 'laporan yang dijadwalkan'],
          ['4 VALUE CHANGE', 'nilai penting berubah, misalnya IP WAN'], ['6 CONNECTION REQUEST', 'modem dipanggil ACS'],
          ['7 TRANSFER COMPLETE', 'unduhan berkas selesai'], ['8 DIAGNOSTICS COMPLETE', 'ping atau traceroute selesai'], ['M Reboot', 'modem selesai reboot atas perintah ACS'],
        ] },
        'Tanpa pilihan berarti semua event.',
      ] },
      { title: 'Tindakan yang tersedia', body: [
        { rows: [
          ['Tambah tag, Hapus tag', 'memberi label otomatis'], ['Ambil parameter', 'membaca ulang data modem'],
          ['Periksa aturan provision', 'memajukan giliran satu aturan'], ['Jalankan workflow', 'ACL FiberHome atau web ZTE dari WAN'],
        ] },
        'Maksimal 6 tindakan, dijalankan berurutan.',
      ] },
      { title: 'Contoh: menandai modem baru', body: [
        { steps: [
          'Tekan **Atur** pada preset **bootstrap**, atau buat **Preset baru** dengan event `0 BOOTSTRAP`.',
          'Tindakan: **Tambah tag** `baru`, lalu **Ambil parameter**.',
          'Simpan sebagai **Aktif, Uji coba**. Angka "cocok" naik bila ada modem yang memenuhi syarat.',
          'Ganti mode ke **Jalankan**.',
        ] },
        'Riwayat event sebelum preset diaktifkan tidak diputar ulang. Kolom **Wajib punya tag** membatasi preset ke modem bertag itu.',
      ] },
    ],
  },
  {
    id: 'massal', title: 'Operasi massal', route: '/massal', admin: true, summary: 'Satu perintah untuk banyak modem.',
    sections: [
      { title: 'Menjalankan operasi', body: [
        { steps: [
          'Pilih **Jenis aksi** dan isi kolomnya.',
          'Di **Target**, saring daftar modem menurut **Merek**, **Model**, **Jenis PON** (GPON, EPON, XPON), **Tag**, atau **Cari**. Angka di tiap pilihan adalah jumlah modemnya. **Hanya yang aktif** menyembunyikan modem yang tidak aktif.',
          'Centang modemnya, atau tekan **Pilih semua** untuk mengambil semua yang tampil.',
          'Tekan **Pratinjau target**. Periksa jumlah modem dan peringatannya.',
          'Tekan **Jalankan pada … modem**, lalu setujui.',
        ] },
        'Jenis PON **Belum diketahui** berarti modem belum melaporkan parameter yang menunjukkan jenisnya. Maksimal 2000 modem per operasi. Modem dipanggil bertahap; yang tidak terjangkau mengerjakannya saat melapor, paling lama 24 jam.',
        { warn: 'Uji pada satu modem dulu: centang satu modem saja, periksa hasilnya, baru jalankan ke yang lain.' },
      ] },
      { title: 'Pilihan aksi', body: [
        { rows: [
          ['Ambil parameter', 'hanya membaca, aman kapan saja'], ['Reboot', 'layanan pelanggan putus sebentar'], ['Pasang firmware', 'hanya ke model yang cocok dengan berkasnya'],
          ['Ubah mode uplink (Huawei)', 'GPON, EPON, atau Auto. Baru berlaku setelah reboot. Ketik `UBAH` bila diminta'],
          ['Ganti URL ACS', 'memindahkan modem ke server ACS lain. Ketik `PINDAH`'], ['Ganti akun web modem', 'super admin atau pengguna biasa'],
        ] },
        { warn: 'Mode uplink yang tidak cocok dengan OLT membuat modem putus setelah reboot dan hanya bisa dipulihkan di lokasi. URL ACS yang salah membuat modem tidak bisa diatur dari sini lagi.' },
      ] },
      { title: 'Memindahkan modem ke ACS lain', body: [
        'Bila aturan **ACS & Connection Request** sedang diterapkan, aturan itu mengembalikan URL ke server ini. Nonaktifkan dulu, atau kecualikan modelnya. Pratinjau menampilkan peringatan bila ini terjadi.',
      ] },
      { title: 'Riwayat dan hasil', body: [
        'Tekan **Rincian** untuk melihat hasil tiap modem. **Batalkan antrean** menarik yang belum dikirim. Untuk mode uplink, tombol **Reboot yang tersimpan** muncul setelah mode diterima modem.',
      ] },
    ],
  },
  {
    id: 'sistem', title: 'Informasi sistem', route: '/sistem', summary: 'Kesehatan server dan pekerjaan otomatis.',
    sections: [
      { title: 'Membaca pemakaian server', body: [
        'CPU, RAM, Disk, dan Swap. Di dalam container (LXC), angkanya hanya untuk container ini. Bila batas RAM tidak terbaca dari dalam, pembandingnya adalah RAM server fisik dan hal itu tertulis di layar.',
        { list: ['Disk mendekati penuh: hapus firmware lama atau tambah ruang. Database tidak bisa menulis bila disk penuh.', '**Layanan ACS** menampilkan versi, RAM proses, dan ukuran database.'] },
      ] },
      { title: 'Pekerjaan terjadwal', body: [
        'Pekerjaan di belakang layar, antara lain preset, ambil parameter otomatis, workflow, dan aturan provision. Kolom **Hasil terakhir** harus OK. Bila Gagal berulang, baca pesannya lalu lihat log server:',
        { code: 'journalctl -u native-acs -n 50' },
        'Kartu **Tugas otomatis terbaru** di bawahnya menampilkan perintah yang dibuat ACS sendiri, misalnya dari aturan provision.',
      ] },
    ],
  },
  {
    id: 'firmware', title: 'Firmware', route: '/firmware', admin: true, summary: 'Mengunggah dan memasang firmware modem.',
    sections: [
      { title: 'Mengunggah berkas', body: [
        { steps: [
          'Pastikan **URL ACS untuk modem** sudah diisi di Pengaturan. Modem mengunduh berkas dari alamat itu.',
          'Isi **Nama**, **Model**, dan **Versi**. Model harus sama persis dengan **Product class** di halaman modem.',
          'Pilih berkas (maksimal 256 MB), lalu **Unggah**.',
        ] },
        'Berkas yang sudah diunggah tampil di **Tersimpan**. Ikon tempat sampah menghapusnya; modem yang belum selesai mengunduh akan gagal.',
      ] },
      { title: 'Memasang ke modem', body: [
        { list: ['Satu modem: halaman modem, tab **Pemeliharaan**, **Pasang firmware**.', 'Banyak modem: **Operasi massal**, aksi **Pasang firmware**.'] },
        'Hasil "Selesai" berarti modem sudah melapor pemasangannya tanpa kesalahan. Cocokkan juga versinya di halaman modem.',
        { warn: 'Firmware yang salah atau listrik padam saat proses bisa merusak modem. Coba satu modem di kantor lebih dulu, dan hanya pakai berkas dari vendor untuk model dan varian ISP yang sama.' },
      ] },
    ],
  },
  {
    id: 'pembaruan', title: 'Pembaruan', route: '/pembaruan', admin: true, summary: 'Menaikkan versi Native ACS.',
    sections: [
      { title: 'Memperbarui dari web', body: [
        { steps: ['Buka halaman ini. Versi terpasang dan terbaru dibandingkan otomatis.', 'Tekan **Perbarui sekarang**, lalu setujui.', 'Tunggu. Layanan berhenti sebentar dan halaman memuat ulang sendiri.'] },
        'Berkas diperiksa dengan SHA-256 dan database SQLite dicadangkan sebelum versi diganti. Bila ada langkah yang gagal, versi lama tetap dipakai. Modem mencoba lagi sendiri.',
      ] },
      { title: 'Bila pembaruan gagal', body: [
        'Jalankan installer di server sebagai root. Konfigurasi, akun, dan data tetap ada:',
        { code: 'curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash' },
        'Kembali ke versi sebelumnya:',
        { code: 'runuser -u native-acs -- /opt/native-acs/bin/native-acs-update --rollback\nsystemctl restart native-acs' },
      ] },
    ],
  },
  {
    id: 'bot-telegram', title: 'Bot Telegram', route: '/bot-telegram', admin: true, summary: 'Cek modem dan terima peringatan lewat Telegram.',
    sections: [
      { title: 'Memasang bot', body: [
        { steps: [
          'Buat bot **baru** di **@BotFather** dan salin tokennya. Token yang sudah dipakai program lain (misalnya bot GenieACS) akan bentrok.',
          'Di **Bot & AI > Bot Telegram**, isi token, centang **Bot aktif**, lalu **Simpan**.',
          'Kirim `/id` ke bot, masukkan angkanya ke **Chat ID yang diizinkan**, lalu **Simpan**.',
          'Tekan **Kirim pesan uji**.',
        ] },
        'Di halaman yang sama bisa diatur penerima peringatan, ambang redaman, jumlah baris tiap daftar, dan teks tambahan `/help`.',
        'Server harus bisa membuka `api.telegram.org`. Token disimpan terenkripsi dan tidak ditampilkan lagi.',
      ] },
      { title: 'Perintah', body: [
        { rows: [
          ['/cek <pppoe/SN/IP>', 'detail satu modem; pesan tanpa garis miring dianggap /cek'], ['/cari <kata>', 'daftar modem yang cocok'], ['/status', 'jumlah modem aktif dan offline'],
          ['/offline', 'modem offline'], ['/redaman [batas]', 'RX di bawah batas, bawaan -25 dBm'], ['/fault', 'fault terbaru'], ['/tanya <pertanyaan>', 'asisten AI'],
          ['/refresh <kata>', 'ambil data terbaru dari modem'], ['/reboot <kata>', 'restart modem, dengan tombol konfirmasi'],
        ] },
        { warn: '`/refresh` dan `/reboot` hanya berjalan bila **Izinkan aksi** dicentang. Siapa pun di Chat ID yang diizinkan (termasuk anggota grup) bisa memakainya.' },
      ] },
    ],
  },
  {
    id: 'asisten-ai', title: 'Asisten AI', route: '/asisten-ai', admin: true, summary: 'Tanya kondisi modem dengan bahasa biasa.',
    sections: [
      { title: 'Mengaktifkan', body: [
        { steps: ['Di **Bot & AI > Asisten AI**, pilih **Penyedia** dan isi **API key** serta **Model**.', 'Centang **Asisten AI aktif**, lalu **Simpan**.', 'Tekan **Tes koneksi**.', 'Coba di kotak **Coba tanya**, atau kirim `/tanya` ke bot Telegram.'] },
        'Penyedia: Claude, OpenAI, Gemini, OpenRouter, Ollama di server sendiri, atau layanan lain berformat OpenAI. Bila penyedia atau **Base URL** diganti, API key harus diisi ulang.',
        'Asisten hanya membaca data. Biaya pemakaian ditagih oleh penyedia AI; **Batas pertanyaan per hari** menahannya.',
        { warn: 'Nama PPPoE, IP, SSID, dan redaman modem yang dibaca asisten dikirim ke penyedia AI. Sandi dan kunci tidak ikut dikirim.' },
      ] },
    ],
  },
  {
    id: 'pengaturan', title: 'Pengaturan umum', route: '/pengaturan', summary: 'URL ACS, akun modem, NAT, NBI, parameter virtual, dan impor.',
    sections: [
      { title: 'Isi halaman ini', body: [
        'Tombol di samping melompat ke bagiannya: **Identitas**, **ACS**, **Akun modem**, **NBI**, **Parameter virtual**, **Impor GenieACS**, dan **Server**. Selain admin hanya melihat **ACS** dan **Server**, tanpa bisa mengubah.',
        'Bagian **Server** (kartu **Informasi server**) menampilkan nama akun CWMP, akun Connection Request, dan apakah enkripsi nilai rahasia aktif.',
      ] },
      { title: 'Nama dan logo perusahaan (admin)', body: [
        { steps: [
          'Di **Identitas perusahaan**, isi **Nama perusahaan** (maksimal 40 karakter).',
          'Pilih berkas **Logo** berupa PNG, JPG, atau WebP. Gambar diperkecil otomatis.',
          'Tekan **Simpan**. Nama dan logo langsung tampil di menu samping.',
        ] },
        'Kosongkan nama atau tekan **Hapus logo** untuk kembali ke tampilan bawaan.',
      ] },
      { title: 'URL ACS dan ambil parameter otomatis', body: [
        '**URL ACS untuk modem** adalah alamat server ini dari sisi modem, dengan port `7547`. Dipakai aturan provisioning sebagai `{acs_url}` dan sebagai alamat unduh firmware. Mengisinya saja belum mengubah modem.',
        '**Ambil parameter otomatis** membaca ulang modem yang aktif tiap sekian jam (bawaan 6, `0` = mati). Makin sering, makin berat beban server dan modem.',
      ] },
      { title: 'Modem di balik NAT', body: [
        'Tandanya: banyak modem terbaca dengan IP yang sama, yaitu IP router di depan server ACS.',
        { steps: [
          'Pastikan server ACS punya rute ke IP TR-069 modem.',
          'Di bagian **ACS**, centang **Modem sampai ke ACS lewat NAT**. Langsung tersimpan, tanpa tombol **Simpan**.',
          'Tunggu modem melapor, buka salah satunya, lalu tekan **Minta koneksi** untuk mencoba.',
        ] },
        'ACS lalu memanggil modem di IP TR-069 yang dilaporkannya, khusus alamat jaringan privat. Tanpa rute, panggilan tetap gagal dan tugas menunggu Inform berikutnya.',
      ] },
      { title: 'Akun modem (CWMP)', body: [
        'Nama dan kata sandi yang harus dikirim modem saat melapor. Berlaku untuk semua modem dan langsung aktif setelah disimpan.',
        { warn: 'Mengganti akun ini membuat modem dengan akun lama ditolak sampai disamakan. Yang ditolak tampil di Dashboard.' },
      ] },
      { title: 'NBI untuk Salfanet Radius dan aplikasi GenieACS', body: [
        { steps: [
          'Tekan **Aktifkan NBI**.',
          'Salin kata sandinya saat itu juga. Kata sandi hanya tampil sekali.',
          'Di aplikasi lain isi alamat NBI yang tertulis, nama pengguna bebas, dan kata sandi tadi.',
          'Untuk melihatnya lagi, tekan **Tampilkan** lalu masukkan kata sandi login Anda.',
        ] },
        'Port NBI sama dengan web ini, bukan `7557` seperti GenieACS. **Ganti kata sandi** memutus aplikasi yang memakai kata sandi lama. **Matikan** menutup NBI.',
      ] },
      { title: 'Membatasi IP yang boleh mengakses NBI', body: [
        'Bagian **IP yang boleh mengakses NBI** muncul setelah NBI aktif. Selama **Batasi ke daftar ini** mati, semua alamat boleh asal kata sandinya benar.',
        { steps: [
          'Jalankan dulu aplikasi Anda (misalnya Salfanet Radius) agar mengakses NBI sekali.',
          'Di **Yang belakangan mengakses**, tekan **Muat ulang**, lalu **Izinkan** pada alamatnya. Bisa juga diisi manual di **IP atau jaringan**, lalu **Tambah**.',
          'Centang **Batasi ke daftar ini**, lalu setujui.',
        ] },
        { warn: 'Mencentang pembatasan saat daftar masih kosong menolak semua aplikasi di luar server ACS, termasuk Salfanet Radius.' },
      ] },
      { title: 'Parameter virtual', body: [
        'Satu nama untuk beberapa path vendor, dipakai aplikasi lewat NBI, misalnya `RXPower` atau `pppoeUsername`. Isi satu sumber per baris; yang pertama terisi dipakai.',
        { rows: [
          ['path biasa', '`*` mewakili nomor instans'], ['state:', 'nilai yang sudah dinormalkan ACS, misalnya `state:optical.rx_power`'],
          ['sum:', 'menjumlahkan semua instans'], ['duration:', 'detik menjadi hari dan jam'], ['calc:', 'hitungan bawaan'],
        ] },
        'Biarkan bawaannya bila tidak ada kebutuhan khusus. **Kembalikan bawaan** menghapus buatan sendiri.',
      ] },
      { title: 'Impor dari GenieACS', body: [
        { steps: [
          'Di server GenieACS jalankan perintah di bawah.',
          'Unggah berkas `devices.json` di bagian **Impor dari GenieACS** (maksimal 64 MB).',
          'Arahkan URL ACS modem ke server ini.',
        ] },
        { code: 'curl http://127.0.0.1:7557/devices -o devices.json' },
        'Perangkat yang sudah ada tidak ditimpa. Preset dan provision GenieACS tidak ikut, buat ulang di menu Konfigurasi.',
      ] },
    ],
  },
  {
    id: 'pengguna', title: 'Pengguna', route: '/pengguna', admin: true, summary: 'Akun untuk masuk ke web ini.',
    sections: [
      { title: 'Menambah dan mengatur akun', body: [
        { steps: ['Isi nama, kata sandi minimal 10 karakter, dan peran.', 'Tekan **Tambah pengguna**.'] },
        'Buat satu akun per orang. Beri peran **operator** untuk teknisi dan **viewer** untuk yang hanya memantau.',
        { rows: [
          ['Ganti peran, Nonaktifkan, Ganti sandi', 'semua sesi akun itu berakhir'], ['Hapus', 'akun hilang permanen'],
        ] },
        'Akun Anda sendiri tidak bisa dihapus, dinonaktifkan, atau diturunkan perannya dari sini.',
      ] },
      { title: 'Akun terkunci', body: [
        'Lima kali salah kata sandi mengunci login selama 15 menit untuk kombinasi alamat IP dan nama pengguna itu. Tunggu, atau coba dari jaringan lain.',
      ] },
    ],
  },
  {
    id: 'tunnel', title: 'Cloudflare Tunnel', route: '/tunnel', admin: true, summary: 'Membuka web ini dari luar tanpa IP publik.',
    sections: [
      { title: 'Menghubungkan', body: [
        { steps: [
          'Ganti kata sandi bawaan semua akun. Tunnel ditolak selama masih ada yang memakainya.',
          'Di dashboard Cloudflare, buka **Networking > Tunnels** dan buat tunnel sampai muncul perintah pemasangan. Biarkan halaman itu terbuka.',
          'Salin perintahnya dengan ikon salin, lalu tempel di **Token tunnel**. Perintah itu tidak perlu dijalankan di server.',
          'Tekan **Hubungkan** dan tunggu status **Terhubung**.',
          'Kembali ke Cloudflare, tekan **Continue**, lalu tambahkan route **Published application** dengan Service URL yang tertulis di halaman ini.',
        ] },
        'Yang terbuka hanya web dan API. Port modem `7547` tidak ikut lewat tunnel.',
        '**Putuskan** mematikan tunnel tetapi menyimpan token. **Hapus token** mematikan dan menghapus token dari server.',
        { warn: 'Halaman login ACS jadi bisa dibuka siapa saja di internet. Pakai kata sandi kuat, dan sebaiknya tambahkan Cloudflare Access di depannya.' },
      ] },
      { title: 'Status dan masalah', body: [
        { rows: [
          ['Mengunduh cloudflared', 'pertama kali saja, butuh akses ke GitHub'], ['Menghubungkan', 'menunggu Cloudflare. Bila lama, periksa apakah server boleh keluar ke internet'],
          ['Gagal', 'baca pesan dan **Log cloudflared** di bawahnya. ACS mencoba lagi sendiri'], ['Terhubung, tetapi alamat tidak terbuka', 'periksa route dan Service URL di Cloudflare'],
        ] },
      ] },
    ],
  },
  {
    id: 'akun', title: 'Akun saya', route: '/akun', summary: 'Mengganti kata sandi dan memulihkan akses.',
    sections: [
      { title: 'Mengganti kata sandi', body: [
        'Isi kata sandi lama dan yang baru (minimal 10 karakter), lalu **Ganti sandi**. Semua sesi akun ini berakhir dan Anda diminta masuk lagi. Sesi juga berakhir sendiri setelah 7 hari tidak dipakai.',
      ] },
      { title: 'Lupa kata sandi admin', body: [
        'Jalankan di server sebagai root:',
        { code: "runuser -u native-acs -- sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --reset-admin'\nsystemctl restart native-acs" },
        'Akun `admin` kembali ke kata sandi bawaan `admin12345`.',
        { warn: 'Segera masuk dan ganti. Bila tunnel aktif, siapa pun bisa masuk dengan kata sandi bawaan itu.' },
      ] },
    ],
  },
  {
    id: 'server', title: 'Pasang di server', summary: 'Installer, port, dan alamat yang dipakai modem.',
    sections: [
      { title: 'Syarat dan cara pasang', body: [
        'Linux x86_64, ARM64, atau ARMv7 (misalnya STB dengan Armbian) yang memakai systemd, dengan akses ke GitHub. Jalankan sebagai root:',
        { code: 'curl -fsSL https://raw.githubusercontent.com/s4lfanet/native-acs-rust/main/deploy/install.sh | bash' },
        'Bila bukan root, ganti `| bash` dengan `| sudo bash`. Installer menampilkan alamat, kata sandi CWMP, dan token mesin. **Catat saat itu juga.** Aman dijalankan ulang: konfigurasi dan data tidak ditimpa.',
      ] },
      { title: 'Port dan firewall', body: [
        { rows: [
          ['TCP `7547`', 'dipakai modem (CWMP). Harus bisa dijangkau modem'],
          ['TCP `7549`', 'web ini dan API. Batasi hanya untuk alamat tepercaya, atau taruh di belakang reverse proxy TLS'],
        ] },
        { warn: 'Tanpa proxy TLS, kata sandi web dan akun CWMP lewat jaringan tanpa enkripsi. Jangan membuka port ini ke internet tanpa pembatasan.' },
      ] },
      { title: 'Lokasi berkas', body: [
        { rows: [
          ['Program', '`/opt/native-acs/bin/`'],
          ['Konfigurasi dan kunci', '`/etc/native-acs/native-acs.env`'],
          ['Database, cadangan, firmware', '`/var/lib/native-acs/`'],
        ] },
      ] },
      { title: 'Memeriksa layanan', body: [
        { code: 'systemctl status native-acs' },
        { code: 'journalctl -u native-acs -n 50' },
      ] },
    ],
  },
  {
    id: 'perawatan', title: 'Cadangan dan perawatan', summary: 'Mencadangkan, memulihkan, pindah server, dan mencopot.',
    sections: [
      { title: 'Membuat cadangan', body: [
        'Aman dijalankan saat layanan hidup (database SQLite). Tiga cadangan terbaru disimpan di folder itu:',
        { code: "runuser -u native-acs -- sh -c 'set -a; . /etc/native-acs/native-acs.env; /opt/native-acs/bin/native-acs --backup /var/lib/native-acs/backups'" },
        'Salin juga berkas cadangan **dan** `/etc/native-acs/native-acs.env` ke komputer lain. Tanpa kunci enkripsi di berkas itu, nilai rahasia di database tidak bisa dibuka.',
        'Pemakai PostgreSQL mencadangkan sendiri dengan `pg_dump`.',
      ] },
      { title: 'Memulihkan cadangan', body: [
        'Ganti `NAMA-CADANGAN.db` dengan berkas yang mau dipakai. Data setelah cadangan itu dibuat akan hilang.',
        { code: 'systemctl stop native-acs\ncd /var/lib/native-acs\nmkdir -p sebelum-pulih && mv acs.db* sebelum-pulih/\ninstall -o native-acs -g native-acs -m 600 backups/NAMA-CADANGAN.db acs.db\nsystemctl start native-acs' },
        'Periksa jumlah modem di **Dashboard**. Bila salah, hentikan layanan dan kembalikan isi folder `sebelum-pulih`.',
      ] },
      { title: 'Pindah ke server lain', body: [
        { steps: [
          'Pasang Native ACS di server baru.',
          'Hentikan layanan di kedua server.',
          'Salin `/etc/native-acs/` dan `/var/lib/native-acs/` dari server lama, lalu pastikan pemilik isi `/var/lib/native-acs/` adalah `native-acs`.',
          'Jalankan layanan di server baru.',
          'Bila alamat server berubah: nyalakan lagi server lama, jalankan **Operasi massal > Ganti URL ACS** di sana, tunggu semua modem pindah, lalu matikan. Sesuaikan juga **URL ACS untuk modem** di server baru.',
        ] },
      ] },
      { title: 'Mencopot', body: [
        'Data disimpan:',
        { code: '/opt/native-acs/bin/native-acs-uninstall' },
        'Hapus semuanya, termasuk database dan cadangan. Tidak bisa dibatalkan:',
        { code: '/opt/native-acs/bin/native-acs-uninstall --purge' },
      ] },
    ],
  },
  {
    id: 'integrasi', title: 'Integrasi aplikasi lain', summary: 'Menghubungkan Salfanet NMS, Salfanet Radius, dan aplikasi sendiri.',
    sections: [
      { title: 'Memilih jalur integrasi', body: [
        { rows: [
          ['Salfanet NMS', 'menu **Integrasi ACS** di NMS, pilih Native ACS, isi alamat `http://IP-SERVER:7549` dan token mesin'],
          ['Salfanet Radius, aplikasi GenieACS', 'NBI, lihat panduan **Pengaturan umum**'],
          ['Aplikasi buatan sendiri', 'REST API di `/api/v1` dengan token mesin'],
        ] },
      ] },
      { title: 'Token mesin', body: [
        'Tersimpan di server, bukan di web ini:',
        { code: 'grep ^ACS_INTERNAL_TOKEN= /etc/native-acs/native-acs.env' },
        { warn: 'Token ini setara admin penuh. Simpan hanya di server aplikasi, jangan di aplikasi HP, halaman web, atau grup chat.' },
      ] },
      { title: 'Contoh dan dokumentasi API', body: [
        { code: 'curl -H "Authorization: Bearer TOKEN" "http://IP-SERVER:7549/api/v1/devices?online=false&per_page=20"' },
        'Daftar endpoint, contoh perintah, dan kode galat ada di README GitHub `s4lfanet/native-acs-rust`, bagian **Integrasi**.',
      ] },
    ],
  },
  {
    id: 'masalah', title: 'Masalah yang sering terjadi', summary: 'Gejala, penyebab, dan langkah pemeriksaan.',
    sections: [
      { title: 'Modem tidak muncul di daftar', body: [
        { steps: [
          'Lihat Dashboard. Bila ada kartu **Modem yang ditolak masuk**, samakan akunnya.',
          'Periksa URL ACS di modem: diawali `http://`, port `7547`, bukan `7549`.',
          'Pastikan modem punya IP di WAN TR-069 dan ada rute ke server.',
          'Pastikan firewall server mengizinkan TCP `7547`.',
          'Periksa di server apakah ada koneksi masuk dari modem:',
        ] },
        { code: 'journalctl -u native-acs -f' },
      ] },
      { title: 'Modem Aktif berubah jadi Terlambat atau Offline', body: [
        'Biasanya jadwal Inform modem terlalu jarang, atau modem mati. Aktifkan aturan **Interval lapor (status realtime)** dengan nilai 300. Keterangan di bawah status menjelaskan hasil panggilan terakhir:',
        { rows: [
          ['tidak menjawab panggilan', 'modem mati, di balik NAT, atau portnya tertutup'], ['menolak akun panggilan', 'akun Connection Request berbeda'],
          ['alamat panggilan diblokir', 'alamat itu tidak diizinkan kebijakan server'], ['menerima panggilan, menunggu Inform', 'modem menjawab, tunggu sebentar'],
          ['akun panggilan belum diketahui', 'ACS belum tahu akun Connection Request modem itu'], ['membalas panggilan dengan error', 'modem menjawab tetapi menolak permintaannya'],
        ] },
        'Bila semua modem terbaca dengan IP router, lihat **Modem di balik NAT** pada panduan **Pengaturan umum**.',
      ] },
      { title: 'Redaman, PPPoE, atau WiFi kosong', body: [
        { steps: ['Buka modem dan tekan **Segarkan parameter**, tunggu tugasnya Selesai.', 'Cari nilainya di tab **Parameter**, misalnya `RXPower`.', 'Bila parameternya ada tetapi ringkasan tetap kosong, laporkan merek, model, firmware, dan path-nya di grup Telegram agar profilnya ditambah.', 'Bila parameternya tidak ada, modem memang tidak melaporkannya lewat TR-069.'] },
      ] },
      { title: 'Aturan provisioning tidak berjalan', body: [
        { list: [
          'Status masih **Uji coba**: tidak ada yang ditulis ke modem.',
          '**Tertahan**: isi variabelnya, atau tunggu ACS selesai membaca parameter modem.',
          '**Gagal**: modem menerima perintah tetapi nilainya tidak berubah, atau menolaknya. Lihat halaman Gangguan.',
          'Modem hanya diperiksa bila berstatus Aktif dan parameternya pernah terbaca.',
        ] },
      ] },
      { title: 'Web modem tidak terbuka', body: [
        { list: [
          'Komputer Anda harus punya rute ke IP modem itu.',
          'Akses web dari WAN harus sudah dibuka lewat aturan **Akses web remote (WAN)**.',
          'Nokia memakai https dengan sertifikat buatan sendiri, jadi browser menampilkan peringatan.',
          'Sebagian modem hanya membuka web di salah satu WAN. Coba IP WAN di tab Ringkasan dan IP di kepala halaman.',
        ] },
      ] },
      { title: 'Tidak bisa masuk', body: [
        { list: ['Salah lima kali: tunggu 15 menit.', 'Lupa kata sandi: lihat panduan **Akun saya**.', '"Server belum bisa dihubungi": periksa `systemctl status native-acs`.'] },
      ] },
      { title: 'Meminta bantuan', body: [
        'Sertakan versi ACS (menu pengguna di kanan atas), merek, model dan firmware modem, serta kode di halaman Gangguan. Tutupi token, kata sandi, dan akun PPPoE pada tangkapan layar. Tautan grup Telegram ada di bagian bawah menu samping.',
      ] },
    ],
  },
  {
    id: 'istilah', title: 'Istilah', summary: 'Arti singkatan yang dipakai di aplikasi ini.',
    sections: [
      { title: 'Daftar istilah', body: [
        { rows: [
          ['ACS', 'server yang mengatur modem dari jauh, yaitu aplikasi ini'], ['TR-069, CWMP', 'bahasa yang dipakai modem dan ACS'], ['CPE, ONT, ONU', 'modem di rumah pelanggan'],
          ['Inform', 'laporan modem ke ACS'], ['Connection Request', 'panggilan ACS agar modem segera melapor'], ['Parameter, path', 'nama satu pengaturan modem, misalnya `InternetGatewayDevice.DeviceInfo.UpTime`'],
          ['TR-098, TR-181', 'dua susunan parameter: diawali `InternetGatewayDevice` atau `Device`'], ['OUI, Product class', 'kode pabrik dan kode model'],
          ['Fault', 'penolakan dari modem beserta kodenya'], ['NBI', 'pintu untuk aplikasi lain, meniru GenieACS'], ['RX, TX', 'daya optik yang diterima dan dipancarkan modem, dalam dBm'],
        ] },
      ] },
    ],
  },
];

/** Topik untuk alamat halaman; halaman satu modem punya topik sendiri. */
export function topicFor(path: string): Topic {
  if (path.startsWith('/perangkat/')) return TOPICS.find((t) => t.id === 'detail')!;
  return TOPICS.find((t) => t.route === path) ?? TOPICS[0];
}

const words = (b: Block): string => typeof b === 'string' ? b
  : 'steps' in b ? b.steps.join(' ') : 'list' in b ? b.list.join(' ') : 'rows' in b ? b.rows.flat().join(' ') : 'warn' in b ? b.warn : b.code;
const plain = (s: string) => s.replace(/\*\*|`/g, '').toLowerCase();
const INDEX = TOPICS.map((topic) => ({ topic, sections: topic.sections.map((section) => ({ section, text: plain([topic.title, section.title, ...section.body.map(words)].join(' ')) })) }));

/** Bagian yang memuat semua kata pencarian, dikelompokkan per topik. */
export function searchGuide(query: string) {
  const need = plain(query).split(/\s+/).filter(Boolean);
  return INDEX.map(({ topic, sections }) => ({ topic, sections: sections.filter((s) => need.every((w) => s.text.includes(w))).map((s) => s.section) })).filter((r) => r.sections.length);
}
