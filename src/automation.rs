//! Otomasi mode mandiri: pengaturan, tag, aturan provision, preset, dan ambil parameter berkala.
//! Dipindahkan dari Salfanet NMS (`acs_provision.py`, `acs_presets.py`, `acs_autorefresh.py`).
//! Semua aturan & preset bawaan mulai NONAKTIF dan `dry_run`; tidak ada yang menulis ke modem
//! sebelum admin mengaktifkannya dalam mode `apply`.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::{AnyPool, AssertSqlSafe, Row, any::AnyRow};

use crate::crypto::FieldCipher;
use crate::cwmp::model::{AcsRequest, ParamValue};
use crate::persist::Dialect;
use crate::provision::{self, Device, Filter, History, Outcome, RuleDef, Var};
use crate::tasks::{NewTask, TaskQueue};

pub const EVENT_CODES: &[&str] = &[
    "0 BOOTSTRAP",
    "1 BOOT",
    "2 PERIODIC",
    "3 SCHEDULED",
    "4 VALUE CHANGE",
    "6 CONNECTION REQUEST",
    "7 TRANSFER COMPLETE",
    "8 DIAGNOSTICS COMPLETE",
    "M Reboot",
];
const CYCLE_SECS: u64 = 60;
const EVENT_BATCH: i64 = 500;
const CYCLE_TASK_LIMIT: usize = 20;
const CHECK_LIMIT: usize = 60;
const REFRESH_LIMIT: usize = 25;
pub const DEFAULT_REFRESH_HOURS: i64 = 6;
pub const MAX_TAGS: usize = 20;
const BY_PROV: &str = "acs-prov";
const BY_AUTO: &str = "acs-auto";
const BY_PRESET: &str = "acs-preset";

pub type Res<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn valid_tag(t: &str) -> bool {
    let mut chars = t.chars();
    t.len() <= 32
        && chars
            .next()
            .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || " ._-".contains(c))
}

