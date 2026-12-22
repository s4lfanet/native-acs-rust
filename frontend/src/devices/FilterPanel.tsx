import { Field } from '../ui';
import { NONE, RX, STATES, type Filters } from './filters';

export type Group = { vendor: string; model: string; version: string; count: number };
export type TagCount = { tag: string; count: number };

const same = (a: string, b?: string) => !b || a.toLowerCase() === b.toLowerCase();
function options(groups: Group[], key: 'vendor' | 'model' | 'version'): [string, string][] {
  const seen = new Map<string, { value: string; n: number }>();
  for (const g of groups) {
    const id = g[key].toLowerCase(), old = seen.get(id);
    seen.set(id, { value: old?.value ?? g[key], n: (old?.n ?? 0) + g.count });
  }
  return [...seen.values()].sort((a, b) => b.n - a.n).map(({ value, n }) => [value, `${value === NONE ? 'Tidak dilaporkan' : value} (${n})`]);
}

/** Model mengikuti merek yang dipilih, firmware mengikuti keduanya. */
export function FilterPanel({ groups, tags, value: f, change }: { groups: Group[]; tags: TagCount[]; value: Filters; change: (next: Filters) => void }) {
  const byVendor = groups.filter((g) => same(g.vendor, f.vendor));
  const byModel = byVendor.filter((g) => same(g.model, f.model));
  return (
    <section id="saringan" className="panel filters" aria-label="Saringan">
      <Choice label="Redaman" value={f.rx} list={RX} onChange={(rx) => change({ rx })} />
      <Choice label="Merek" value={f.vendor} list={options(groups, 'vendor')} onChange={(vendor) => change({ vendor, model: '', version: '' })} />
      <Choice label="Model" value={f.model} list={options(byVendor, 'model')} onChange={(model) => change({ model, version: '' })} />
      <Choice label="Firmware" value={f.version} list={options(byModel, 'version')} onChange={(version) => change({ version })} />
      <Choice label="Kondisi" value={f.state} list={STATES} onChange={(state) => change({ state })} />
      <Choice label="Tag" value={f.tag} list={[...tags.map((t): [string, string] => [t.tag, `${t.tag} (${t.count})`]), [NONE, 'Tanpa tag']]} onChange={(tag) => change({ tag })} />
    </section>
  );
}

function Choice({ label, value = '', list, onChange }: { label: string; value?: string; list: [string, string][]; onChange: (v: string) => void }) {
  // Nilai dari alamat bisa berbeda besar-kecil hurufnya, atau modemnya sudah tidak ada.
  const known = list.find(([v]) => same(v, value) && value)?.[0];
  return (
    <Field label={label}>
      <select value={known ?? value} onChange={(e) => onChange(e.target.value)}>
        <option value="">Semua</option>
        {value && !known && <option value={value}>{value}</option>}
        {list.map(([v, text]) => <option key={v} value={v}>{text}</option>)}
      </select>
    </Field>
  );
}
