use super::*;
use std::{
    collections::HashMap,
    io::{BufRead, BufReader},
    process::{Command, Output, Stdio},
    sync::mpsc,
};

fn cli() -> Command {
    let bin =
        PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".opencode/bin/opencode");
    Command::new(if bin.is_file() {
        bin
    } else {
        "opencode".into()
    })
}

pub fn reload() -> Result<(), String> {
    let out = cli().arg("reload").output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err("Ricarica fallita, usa /reload in OpenCode".into())
    }
}

fn history() -> Command {
    let mut c = Command::new("/usr/bin/python3");
    c.args(["-I", "-c", include_str!("sessions.py")]);
    c.env("OC_ROUTER_ENV", concat!(env!("CARGO_MANIFEST_DIR"), "/.env"));
    c
}
fn output(cmd: &mut Command) -> Result<String, String> {
    let out = cmd
        .stdin(std::process::Stdio::null())
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| e.to_string())?;
    output_text(out)
}
fn output_text(out: Output) -> Result<String, String> {
    let result = String::from_utf8_lossy(&out.stdout)
        .trim_end_matches('\n')
        .to_owned();
    if out.status.success() {
        Ok(result)
    } else {
        let error = String::from_utf8_lossy(&out.stderr);
        Err(error
            .lines()
            .chain(result.lines())
            .find(|s| !s.trim().is_empty())
            .unwrap_or("Operazione fallita")
            .chars()
            .take(400)
            .collect())
    }
}
fn read() -> Result<Vec<SessionRow>, String> {
    output(&mut history())?
        .lines()
        .map(|line| {
            let v: Vec<_> = line.split('\t').collect();
            let [
                id,
                busy,
                project,
                path,
                model,
                detail,
                seen,
                title,
                status,
                action,
                subs,
                signal,
                edited,
            ] = v[..]
            else {
                return Err("Formato sessione non valido".into());
            };
            Ok(SessionRow {
                id: id.into(),
                live: busy == "1",
                signal: signal == "1",
                edited: edited == "1",
                project: project.into(),
                path: path.into(),
                model: model.into(),
                detail: detail.into(),
                seen: seen.into(),
                title: title.into(),
                status: status.into(),
                action: action.into(),
                subs: subs.replace('\x1e', "\n"),
            })
        })
        .collect()
}
const WORKER: &str = include_str!("../routing/worker.inc.jsonc");

#[cfg(target_os = "linux")]
pub fn install_routing(dir: &Path) -> Result<(), String> {
    if dir.with_file_name("opencode.jsonc").is_file()
        && dir.join("active").is_symlink()
        && TIERS.iter().all(|(tier, _)| {
            SLOTS.iter().all(|slot| dir.join(tier).join(slot).is_file())
        })
    {
        return Ok(());
    }

    macro_rules! profile {
        ($tier:literal) => {
            profile!($tier, "coding", "coding-fast", "coding-hard", "search", "review", "review-final")
        };
        ($tier:literal, $($slot:literal),+) => {
            [$(concat!($tier, "/", $slot, "=", include_str!(concat!("../routing/", $tier, "/", $slot)))),+]
        };
    }

    let mut command = Command::new("/bin/bash");
    command
        .args(["-c", include_str!("../install-routing.sh"), "oc-router", "--ui"])
        .args(profile!("opencode"))
        .args(profile!("openrouter"))
        .args(profile!("free"));
    output(&mut command).map(|_| ())
}

pub fn worker_enabled(dir: &Path) -> Result<bool, String> {
    let path = dir.with_file_name("opencode.jsonc");
    let text = std::fs::read_to_string(&path)
        .map_err(|error| format!("{} · {error}", path.display()))?;
    if text.contains(WORKER) {
        Ok(true)
    } else if text.contains("routing/active/") {
        Err("Configurazione di routing personalizzata. Verifica opencode.jsonc.".into())
    } else {
        Ok(false)
    }
}

