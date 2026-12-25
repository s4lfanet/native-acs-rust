import { useState, type FormEvent, type ReactNode } from 'react';
import { api, useLoad } from '../api';
import { Badge, Card, Field, Loading, PageHead } from '../ui';

type Settings = {
  enabled: boolean; token_set: boolean; chats: string; actions: boolean; alert_minutes: number; fault_threshold: number;
  ai_enabled: boolean; provider: string; key_set: boolean; model: string; base_url: string; daily_limit: number; max_tokens: number; extra_prompt: string;
  alert_chats: string; redaman_limit: number; redaman_good: number; redaman_floor: number;
  list_redaman: number; list_offline: number; list_cari: number; list_fault: number; help_footer: string;
};
type Note = { text: string; tone: string } | null;

const load = () => api<Settings>('/bot');

/** Simpan sebagian isian; server menjawab pengaturan terbaru tanpa token/API key. */
function useSave(done: (s: Settings) => void) {
  const [note, setNote] = useState<Note>(null);
  const [busy, setBusy] = useState(false);
  const run = async (job: () => Promise<string>) => {
    setBusy(true); setNote(null);
    try { setNote({ text: await job(), tone: 'ok' }); } catch (e) { setNote({ text: (e as Error).message, tone: 'bad' }); }
    setBusy(false);
  };
  const save = (body: object) => run(async () => { done(await api<Settings>('/bot', { method: 'PUT', body })); return 'Disimpan'; });
  return { note, busy, run, save };
}

const Message = ({ note }: { note: Note }) => note && <p className={'msg ' + note.tone} role="status">{note.text}</p>;
const Toggle = ({ on, set, children }: { on: boolean; set: (v: boolean) => void; children: ReactNode }) => (
  <label className="check"><input type="checkbox" checked={on} onChange={(e) => set(e.target.checked)} />{children}</label>
);

function Page({ title, sub, form }: { title: string; sub: string; form: (s: Settings, saved: (s: Settings) => void) => ReactNode }) {
  const { data, error, reload } = useLoad(load, []);
  const [next, setNext] = useState<Settings | null>(null);
  const s = next ?? data;
  return (
    <>
      <PageHead title={title} sub={sub} />
      {!s ? <Loading error={error} retry={reload} /> : <div className="stack bot">{form(s, setNext)}</div>}
    </>
  );
}

export function TelegramPage() {
  return <Page title="Bot Telegram" sub="Cek modem dan terima peringatan lewat Telegram" form={(s, saved) => <TelegramForm s={s} saved={saved} />} />;
}

// Kolom angka: [kunci, label, minimum, maksimum]
const NUMBERS = [
  ['redaman_limit', 'Redaman lemah di bawah (dBm)', -100, 0], ['redaman_good', 'Redaman bagus di atas (dBm)', -100, 0], ['redaman_floor', 'Abaikan RX di bawah (dBm)', -100, 0],
  ['list_redaman', 'Baris maksimal /redaman', 1, 100], ['list_offline', 'Baris maksimal /offline', 1, 100], ['list_cari', 'Baris maksimal /cari', 1, 100], ['list_fault', 'Baris maksimal /fault', 1, 100],
] as const;

