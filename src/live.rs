use super::*;
use std::{collections::HashMap, sync::mpsc};

pub fn route(s: &mut State, change: routing::Change) {
    let Some((tx, _, wake)) = &s.live.channel else {
        return;
    };
    if s.live.switching || s.linked {
        return;
    }
    let (tx, wake, dir) = (tx.clone(), wake.clone(), s.routing_dir.clone());
    s.live.switching = true;
    s.routing_error = None;
    std::thread::spawn(move || {
        let _ = tx.send(Event::Routing(routing::apply(
            &dir,
            change,
            opencode::reload,
        )));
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
    Models(Result<String, String>),
    Routing(Result<(), String>),
    Rows(Result<Vec<SessionRow>, String>),
    LocalSummary(String, String),
    Report(String, ReportKind, String),
    Stats(Result<Vec<stats::Usage>, String>),
}
#[derive(Default)]
pub struct Live {
    channel: Option<(mpsc::Sender<Event>, mpsc::Receiver<Event>, rune::Waker)>,
    pub switching: bool,
    pub catalog_error: Option<String>,
    pub local_summaries: HashMap<String, String>,
    pub reports: HashMap<String, String>,
    pub pending: Option<String>,
    pub error: Option<String>,
    pub review_model: String,
}
fn latest_signal() -> Option<std::time::SystemTime> {
    let dir = files::tray();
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
    // Le voci già salvate sono subito disponibili, anche con la CLI lenta o assente.
    let (models_tx, models_wake) = (tx.clone(), wake.clone());
    std::thread::spawn(move || {
        let models = opencode::run(opencode::cli().arg("models"), None, 30);
        let _ = models_tx.send(Event::Models(models));
        models_wake();
    });
    std::thread::spawn(move || {
        loop {
            let version = latest_signal();
            if tx.send(Event::Rows(history::read())).is_err() {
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
            let result = history::statistics();
            let _ = tx.send(Event::Stats(result));
            wake();
        });
    }
    let mut change = false;
    let mut refresh = false;
    for event in rx.try_iter() {
        change = true;
        match event {
            Event::Models(Ok(output)) => {
                s.models_by_tier = model_catalog(&s.routing_dir, &parse_model_list(&output));
                s.open_slot = None;
                refresh = true;
            }
            Event::Models(Err(error)) => s.live.catalog_error = Some(error),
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
        let _ = tx.send(Event::Rows(history::read()));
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
        || routing::worker_enabled(&s.routing_dir) != Ok(true)
        || s.live.pending.is_some()
        || (kind == ReportKind::Review && row.live)
    {
        return;
    }
    let env = s.settings.path.clone();
    let (tx, wake, id, path) = (tx.clone(), wake.clone(), row.id.clone(), row.path.clone());
    s.live.local_summaries.remove(&id);
    s.live.reports.remove(&id);
    let Ok(tier) = routing::active(&s.routing_dir) else {
        return;
    };
    let active = s.routing_dir.join(tier);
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
            ReportKind::Local => history::report(&id, false).map(|(local, _)| local),
            ReportKind::Analysis => analysis::run(&id, &model, &env, |local| {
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

fn slot_model(slot: &Path) -> Result<String, String> {
    let name = slot.file_name().unwrap_or_default().to_string_lossy();
    let value = std::fs::read_to_string(slot).map_err(|e| format!("Slot {name} · {e}"))?;
    let model = value.trim();
    if routing::validate(model).is_err() {
        return Err(format!("Modello {name} non valido"));
    }
    Ok(model.into())
}

fn run_review(id: &str, path: &str, model: &str) -> Result<String, String> {
    let text=opencode::run(opencode::cli().current_dir(path).args(["run","--session",id,"--fork","--agent","plan","--model",model,
        "Esegui una code review in sola lettura del lavoro di questa sessione. Controlla il diff relativo alla richiesta e le modifiche dei subagenti. Ignora modifiche estranee. Riporta in italiano problemi per gravità, file, riga e test mancanti. Se non puoi attribuire il diff alla sessione dichiaralo. Non modificare alcun file."]), None, 300)?;
    if text.is_empty() {
        return Err("Review senza risposta".into());
    }
    Ok(format!("Review · {model}\n{text}"))
}
