import { el, session, canOperate, redraw, api, when, exact, val, PRESENCE, STATUS, state, field, select, list, pager, ask, status, go, deviceLink, signOut } from './core.js';

/* ---------- halaman ---------- */
function deviceRow(d) {
  return el('a', { class: 'row dev', href: deviceLink(d.device_key) },
    el('span', { class: 'c-serial mono' }, val(d.serial_number)),
    el('span', { class: 'c-model' }, [d.manufacturer, d.model_name].filter(Boolean).join(' ') || '-'),
    el('span', { class: 'c-ip mono' }, val(d.last_ip)),
    el('span', { class: 'c-time meta' }, when(d.last_inform_at)),
    state(d.presence, PRESENCE[d.presence] || '-', 'c-state'));
}

export async function home() {
  const [s, o, off, late, faults] = await Promise.all([
    api('/status'), api('/overview'), api('/devices?presence=offline&per_page=5'),
    api('/devices?presence=stale&per_page=5'), api('/faults?per_page=5'),
  ]);
  const d = o.devices;
  const parts = [['active', d.online], ['stale', d.stale], ['offline', d.offline]];
  const track = el('div', { class: 'track' }, parts.filter(([, n]) => n > 0).map(([k, n]) => {
    const a = el('a', { class: 'seg-' + k, href: '#/perangkat?status=' + k, 'aria-label': `${n} ${PRESENCE[k]}` });
    a.style.flex = `${n} 1 0`;
    return a;
  }));
  const legend = el('div', { class: 'legend' },
    [['active', d.online, 'Aktif, lapor < 2 jam'], ['stale', d.stale, 'Lama diam, 2–24 jam'], ['offline', d.offline, 'Offline > 24 jam']]
      .map(([k, n, l]) => el('a', { href: '#/perangkat?status=' + k }, el('b', {}, String(n)), el('span', {}, el('i', { class: 'dot ' + k }), l))),
    el('a', { href: '#/tugas?status=queued' }, el('b', {}, String(o.tasks.queued || 0)), el('span', {}, 'Tugas antre')));
  const attention = [...off.devices, ...late.devices].slice(0, 8);
  return [
    el('h1', {}, d.total ? `${d.online} dari ${d.total} modem melapor dalam 2 jam terakhir` : 'Belum ada modem yang melapor'),
    el('section', { class: 'fleet', 'aria-label': 'Kondisi modem' }, track, legend),
    el('div', { class: 'cols' },
      el('section', { class: 'panel' }, el('h2', {}, 'Perlu dicek'),
        list(attention.map(deviceRow), d.total ? 'Semua modem aktif.' : 'Arahkan URL ACS di modem ke server ini untuk mulai.')),
      el('section', { class: 'panel' }, el('h2', {}, 'Gangguan terbaru'),
        list(faults.faults.map((f) => el('a', { class: 'row short', href: deviceLink(f.device_key) },
          el('span', {}, el('span', { class: 'mono' }, f.device_key), el('div', { class: 'meta' }, val(f.fault_string || f.rpc))),
          el('span', { class: 'meta' }, when(f.finished_at)))), 'Tidak ada tugas yang gagal.'))),
    el('p', { class: 'note' }, `Database ${s.database}. Skema ${s.schema}. `,
      s.cwmp.enabled ? `CWMP ${s.cwmp.bind}, ${s.cwmp.active_sessions} sesi, ${s.cwmp.pending_enrolment} menunggu enrolmen.` : 'CWMP nonaktif.',
      s.task_queue.secret_encryption ? '' : ' Enkripsi rahasia belum aktif.'),
  ];
}

