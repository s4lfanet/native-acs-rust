# Uji responsif

Chrome headless (Playwright) terhadap binari nyata dengan data tiruan (64 modem buatan dan satu modem CWMP tiruan).

Diperiksa otomatis di halaman masuk dan 20 layar atau tab: gulir horizontal, elemen keluar layar, teks tombol terpotong, error halaman.

| Viewport | Terang | Gelap |
|---|---|---|
| 320×568, 360×800, 375×812, 412×915, 430×932 | lulus | lulus |
| 390×844 | lulus, dilihat | lulus, dilihat sebagian |
| 768×1024, 1024×768 | lulus | lulus |
| 820×1180 | lulus, laci dilihat | lulus |
| 1280×720, 1536×864, 1920×1080 | lulus | lulus |
| 1366×768 | lulus, dilihat sebagian | lulus |
| 1440×900 | lulus, dilihat | lulus, dilihat sebagian |
| 2560×1440 | lulus, dasbor dilihat | lulus |
| 683×384 (setara zoom 200%) | lulus (dasbor) | tidak diuji |

Tambahan: sidebar terbuka di 1024px dan ciut di 1440px (10 layar), layar setinggi 480px, teks tanpa spasi 60 huruf, pesan fault panjang.

"Dilihat" berarti tangkapan layar diperiksa mata; baris lain hanya pemeriksaan otomatis.

**Belum diuji:** HP fisik, Safari/iOS, Firefox, papan ketik virtual, pembaca layar.

Tangkapan layar ada di `docs/frontend/screenshots/` (data tiruan).
