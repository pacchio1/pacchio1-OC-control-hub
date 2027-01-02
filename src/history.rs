//! Lettura dello storico v2 di OpenCode. Ogni aggiornamento usa una transazione
//! di sola lettura, chiusa prima di contattare un modello.
mod summary;
mod usage;

use super::{SessionRow, files, stats};
use rusqlite::{Connection, OpenFlags, OptionalExtension, Result};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
    time::{Duration, SystemTime},
};

pub const SUMMARY_TITLE: &str = "OC Router · Riassunto";

struct Session {
    parent: Option<String>,
    title: String,
    path: String,
    model: String,
    agent: String,
    updated: i64,
    busy: bool,
    suspended: bool,
    archived: bool,
    outcome: String,
}

struct History {
    db: Connection,
    rows: HashMap<String, Session>,
    children: HashMap<String, Vec<String>>,
    signals: HashMap<String, Value>,
    now: i64,
}

struct Part {
    kind: String,
    data: Value,
    updated: i64,
    seq: i64,
}

struct Info {
    busy: bool,
    updated: i64,
    detail: String,
    action: String,
    status: String,
}

fn clean(value: &str, size: usize) -> String {
    value
        .replace('\0', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(size)
        .collect()
}

fn string(value: &Value) -> &str {
    value.as_str().unwrap_or_default()
}

fn model_name(provider: &str, id: &str) -> String {
    match (provider, id) {
        ("", "") => String::new(),
        ("", _) => id.into(),
        (_, "") => provider.into(),
        _ => format!("{provider}/{id}"),
    }
}

fn model_json(text: &str) -> String {
    let model: Value = serde_json::from_str(text).unwrap_or_default();
    let id = model["id"]
        .as_str()
        .or_else(|| model["modelID"].as_str())
        .unwrap_or_default();
    if id.is_empty() {
        return "—".into();
    }
    model_name(string(&model["providerID"]), id)
}

fn tray_signals(dir: &Path, now: i64) -> HashMap<String, Value> {
    let mut latest = HashMap::<String, (i64, Value)>::new();
    for file in fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = file.path();
        if !file
            .file_name()
            .to_string_lossy()
            .starts_with("router-live-")
            || path.extension().is_none_or(|ext| ext != "json")
        {
            continue;
        }
        let Ok(bytes) = fs::read(path) else { continue };
        let Ok(data) = serde_json::from_slice::<Value>(&bytes) else {
            continue;
        };
        let Some(ts) = data["ts"].as_i64() else {
            continue;
        };
        if !(0..25000).contains(&now.saturating_sub(ts)) {
            continue;
        }
        for row in data["rows"].as_array().into_iter().flatten() {
            let Some(id) = row["id"].as_str() else {
                continue;
            };
            if row["state"].is_string() && latest.get(id).is_none_or(|(stamp, _)| ts > *stamp) {
                latest.insert(id.into(), (ts, row.clone()));
            }
        }
    }
    latest.into_iter().map(|(id, (_, row))| (id, row)).collect()
}

fn activity(data: &Value) -> String {
    let name = string(&data["name"]);
    let input = &data["state"]["input"];
    let target = ["description", "filePath", "path", "pattern", "query"]
        .into_iter()
        .find_map(|k| input[k].as_str().filter(|v| !v.is_empty()));
    match target {
        Some(value) => clean(&format!("{name} · {value}"), 180),
        None => clean(name, 180),
    }
}