function TelegramForm({ s, saved }: { s: Settings; saved: (s: Settings) => void }) {
  const [v, setV] = useState({ enabled: s.enabled, token: '', chats: s.chats, actions: s.actions, alert_chats: s.alert_chats, alert_minutes: String(s.alert_minutes), fault_threshold: String(s.fault_threshold), help_footer: s.help_footer });
  const [nums, setNums] = useState(() => Object.fromEntries(NUMBERS.map(([k]) => [k, String(s[k])])));
  const set = (p: Partial<typeof v>) => setV({ ...v, ...p });
  const { note, busy, run, save } = useSave((n) => { saved(n); setV((old) => ({ ...old, token: '' })); });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save({ ...v, alert_minutes: Number(v.alert_minutes), fault_threshold: Number(v.fault_threshold), ...Object.fromEntries(Object.entries(nums).map(([k, n]) => [k, Number(n)])) });
  };
  return (
    <>
      <p className="chips" role="status">
        <Badge kind={!s.enabled ? '' : s.token_set && s.chats ? 'active' : 'stale'}>{!s.enabled ? 'Telegram nonaktif' : !s.token_set ? 'Token belum diisi' : !s.chats ? 'Belum ada Chat ID' : 'Telegram aktif'}</Badge>
        <Badge kind={s.ai_enabled ? 'active' : ''}>{s.ai_enabled ? 'AI aktif' : 'AI nonaktif'}</Badge>
      </p>
      <form onSubmit={submit}>
        <Card title="Bot Telegram">
          <Toggle on={v.enabled} set={(enabled) => set({ enabled })}>Bot aktif</Toggle>
          <div className="fields">
            <Field label={'Token bot' + (s.token_set ? ' (tersimpan, kosongkan bila tidak diganti)' : ' dari @BotFather')}><input type="password" autoComplete="off" value={v.token} onChange={(e) => set({ token: e.target.value })} /></Field>
            <Field label="Chat ID yang diizinkan (pisahkan dengan koma)"><input className="mono" value={v.chats} onChange={(e) => set({ chats: e.target.value })} /></Field>
            <Field label="Penerima peringatan (kosong = sama dengan di atas)"><input className="mono" value={v.alert_chats} onChange={(e) => set({ alert_chats: e.target.value })} /></Field>
            <Field label="Cek peringatan fault tiap (menit, 0 = mati)"><input type="number" min={0} max={1440} required value={v.alert_minutes} onChange={(e) => set({ alert_minutes: e.target.value })} /></Field>
            <Field label="Peringatkan bila fault lebih dari"><input type="number" min={0} required value={v.fault_threshold} onChange={(e) => set({ fault_threshold: e.target.value })} /></Field>
          </div>
          <Toggle on={v.actions} set={(actions) => set({ actions })}>Izinkan aksi: ambil data terbaru dan restart modem</Toggle>
        </Card>
        <Card title="Isi jawaban bot">
          <div className="fields">
            {NUMBERS.map(([k, label, min, max]) => <Field key={k} label={label}><input type="number" step="any" min={min} max={max} required value={nums[k]} onChange={(e) => setNums({ ...nums, [k]: e.target.value })} /></Field>)}
          </div>
          <Field label="Teks tambahan di /help (mis. kontak admin)"><input maxLength={500} value={v.help_footer} onChange={(e) => set({ help_footer: e.target.value })} /></Field>
        </Card>
        <div className="actions">
          <button type="button" className="btn" disabled={busy || !s.token_set} onClick={() => run(async () => { await api('/bot/test', { method: 'POST', body: {} }); return 'Pesan uji terkirim'; })}>Kirim pesan uji</button>
          <button type="submit" className="btn primary" disabled={busy}>Simpan</button>
        </div>
        <Message note={note} />
      </form>
      <Card title="Cara memasang">
        <ol>
          <li>Buat bot di <strong>@BotFather</strong>, lalu tempel tokennya di atas, centang <strong>Bot aktif</strong>, dan simpan.</li>
          <li>Kirim <code>/id</code> ke bot Anda. Tunggu sampai sekitar 30 detik.</li>
          <li>Masukkan angka Chat ID ke kolom di atas, simpan, lalu kirim <code>/help</code>.</li>
        </ol>
      </Card>
    </>
  );
}

export function AiPage() {
  return <Page title="Asisten AI" sub="Tanya kondisi modem dengan bahasa biasa; hanya membaca data" form={(s, saved) => <AiForm s={s} saved={saved} />} />;
}

// Memilih penyedia mengisi model contoh; alamat bawaan diurus server.
const PROVIDERS = [
  { id: 'anthropic', name: 'Claude (Anthropic)', model: 'claude-sonnet-5-6', key: 'https://console.anthropic.com/settings/keys' },
  { id: 'openai', name: 'OpenAI', model: 'gpt-4o-mini', key: 'https://platform.openai.com/api-keys' },
  { id: 'gemini', name: 'Google Gemini', model: 'gemini-3.8-flash', key: 'https://aistudio.google.com/apikey' },
  { id: 'openrouter', name: 'OpenRouter', model: 'anthropic/claude-sonnet-4.5', key: 'https://openrouter.ai/keys' },
  { id: 'ollama', name: 'Ollama (lokal, tanpa key)', model: 'qwen2.5:7b', key: '' },
  { id: 'custom', name: 'Lainnya (format OpenAI)', model: '', key: '' },
];

