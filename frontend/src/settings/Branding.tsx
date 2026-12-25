import { useState, type ChangeEvent, type FormEvent } from 'react';
import { api } from '../api';
import { setBranding, useBranding, type Branding as Saved } from '../branding';
import { Card, Field } from '../ui';

const SIDE = 640;
/** Batas panjang data URL; di bawah batas 256 KB di server. */
const MAX_URL = 340_000;

/** Buang pinggiran kosong (transparan atau warna polos) supaya logonya sendiri yang tampil besar. */
function trim(img: ImageBitmap) {
  const canvas = document.createElement('canvas');
  const scale = Math.min(1, 1600 / Math.max(img.width, img.height));
  const w = (canvas.width = Math.max(1, Math.round(img.width * scale)));
  const h = (canvas.height = Math.max(1, Math.round(img.height * scale)));
  const ctx = canvas.getContext('2d', { willReadFrequently: true })!;
  ctx.drawImage(img, 0, 0, w, h);
  const px = ctx.getImageData(0, 0, w, h).data;
  // Warna latar diambil dari piksel kiri atas.
  const blank = (i: number) => (px[3] < 16 ? px[i + 3] < 16 : [0, 1, 2, 3].every((c) => Math.abs(px[i + c] - px[c]) <= 12));
  let left = w, top = h, right = -1, bottom = -1;
  for (let y = 0; y < h; y++) for (let x = 0; x < w; x++) {
    if (blank((y * w + x) * 4)) continue;
    left = Math.min(left, x); right = Math.max(right, x); top = Math.min(top, y); bottom = y;
  }
  return right < 0 ? { canvas, x: 0, y: 0, w, h } : { canvas, x: left, y: top, w: right - left + 1, h: bottom - top + 1 };
}

/** Potong dan perkecil di browser supaya berkas sebesar apa pun tetap ringan disimpan. */
async function shrink(file: File) {
  const cut = trim(await createImageBitmap(file));
  for (let side = SIDE; ; side = Math.round(side * 0.75)) {
    const scale = Math.min(1, side / Math.max(cut.w, cut.h));
    const canvas = document.createElement('canvas');
    canvas.width = Math.max(1, Math.round(cut.w * scale));
    canvas.height = Math.max(1, Math.round(cut.h * scale));
    canvas.getContext('2d')!.drawImage(cut.canvas, cut.x, cut.y, cut.w, cut.h, 0, 0, canvas.width, canvas.height);
    const url = canvas.toDataURL('image/png');
    if (url.length <= MAX_URL || side <= 128) return url;
  }
}

export default function Branding() {
  const saved = useBranding();
  // `null` = belum diubah pengguna.
  const [company, setCompany] = useState<string | null>(null);
  const [logo, setLogo] = useState<string | null>(null);
  const [note, setNote] = useState<{ text: string; tone: string } | null>(null);
  const shown = logo ?? saved.logo;
  const dirty = (company !== null && company.trim() !== saved.company) || (logo !== null && logo !== saved.logo);
  const pick = async (e: ChangeEvent<HTMLInputElement>) => {
    const input = e.target, file = input.files?.[0];
    if (!file) return;
    try { setLogo(await shrink(file)); setNote(null); } catch { setNote({ text: 'Berkas itu bukan gambar PNG, JPG, atau WebP', tone: 'bad' }); }
    input.value = '';
  };
  const submit = async (e: FormEvent) => {
    e.preventDefault();
    try {
      setBranding(await api<Saved>('/settings/branding', { method: 'PUT', body: { company: company ?? undefined, logo: logo ?? undefined } }));
      setCompany(null); setLogo(null);
      setNote({ text: 'Identitas disimpan', tone: 'ok' });
    } catch (err) { setNote({ text: (err as Error).message, tone: 'bad' }); }
  };
  return (
    <Card title="Identitas perusahaan">
      <form onSubmit={submit}>
        <div className="fields">
          <Field label="Nama perusahaan"><input maxLength={40} placeholder="Native ACS" value={company ?? saved.company} onChange={(e) => { setCompany(e.target.value); setNote(null); }} /></Field>
          <Field label="Logo (PNG, JPG, atau WebP)"><input type="file" accept="image/png,image/jpeg,image/webp" onChange={pick} /></Field>
        </div>
        {shown && <p><img className="logo-preview" src={shown} alt="Pratinjau logo" /></p>}
        <div className="actions">
          {shown && <button type="button" className="btn" onClick={() => { setLogo(''); setNote(null); }}>Hapus logo</button>}
          <button type="submit" className="btn primary" disabled={!dirty}>Simpan</button>
        </div>
        {dirty && <p className="msg warn" role="status">Ada perubahan yang belum disimpan.</p>}
        {!dirty && note && <p className={'msg ' + note.tone} role="status">{note.text}</p>}
        {dirty && note?.tone === 'bad' && <p className="msg bad" role="alert">{note.text}</p>}
      </form>
    </Card>
  );
}
