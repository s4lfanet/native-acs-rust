export interface Rejected { ip: string; username: string | null; first_seen: number; last_seen: number; attempts: number }
export type Me = { username: string; role: 'admin' | 'operator' | 'viewer'; machine_token?: boolean; default_password?: boolean };
export type Presence = 'active' | 'stale' | 'offline';
export type Device = {
  id: number; device_key: string; serial_number: string; product_class: string | null; manufacturer: string | null; model_name: string | null;
  software_version: string | null; mac_address: string | null; data_model: string | null; last_ip: string | null; tr069_ip?: string | null;
  inform_count: number; first_seen_at: string | null; last_inform_at: string | null; last_boot_at: string | null; presence: Presence;
  /* Interval Inform yang dilaporkan modem (detik) dan hasil panggilan ACS saat modem terlambat. */
  inform_interval?: number | null; probe?: { status: string; ago_secs: number } | null;
  oui: string | null; hardware_version: string | null;
  /* Hanya ada di daftar perangkat: nilai ternormalisasi per domain, tag, dan jumlah tugas antre. */
  summary?: Record<string, string>; tags?: string[]; pending_tasks?: number;
};
export type Param = { path: string; value: string | null; type: string | null; writable: boolean | null };
export type Task = { id: number; device_key: string; created_by?: string | null; rpc: string; status: string; created_at: string | null; fault_string: string | null; idempotency_key: string | null; claimed_at?: string | null; finished_at?: string | null; fault_code?: number | null; result?: unknown };
export type Fault = { task_id: number; device_key: string; rpc: string; status: string; fault_code: number | null; fault_string: string | null; finished_at: string | null; attempts?: number };
export type Status = {
  version: string; database: string; schema: string;
  uptime_seconds: number;
  cwmp: { enabled: boolean; bind: string; active_sessions: number; pending_enrolment: number };
  task_queue: { secret_encryption: boolean };
};
export type Overview = {
  devices: { total: number; online: number; stale: number; offline: number }; tasks: Record<string, number>; waiting_devices: number;
  optical: { strong: number; good: number; weak: number; critical: number }; vendors: { name: string; count: number }[];
};
export type User = { id: number; username: string; role: Me['role']; active: boolean; last_login_at: string | null };
export type Update = { enabled: boolean; current: string; latest?: string; update_available?: boolean; message?: string; error?: string; progress?: { state: string; message: string } };
export type StateItem = { domain: string; raw_path: string; raw_value: string; value: string | null; valid: boolean; note: string | null };

export type Tunnel = {
  enabled: boolean; token_set: boolean; installed: boolean; key_ready: boolean; port: number; connections: number;
  state: 'off' | 'installing' | 'connecting' | 'connected' | 'error'; message: string; log: string[];
};