export async function devices({ q }) {
  const page = Number(q.get('page')) || 1, presence = q.get('status') || '', text = q.get('q') || '', per = 50;
  const p = new URLSearchParams({ per_page: per, page });
  if (presence) p.set('presence', presence);
  if (text) p.set('q', text);
  const [r, o] = await Promise.all([api('/devices?' + p), api('/overview')]);
  const search = el('input', { type: 'search', value: text, placeholder: 'Serial, MAC, model, atau IP', name: 'q' });
  const d = o.devices;
  return [
    el('h1', {}, 'Perangkat'),
    el('form', { class: 'bar', onsubmit: (e) => { e.preventDefault(); go('perangkat', { q: search.value.trim(), status: presence }); } },
      field('Cari', search), el('button', { type: 'submit' }, 'Cari')),
    el('nav', { class: 'tabs', 'aria-label': 'Saring status' },
      [['', 'Semua', d.total], ['active', 'Aktif', d.online], ['stale', 'Lama diam', d.stale], ['offline', 'Offline', d.offline]].map(([k, l, n]) => {
        const params = new URLSearchParams();
        if (k) params.set('status', k);
        if (text) params.set('q', text);
        return el('a', { href: '#/perangkat' + (params.size ? '?' + params : ''), 'aria-current': String(k === presence) }, `${l} ${n}`);
      })),
    el('div', { class: 'bar' }),
    list(r.devices.map(deviceRow), 'Tidak ada modem yang cocok.'),
    pager(page, r.total, per, (n) => go('perangkat', { q: text, status: presence, page: n })),
  ];
}

