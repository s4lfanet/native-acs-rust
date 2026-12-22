import { $, el, store, session, isAdmin, api, field, status, route, signOut } from './core.js';
import { home, devices, deviceDetail, taskPage, faultPage, users, account, updates } from './pages.js';

let auto = store.get('localStorage', 'acs_auto') !== 'off';
let generation = 0;
/* ---------- masuk ---------- */
function loginView(mode = 'account') {
  const msg = status();
  const useToken = mode === 'token';
  const user = el('input', { required: true, autocomplete: 'username' });
  const secret = el('input', { type: 'password', required: true, autocomplete: useToken ? 'off' : 'current-password' });
  const submit = async (e) => {
    e.preventDefault();
    try {
      if (useToken) {
        session.token = secret.value.trim();
        await api('/status');
      } else {
        const r = await fetch('/api/v1/auth/login', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ username: user.value, password: secret.value }) });
        const j = await r.json().catch(() => ({}));
        if (!r.ok) throw new Error(j.error || 'HTTP ' + r.status);
        session.token = j.token;
      }
      store.set('sessionStorage', 'acs_token', session.token);
      render();
    } catch (err) {
      session.token = '';
      msg.say(err.message, 'bad');
    }
  };
  return el('section', { class: 'panel login' },
    el('h1', {}, 'Native ACS'),
    el('p', { class: 'note' }, useToken ? 'Token ada di file konfigurasi server (lihat README).' : 'Belum punya akun? Masuk dengan token admin, lalu buat di menu Pengguna.'),
    el('form', { onsubmit: submit },
      useToken ? null : field('Nama pengguna', user),
      field(useToken ? 'Token admin' : 'Kata sandi', secret),
      el('button', { type: 'submit', class: 'primary' }, 'Masuk'),
      el('button', { type: 'button', class: 'quiet', onclick: () => $('#main').replaceChildren(loginView(useToken ? 'account' : 'token')) }, useToken ? 'Masuk dengan akun' : 'Masuk dengan token admin')),
    msg);
}

/* ---------- kerangka ---------- */
function menu() {
  const items = [['', 'Ringkasan', home], ['perangkat', 'Perangkat', devices], ['tugas', 'Tugas', taskPage], ['gangguan', 'Gangguan', faultPage]];
  if (isAdmin()) items.push(['pengguna', 'Pengguna', users], ['pembaruan', 'Pembaruan', updates]);
  if (session.me && !session.me.machine_token) items.push(['akun', 'Akun saya', account]);
  return items;
}

async function render({ quiet = false } = {}) {
  const run = ++generation;
  const main = $('#main');
  if (!session.token) {
    $('#top').hidden = true;
    main.replaceChildren(loginView());
    return;
  }
  try {
    if (!session.me) session.me = await api('/auth/me');
    const r = route();
    const items = menu();
    const item = items.find(([k]) => k === r.page) || items[0];
    $('#top').hidden = false;
    $('#user').textContent = `${session.me.machine_token ? 'token admin' : session.me.username} (${session.me.role})`;
    $('#nav').replaceChildren(...items.map(([k, label]) => el('a', { href: '#/' + k, 'aria-current': k === item[0] ? 'page' : null }, label)));
    $('#nav [aria-current]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' });
    if (!$('#ver').textContent) api('/status').then((st) => { $('#ver').textContent = st.version; }, () => {});
    const view = item[0] === 'perangkat' && r.key ? deviceDetail : item[2];
    const nodes = await view(r);
    if (run !== generation) return;
    main.replaceChildren(...nodes.filter(Boolean));
  } catch (e) {
    if (run !== generation || !session.token) return;
    if (!quiet) main.replaceChildren(el('div', { class: 'empty', role: 'alert' }, e.message));
  }
}

/* Muat ulang otomatis hanya untuk halaman pantau, dan tidak saat pengguna sedang mengisi sesuatu. */
function tick() {
  const r = route();
  const watching = ['', 'perangkat', 'tugas', 'gangguan'].includes(r.page) && !r.key;
  const busy = $('#dlg').open || /^(INPUT|SELECT|TEXTAREA)$/.test(document.activeElement?.tagName || '');
  if (auto && session.token && watching && !busy && !document.hidden) render({ quiet: true });
}

const root = document.documentElement;
const saved = store.get('localStorage', 'acs_theme');
if (saved) root.dataset.theme = saved;
$('#theme').addEventListener('click', () => {
  const dark = root.dataset.theme ? root.dataset.theme === 'dark' : matchMedia('(prefers-color-scheme: dark)').matches;
  root.dataset.theme = dark ? 'light' : 'dark';
  store.set('localStorage', 'acs_theme', root.dataset.theme);
});
$('#auto').setAttribute('aria-pressed', String(auto));
$('#auto').title = 'Muat ulang otomatis tiap 15 detik';
$('#auto').addEventListener('click', (e) => {
  auto = !auto;
  e.currentTarget.setAttribute('aria-pressed', String(auto));
  store.set('localStorage', 'acs_auto', auto ? 'on' : 'off');
});
$('#out').addEventListener('click', () => signOut(false));
addEventListener('hashchange', () => { render(); scrollTo(0, 0); });
addEventListener('acs:render', () => render());
setInterval(tick, 15000);
render();
