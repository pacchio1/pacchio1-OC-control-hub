use super::*;
use std::{collections::HashMap, process::Command, sync::mpsc};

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
    c
}
fn output(cmd: &mut Command) -> Result<String, String> {
    let out = cmd
        .stdin(std::process::Stdio::null())
        .env("NO_COLOR", "1")
        .output()
        .map_err(|e| e.to_string())?;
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
enum Event {
    Rows(Result<Vec<SessionRow>, String>),
    Report(String, String),
    Stats(Result<Vec<stats::Usage>, String>),
}
#[derive(Default)]
pub struct Live {
    channel: Option<(mpsc::Sender<Event>, mpsc::Receiver<Event>, rune::Waker)>,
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
    for event in rx.try_iter() {
        change = true;
        match event {
            Event::Stats(result) => {
                s.stats.data = Some(result);
                s.stats.loading = false;
            }
            Event::Rows(Ok(rows)) => {
                let selected = s.sessions.get(s.selected_session);
                s.selected_session = selected
                    .and_then(|old| rows.iter().position(|r| r.id == old.id))
                    .unwrap_or(0);
                s.live.review_model = std::fs::read_to_string(s.routing_dir.join("active/review"))
                    .unwrap_or_default()
                    .trim()
                    .into();
                s.sessions = rows;
                s.live.error = None;
            }
            Event::Rows(Err(e)) => s.live.error = Some(e),
            Event::Report(id, text) => {
                s.live.pending = None;
                s.live.reports.insert(id, text);
            }
        }
    }
    change
}
pub fn report(s: &mut State, review: bool) {
    let Some(row) = s.sessions.get(s.selected_session) else {
        return;
    };
    let Some((tx, _, wake)) = &s.live.channel else {
        return;
    };
    if s.live.pending.is_some() || (review && row.live) {
        return;
    }
    let (tx, wake, id, path) = (tx.clone(), wake.clone(), row.id.clone(), row.path.clone());
    let slot = s
        .routing_dir
        .join("active")
        .join(if review { "review" } else { "search" });
    let model = match slot_model(&slot) {
        Ok(model) => model,
        Err(error) => {
            s.live.reports.insert(id, format!("Errore · {error}"));
            return;
        }
    };
    s.live.pending = Some(id.clone());
    s.live.reports.insert(
        id.clone(),
        if review {
            format!("Review in corso · {model}")
        } else {
            format!("Riassunto in corso · Search · {model}")
        },
    );
    std::thread::spawn(move || {
        let result = if review {
            run_review(&id, &path, &model)
        } else {
            output(
                history()
                    .args(["--summary", &id, &model])
                    .arg(cli().get_program()),
            )
            .map(|text| format!("Riassunto · Search · {model}\n{text}"))
            .map_err(|error| format!("Search · {model} · {error}"))
        };
        let _ = tx.send(Event::Report(
            id,
            result.unwrap_or_else(|e| format!("Errore · {e}")),
        ));
        wake();
    });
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