export async function deviceDetail({ key }) {
  const enc = encodeURIComponent(key);
  const [d, tasks] = await Promise.all([api('/devices/' + enc), api(`/tasks?limit=10&device_key=${enc}`)]);
  const msg = status();
  const root = d.data_model === 'tr181' ? 'Device.' : 'InternetGatewayDevice.';
  const send = async (request, done) => {
    try {
      const t = await api('/tasks', { method: 'POST', body: { device_key: d.device_key, request, created_by: 'web', expires_in_secs: 3600 } });
      msg.say(`${done} (tugas #${t.id || t.task_id}). Dijalankan saat modem terhubung.`, 'ok');
    } catch (e) { msg.say(e.message, 'bad'); }
  };
  const path = el('input', { placeholder: root + '…', class: 'mono' });
  const value = el('input', {});
  const type = select([['string', 'string'], ['unsignedInt', 'unsignedInt'], ['int', 'int'], ['boolean', 'boolean']], 'string');
  const change = async (e) => {
    e.preventDefault();
    const name = path.value.trim();
    if (!name || name.endsWith('.')) return msg.say('Isi path parameter lengkap, tidak diakhiri titik', 'warn');
    if (await ask({ title: 'Ubah parameter di modem?', text: `${name} pada ${d.serial_number}. Perubahan dikirim ke modem sungguhan.`, ok: 'Ubah' }))
      send({ rpc: 'SetParameterValues', params: [{ name, value: value.value, xsd_type: type.value }], parameter_key: 'web-' + Date.now() }, 'Perubahan dijadwalkan');
  };
  const button = (label, onclick, cls) => el('button', { type: 'button', class: cls, onclick }, label);
  const actions = canOperate() ? el('section', { class: 'panel' }, el('h2', {}, 'Aksi'),
    el('div', { class: 'bar' },
      button('Minta koneksi sekarang', async () => {
        try {
          const r = await api(`/devices/${d.id}/connection-request`, { method: 'POST', body: {} });
          msg.say('Connection Request: ' + (r.result || 'terkirim'), r.result === 'sent' ? 'ok' : 'warn');
        } catch (e) { msg.say(e.message, 'bad'); }
      }, 'primary'),
      button('Segarkan parameter', () => send({ rpc: 'GetParameterValues', names: [root] }, 'Penyegaran dijadwalkan')),
      button('Bersihkan antrean', async () => {
        if (!await ask({ title: 'Batalkan semua tugas antre?', text: d.serial_number, ok: 'Batalkan tugas', danger: true })) return;
        try {
          const r = await api(`/devices/${enc}/tasks/clear`, { method: 'POST', body: { by: 'web' } });
          msg.say(r.cancelled + ' tugas antre dibatalkan', 'ok');
        } catch (e) { msg.say(e.message, 'bad'); }
      }),
      button('Reboot modem', async () => {
        if (await ask({ title: 'Reboot modem?', text: `Layanan pelanggan ${d.serial_number} terputus sebentar.`, ok: 'Reboot', danger: true }))
          send({ rpc: 'Reboot', command_key: 'web-' + Date.now() }, 'Reboot dijadwalkan');
      }, 'danger')),
    el('form', { class: 'bar', onsubmit: change }, field('Path parameter', path), field('Nilai baru', value), field('Tipe', type),
      el('button', { type: 'submit' }, 'Ubah parameter')),
    msg) : null;

  const filter = el('input', { type: 'search', placeholder: 'mis. SSID, PPPoE, Uptime' });
  const results = el('div');
  let page = 1;
  const PER = 100;
  const draw = () => {
    const needle = filter.value.trim().toLowerCase();
    const hits = needle ? d.parameters.filter((p) => (p.path + ' ' + val(p.value)).toLowerCase().includes(needle)) : d.parameters;
    results.replaceChildren(
      list(hits.slice((page - 1) * PER, page * PER).map((p) => el('div', { class: 'row param' },
        el('span', { class: 'mono meta' }, p.path),
        el('span', {}, val(p.value)),
        canOperate() && p.writable ? button('Ubah', () => {
          path.value = p.path;
          value.value = p.value == null ? '' : p.value;
          const t = String(p.type || '').replace('xsd:', '');
          if ([...type.options].some((o) => o.value === t)) type.value = t;
          path.scrollIntoView({ block: 'center' });
          value.focus();
        }) : el('span'))), 'Tidak ada parameter yang cocok.'),
      pager(page, hits.length, PER, (n) => { page = n; draw(); }));
  };
  filter.addEventListener('input', () => { page = 1; draw(); });
  draw();

  const facts = [['Produsen', d.manufacturer], ['Model', d.model_name], ['Firmware', d.software_version], ['MAC', d.mac_address], ['IP', d.last_ip],
    ['Data model', d.data_model], ['Inform terakhir', exact(d.last_inform_at)], ['Boot terakhir', exact(d.last_boot_at)], ['Pertama terlihat', exact(d.first_seen_at)], ['Jumlah Inform', d.inform_count]];
  return [
    el('p', {}, el('a', { href: '#/perangkat' }, 'Perangkat')),
    el('div', { class: 'head' }, el('h1', { class: 'mono' }, val(d.serial_number)), state(d.presence, PRESENCE[d.presence] || '-')),
    el('section', { class: 'panel' }, el('dl', { class: 'facts' }, facts.map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, val(v)))))),
    actions,
    tasks.tasks.length ? el('section', { class: 'panel' }, el('h2', {}, 'Tugas terakhir'), list(tasks.tasks.map(taskRow), '')) : null,
    el('section', { class: 'panel' }, el('div', { class: 'head' }, el('h2', {}, 'Parameter'), el('span', { class: 'note' }, d.parameters.length >= 5000 ? '5.000 pertama' : d.parameters.length + ' parameter')),
      el('div', { class: 'bar' }, field('Saring parameter', filter)), results),
  ];
}

function taskRow(t) {
  return el('div', { class: 'row task' },
    el('span', { class: 'c-id mono' }, '#' + t.id),
    el('a', { class: 'c-dev mono', href: deviceLink(t.device_key) }, t.device_key),
    el('span', { class: 'c-rpc' }, t.rpc, el('div', { class: 'meta' }, when(t.created_at))),
    state(t.status, STATUS[t.status] || t.status, 'c-state'),
    el('span', { class: 'c-err meta' }, t.fault_string || ''),
    t.status === 'queued' && canOperate() ? el('button', { type: 'button', onclick: async () => {
      if (!await ask({ title: `Batalkan tugas #${t.id}?`, ok: 'Batalkan tugas', danger: true })) return;
      try { await api(`/tasks/${t.id}/cancel`, { method: 'POST', body: { by: 'web' } }); } catch (e) { await ask({ title: 'Gagal membatalkan', text: e.message, ok: 'Tutup' }); }
      redraw();
    } }, 'Batalkan') : el('span'));
}