pub fn route(s: &mut State, args: &[&str]) {
    let Some((tx, _, wake)) = &s.live.channel else {
        return;
    };
    if s.live.switching {
        return;
    }
    let (tx, wake) = (tx.clone(), wake.clone());
    let mut command = Command::new("/usr/bin/python3");
    command
        .args(["-I", "-c", include_str!("../scripts/oc-tier")])
        .env("OC_ROUTER_BLOCK", WORKER)
        .args(args);
    s.live.switching = true;
    s.routing_error = None;
    std::thread::spawn(move || {
        let _ = tx.send(Event::Routing(output(&mut command)));
        wake();
    });
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ReportKind {
    Local,
    Analysis,
    Review,
}

enum Event {
    Routing(Result<String, String>),
    Rows(Result<Vec<SessionRow>, String>),
    LocalSummary(String, String),
    Report(String, ReportKind, String),
    Stats(Result<Vec<stats::Usage>, String>),
}
#[derive(Default)]
pub struct Live {
    channel: Option<(mpsc::Sender<Event>, mpsc::Receiver<Event>, rune::Waker)>,
    pub switching: bool,
    pub local_summaries: HashMap<String, String>,
    pub reports: HashMap<String, String>,
    pub pending: Option<String>,
    pub error: Option<String>,
    pub review_model: String,
}
fn latest_signal() -> Option<std::time::SystemTime> {
    let dir = PathBuf::from(std::env::var_os("HOME")?).join(".config/opencode-tray");
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("router-live-"))
        .filter_map(|e| e.metadata().ok()?.modified().ok())
        .max()
}
pub fn setup(s: &mut State, wake: rune::Waker) {
    if snapshot_mode() {
        return;
    }
    let (tx, rx) = mpsc::channel();
    s.live.channel = Some((tx.clone(), rx, wake.clone()));
    std::thread::spawn(move || {
        loop {
            let version = latest_signal();
            if tx.send(Event::Rows(read())).is_err() {
                break;
            }
            wake();
            let previous = version;
            for _ in 0..16 {
                std::thread::sleep(std::time::Duration::from_millis(250));
                if latest_signal() != previous {
                    break;
                }
            }
        }
    });
}
pub fn poll(s: &mut State, now: f64, _: &mut Tx) -> bool {
    let Some((tx, rx, wake)) = &s.live.channel else {
        return false;
    };
    if s.page == Page::Stats && !s.stats.loading && (s.stats.refresh || now - s.stats.last >= 15.) {
        s.stats.loading = true;
        s.stats.refresh = false;
        s.stats.last = now;
        let (tx, wake) = (tx.clone(), wake.clone());
        std::thread::spawn(move || {
            let result = output(history().arg("--stats")).and_then(stats::parse);
            let _ = tx.send(Event::Stats(result));
            wake();
        });
    }
    let mut change = false;
    let mut refresh = false;
    for event in rx.try_iter() {
        change = true;
        match event {
            Event::Routing(result) => {
                s.live.switching = false;
                s.routing_error = result.err();
                refresh = true;
            }
            Event::Stats(result) => {
                s.stats.data = Some(result);
                s.stats.loading = false;
            }
            Event::Rows(Ok(rows)) => {
                let selected = s.sessions.get(s.selected_session);
                s.selected_session = selected
                    .and_then(|old| rows.iter().position(|r| r.id == old.id))
                    .unwrap_or(0);
                refresh = true;
                s.sessions = rows;
                s.live.error = None;
            }
            Event::Rows(Err(e)) => {
                refresh = true;
                s.live.error = Some(e);
            }
            Event::LocalSummary(id, text) => {
                s.live.local_summaries.insert(id, text);
            }
            Event::Report(id, kind, text) => {
                s.live.pending = None;
                if kind == ReportKind::Local {
                    s.live.local_summaries.insert(id, text);
                } else {
                    s.live.reports.insert(id, text);
                }
            }
        }
    }
    if refresh && !s.live.switching {
        s.load_routing();
    }
    change
}
pub fn refresh_sessions(s: &mut State) {
    let Some((tx, _, wake)) = &s.live.channel else {
        return;
    };
    let (tx, wake) = (tx.clone(), wake.clone());
    std::thread::spawn(move || {
        let _ = tx.send(Event::Rows(read()));
        wake();
    });
}