fn phase(tool: &str, fallback: &'static str) -> &'static str {
    match tool {
        "read" | "grep" | "glob" | "webfetch" | "websearch" | "search" | "list" | "codesearch" => {
            "search"
        }
        "edit" | "write" | "apply_patch" | "patch" => "coding",
        "task" | "agent" => "subagenti",
        _ => fallback,
    }
}

fn priority(status: &str) -> u8 {
    match status {
        "quota esaurita" => 4,
        "in attesa" => 3,
        "in corso" => 2,
        "esecuzione" => 1,
        _ => 0,
    }
}

impl History {
    fn open() -> std::result::Result<Self, String> {
        let path = files::database();
        if !path.is_file() {
            return Err(
                "Nessuna sessione disponibile. Avvia la prima sessione in OpenCode.".into(),
            );
        }
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as i64;
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        Connection::open_with_flags(path, flags)
            .and_then(|db| Self::load(db, now, tray_signals(&files::tray(), now)))
            .map_err(history_error)
    }

    fn load(db: Connection, now: i64, signals: HashMap<String, Value>) -> Result<Self> {
        db.busy_timeout(Duration::from_secs(1))?;
        db.execute_batch("BEGIN")?;
        let mut rows = HashMap::new();
        let mut children = HashMap::<String, Vec<String>>::new();
        {
            let mut statement = db.prepare(
                "SELECT id, parent_id, title, directory, model, agent,
                time_updated, time_busy, time_idle, time_suspended, time_archived, idle_outcome
                FROM session_v2 ORDER BY time_updated DESC",
            )?;
            let mut query = statement.query([])?;
            while let Some(row) = query.next()? {
                let id: String = row.get(0)?;
                let parent: Option<String> = row.get(1)?;
                if let Some(pid) = &parent {
                    children.entry(pid.clone()).or_default().push(id.clone());
                }
                let text = |i: usize| {
                    row.get::<_, Option<String>>(i)
                        .map(Option::unwrap_or_default)
                };
                let number = |i: usize| row.get::<_, Option<i64>>(i).map(Option::unwrap_or_default);
                let title = clean(&text(2)?, 180);
                let suspended = number(9)? != 0;
                let archived = number(10)? != 0;
                let session = Session {
                    parent,
                    title: if title.is_empty() { id.clone() } else { title },
                    path: text(3)?,
                    model: model_json(&text(4)?),
                    agent: text(5)?,
                    updated: number(6)?,
                    busy: !suspended && !archived && number(7)? > number(8)?,
                    suspended,
                    archived,
                    outcome: text(11)?,
                };
                rows.insert(id, session);
            }
        }
        Ok(Self {
            db,
            now,
            rows,
            children,
            signals,
        })
    }

    fn descendants<'a>(&'a self, id: &'a str) -> Vec<&'a str> {
        let mut seen = HashSet::from([id]);
        let mut pending = vec![id];
        let mut output = Vec::new();
        while let Some(parent) = pending.pop() {
            for child in self.children.get(parent).into_iter().flatten() {
                if seen.insert(child) {
                    pending.push(child);
                    output.push(child.as_str());
                }
            }
        }
        output.sort_by_key(|sid| std::cmp::Reverse(self.rows[*sid].updated));
        output
    }

    fn recent(&self, id: &str, limit: i64) -> Result<Vec<Part>> {
        self.db
            .prepare_cached(
                "SELECT p.type, p.data, p.time_updated, m.seq
            FROM (SELECT id, seq FROM session_message WHERE session_id=?1 AND type='assistant'
                  ORDER BY seq DESC LIMIT ?2) m
            JOIN session_part p ON p.message_id=m.id
            WHERE p.type IN ('tool','text') ORDER BY m.seq DESC, p.ordinal DESC LIMIT ?2",
            )?
            .query_map((id, limit), |row| {
                Ok(Part {
                    kind: row.get(0)?,
                    data: serde_json::from_str(&row.get::<_, String>(1)?).unwrap_or_default(),
                    updated: row.get(2)?,
                    seq: row.get(3)?,
                })
            })?
            .collect()
    }

    fn model(&self, id: &str, latest_message: bool) -> Result<String> {
        if let Some(model) = self
            .signals
            .get(id)
            .and_then(|r| r["model"].as_str())
            .filter(|v| !v.is_empty())
        {
            return Ok(clean(model, 180));
        }
        if latest_message
            && let Some(data) = self
                .db
                .query_row(
                    "SELECT data->'$.model' FROM session_message
             WHERE session_id=? AND type='assistant'
             AND coalesce(data->>'$.model.id', data->>'$.model.modelID') IS NOT NULL
             ORDER BY seq DESC LIMIT 1",
                    [id],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
        {
            return Ok(model_json(&data));
        }
        Ok(self.rows[id].model.clone())
    }

    fn info(&self, id: &str, parts: &[Part]) -> Info {
        let session = &self.rows[id];
        let agent = session.agent.as_str();
        let mut busy = session.busy;
        let mut status = match session.outcome.as_str() {
            _ if busy => "in corso",
            _ if session.suspended => "sospesa",
            "succeeded" => "completata",
            "failed" => "errore",
            "interrupted" => "interrotta",
            _ => "inattiva",
        };
        let mut detail = match agent {
            _ if agent.contains("review") => "review",
            "plan" | "explore" | "search" => "search",
            _ if agent.starts_with("build") || agent.starts_with("coding") => "coding",
            _ => "misti",
        };
        let mut action = if agent.is_empty() { "—" } else { agent }.to_string();
        if let Some(part) = parts.iter().find(|p| p.kind == "tool") {
            let data = &part.data;
            let state = &data["state"];
            action = activity(data);
            detail = if agent.contains("review")
                || string(&state["input"]["subagent_type"]).contains("review")
            {
                "review"
            } else {
                phase(string(&data["name"]), detail)
            };
            if matches!(string(&state["status"]), "error" | "failed") {
                action.push_str(" (errore)");
            }
        }
        if let Some(event) = self.signals.get(id) {
            let state = string(&event["state"]);
            busy = matches!(state, "working" | "shell" | "attention" | "quota");
            status = match state {
                "working" => "in corso",
                "shell" => "esecuzione",
                "quota" => "quota esaurita",
                "attention" => "in attesa",
                "idle" => "a riposo",
                _ => state,
            };
            let tool = clean(string(&event["activity"]), 180).to_lowercase();
            action = clean(string(&event["reason"]), 180);
            if action.is_empty() {
                action = tool.clone();
            }
            if action.is_empty() || state == "idle" {
                action = "—".into();
            }
            detail = if state == "idle" {
                "idle"
            } else if agent.contains("review") || tool.contains("review") {
                "review"
            } else if tool == "subagent" {
                "subagenti"
            } else {
                phase(&tool, if state == "shell" { "shell" } else { detail })
            };
        }
        let updated = parts
            .iter()
            .map(|p| p.updated)
            .fold(session.updated, i64::max);
        Info {
            busy,
            updated,
            detail: detail.into(),
            action,
            status: status.into(),
        }
    }

    fn edited(&self, id: &str, turn: i64) -> Result<bool> {
        self.db
            .prepare_cached(
                "SELECT EXISTS(
            SELECT 1 FROM session_message m JOIN session_part p ON p.message_id=m.id
            WHERE m.session_id=? AND m.time_created>=? AND p.type='tool'
            AND p.data->>'$.name' IN ('edit','write','apply_patch','patch')
            AND p.data->>'$.state.status'='completed')",
            )?
            .query_row((id, turn), |row| row.get(0))
    }

    fn seen(&self, updated: i64) -> Result<String> {
        let age = self.now.saturating_sub(updated) / 1000;
        Ok(match age {
            ..10 => "ora".into(),
            10..60 => format!("{age}s fa"),
            60..3600 => format!("{} min fa", age / 60),
            _ => self.db.prepare_cached(
                "SELECT coalesce(strftime('%d/%m/%Y %H:%M', ? / 1000, 'unixepoch','localtime'), '—')")?
                .query_row([updated], |row| row.get(0))?,
        })
    }

    fn list(&self) -> Result<Vec<SessionRow>> {
        let mut result = Vec::new();
        for (id, session) in &self.rows {
            if session
                .parent
                .as_ref()
                .is_some_and(|p| self.rows.contains_key(p))
                || (session.archived && session.title == SUMMARY_TITLE)
            {
                continue;
            }
            let mut info = self.info(id, &self.recent(id, 3)?);
            let mut signal = self.signals.contains_key(id);
            let turn = self
                .db
                .prepare_cached(
                    "SELECT time_created FROM session_message
                WHERE session_id=? AND type='user' ORDER BY seq DESC LIMIT 1",
                )?
                .query_row([id], |r| r.get(0))
                .optional()?
                .unwrap_or(0);
            let mut edited = self.edited(id, turn)?;
            let mut subs = Vec::new();
            for sid in self.descendants(id) {
                let child = &self.rows[sid];
                let sub = self.info(sid, &self.recent(sid, 3)?);
                let name = if child.agent.is_empty() {
                    &child.title
                } else {
                    &child.agent
                };
                edited = edited || self.edited(sid, turn)?;
                if sub.busy && priority(&sub.status) > priority(&info.status) {
                    info.status.clone_from(&sub.status);
                    info.action = format!("{name} · {}", sub.action);
                    info.detail = "subagenti".into();
                    signal = self.signals.contains_key(sid);
                }
                info.busy |= sub.busy;
                info.updated = info.updated.max(sub.updated);
                subs.push(format!(
                    "{name} · {} · {} · {}",
                    sub.status, sub.detail, sub.action
                ));
            }
            let project = Path::new(&session.path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("/");
            result.push((
                priority(&info.status),
                info.updated,
                SessionRow {
                    id: id.clone(),
                    live: info.busy,
                    signal,
                    edited,
                    project: project.into(),
                    path: session.path.clone(),
                    model: self.model(id, false)?,
                    detail: info.detail,
                    seen: self.seen(info.updated)?,
                    title: session.title.clone(),
                    status: info.status,
                    action: info.action,
                    subs: subs.join("\n"),
                },
            ));
        }
        result.sort_by(|a, b| (b.0, b.1, &b.2.id).cmp(&(a.0, a.1, &a.2.id)));
        Ok(result.into_iter().map(|(_, _, row)| row).collect())
    }
}

fn history_error(e: rusqlite::Error) -> String {
    format!("Storico OpenCode non disponibile · {e}")
}

pub fn read() -> std::result::Result<Vec<SessionRow>, String> {
    History::open()?.list().map_err(history_error)
}

pub fn report(id: &str, analyze: bool) -> std::result::Result<(String, String), String> {
    let history = History::open()?;
    if !history.rows.contains_key(id) {
        return Err("La sessione selezionata non è più disponibile.".into());
    }
    history.report(id, analyze).map_err(history_error)
}

pub fn statistics() -> std::result::Result<Vec<stats::Usage>, String> {
    let history = History::open()?;
    let prices = fs::read(files::models())
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    history.statistics(&prices).map_err(history_error)
}

#[cfg(test)]
mod tests;