export async function taskPage({ q }) {
  const page = Number(q.get('page')) || 1, st = q.get('status') || '', per = 50;
  const p = new URLSearchParams({ limit: per, offset: (page - 1) * per });
  if (st) p.set('status', st);
  const r = await api('/tasks?' + p);
  return [
    el('h1', {}, 'Tugas'),
    el('div', { class: 'bar' }, field('Status', select([['', 'Semua'], ...Object.entries(STATUS)], st, { onchange: (e) => go('tugas', { status: e.target.value }) }))),
    list(r.tasks.map(taskRow), 'Belum ada tugas.'),
    pager(page, r.total, per, (n) => go('tugas', { status: st, page: n })),
  ];
}

export async function faultPage({ q }) {
  const page = Number(q.get('page')) || 1, code = q.get('code') || '', per = 50;
  const p = new URLSearchParams({ per_page: per, page });
  if (code) p.set('code', code);
  const r = await api('/faults?' + p);
  const input = el('input', { inputmode: 'numeric', value: code, placeholder: 'mis. 9005' });
  return [
    el('h1', {}, 'Gangguan'),
    el('p', { class: 'note' }, 'Tugas yang gagal atau hasilnya tidak pasti.'),
    el('form', { class: 'bar', onsubmit: (e) => { e.preventDefault(); go('gangguan', { code: input.value.replace(/\D/g, '') }); } },
      field('Kode fault', input), el('button', { type: 'submit' }, 'Saring')),
    list(r.faults.map((f) => el('a', { class: 'row task', href: deviceLink(f.device_key) },
      el('span', { class: 'c-id mono' }, '#' + f.task_id),
      el('span', { class: 'c-dev mono' }, f.device_key),
      el('span', { class: 'c-rpc' }, f.rpc, el('div', { class: 'meta' }, when(f.finished_at))),
      state(f.status, STATUS[f.status] || f.status, 'c-state'),
      el('span', { class: 'c-err' }, val(f.fault_string)),
      el('span', { class: 'mono' }, val(f.fault_code)))), 'Tidak ada gangguan.'),
    pager(page, r.total, per, (n) => go('gangguan', { code, page: n })),
  ];
}

const ROLES = [['viewer', 'viewer'], ['operator', 'operator'], ['admin', 'admin']];
const NEW_PASSWORD = { name: 'password', type: 'password', autocomplete: 'new-password', min: 10 };

export async function users() {
  const r = await api('/users');
  const msg = status();
  const act = async (fn) => { try { await fn(); redraw(); } catch (e) { msg.say(e.message, 'bad'); } };
  const name = el('input', { required: true, autocomplete: 'off' });
  const pass = el('input', { type: 'password', required: true, minlength: 10, autocomplete: 'new-password' });
  const role = select(ROLES, 'viewer');
  return [
    el('h1', {}, 'Pengguna'),
    el('p', { class: 'note' }, 'Admin: semua. Operator: tugas, reboot, antrean. Viewer: hanya melihat. Mengubah peran, status, atau sandi mengakhiri semua sesi pengguna itu.'),
    el('form', { class: 'bar', onsubmit: (e) => { e.preventDefault(); act(() => api('/users', { method: 'POST', body: { username: name.value.trim(), password: pass.value, role: role.value } })); } },
      field('Nama pengguna', name), field('Kata sandi (min. 10)', pass), field('Peran', role), el('button', { type: 'submit', class: 'primary' }, 'Tambah pengguna')),
    msg,
    list(r.users.map((u) => {
      const self = !session.me.machine_token && u.username === session.me.username;
      const patch = (body) => act(() => api('/users/' + u.id, { method: 'PATCH', body }));
      return el('div', { class: 'row usr' },
        el('span', {}, u.username, el('div', { class: 'meta' }, u.last_login_at ? ['Masuk ', when(u.last_login_at)] : 'Belum pernah masuk')),
        select(ROLES, u.role, { 'aria-label': 'Peran ' + u.username, disabled: self, onchange: async (e) => {
          const next = e.target.value;
          if (await ask({ title: `Ubah peran ${u.username} menjadi ${next}?`, ok: 'Ubah peran' })) patch({ role: next });
          else e.target.value = u.role;
        } }),
        state(u.active ? 'active' : 'offline', u.active ? 'Aktif' : 'Nonaktif'),
        el('span'),
        el('div', { class: 'bar' },
          el('button', { type: 'button', disabled: self, onclick: () => patch({ active: !u.active }) }, u.active ? 'Nonaktifkan' : 'Aktifkan'),
          el('button', { type: 'button', onclick: async () => {
            const a = await ask({ title: 'Ganti sandi ' + u.username, fields: [{ ...NEW_PASSWORD, label: 'Kata sandi baru (min. 10)' }], ok: 'Ganti sandi' });
            if (a) patch({ password: a.password });
          } }, 'Ganti sandi'),
          el('button', { type: 'button', class: 'danger', disabled: self, onclick: async () => {
            if (await ask({ title: `Hapus pengguna ${u.username}?`, ok: 'Hapus', danger: true })) act(() => api('/users/' + u.id, { method: 'DELETE' }));
          } }, 'Hapus')));
    }), 'Belum ada akun. Buat akun agar tidak perlu berbagi token admin.'),
  ];
}