pub fn report(s: &mut State, kind: ReportKind) {
    let Some(row) = s.sessions.get(s.selected_session) else {
        return;
    };
    let Some((tx, _, wake)) = &s.live.channel else {
        return;
    };
    if !s.worker_ready()
        || worker_enabled(&s.routing_dir) != Ok(true)
        || s.live.pending.is_some()
        || (kind == ReportKind::Review && row.live)
    {
        return;
    }
    let (tx, wake, id, path) = (tx.clone(), wake.clone(), row.id.clone(), row.path.clone());
    s.live.local_summaries.remove(&id);
    s.live.reports.remove(&id);
    let active = s.routing_dir.join("active");
    let model = match kind {
        ReportKind::Local => String::new(),
        ReportKind::Analysis => slot_model(&active.join("search")).unwrap_or_default(),
        ReportKind::Review => match slot_model(&active.join("review")) {
            Ok(model) => model,
            Err(error) => {
                s.live.reports.insert(id, format!("Errore · {error}"));
                return;
            }
        },
    };
    s.live.pending = Some(id.clone());
    match kind {
        ReportKind::Local => {
            s.live
                .local_summaries
                .insert(id.clone(), "Lettura della sessione…".into());
        }
        ReportKind::Analysis => {
            s.live
                .reports
                .insert(id.clone(), "Analisi del modello in corso…".into());
        }
        ReportKind::Review => {
            s.live
                .reports
                .insert(id.clone(), format!("Review in corso · {model}"));
        }
    }
    std::thread::spawn(move || {
        let result = match kind {
            ReportKind::Local => output(history().args(["--summary", &id])),
            ReportKind::Analysis => run_analysis(&id, &model, |local| {
                let _ = tx.send(Event::LocalSummary(id.clone(), local));
                wake();
            }),
            ReportKind::Review => run_review(&id, &path, &model),
        };
        let _ = tx.send(Event::Report(
            id,
            kind,
            result.unwrap_or_else(|e| format!("Errore · {e}")),
        ));
        wake();
    });
}

fn run_analysis(id: &str, model: &str, on_local: impl FnOnce(String)) -> Result<String, String> {
    let mut child = history()
        .args(["--analyze", id, model])
        .arg(cli().get_program())
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut reader = BufReader::new(child.stdout.as_mut().unwrap());
    let mut line = String::new();
    let first = reader.read_line(&mut line);
    if matches!(first, Ok(n) if n > 0) {
        on_local(line.trim_end().replace('\x1e', "\n"));
    }
    // A fast reply can already be buffered after the local summary.
    let mut buffered = reader.buffer().to_vec();
    let mut out = child.wait_with_output().map_err(|e| e.to_string())?;
    first.map_err(|e| e.to_string())?;
    if !buffered.is_empty() {
        buffered.append(&mut out.stdout);
        out.stdout = buffered;
    }
    output_text(out)
}

fn slot_model(slot: &Path) -> Result<String, String> {
    let name = slot.file_name().unwrap_or_default().to_string_lossy();
    let value = std::fs::read_to_string(slot).map_err(|e| format!("Slot {name} · {e}"))?;
    let model = value.trim();
    if model.starts_with('-')
        || model.contains(char::is_whitespace)
        || !model
            .split_once('/')
            .is_some_and(|(provider, id)| !provider.is_empty() && !id.is_empty())
    {
        return Err(format!("Modello {name} non valido"));
    }
    Ok(model.into())
}

fn run_review(id: &str, path: &str, model: &str) -> Result<String, String> {
    let text=output(cli().current_dir(path).args(["run","--session",id,"--fork","--agent","plan","--model",model,
        "Esegui una code review in sola lettura del lavoro di questa sessione. Controlla il diff relativo alla richiesta e le modifiche dei subagenti. Ignora modifiche estranee. Riporta in italiano problemi per gravità, file, riga e test mancanti. Se non puoi attribuire il diff alla sessione dichiaralo. Non modificare alcun file."]))?;
    if text.is_empty() {
        return Err("Review senza risposta".into());
    }
    Ok(format!("Review · {model}\n{text}"))
}
