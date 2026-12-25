import { useState, type FormEvent, type ReactNode } from 'react';
import { api, useLoad } from '../api';
import { Card, Field, Loading, PageHead } from '../ui';

type Settings = {
  enabled: boolean; token_set: boolean; chats: string; actions: boolean; alert_minutes: number; fault_threshold: number;
  ai_enabled: boolean; provider: string; key_set: boolean; model: string; base_url: string; daily_limit: number;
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

function TelegramForm({ s, saved }: { s: Settings; saved: (s: Settings) => void }) {
  const [v, setV] = useState({ enabled: s.enabled, token: '', chats: s.chats, actions: s.actions, alert_minutes: String(s.alert_minutes), fault_threshold: String(s.fault_threshold) });
  const set = (p: Partial<typeof v>) => setV({ ...v, ...p });
  const { note, busy, run, save } = useSave((n) => { saved(n); setV((old) => ({ ...old, token: '' })); });
  const submit = (e: FormEvent) => {
    e.preventDefault();
    save({ ...v, alert_minutes: Number(v.alert_minutes), fault_threshold: Number(v.fault_threshold) });
  };
  return (
    <>
      <Card title="Pengaturan bot">
        <form onSubmit={submit}>
          <Toggle on={v.enabled} set={(enabled) => set({ enabled })}>Bot aktif</Toggle>
          <div className="fields">
            <Field label={'Token bot' + (s.token_set ? ' (tersimpan, kosongkan bila tidak diganti)' : ' dari @BotFather')}><input type="password" autoComplete="off" value={v.token} onChange={(e) => set({ token: e.target.value })} /></Field>
            <Field label="Chat ID yang diizinkan (pisahkan dengan koma)"><input className="mono" inputMode="text" value={v.chats} onChange={(e) => set({ chats: e.target.value })} /></Field>
            <Field label="Cek peringatan fault tiap (menit, 0 = mati)"><input type="number" min={0} max={1440} required value={v.alert_minutes} onChange={(e) => set({ alert_minutes: e.target.value })} /></Field>
            <Field label="Peringatkan bila fault lebih dari"><input type="number" min={0} required value={v.fault_threshold} onChange={(e) => set({ fault_threshold: e.target.value })} /></Field>
          </div>
          <Toggle on={v.actions} set={(actions) => set({ actions })}>Izinkan aksi: ambil data terbaru dan restart modem</Toggle>
          <div className="actions">
            <button type="button" className="btn" disabled={busy || !s.token_set} onClick={() => run(async () => { await api('/bot/test', { method: 'POST', body: {} }); return 'Pesan uji terkirim'; })}>Kirim pesan uji</button>
            <button type="submit" className="btn primary" disabled={busy}>Simpan</button>
          </div>
          <Message note={note} />
        </form>
      </Card>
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

const PROVIDERS = [['anthropic', 'Anthropic (Claude)'], ['openai', 'OpenAI'], ['openrouter', 'OpenRouter'], ['custom', 'Lainnya (format OpenAI)']];

function AiForm({ s, saved }: { s: Settings; saved: (s: Settings) => void }) {
  const [v, setV] = useState({ ai_enabled: s.ai_enabled, provider: s.provider, key: '', model: s.model, base_url: s.base_url, daily_limit: String(s.daily_limit) });
  const set = (p: Partial<typeof v>) => setV({ ...v, ...p });
  const { note, busy, save } = useSave((n) => { saved(n); setV((old) => ({ ...old, key: '' })); });
  const ask = useSave(() => {});
  const [question, setQuestion] = useState('');
  const [answer, setAnswer] = useState('');
  const submit = (e: FormEvent) => { e.preventDefault(); save({ ...v, daily_limit: Number(v.daily_limit) }); };
  const send = (e: FormEvent) => {
    e.preventDefault();
    setAnswer('');
    ask.run(async () => { setAnswer((await api<{ answer: string }>('/bot/ask', { method: 'POST', body: { question } })).answer); return 'Selesai'; });
  };
  return (
    <>
      <Card title="Pengaturan asisten">
        <form onSubmit={submit}>
          <Toggle on={v.ai_enabled} set={(ai_enabled) => set({ ai_enabled })}>Asisten AI aktif</Toggle>
          <div className="fields">
            <Field label="Penyedia"><select value={v.provider} onChange={(e) => set({ provider: e.target.value })}>{PROVIDERS.map(([id, name]) => <option key={id} value={id}>{name}</option>)}</select></Field>
            <Field label={'API key' + (s.key_set ? ' (tersimpan, kosongkan bila tidak diganti)' : '')}><input type="password" autoComplete="off" value={v.key} onChange={(e) => set({ key: e.target.value })} /></Field>
            <Field label="Model"><input className="mono" required value={v.model} onChange={(e) => set({ model: e.target.value })} /></Field>
            <Field label="Base URL (kosong = bawaan penyedia)"><input className="mono" value={v.base_url} onChange={(e) => set({ base_url: e.target.value })} /></Field>
            <Field label="Batas pertanyaan per hari"><input type="number" min={0} max={10000} required value={v.daily_limit} onChange={(e) => set({ daily_limit: e.target.value })} /></Field>
          </div>
          <p className="muted">Data modem yang dibaca asisten (nama PPPoE, IP, SSID, redaman) dikirim ke penyedia AI. Sandi dan kunci tidak ikut dikirim.</p>
          <div className="actions"><button type="submit" className="btn primary" disabled={busy}>Simpan</button></div>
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