export async function account() {
  const msg = status();
  const old = el('input', { type: 'password', required: true, autocomplete: 'current-password' });
  const next = el('input', { type: 'password', required: true, minlength: 10, autocomplete: 'new-password' });
  return [
    el('h1', {}, 'Akun saya'),
    el('p', { class: 'note' }, 'Setelah sandi diganti, semua sesi akun ini berakhir.'),
    el('form', { class: 'bar', onsubmit: async (e) => {
      e.preventDefault();
      try {
        await api('/auth/password', { method: 'POST', body: { old_password: old.value, new_password: next.value } });
        await ask({ title: 'Kata sandi diganti', text: 'Silakan masuk lagi.', ok: 'Masuk' });
        await signOut(true);
      } catch (err) { msg.say(err.message, 'bad'); }
    } }, field('Kata sandi lama', old), field('Kata sandi baru (min. 10)', next), el('button', { type: 'submit', class: 'primary' }, 'Ganti sandi')),
    msg,
  ];
}

export async function updates() {
  const u = await api('/system/update');
  const msg = status();
  const box = el('section', { class: 'panel' }, el('p', {}, 'Versi terpasang ', el('span', { class: 'mono' }, u.current)));
  const wait = async () => {
    for (let i = 0; i < 90; i++) {
      await new Promise((r) => setTimeout(r, 2000));
      try { if ((await api('/status')).version !== u.current) return location.reload(); } catch { /* layanan sedang restart */ }
    }
    msg.say('Versi belum berubah. Cek log layanan.', 'warn');
  };
  if (!u.enabled) box.append(el('p', {}, u.message));
  else if (u.error) box.append(el('p', { class: 'msg bad' }, 'Gagal memeriksa pembaruan: ' + u.error));
  else {
    box.append(el('p', {}, 'Versi terbaru ', el('span', { class: 'mono' }, u.latest)));
    if (u.update_available) box.append(el('button', { type: 'button', class: 'primary', onclick: async (e) => {
      const button = e.currentTarget;
      if (!await ask({ title: `Perbarui ke ${u.latest}?`, text: 'Layanan restart singkat; modem mencoba lagi sendiri.', ok: 'Perbarui' })) return;
      button.disabled = true;
      try { await api('/system/update', { method: 'POST' }); msg.say('Memperbarui, halaman akan memuat ulang.'); wait(); } catch (err) { msg.say(err.message, 'bad'); button.disabled = false; }
    } }, 'Perbarui sekarang'));
    else box.append(el('p', { class: 'note' }, 'Sudah versi terbaru.'));
    if (u.progress && u.progress.state === 'failed') box.append(el('p', { class: 'msg bad' }, 'Pembaruan terakhir gagal: ' + u.progress.message));
  }
  box.append(msg);
  return [el('h1', {}, 'Pembaruan'), box];
}