/// Rapikan tag dari pengguna: huruf kecil, spasi tunggal, unik.
pub fn clean_tags(raw: &[String]) -> Res<BTreeSet<String>> {
    let mut out = BTreeSet::new();
    for t in raw {
        let t = t
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if t.is_empty() {
            continue;
        }
        if !valid_tag(&t) {
            return Err(format!(
                "tag \"{t}\" tidak valid (1–32: huruf, angka, spasi, titik, minus, garis bawah)"
            ));
        }
        out.insert(t);
    }
    Ok(out)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PresetDef {
    #[serde(default)]
    pub events: String,
    #[serde(default)]
    pub require_tag: String,
    #[serde(flatten)]
    pub filter: Filter,
    #[serde(default)]
    pub actions: Vec<Action>,
}

#[derive(Debug, Clone)]
pub struct Rule {
    pub id: i64,
    pub builtin_key: Option<String>,
    pub name: String,
    pub enabled: bool,
    pub mode: String,
    pub def: RuleDef,
}

#[derive(Debug, Clone)]
pub struct Preset {
    pub id: i64,
    pub builtin_key: Option<String>,
    pub name: String,
    pub enabled: bool,
    pub mode: String,
    pub def: PresetDef,
    pub last_event_id: i64,
    pub matched: i64,
    pub executed: i64,
}

const CWMP_USER_SETTING: &str = "cwmp_username";
const CWMP_PASS_SETTING: &str = "cwmp_password";

/// Nilai sistem untuk variabel `{acs_url}`, `{acs_user}`, dst. (dari konfigurasi server).
#[derive(Clone, Default)]
pub struct ServerVars {
    pub cwmp: Option<(String, String)>,
    pub connreq: Option<(String, String)>,
}

pub struct Automation {
    pub pool: AnyPool,
    pub d: Dialect,
    pub cipher: Option<FieldCipher>,
    pub tasks: Arc<TaskQueue>,
    pub server: ServerVars,
}

fn int(r: &AnyRow, c: &str) -> i64 {
    r.try_get::<i64, _>(c)
        .or_else(|_| r.try_get::<i32, _>(c).map(i64::from))
        .unwrap_or(0)
}
fn text(r: &AnyRow, c: &str) -> String {
    r.try_get::<Option<String>, _>(c)
        .ok()
        .flatten()
        .unwrap_or_default()
}

struct Target {
    id: i64,
    key: String,
    serial: String,
    profile_key: String,
    dev: Device,
    last_bootstrap: String,
}

fn target(r: &AnyRow) -> Target {
    Target {
        id: int(r, "id"),
        key: text(r, "device_key"),
        serial: text(r, "serial_number"),
        profile_key: text(r, "profile_key"),
        dev: Device {
            data_model: text(r, "data_model"),
            manufacturer: text(r, "manufacturer"),
            product: format!("{} {}", text(r, "product_class"), text(r, "model_name")),
        },
        last_bootstrap: text(r, "bootstrap"),
    }
}

impl Automation {
    pub(crate) fn sql(&self, s: &str) -> AssertSqlSafe<String> {
        AssertSqlSafe(self.d.sql(s))
    }

    async fn rows(&self, sql: &str, binds: &[&str]) -> Res<Vec<AnyRow>> {
        let mut q = sqlx::query(self.sql(sql));
        for b in binds {
            q = q.bind(b.to_string());
        }
        q.fetch_all(&self.pool).await.map_err(err)
    }

    // ------------------------------------------------------------ pengaturan

    pub async fn setting(&self, key: &str) -> Res<Option<String>> {
        Ok(self
            .rows("SELECT value FROM acs_settings WHERE key = $1", &[key])
            .await?
            .first()
            .map(|r| text(r, "value")))
    }

    pub async fn set_setting(&self, key: &str, value: &str) -> Res<()> {
        sqlx::query(self.sql(
            "INSERT INTO acs_settings (key, value) VALUES ($1, $2) ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        ))
        .bind(key.to_string())
        .bind(value.to_string())
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    /// Akun CWMP yang disimpan dari web. `None` = pakai konfigurasi server.
    pub async fn cwmp_saved(&self) -> Res<Option<(String, String)>> {
        let user = self.setting(CWMP_USER_SETTING).await?.unwrap_or_default();
        let pass = self.setting(CWMP_PASS_SETTING).await?.unwrap_or_default();
        if user.is_empty() || pass.is_empty() {
            return Ok(None);
        }
        let pass = self
            .cipher
            .as_ref()
            .and_then(|c| c.decrypt(&pass))
            .ok_or("kata sandi CWMP tersimpan tidak bisa dibuka (kunci enkripsi berubah?)")?;
        Ok(Some((user, pass)))
    }

    /// Simpan akun CWMP; kata sandi selalu terenkripsi.
    pub async fn save_cwmp(&self, user: &str, pass: &str) -> Res<()> {
        let pass = self.store_var(pass, true)?.value;
        // Kata sandi lebih dulu: bila gagal di tengah, nama pengguna kosong = belum dipakai.
        self.set_setting(CWMP_PASS_SETTING, &pass).await?;
        self.set_setting(CWMP_USER_SETTING, user).await
    }

    pub async fn refresh_hours(&self) -> Res<i64> {
        Ok(self
            .setting("autorefresh_hours")
            .await?
            .and_then(|v| v.parse().ok())
            .unwrap_or(DEFAULT_REFRESH_HOURS)
            .clamp(0, 168))
    }

    // ------------------------------------------------------------ tag

    pub async fn tag_counts(&self) -> Res<Vec<Value>> {
        Ok(self
            .rows(
                "SELECT tag, COUNT(*) AS n FROM acs_device_tags GROUP BY tag ORDER BY tag",
                &[],
            )
            .await?
            .iter()
            .map(|r| json!({ "tag": text(r, "tag"), "count": int(r, "n") }))
            .collect())
    }

    async fn tags_of(&self, device_id: i64) -> Res<BTreeSet<String>> {
        let rows = sqlx::query(self.sql("SELECT tag FROM acs_device_tags WHERE device_id = $1"))
            .bind(device_id)
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
        Ok(rows.iter().map(|r| text(r, "tag")).collect())
    }

    pub async fn device_id(&self, key: &str) -> Res<Option<i64>> {
        Ok(self
            .rows("SELECT id FROM acs_devices WHERE device_key = $1", &[key])
            .await?
            .first()
            .map(|r| int(r, "id")))
    }

    /// Akar data model modem (`InternetGatewayDevice` atau `Device`).
    pub async fn root_of(&self, device_id: i64) -> Res<&'static str> {
        let row = sqlx::query(self.sql("SELECT data_model FROM acs_devices WHERE id = $1"))
            .bind(device_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(|e| e.to_string())?;
        Ok(match row.map(|r| text(&r, "data_model")).as_deref() {
            Some("tr181") => "Device",
            _ => "InternetGatewayDevice",
        })
    }

    /// Masih ada tugas sejenis yang menunggu/berjalan untuk modem ini?
    pub async fn has_active_rpc(&self, device_id: i64, rpc: &str) -> Res<bool> {
        let row = sqlx::query(self.sql(
            "SELECT t.id FROM acs_tasks t JOIN acs_devices d ON d.device_key = t.device_key WHERE d.id = $1 AND t.rpc = $2 AND t.status IN ('queued', 'running') LIMIT 1",
        ))
        .bind(device_id)
        .bind(rpc.to_string())
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| e.to_string())?;
        Ok(row.is_some())
    }

    /// Parameter tersimpan semua modem untuk path tertentu: (modem, path, (nilai, tipe, bisa ditulis)).
    pub async fn params_named(
        &self,
        paths: &[String],
    ) -> Res<Vec<(i64, String, (String, String, bool))>> {
        let marks: Vec<String> = (1..=paths.len()).map(|i| format!("${i}")).collect();
        let sql = format!(
            "SELECT device_id, path, value, xsd_type, CASE WHEN writable IS NULL OR writable THEN 1 ELSE 0 END AS w \
             FROM acs_parameters WHERE path IN ({})",
            marks.join(", ")
        );
        let binds: Vec<&str> = paths.iter().map(String::as_str).collect();
        Ok(self
            .rows(&sql, &binds)
            .await?
            .iter()
            .map(|r| {
                let found = (text(r, "value"), text(r, "xsd_type"), int(r, "w") == 1);
                (int(r, "device_id"), text(r, "path"), found)
            })
            .collect())
    }

    pub async fn device_maker(&self, key: &str) -> Res<Option<(i64, String)>> {
        Ok(self
            .rows(
                "SELECT id, manufacturer FROM acs_devices WHERE device_key = $1",
                &[key],
            )
            .await?
            .first()
            .map(|r| (int(r, "id"), text(r, "manufacturer"))))
    }

    pub async fn tags(&self, device_id: i64) -> Res<Vec<String>> {
        Ok(self.tags_of(device_id).await?.into_iter().collect())
    }

    async fn add_tag(&self, device_id: i64, tag: &str) -> Res<()> {
        sqlx::query(self.sql(
            "INSERT INTO acs_device_tags (device_id, tag) VALUES ($1, $2) ON CONFLICT (device_id, tag) DO NOTHING",
        ))
        .bind(device_id)
        .bind(tag.to_string())
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(())
    }

    async fn remove_tag(&self, device_id: i64, tag: &str) -> Res<()> {
        sqlx::query(self.sql("DELETE FROM acs_device_tags WHERE device_id = $1 AND tag = $2"))
            .bind(device_id)
            .bind(tag.to_string())
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(())
    }

    /// Ganti seluruh tag sebuah modem (huruf kecil, unik, maks 20).
    pub async fn set_tags(&self, device_id: i64, raw: &[String]) -> Res<Vec<String>> {
        let want = clean_tags(raw)?;
        if want.len() > MAX_TAGS {
            return Err(format!("maksimal {MAX_TAGS} tag per modem"));
        }
        let have = self.tags_of(device_id).await?;
        for t in have.difference(&want) {
            self.remove_tag(device_id, t).await?;
        }
        for t in want.difference(&have) {
            self.add_tag(device_id, t).await?;
        }
        Ok(want.into_iter().collect())
    }

    pub async fn ids_of(&self, keys: &[String]) -> Res<Vec<i64>> {
        let mut out = BTreeSet::new();
        for key in keys {
            out.extend(self.device_id(key).await?);
        }
        Ok(out.into_iter().collect())
    }

    pub async fn ids_matching(&self, filter: &crate::device_filter::Sql) -> Res<Vec<i64>> {
        let sql = format!(
            "SELECT id FROM acs_devices WHERE {} ORDER BY id",
            filter.where_
        );
        let binds: Vec<&str> = filter.binds.iter().map(String::as_str).collect();
        let rows = self.rows(&sql, &binds).await?;
        Ok(rows.iter().map(|r| int(r, "id")).collect())
    }

    /// Hapus lalu tambah tag pada banyak modem sekaligus: semua berhasil atau tidak sama sekali.
    /// Mengembalikan jumlah modem yang tagnya sudah penuh sehingga ada tag yang tidak ditambahkan.
    pub async fn change_tags(
        &self,
        ids: &[i64],
        add: &BTreeSet<String>,
        remove: &BTreeSet<String>,
    ) -> Res<i64> {
        const CHUNK: usize = 500;
        let mut tx = self.pool.begin().await.map_err(err)?;
        let mut full = 0;
        for chunk in ids.chunks(CHUNK) {
            // Angka dari DB sendiri, aman ditanam ke SQL.
            let list = chunk
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(",");
            for tag in remove {
                let sql =
                    format!("DELETE FROM acs_device_tags WHERE tag = $1 AND device_id IN ({list})");
                sqlx::query(self.sql(&sql))
                    .bind(tag.clone())
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
            for tag in add {
                let sql = format!(
                    "INSERT INTO acs_device_tags (device_id, tag) SELECT d.id, $1 FROM acs_devices d \
                     WHERE d.id IN ({list}) \
                     AND (SELECT COUNT(*) FROM acs_device_tags t WHERE t.device_id = d.id) < {MAX_TAGS} \
                     ON CONFLICT (device_id, tag) DO NOTHING"
                );
                sqlx::query(self.sql(&sql))
                    .bind(tag.clone())
                    .execute(&mut *tx)
                    .await
                    .map_err(err)?;
            }
            if add.is_empty() {
                continue;
            }
            let wanted = add
                .iter()
                .map(|t| format!("'{t}'")) // sudah lolos `valid_tag`: tanpa tanda kutip
                .collect::<Vec<_>>()
                .join(",");
            let sql = format!(
                "SELECT COUNT(*) AS n FROM acs_devices d WHERE d.id IN ({list}) AND (SELECT COUNT(*) \
                 FROM acs_device_tags t WHERE t.device_id = d.id AND t.tag IN ({wanted})) < {}",
                add.len()
            );
            let row = sqlx::query(self.sql(&sql))
                .fetch_one(&mut *tx)
                .await
                .map_err(err)?;
            full += int(&row, "n");
        }
        tx.commit().await.map_err(err)?;
        Ok(full)
    }

    // ------------------------------------------------------------ aturan

    fn rule_row(r: &AnyRow) -> Rule {
        Rule {
            id: int(r, "id"),
            builtin_key: r.try_get::<Option<String>, _>("builtin_key").ok().flatten(),
            name: text(r, "name"),
            enabled: int(r, "enabled") == 1,
            mode: text(r, "mode"),
            def: serde_json::from_str(&text(r, "def")).unwrap_or_default(),
        }
    }

    pub async fn rules(&self) -> Res<Vec<Rule>> {
        Ok(self
            .rows(
                "SELECT id, builtin_key, name, enabled, mode, def FROM acs_prov_rules ORDER BY id",
                &[],
            )
            .await?
            .iter()
            .map(Self::rule_row)
            .collect())
    }

    pub async fn rule(&self, id: i64) -> Res<Option<Rule>> {
        Ok(self.rules().await?.into_iter().find(|r| r.id == id))
    }

    pub async fn insert_rule(&self, rule: &Rule, by: &str) -> Res<i64> {
        let row = sqlx::query(self.sql(
            "INSERT INTO acs_prov_rules (builtin_key, name, enabled, mode, def, updated_at, updated_by) \
             VALUES ($1, $2, $3, $4, $5, {now}, $6) RETURNING id",
        ))
        .bind(rule.builtin_key.clone())
        .bind(rule.name.clone())
        .bind(i32::from(rule.enabled))
        .bind(rule.mode.clone())
        .bind(serde_json::to_string(&rule.def).map_err(err)?)
        .bind(by.to_string())
        .fetch_one(&self.pool)
        .await
        .map_err(err)?;
        Ok(int(&row, "id"))
    }

    pub async fn save_rule(&self, rule: &Rule, by: &str) -> Res<()> {
        sqlx::query(self.sql(
            "UPDATE acs_prov_rules SET name = $1, enabled = $2, mode = $3, def = $4, updated_at = {now}, updated_by = $5 WHERE id = $6",
        ))
        .bind(rule.name.clone())
        .bind(i32::from(rule.enabled))
        .bind(rule.mode.clone())
        .bind(serde_json::to_string(&rule.def).map_err(err)?)
        .bind(by.to_string())
        .bind(rule.id)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        // Definisi/mode berubah → coba lagi dari awal.
        sqlx::query(self.sql("UPDATE acs_prov_state SET attempts = 0 WHERE rule_id = $1"))
            .bind(rule.id)
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(())
    }

    pub async fn delete(&self, table: &'static str, id: i64) -> Res<bool> {
        if table == "acs_prov_rules" {
            sqlx::query(self.sql("DELETE FROM acs_prov_state WHERE rule_id = $1"))
                .bind(id)
                .execute(&self.pool)
                .await
                .map_err(err)?;
        }
        let r = sqlx::query(self.sql(&format!("DELETE FROM {table} WHERE id = $1")))
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(r.rows_affected() > 0)
    }

    pub async fn rule_counts(&self) -> Res<BTreeMap<i64, BTreeMap<String, i64>>> {
        let mut out: BTreeMap<i64, BTreeMap<String, i64>> = BTreeMap::new();
        for r in self
            .rows("SELECT rule_id, status, COUNT(*) AS n FROM acs_prov_state GROUP BY rule_id, status", &[])
            .await?
        {
            out.entry(int(&r, "rule_id")).or_default().insert(text(&r, "status"), int(&r, "n"));
        }
        Ok(out)
    }

    /// Variabel aturan (rahasia didekripsi) + variabel sistem.
    async fn vars(&self, def: &RuleDef) -> Res<BTreeMap<String, String>> {
        let mut out = BTreeMap::new();
        for (k, v) in &def.vars {
            let value = if v.secret && !v.value.is_empty() {
                self.cipher
                    .as_ref()
                    .and_then(|c| c.decrypt(&v.value))
                    .unwrap_or_default()
            } else {
                v.value.clone()
            };
            out.insert(k.clone(), value);
        }
        out.insert(
            "acs_url".into(),
            self.setting("acs_url").await?.unwrap_or_default(),
        );
        // Akun yang disimpan dari web mengalahkan konfigurasi server.
        let cwmp = self
            .cwmp_saved()
            .await?
            .or_else(|| self.server.cwmp.clone());
        for (user, pass, creds) in [
            ("acs_user", "acs_pass", &cwmp),
            ("cr_user", "cr_pass", &self.server.connreq),
        ] {
            let (u, p) = creds.clone().unwrap_or_default();
            out.insert(user.into(), u);
            out.insert(pass.into(), p);
        }
        Ok(out)
    }

    /// Simpan nilai variabel; yang rahasia dienkripsi.
    pub fn store_var(&self, value: &str, secret: bool) -> Res<Var> {
        let value = if secret && !value.is_empty() {
            self.cipher
                .as_ref()
                .ok_or("kunci enkripsi (CREDENTIAL_ENCRYPTION_KEY) belum diatur di server")?
                .encrypt(value)
        } else {
            value.to_string()
        };
        Ok(Var { value, secret })
    }

    pub(crate) async fn params_of(&self, device_id: i64) -> Res<BTreeMap<String, (String, bool)>> {
        let rows = sqlx::query(self.sql(
            "SELECT path, value, CASE WHEN secret THEN 1 ELSE 0 END AS secret FROM acs_parameters WHERE device_id = $1",
        ))
        .bind(device_id)
        .fetch_all(&self.pool)
        .await
        .map_err(err)?;
        Ok(rows
            .iter()
            .map(|r| (text(r, "path"), (text(r, "value"), int(r, "secret") == 1)))
            .collect())
    }

    async fn targets(&self, filter: &str) -> Res<Vec<Target>> {
        let sql = format!(
            "SELECT id, device_key, serial_number, manufacturer, product_class, model_name, data_model, profile_key, \
             {} AS bootstrap FROM acs_devices WHERE {filter} ORDER BY id",
            self.d.ts("last_bootstrap_at")
        );
        Ok(self.rows(&sql, &[]).await?.iter().map(target).collect())
    }

    /// Modem online, data model dikenal, dan parameternya sudah pernah diambil.
    async fn candidates(&self) -> Res<Vec<Target>> {
        self.targets(&format!(
            "data_model IN ('tr098','tr181') AND {} AND device_key IN \
             (SELECT device_key FROM acs_tasks WHERE rpc = 'GetParameterValues' AND status = 'completed')",
            crate::devices::online_expr(self.d)
        ))
        .await
    }

    async fn history(&self, device_id: i64, rule_id: i64, bootstrap: &str) -> Res<Option<History>> {
        let sql = format!(
            "SELECT rule_hash, attempts, {} AS applied FROM acs_prov_state WHERE device_id = $1 AND rule_id = $2",
            self.d.ts("applied_at")
        );
        let row = sqlx::query(self.sql(&sql))
            .bind(device_id)
            .bind(rule_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(err)?;
        Ok(row.map(|r| {
            let applied = text(&r, "applied");
            History {
                rule_hash: text(&r, "rule_hash"),
                attempts: int(&r, "attempts"),
                applied: !applied.is_empty(),
                reset_since: !applied.is_empty() && bootstrap > applied.as_str(),
            }
        }))
    }

    #[allow(clippy::too_many_arguments)]
    async fn save_state(
        &self,
        device_id: i64,
        rule_id: i64,
        hash: &str,
        status: &str,
        attempts: i64,
        note: Option<&str>,
        applied: bool,
    ) -> Res<()> {
        let applied_sql = if applied { "{now}" } else { "NULL" };
        let keep = if applied {
            "excluded.applied_at"
        } else {
            "acs_prov_state.applied_at"
        };
        let sql = format!(
            "INSERT INTO acs_prov_state (device_id, rule_id, rule_hash, status, attempts, note, applied_at, checked_at) \
             VALUES ($1, $2, $3, $4, $5, $6, {applied_sql}, {{now}}) ON CONFLICT (device_id, rule_id) DO UPDATE SET \
             rule_hash = excluded.rule_hash, status = excluded.status, attempts = excluded.attempts, note = excluded.note, \
             applied_at = {keep}, checked_at = excluded.checked_at"
        );
        sqlx::query(self.sql(&sql))
            .bind(device_id)
            .bind(rule_id)
            .bind(hash.to_string())
            .bind(status.to_string())
            .bind(attempts as i32)
            .bind(note.map(|n| n.chars().take(400).collect::<String>()))
            .execute(&self.pool)
            .await
            .map_err(err)?;
        Ok(())
    }

    async fn create_task(
        &self,
        key: &str,
        request: AcsRequest,
        by: &str,
        idem: String,
    ) -> Res<i64> {
        let (view, _) = self
            .tasks
            .create(NewTask {
                device_key: key.to_string(),
                request,
                // Baca berkala seluruh parameter lama; perintah teknisi harus mendahuluinya.
                priority: if by == BY_AUTO { -10 } else { 0 },
                expires_in_secs: Some(3600),
                max_attempts: None,
                idempotency_key: Some(idem),
                created_by: Some(by.to_string()),
            })
            .await
            .map_err(err)?;
        Ok(view["id"].as_i64().unwrap_or(0))
    }

    async fn busy(&self, key: &str, by: &str) -> Res<bool> {
        Ok(!self
            .rows(
                "SELECT id FROM acs_tasks WHERE device_key = $1 AND created_by = $2 AND status IN ('queued','running') LIMIT 1",
                &[key, by],
            )
            .await?
            .is_empty())
    }

    /// Simulasi satu aturan tanpa efek samping.
    pub async fn preview(&self, rule: &Rule) -> Res<Value> {
        let vars = self.vars(&rule.def).await?;
        let hash = provision::hash(&rule.def, &vars);
        let (mut devices, mut change, mut ok, mut blocked, mut failed) = (0, 0, 0, 0, 0);
        let mut sample = Vec::new();
        for t in self.candidates().await?.into_iter().take(400) {
            if !rule.def.filter.matches(&t.dev) {
                continue;
            }
            devices += 1;
            let plan = provision::plan(&rule.def, &t.dev, &self.params_of(t.id).await?, &vars);
            let history = self.history(t.id, rule.id, &t.last_bootstrap).await?;
            match provision::evaluate(&plan, &hash, history.as_ref()) {
                Outcome::Ok(_) => ok += 1,
                Outcome::Blocked(_) => blocked += 1,
                Outcome::Failed(_) => failed += 1,
                Outcome::Change(todo, _) => {
                    change += 1;
                    if sample.len() < 20 {
                        let changes: Vec<Value> = todo
                            .iter()
                            .take(12)
                            .map(|c| json!({ "path": c.path, "secret": c.secret, "value": (!c.secret).then_some(&c.value) }))
                            .collect();
                        sample.push(
                            json!({ "device_key": t.key, "serial": t.serial, "changes": changes }),
                        );
                    }
                }
            }
        }
        Ok(
            json!({ "devices": devices, "would_change": change, "ok": ok, "blocked": blocked, "failed": failed, "sample": sample }),
        )
    }

    /// Baca cabang yang dipakai aturan aktif tetapi tidak ikut dibaca berkala (`X_HW_Security`,
    /// `Firewall`, `X_FH_ACL`, akun web, ...). Meminta cabang yang tidak dimiliki modem membuat
    /// seluruh permintaan ditolak, jadi yang belum dikenal dicari lewat satu baca penuh (tiap
    /// minggu, atau setelah factory reset); yang sudah dikenal dibaca ulang tiap hari.
    /// `true` bila ada tugas baca baru.
    async fn read_branches(
        &self,
        t: &Target,
        rules: &[&Rule],
        params: &BTreeMap<String, (String, bool)>,
    ) -> Res<bool> {
        let covered = self.refresh_names(&t.profile_key, &t.dev.data_model);
        let wanted: BTreeSet<String> = rules
            .iter()
            .flat_map(|r| provision::branches(&r.def, &t.dev, &covered))
            .collect();
        if wanted.is_empty() {
            return Ok(false);
        }
        let known: Vec<String> = wanted
            .iter()
            .filter(|b| {
                params
                    .range((*b).clone()..)
                    .next()
                    .is_some_and(|(p, _)| p.starts_with(b.as_str()))
            })
            .cloned()
            .collect();
        let day = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 86400)
            .unwrap_or(0);
        // Dibulatkan ke jam: ada modem yang mengirim BOOTSTRAP di tiap sesi.
        let boot: String = t
            .last_bootstrap
            .chars()
            .filter(char::is_ascii_digit)
            .take(10)
            .collect();
        let mut plans = Vec::new();
        if known.len() < wanted.len() {
            let root = format!("{}.", provision::root_of(&t.dev.data_model));
            // Tersebar antar-modem: minggu tiap modem mulai di hari yang berbeda.
            let week = (day + t.id.unsigned_abs() % 7) / 7;
            plans.push((format!("provfull{}-{week}-{boot}", t.id), vec![root]));
        }
        if !known.is_empty() {
            plans.push((format!("provread{}-{day}-{boot}", t.id), known));
        }
        for (idem, names) in plans {
            let exists = !self
                .rows(
                    "SELECT id FROM acs_tasks WHERE idempotency_key = $1 LIMIT 1",
                    &[&idem],
                )
                .await?
                .is_empty();
            if !exists {
                self.create_task(
                    &t.key,
                    AcsRequest::GetParameterValues { names },
                    BY_PROV,
                    idem,
                )
                .await?;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Satu putaran penerapan aturan yang aktif. Mengembalikan jumlah tugas tulis yang diantrekan.
    pub async fn run_rules(&self) -> Res<usize> {
        let rules: Vec<Rule> = self
            .rules()
            .await?
            .into_iter()
            .filter(|r| r.enabled)
            .collect();
        if rules.is_empty() {
            return Ok(0);
        }
        let mut prepared = Vec::new();
        for rule in rules {
            let vars = self.vars(&rule.def).await?;
            let hash = provision::hash(&rule.def, &vars);
            prepared.push((rule, vars, hash));
        }
        let mut devices = self.candidates().await?;
        // Bergilir: yang paling lama tidak diperiksa (atau belum pernah) lebih dulu.
        let checked: BTreeMap<i64, String> = self
            .rows(
                &format!("SELECT device_id, {} AS at FROM (SELECT device_id, MIN(checked_at) AS first_check FROM acs_prov_state GROUP BY device_id) s", self.d.ts("first_check")),
                &[],
            )
            .await?
            .iter()
            .map(|r| (int(r, "device_id"), text(r, "at")))
            .collect();
        devices.sort_by_key(|t| (checked.get(&t.id).cloned(), t.id));
        let bucket = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 3600)
            .unwrap_or(0);
        let mut queued = 0;
        let mut reads = 0;
        for t in devices.iter().take(CHECK_LIMIT) {
            if self.busy(&t.key, BY_PROV).await? {
                continue; // tunggu tugas sebelumnya (tulis + baca ulang) selesai
            }
            let params = self.params_of(t.id).await?;
            if reads < REFRESH_LIMIT {
                let active: Vec<&Rule> = prepared
                    .iter()
                    .map(|(r, _, _)| r)
                    .filter(|r| r.def.filter.matches(&t.dev))
                    .collect();
                if self.read_branches(t, &active, &params).await? {
                    reads += 1;
                    // Catat giliran agar modem lain tidak menunggu bacaan ini.
                    for (rule, _, hash) in &prepared {
                        if !rule.def.filter.matches(&t.dev) {
                            continue;
                        }
                        let h = self.history(t.id, rule.id, &t.last_bootstrap).await?;
                        let (old, tries) =
                            h.map_or((hash.clone(), 0), |h| (h.rule_hash, h.attempts));
                        let note = Some("membaca parameter aturan dari modem");
                        self.save_state(t.id, rule.id, &old, "blocked", tries, note, false)
                            .await?;
                    }
                    continue;
                }
            }
            for (rule, vars, hash) in &prepared {
                if !rule.def.filter.matches(&t.dev) {
                    continue;
                }
                let plan = provision::plan(&rule.def, &t.dev, &params, vars);
                let history = self.history(t.id, rule.id, &t.last_bootstrap).await?;
                let attempts = history
                    .as_ref()
                    .filter(|h| &h.rule_hash == hash)
                    .map_or(0, |h| h.attempts);
                match provision::evaluate(&plan, hash, history.as_ref()) {
                    // Sudah sesuai → hitungan percobaan diulang dari nol.
                    Outcome::Ok(note) => {
                        self.save_state(t.id, rule.id, hash, "ok", 0, note.as_deref(), false)
                            .await?
                    }
                    Outcome::Blocked(note) => {
                        self.save_state(
                            t.id,
                            rule.id,
                            hash,
                            "blocked",
                            attempts,
                            Some(&note),
                            false,
                        )
                        .await?
                    }
                    Outcome::Failed(note) => {
                        self.save_state(t.id, rule.id, hash, "failed", attempts, Some(&note), false)
                            .await?
                    }
                    Outcome::Change(todo, note) => {
                        if rule.mode != "apply" || queued >= CYCLE_TASK_LIMIT {
                            self.save_state(
                                t.id,
                                rule.id,
                                hash,
                                "dry_run",
                                attempts,
                                Some(&note),
                                false,
                            )
                            .await?;
                            continue;
                        }
                        let attempt = attempts + 1;
                        let short = &hash[..8];
                        let request = AcsRequest::SetParameterValues {
                            params: todo
                                .iter()
                                .map(|c| ParamValue {
                                    name: c.path.clone(),
                                    value: c.value.clone(),
                                    xsd_type: c.typ.clone(),
                                })
                                .collect(),
                            parameter_key: format!("acs-prov-{}", rule.id),
                        };
                        let idem = format!("prov{}-{}-{short}-{attempt}-{bucket}", rule.id, t.id);
                        match self.create_task(&t.key, request, BY_PROV, idem).await {
                            Ok(_) => {
                                self.save_state(
                                    t.id,
                                    rule.id,
                                    hash,
                                    "applied",
                                    attempt,
                                    Some(&note),
                                    true,
                                )
                                .await?;
                                queued += 1;
                                let names: Vec<String> = todo
                                    .iter()
                                    .filter(|c| !c.secret)
                                    .take(100)
                                    .map(|c| c.path.clone())
                                    .collect();
                                if !names.is_empty() {
                                    let idem = format!(
                                        "provv{}-{}-{short}-{attempt}-{bucket}",
                                        rule.id, t.id
                                    );
                                    if let Err(e) = self
                                        .create_task(
                                            &t.key,
                                            AcsRequest::GetParameterValues { names },
                                            BY_PROV,
                                            idem,
                                        )
                                        .await
                                    {
                                        tracing::warn!(device = %t.key, error = %e, "baca ulang provision tidak diantrekan");
                                    }
                                }
                            }
                            Err(e) => {
                                self.save_state(
                                    t.id,
                                    rule.id,
                                    hash,
                                    "failed",
                                    attempt,
                                    Some(&e),
                                    false,
                                )
                                .await?
                            }
                        }
                    }
                }
            }
        }
        Ok(queued)
    }

    pub async fn seed_rules(&self, by: &str) -> Res<usize> {
        let have: BTreeSet<String> = self
            .rules()
            .await?
            .into_iter()
            .filter_map(|r| r.builtin_key)
            .collect();
        let mut n = 0;
        for b in provision::builtins() {
            if have.contains(b.key) {
                continue;
            }
            let rule = Rule {
                id: 0,
                builtin_key: Some(b.key.into()),
                name: b.name.into(),
                enabled: false,
                mode: "dry_run".into(),
                def: b.def,
            };
            self.insert_rule(&rule, by).await?;
            n += 1;
        }
        Ok(n)
    }

    // ------------------------------------------------------------ preset

    pub async fn presets(&self) -> Res<Vec<Preset>> {
        Ok(self
            .rows("SELECT id, builtin_key, name, enabled, mode, def, last_event_id, matched, executed FROM acs_presets ORDER BY id", &[])
            .await?
            .iter()
            .map(|r| Preset {
                id: int(r, "id"),
                builtin_key: r.try_get::<Option<String>, _>("builtin_key").ok().flatten(),
                name: text(r, "name"),
                enabled: int(r, "enabled") == 1,
                mode: text(r, "mode"),
                def: serde_json::from_str(&text(r, "def")).unwrap_or_default(),
                last_event_id: int(r, "last_event_id"),
                matched: int(r, "matched"),
                executed: int(r, "executed"),
            })
            .collect())
    }

    async fn max_event_id(&self) -> Res<i64> {
        Ok(self
            .rows(
                "SELECT COALESCE(MAX(id), 0) AS n FROM acs_device_events",
                &[],
            )
            .await?
            .first()
            .map_or(0, |r| int(r, "n")))
    }

    /// `id == 0` = baru. Preset baru / baru diaktifkan mulai dari event terakhir (riwayat tidak diputar ulang).
    pub async fn save_preset(&self, p: &Preset, restart: bool, by: &str) -> Res<i64> {
        let def = serde_json::to_string(&p.def).map_err(err)?;
        if p.id == 0 {
            let row = sqlx::query(self.sql(
                "INSERT INTO acs_presets (builtin_key, name, enabled, mode, def, last_event_id, updated_at, updated_by) \
                 VALUES ($1, $2, $3, $4, $5, $6, {now}, $7) RETURNING id",
            ))
            .bind(p.builtin_key.clone())
            .bind(p.name.clone())
            .bind(i32::from(p.enabled))
            .bind(p.mode.clone())
            .bind(def)
            .bind(self.max_event_id().await?)
            .bind(by.to_string())
            .fetch_one(&self.pool)
            .await
            .map_err(err)?;
            return Ok(int(&row, "id"));
        }
        let last = if restart {
            self.max_event_id().await?
        } else {
            p.last_event_id
        };
        sqlx::query(self.sql(
            "UPDATE acs_presets SET name = $1, enabled = $2, mode = $3, def = $4, last_event_id = $5, updated_at = {now}, updated_by = $6 WHERE id = $7",
        ))
        .bind(p.name.clone())
        .bind(i32::from(p.enabled))
        .bind(p.mode.clone())
        .bind(def)
        .bind(last)
        .bind(by.to_string())
        .bind(p.id)
        .execute(&self.pool)
        .await
        .map_err(err)?;
        Ok(p.id)
    }

    pub fn refresh_names(&self, profile_key: &str, data_model: &str) -> Vec<String> {
        let root = format!("{}.", provision::root_of(data_model));
        let names: Vec<String> = crate::profiles::builtin()
            .map(|set| {
                set.refresh(profile_key)
                    .iter()
                    .filter(|r| r.starts_with(&root))
                    .take(16)
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        if names.is_empty() { vec![root] } else { names }
    }

    async fn act(
        &self,
        preset: &Preset,
        a: &Action,
        t: &Target,
        tags: &mut BTreeSet<String>,
        bucket: u64,
    ) -> Res<bool> {
        match (a.kind.as_str(), &a.tag, a.rule_id) {
            ("add_tag", Some(tag), _) => {
                if tags.contains(tag) || tags.len() >= MAX_TAGS {
                    return Ok(false);
                }
                self.add_tag(t.id, tag).await?;
                tags.insert(tag.clone());
                Ok(true)
            }
            ("remove_tag", Some(tag), _) => {
                if !tags.remove(tag) {
                    return Ok(false);
                }
                self.remove_tag(t.id, tag).await?;
                Ok(true)
            }
            ("run_workflow", _, _) => {
                let Some(kind) = a
                    .workflow
                    .as_deref()
                    .filter(|k| crate::workflows::PRESET_KINDS.contains(k))
                else {
                    return Ok(false);
                };
                let args = crate::workflows::Args::default();
                Ok(self
                    .create_workflow(t.id, kind, &args, None, BY_PRESET, true)
                    .await?
                    .is_some())
            }
            ("run_provision", _, Some(rule)) => {
                // Majukan giliran pemeriksaan; aturan tetap mengikuti dry_run/apply-nya sendiri.
                let r = sqlx::query(self.sql("UPDATE acs_prov_state SET checked_at = '1970-01-01 00:00:00' WHERE device_id = $1 AND rule_id = $2"))
                    .bind(t.id)
                    .bind(rule)
                    .execute(&self.pool)
                    .await
                    .map_err(err)?;
                Ok(r.rows_affected() > 0)
            }
            ("refresh_params", _, _) => {
                if !matches!(t.dev.data_model.as_str(), "tr098" | "tr181") {
                    return Ok(false);
                }
                let names = self.refresh_names(&t.profile_key, &t.dev.data_model);
                let idem = format!("preset{}-{}-{bucket}", preset.id, t.id);
                self.create_task(
                    &t.key,
                    AcsRequest::GetParameterValues { names },
                    BY_PRESET,
                    idem,
                )
                .await?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    /// Proses event baru untuk semua preset aktif.
    pub async fn run_presets(&self) -> Res<()> {
        let bucket = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 3600)
            .unwrap_or(0);
        for p in self.presets().await?.into_iter().filter(|p| p.enabled) {
            let events = sqlx::query(self.sql(
                "SELECT id, device_id, code FROM acs_device_events WHERE id > $1 ORDER BY id LIMIT $2",
            ))
            .bind(p.last_event_id)
            .bind(EVENT_BATCH)
            .fetch_all(&self.pool)
            .await
            .map_err(err)?;
            let Some(last) = events.last().map(|r| int(r, "id")) else {
                continue;
            };
            let want = provision::split(&p.def.events);
            let ids: BTreeSet<i64> = events
                .iter()
                .filter(|e| want.is_empty() || want.contains(&text(e, "code").to_lowercase()))
                .map(|e| int(e, "device_id"))
                .collect();
            let mut hits = Vec::new();
            if !ids.is_empty() {
                let list = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",");
                for t in self.targets(&format!("id IN ({list})")).await? {
                    let tags = self.tags_of(t.id).await?;
                    if p.def.filter.matches(&t.dev)
                        && (p.def.require_tag.is_empty() || tags.contains(&p.def.require_tag))
                    {
                        hits.push((t, tags));
                    }
                }
            }
            let (mut matched, mut executed) = (0, 0);
            if p.mode != "apply" {
                matched = hits.len() as i64;
            } else {
                for (t, mut tags) in hits {
                    let mut changed = false;
                    for a in &p.def.actions {
                        match self.act(&p, a, &t, &mut tags, bucket).await {
                            Ok(c) => changed |= c,
                            Err(e) => {
                                tracing::warn!(preset = p.id, device = %t.key, error = %e, "aksi preset gagal")
                            }
                        }
                    }
                    executed += i64::from(changed);
                }
            }
            // Bila modem dihapus di tengah putaran ini, penanda tidak boleh melewati event yang tersisa.
            let end = crate::removal::LAST_EVENT;
            sqlx::query(self.sql(&format!(
                "UPDATE acs_presets SET last_event_id = CASE WHEN $1 > {end} THEN {end} ELSE $1 END, matched = matched + $2, executed = executed + $3, last_run_at = {{now}} WHERE id = $4",
            )))
            .bind(last)
            .bind(matched)
            .bind(executed)
            .bind(p.id)
            .execute(&self.pool)
            .await
            .map_err(err)?;
        }
        Ok(())
    }

    pub async fn seed_presets(&self, by: &str) -> Res<usize> {
        self.seed_rules(by).await?;
        let rules: BTreeMap<String, i64> = self
            .rules()
            .await?
            .into_iter()
            .filter_map(|r| r.builtin_key.map(|k| (k, r.id)))
            .collect();
        let have: BTreeSet<String> = self
            .presets()
            .await?
            .into_iter()
            .filter_map(|p| p.builtin_key)
            .collect();
        let tag = |t: &str| Action {
            kind: "add_tag".into(),
            tag: Some(t.into()),
            rule_id: None,
            workflow: None,
        };
        let refresh = || Action {
            kind: "refresh_params".into(),
            tag: None,
            rule_id: None,
            workflow: None,
        };
        let prov = |k: &str| {
            rules.get(k).map(|id| Action {
                kind: "run_provision".into(),
                tag: None,
                rule_id: Some(*id),
                workflow: None,
            })
        };
        let workflow = |k: &str| {
            Some(Action {
                kind: "run_workflow".into(),
                tag: None,
                rule_id: None,
                workflow: Some(k.into()),
            })
        };
        // Padanan preset GenieACS multitab.
        let list: [(&str, &str, &str, Vec<Option<Action>>); 6] = [
            (
                "bootstrap",
                "bootstrap — tandai baru & ambil parameter",
                "0 BOOTSTRAP",
                vec![Some(tag("baru")), Some(refresh())],
            ),
            (
                "default",
                "default — segarkan parameter berkala",
                "2 PERIODIC",
                vec![Some(refresh())],
            ),
            (
                "inform",
                "inform — periksa ACS & Connection Request",
                "",
                vec![prov("acs_core")],
            ),
            (
                "connreq",
                "connreq — periksa Connection Request",
                "",
                vec![prov("acs_connreq")],
            ),
            (
                "useradmin",
                "useradmin — periksa akun admin modem",
                "",
                vec![prov("acs_admin")],
            ),
            (
                "remoteweb",
                "remoteweb — akses web remote (WAN)",
                "",
                vec![
                    prov("acs_remote_web"),
                    workflow("fh_acl_rules"),
                    workflow("zte_http_wan"),
                ],
            ),
        ];
        let mut n = 0;
        for (key, name, events, actions) in list {
            let Some(actions) = actions.into_iter().collect::<Option<Vec<_>>>() else {
                continue; // aturan yang ditunjuk sudah dihapus operator
            };
            if have.contains(key) {
                continue;
            }
            let def = PresetDef {
                events: events.into(),
                actions,
                ..PresetDef::default()
            };
            let p = Preset {
                id: 0,
                builtin_key: Some(key.into()),
                name: name.into(),
                enabled: false,
                mode: "dry_run".into(),
                def,
                last_event_id: 0,
                matched: 0,
                executed: 0,
            };
            self.save_preset(&p, false, by).await?;
            n += 1;
        }
        Ok(n)
    }

    /// Pasang bawaan SEKALI (yang dihapus operator tidak dipasang ulang otomatis).
    pub async fn seed_once(&self) -> Res<()> {
        match self.setting("seed_version").await?.as_deref() {
            Some("3") => return Ok(()),
            Some("2") => self.upgrade_remote_web_rule().await?,
            Some("1") => {
                self.upgrade_remoteweb().await?;
                self.upgrade_remote_web_rule().await?;
            }
            _ => {
                self.seed_presets("system").await?;
            }
        }
        self.set_setting("seed_version", "3").await
    }

    /// Lengkapi aturan "Akses web remote" bawaan dengan WAN kedua Huawei, hanya bila parameternya
    /// belum pernah diubah operator. Status dan mode aturan tetap.
    async fn upgrade_remote_web_rule(&self) -> Res<()> {
        const KEY: &str = "acs_remote_web";
        let Some(b) = provision::builtins().into_iter().find(|b| b.key == KEY) else {
            return Ok(());
        };
        let before: Vec<_> = b
            .def
            .params
            .iter()
            .filter(|i| i.needs.is_empty())
            .cloned()
            .collect();
        for mut rule in self.rules().await? {
            if rule.builtin_key.as_deref() == Some(KEY) && rule.def.params == before {
                rule.def.params = b.def.params.clone();
                self.save_rule(&rule, "system").await?;
            }
        }
        Ok(())
    }

    /// 0.9.0 memasang preset `remoteweb` tanpa workflow. Lengkapi hanya bila belum disentuh operator.
    async fn upgrade_remoteweb(&self) -> Res<()> {
        for mut p in self.presets().await? {
            let untouched = p.builtin_key.as_deref() == Some("remoteweb")
                && !p.enabled
                && p.def.actions.len() == 1
                && p.def.actions[0].kind == "run_provision";
            if untouched {
                for kind in crate::workflows::PRESET_KINDS {
                    p.def.actions.push(Action {
                        kind: "run_workflow".into(),
                        tag: None,
                        rule_id: None,
                        workflow: Some(kind.to_string()),
                    });
                }
                self.save_preset(&p, false, "system").await?;
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ ambil parameter berkala

    /// Modem online yang sudah waktunya dibaca ulang (hanya membaca, tidak mengubah apa pun).
    pub async fn run_autorefresh(&self) -> Res<usize> {
        let hours = self.refresh_hours().await?;
        if hours == 0 {
            return Ok(0);
        }
        let (due, retry) = (self.d.secs_ago(hours as u64 * 3600), self.d.secs_ago(3600));
        let online = self
            .targets(&format!(
                "data_model IN ('tr098','tr181') AND {}",
                crate::devices::online_expr(self.d)
            ))
            .await?;
        let bucket = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() / 3600)
            .unwrap_or(0);
        let mut queued = 0;
        for t in online {
            if queued >= REFRESH_LIMIT {
                break;
            }
            let sql = format!(
                "SELECT status, CASE WHEN COALESCE(finished_at, created_at) <= {due} THEN 1 ELSE 0 END AS old, \
                 CASE WHEN COALESCE(finished_at, created_at) <= {retry} THEN 1 ELSE 0 END AS retry \
                 FROM acs_tasks WHERE device_key = $1 AND idempotency_key LIKE 'auto%' AND status <> 'cancelled' \
                 ORDER BY id DESC LIMIT 1"
            );
            let last = self.rows(&sql, &[&t.key]).await?;
            let wanted = match last.first() {
                None => true,
                Some(r) => match text(r, "status").as_str() {
                    "queued" | "running" => false,
                    "completed" => int(r, "old") == 1,
                    _ => int(r, "retry") == 1,
                },
            };
            if wanted {
                let names = self.refresh_names(&t.profile_key, &t.dev.data_model);
                let idem = format!("auto{}-{bucket}", t.id);
                match self
                    .create_task(
                        &t.key,
                        AcsRequest::GetParameterValues { names },
                        BY_AUTO,
                        idem,
                    )
                    .await
                {
                    Ok(_) => queued += 1,
                    Err(e) => {
                        tracing::warn!(device = %t.key, error = %e, "ambil parameter otomatis gagal diantrekan")
                    }
                }
            }
        }
        Ok(queued)
    }

    pub async fn cycle(&self) {
        let t = Instant::now();
        let r = self.run_presets().await.map(|()| "selesai".to_string());
        note("1-preset", "Preset", t, r);
        let t = Instant::now();
        let r = self.run_autorefresh().await;
        if let Ok(n) = r
            && n > 0
        {
            tracing::info!(tasks = n, "ambil parameter otomatis");
        }
        note(
            "2-refresh",
            "Ambil parameter otomatis",
            t,
            r.map(|n| format!("{n} tugas dibuat")),
        );
        let t = Instant::now();
        let r = self.run_workflows().await.map(|()| "selesai".to_string());
        note("3-workflow", "Workflow", t, r);
        let t = Instant::now();
        let r = self.run_rules().await;
        if let Ok(n) = r
            && n > 0
        {
            tracing::info!(tasks = n, "provision diterapkan");
        }
        note(
            "4-provision",
            "Aturan provision",
            t,
            r.map(|n| format!("{n} tugas dibuat")),
        );
    }
}

/// Catat hasil satu bagian putaran; kegagalan juga ditulis ke log.
fn note(name: &'static str, label: &'static str, started: Instant, outcome: Res<String>) {
    if let Err(e) = &outcome {
        tracing::warn!(error = %e, job = label, "pekerjaan otomatis gagal");
    }
    crate::jobs::record(name, label, CYCLE_SECS, started, outcome);
}

/// Pemanggil modem dan kelanjutan workflow di dalam sesi. Hanya mode mandiri; di mode terpadu
/// NMS yang memutuskan kapan modem dipanggil.
pub fn install_hooks(auto: &Arc<Automation>, connreq: Arc<crate::connreq::ConnReq>) {
    let a = Automation {
        pool: auto.pool.clone(),
        d: auto.d,
        cipher: auto.cipher.clone(),
        tasks: auto.tasks.clone(),
        server: auto.server.clone(),
    };
    let a = Arc::new(a);
    auto.tasks.on_idle(Box::new(move |key| {
        let a = a.clone();
        Box::pin(async move {
            a.continue_workflow(&key).await.unwrap_or_else(|e| {
                tracing::warn!(device = %key, error = %e, "workflow tidak bisa dilanjutkan di sesi ini");
                false
            })
        })
    }));
    crate::probe::spawn(auto.pool.clone(), auto.d, connreq.clone());
    crate::wake::spawn(auto.tasks.clone(), connreq);
}

pub fn spawn(auto: Arc<Automation>) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        if let Err(e) = auto.seed_once().await {
            tracing::warn!(error = %e, "preset bawaan tidak terpasang");
        }
        let mut tick = tokio::time::interval(Duration::from_secs(CYCLE_SECS));
        loop {
            tick.tick().await;
            auto.cycle().await;
        }
    })
}
