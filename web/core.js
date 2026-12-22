export const $ = (s) => document.querySelector(s);
export function el(tag, attrs, ...kids) {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs || {})) {
    if (v == null || v === false) continue;
    if (k === 'class') e.className = v;
    else if (k.startsWith('on')) e.addEventListener(k.slice(2), v);
    else e.setAttribute(k, v === true ? '' : v);
  }
  for (const c of kids.flat()) if (c != null && c !== false) e.append(c);
  return e;
}
export const store = {
  get(s, k) { try { return window[s].getItem(k); } catch { return null; } },
  set(s, k, v) { try { window[s].setItem(k, v); } catch { /* penyimpanan diblokir */ } },
  del(s, k) { try { window[s].removeItem(k); } catch { /* penyimpanan diblokir */ } },
};

export const session = { token: store.get('sessionStorage', 'acs_token') || '', me: null };
export const isAdmin = () => session.me && session.me.role === 'admin';
export const canOperate = () => session.me && session.me.role !== 'viewer';
export const redraw = () => dispatchEvent(new Event('acs:render'));

export async function api(path, { method = 'GET', body } = {}) {
  const r = await fetch('/api/v1' + path, {
    method,
    headers: { Authorization: 'Bearer ' + session.token, 'Content-Type': 'application/json' },
    body: body ? JSON.stringify(body) : undefined,
  });
  if (r.status === 401) {
    await signOut(true);
    throw new Error('Sesi berakhir, silakan masuk lagi');
  }
  const text = await r.text();
  let json = null;
  try { json = text ? JSON.parse(text) : null; } catch { /* bukan JSON */ }
  if (!r.ok) throw new Error((json && (json.error || json.message)) || 'HTTP ' + r.status);
  return json;
}

/* ---------- waktu: API mengirim UTC tanpa zona; tampilkan di zona perangkat (mis. WIB) ---------- */
function parseTime(v) {
  if (!v) return null;
  let s = String(v).replace(' ', 'T');
  if (!/(Z|[+-]\d\d:?\d\d)$/.test(s)) s += 'Z';
  const d = new Date(s);
  return Number.isNaN(d.getTime()) ? null : d;
}
const clock = new Intl.DateTimeFormat('id-ID', { day: 'numeric', month: 'short', year: 'numeric', hour: '2-digit', minute: '2-digit', timeZoneName: 'short' });
function ago(d) {
  const s = Math.max(0, (Date.now() - d.getTime()) / 1000);
  if (s < 60) return 'baru saja';
  if (s < 3600) return Math.floor(s / 60) + ' menit lalu';
  if (s < 86400) return Math.floor(s / 3600) + ' jam lalu';
  return Math.floor(s / 86400) + ' hari lalu';
}
export function when(v) {
  const d = parseTime(v);
  return d ? el('time', { datetime: d.toISOString(), title: clock.format(d) }, ago(d)) : '-';
}
export const exact = (v) => { const d = parseTime(v); return d ? clock.format(d) : '-'; };
export const val = (v) => (v == null || v === '' ? '-' : String(v));

/* ---------- komponen ---------- */
export const PRESENCE = { active: 'Aktif', stale: 'Lama diam', offline: 'Offline' };
export const STATUS = { queued: 'Antre', running: 'Berjalan', waiting_transfer: 'Menunggu transfer', completed: 'Selesai', failed: 'Gagal', unknown: 'Tidak pasti', cancelled: 'Dibatalkan', expired: 'Kedaluwarsa' };
export const state = (key, label, cls) => el('span', { class: 'state ' + (cls || '') }, el('span', { class: 'dot ' + key, 'aria-hidden': 'true' }), label);
export const field = (label, control) => el('label', { class: 'field' }, label, control);
export const select = (options, value, attrs) => {
  const s = el('select', attrs, options.map(([v, l]) => el('option', { value: v }, l)));
  s.value = value;
  return s;
};
export const empty = (text) => el('div', { class: 'empty' }, text);
export function list(items, emptyText) {
  return items.length ? el('ul', { class: 'rows' }, items.map((i) => el('li', {}, i))) : empty(emptyText);
}
export function pager(page, total, per, go) {
  const pages = Math.max(1, Math.ceil(total / per));
  return el('div', { class: 'pager' },
    el('span', { class: 'note' }, total ? `${(page - 1) * per + 1}–${Math.min(page * per, total)} dari ${total}` : '0 data'),
    el('button', { type: 'button', disabled: page <= 1, onclick: () => go(page - 1) }, 'Sebelumnya'),
    el('button', { type: 'button', disabled: page >= pages, onclick: () => go(page + 1) }, 'Berikutnya'));
}
/* Dialog pengganti confirm()/prompt(): kata sandi tidak pernah tampil terang. */
export function ask({ title, text, fields = [], ok = 'Lanjutkan', danger = false }) {
  return new Promise((resolve) => {
    const dlg = $('#dlg');
    const inputs = fields.map((f) => el('input', { type: f.type || 'text', name: f.name, required: true, autocomplete: f.autocomplete || 'off', minlength: f.min }));
    let answer = null;
    const form = el('form', { onsubmit: (e) => { e.preventDefault(); answer = Object.fromEntries(inputs.map((i) => [i.name, i.value])); dlg.close(); } },
      el('h2', {}, title), text ? el('p', {}, text) : null,
      fields.map((f, i) => field(f.label, inputs[i])),
      el('div', { class: 'end' },
        el('button', { type: 'button', onclick: () => dlg.close() }, 'Batal'),
        el('button', { type: 'submit', class: danger ? 'danger' : 'primary' }, ok)));
    dlg.replaceChildren(form);
    dlg.addEventListener('close', () => { dlg.replaceChildren(); resolve(answer); }, { once: true });
    dlg.showModal();
  });
}
export function status() {
  const node = el('p', { class: 'msg note', role: 'status' });
  node.say = (t, kind) => { node.className = 'msg ' + (kind || 'note'); node.textContent = t; };
  return node;
}

/* ---------- alamat: #/halaman/kunci?filter ---------- */
export function route() {
  const [path, query] = location.hash.replace(/^#\/?/, '').split('?');
  const [page, ...rest] = path.split('/');
  let key = '';
  try { key = decodeURIComponent(rest.join('/')); } catch { /* alamat rusak */ }
  return { page, key, q: new URLSearchParams(query || '') };
}
export function go(page, params) {
  const q = new URLSearchParams(Object.entries(params || {}).filter(([, v]) => v !== '' && v != null && v !== 1));
  const next = '#/' + page + (q.size ? '?' + q : '');
  if (location.hash === next) redraw();
  else location.hash = next;
}
export const deviceLink = (key) => '#/perangkat/' + encodeURIComponent(key);

export async function signOut(quiet) {
  if (session.token && !quiet) {
    try { await fetch('/api/v1/auth/logout', { method: 'POST', headers: { Authorization: 'Bearer ' + session.token } }); } catch { /* sesi habis sendiri */ }
  }
  session.token = '';
  session.me = null;
  store.del('sessionStorage', 'acs_token');
  if ($('#dlg').open) $('#dlg').close();
  redraw();
}