function AiForm({ s, saved }: { s: Settings; saved: (s: Settings) => void }) {
  const [v, setV] = useState({ ai_enabled: s.ai_enabled, provider: s.provider, key: '', model: s.model, base_url: s.base_url, daily_limit: String(s.daily_limit), max_tokens: String(s.max_tokens), extra_prompt: s.extra_prompt });
  const set = (p: Partial<typeof v>) => setV({ ...v, ...p });
  const { note, busy, run, save } = useSave((n) => { saved(n); setV((old) => ({ ...old, key: '' })); });
  const ask = useSave(() => {});
  const [question, setQuestion] = useState('');
  const [answer, setAnswer] = useState('');
  const preset = PROVIDERS.find((p) => p.id === v.provider);
  const keyKept = s.key_set && v.provider === s.provider && v.base_url === s.base_url;
  const submit = (e: FormEvent) => { e.preventDefault(); save({ ...v, daily_limit: Number(v.daily_limit), max_tokens: Number(v.max_tokens) }); };
  const send = (e: FormEvent) => {
    e.preventDefault();
    setAnswer('');
    ask.run(async () => { setAnswer((await api<{ answer: string }>('/bot/ask', { method: 'POST', body: { question } })).answer); return 'Selesai'; });
  };
  return (
    <>
      <Card title="Koneksi AI">
        <form onSubmit={submit}>
          <Toggle on={v.ai_enabled} set={(ai_enabled) => set({ ai_enabled })}>Asisten AI aktif</Toggle>
          <div className="fields">
            <Field label="Penyedia"><select value={v.provider} onChange={(e) => set({ provider: e.target.value, model: PROVIDERS.find((p) => p.id === e.target.value)?.model ?? '', base_url: '', key: '' })}>{PROVIDERS.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select></Field>
            <Field label={'API key' + (keyKept ? ' (tersimpan, kosongkan bila tidak diganti)' : '')}><input type="password" autoComplete="off" value={v.key} onChange={(e) => set({ key: e.target.value })} /></Field>
            <Field label="Model"><input className="mono" required value={v.model} onChange={(e) => set({ model: e.target.value })} /></Field>
            <Field label="Base URL (kosong = bawaan penyedia)"><input className="mono" value={v.base_url} onChange={(e) => set({ base_url: e.target.value })} /></Field>
            <Field label="Batas pertanyaan per hari"><input type="number" min={0} max={10000} required value={v.daily_limit} onChange={(e) => set({ daily_limit: e.target.value })} /></Field>
            <Field label="Panjang jawaban maksimal (token)"><input type="number" min={200} max={8000} required value={v.max_tokens} onChange={(e) => set({ max_tokens: e.target.value })} /></Field>
          </div>
          {preset?.key && <p><a href={preset.key} target="_blank" rel="noopener noreferrer">Buat API key {preset.name}</a></p>}
          {s.key_set && !keyKept && <p className="msg warn">Penyedia atau alamat diganti: isi API key yang baru.</p>}
          <Field label="Instruksi tambahan (opsional)"><textarea rows={3} maxLength={1000} value={v.extra_prompt} onChange={(e) => set({ extra_prompt: e.target.value })} /></Field>
          <p className="muted">Data modem yang dibaca asisten (nama PPPoE, IP, SSID, redaman) dikirim ke penyedia AI. Sandi dan kunci tidak ikut dikirim.</p>
          <div className="actions">
            <button type="button" className="btn" disabled={busy} onClick={() => run(async () => { const r = await api<{ ms: number }>('/bot/ai-test', { method: 'POST', body: {} }); return `Koneksi berhasil (${r.ms} ms)`; })}>Tes koneksi</button>
            <button type="submit" className="btn primary" disabled={busy}>Simpan</button>
          </div>
          <p className="muted">Tes memakai pengaturan yang sudah disimpan.</p>
          <Message note={note} />
        </form>
      </Card>
      <Card title="Coba tanya">
        <form onSubmit={send}>
          <Field label="Pertanyaan"><input maxLength={500} required minLength={3} placeholder="Modem mana yang redamannya paling buruk?" value={question} onChange={(e) => setQuestion(e.target.value)} /></Field>
          <div className="actions"><button type="submit" className="btn primary" disabled={ask.busy || !s.ai_enabled}>{ask.busy ? 'Menunggu jawaban…' : 'Tanya'}</button></div>
          {ask.note?.tone === 'bad' && <Message note={ask.note} />}
          {answer && <p style={{ whiteSpace: 'pre-wrap' }} role="status">{answer}</p>}
        </form>
      </Card>
    </>
  );
}
