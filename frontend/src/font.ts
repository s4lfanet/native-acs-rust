import inter from '@fontsource-variable/inter/files/inter-latin-wght-normal.woff2?inline';

/* Rust menanam berkas font satu per satu dan CSP menolak font `data:`, jadi Inter dibawa di dalam
   app.js lalu didaftarkan dari memori. Bila gagal, IBM Plex Sans (berkas font yang sudah ada) dipakai. */
export async function loadInter() {
  try {
    const bytes = Uint8Array.from(atob(inter.slice(inter.indexOf(',') + 1)), (c) => c.charCodeAt(0));
    document.fonts.add(await new FontFace('Inter Variable', bytes, { weight: '100 900' }).load());
  } catch { /* fon cadangan */ }
}
