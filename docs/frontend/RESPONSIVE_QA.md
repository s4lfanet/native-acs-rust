# Uji responsif

Chrome headless (Playwright) terhadap binari nyata dengan data tiruan (64 modem buatan dan satu modem CWMP tiruan).

Diperiksa otomatis di semua 19 layar/tab: gulir horizontal, elemen keluar layar, teks tombol terpotong, error halaman.

| Viewport | Terang | Gelap |
|---|---|---|
| 390×844 | lulus, dilihat | lulus, dilihat |
| 1366×768 | lulus, dilihat | lulus (Ringkasan, Parameter, Detail) |
| 320×568 | lulus | lulus (3 layar) |
| 360×800, 375×812, 412×915, 430×932 | lulus | tidak diuji |
| 768×1024, 820×1180, 1024×768 | lulus | tidak diuji |
| 1280×720, 1440×900, 1536×864, 1920×1080, 2560×1440 | lulus | tidak diuji |
| 683×384 (setara zoom 200%) | - | lulus (3 layar) |

“Dilihat” berarti tangkapan layar diperiksa mata; baris lain hanya pemeriksaan otomatis.

**Belum diuji:** HP fisik, Safari/iOS, Firefox, papan ketik virtual, pembaca layar.

Tangkapan layar ada di `docs/frontend/screenshots/`.
