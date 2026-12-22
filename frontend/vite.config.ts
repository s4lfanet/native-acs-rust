import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// Nama berkas tetap (tanpa hash) karena Rust menanamkannya satu per satu; respons memakai no-store.
/** Browser menahan gambar pertama sampai tema dan font terpasang (CSP melarang skrip inline). */
const blockRender = {
  name: 'block-render',
  transformIndexHtml: { order: 'post' as const, handler: (html: string) => html.replace('<script type="module"', '<script type="module" blocking="render"') },
};

export default defineConfig({
  plugins: [react(), blockRender],
  server: { proxy: { '/api': process.env.ACS_API || 'http://127.0.0.1:7549' } },
  build: {
    assetsInlineLimit: 0,
    modulePreload: false,
    rollupOptions: { output: { entryFileNames: 'assets/app.js', assetFileNames: 'assets/[name][extname]' } },
  },
});
