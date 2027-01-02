//! OC Router UI (rune) - layout allineato alla preview HTML.
//! L'eseguibile contiene profili, configurazione e lettura dello storico.

#![forbid(unsafe_code)]
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod analysis;
mod files;
mod history;
mod live;
mod opencode;
mod routing;
mod settings;
mod stats;
mod tier;
use rune::{AppSpec, Cx, El, col, el, row, text};
use rune::{
    Color, Cursor, Curve, Easing, Pixels, ScrollSpec, Shape, SurfaceFit, SvgRasterOptions,
    TextStyle, Tx,
};
use std::path::{Path, PathBuf};

const MOCK_MODELS: [&[&str]; 3] = [
    &[
        "opencode/mimo-v2.6-flash-free",
        "opencode/muse-ember-1.1-free",
        "opencode/deepseek-v4.1-flash-free",
        "opencode/hy4-flash-free",
    ],
    &[
        "console-openrouter/xiaomi/mimo-v2.6-flash",
        "console-openrouter/meta/muse-ember-1.1",
        "console-openrouter/deepseek/deepseek-v4.1-flash-1214",
        "console-openrouter/tencent/hy4.1-flash",
    ],
    &[
        "opencode/subq-savant-1.4-free",
        "console-openrouter/nvidia/nemotron-3.5-lightning:free",
    ],
];
const DEFAULT_SLOT_MODEL_IDX: [[usize; 6]; 3] =
    [[0, 1, 2, 3, 2, 2], [0, 1, 2, 3, 2, 2], [0, 1, 0, 1, 0, 0]];

const TIERS: &[(&str, &str)] = &[
    ("opencode", "OpenCode"),
    ("openrouter", "OpenRouter"),
    ("free", "complete free"),
];
const SLOTS: &[&str] = &[
    "coding",
    "coding-fast",
    "review",
    "search",
    "review-final",
    "coding-hard",
];

fn snapshot_mode() -> bool {
    std::env::var_os("OC_ROUTER_SNAPSHOT").is_some()
}
const NAV: &[(Page, &str, &str)] = &[
    (
        Page::Sessions,
        "INFO sessioni",
        include_str!("../ICONS/info-octagon.svg"),
    ),
    (
        Page::Router,
        "OC Router",
        include_str!("../ICONS/route-alt-left.svg"),
    ),
    (Page::Skills, "Skill", include_str!("../ICONS/ad-2.svg")),
    (Page::Plugins, "Plugin", include_str!("../ICONS/puzzle.svg")),
    (Page::Agents, "Agents", include_str!("../ICONS/bot-id.svg")),
    (
        Page::Stats,
        "Statistiche",
        include_str!("../ICONS/chart-bar-ascending.svg"),
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Router,
    Sessions,
    Skills,
    Plugins,
    Agents,
    Stats,
    Settings,
}

#[derive(Clone, Debug)]
struct Catalog {
    title: &'static str,
    on_path: String,
    off_path: String,
    on: Vec<String>,
    off: Vec<String>,
    action: Option<String>,
}
impl Catalog {
    fn new(title: &'static str, on_path: &str, off_path: &str, on: Vec<&str>) -> Self {
        Self {
            title,
            on_path: on_path.into(),
            off_path: off_path.into(),
            on: on.into_iter().map(String::from).collect(),
            off: vec![],
            action: None,
        }
    }
    fn connect(&mut self, root: &Path, folder: &str, backup: &str) {
        let dir = root.join(folder);
        let parent = dir
            .canonicalize()
            .ok()
            .and_then(|p| p.parent().map(Path::to_owned))
            .unwrap_or_else(|| root.into());
        self.on_path = dir.display().to_string();
        self.off_path = parent.join(backup).display().to_string();
        self.refresh();
    }
    fn refresh(&mut self) {
        let scan = |path: &str| -> std::io::Result<Vec<String>> {
            let mut list = Vec::new();
            for entry in std::fs::read_dir(path)? {
                let path = entry?.path();
                let ext = path.extension().and_then(|v| v.to_str()).unwrap_or("");
                if match self.title {
                    "Skills" => path.is_dir() && path.join("SKILL.md").is_file(),
                    "Plugin" => {
                        path.is_file() && matches!(ext, "js" | "ts" | "mjs" | "cjs" | "mts" | "cts")
                    }
                    _ => path.is_file() && ext == "md",
                } && let Some(name) = path.file_name().and_then(|v| v.to_str())
                {
                    list.push(name.into());
                }
            }
            list.sort();
            Ok(list)
        };
        for (dir, items) in [
            (&self.on_path, &mut self.on),
            (&self.off_path, &mut self.off),
        ] {
            items.clear();
            match scan(dir) {
                Ok(list) => *items = list,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => self.action = Some(format!("{dir} · {e}")),
            }
        }
    }
    fn toggle(&mut self, name: &str) {
        let (from, to, src, dst) = if self.on.iter().any(|v| v == name) {
            (&mut self.on, &mut self.off, &self.on_path, &self.off_path)
        } else {
            (&mut self.off, &mut self.on, &self.off_path, &self.on_path)
        };
        let Some(index) = from.iter().position(|v| v == name) else {
            return;
        };
        if cfg!(test) || snapshot_mode() {
            to.push(from.remove(index));
            self.action = Some(format!(r#"Azione: mv "{src}/{name}" "{dst}/{name}""#));
            return;
        }
        let source = Path::new(src).join(name);
        let dest = Path::new(dst).join(name);
        let moved = (|| -> std::io::Result<()> {
            std::fs::create_dir_all(dst)?;
            files::move_item(&source, &dest)
        })();
        let status = if dst == &self.on_path {
            "attivato"
        } else {
            "disattivato"
        };
        self.action = Some(match moved {
            Ok(()) => format!(
                "{name} · {status} · {}",
                opencode::reload()
                    .err()
                    .unwrap_or_else(|| "OpenCode ricaricato".into())
            ),
            Err(e) => format!("{name} · {e}"),
        });
        self.refresh();
    }
}

#[derive(Default)]
struct SessionRow {
    signal: bool,
    edited: bool,
    live: bool,
    id: String,
    title: String,
    status: String,
    action: String,
    subs: String,
    project: String,
    path: String,
    model: String,
    detail: String,
    seen: String,
}

struct State {
    enabled: bool,
    page: Page,
    routing_dir: PathBuf,
    linked: bool,
    models_by_tier: Vec<Vec<String>>,
    routing_error: Option<String>,
    tier_idx: usize,
    advanced_open: bool,
    open_slot: Option<usize>,
    slot_model_idx: [[usize; SLOTS.len()]; TIERS.len()],
    selected_session: usize,
    live: live::Live,
    stats: stats::Stats,
    settings: settings::Settings,
    sessions: Vec<SessionRow>,
    skills: Catalog,
    plugins: Catalog,
    agents: Catalog,
}

impl Default for State {
    fn default() -> Self {
        let routing_dir = files::config().join("opencode/routing");
        let snapshots = cfg!(test) || snapshot_mode();
        let linked = !snapshots && routing::linked(&routing_dir);
        let install_error = if snapshots {
            None
        } else {
            routing::prepare(&routing_dir, false).err()
        };
        let models_by_tier = if snapshots {
            MOCK_MODELS
                .iter()
                .map(|models| models.iter().map(|model| (*model).to_string()).collect())
                .collect()
        } else {
            model_catalog(&routing_dir, &[])
        };
        let mut state = Self {
            enabled: true,
            page: Page::Sessions,
            routing_dir: routing_dir.clone(),
            linked,
            models_by_tier,
            routing_error: None,
            tier_idx: 0,
            advanced_open: false,
            open_slot: None,
            slot_model_idx: if snapshots {
                DEFAULT_SLOT_MODEL_IDX
            } else {
                [[0; SLOTS.len()]; TIERS.len()]
            },
            selected_session: 0,
            live: live::Live::default(),
            stats: stats::Stats::default(),
            settings: settings::Settings::new(snapshots),
            // Dati di esempio usati soltanto negli snapshot e nei test.
            skills: Catalog::new(
                "Skills",
                "/home/mark/git/DotFiles/.config/opencode/skills",
                "/home/mark/git/DotFiles/.config/opencode/backup-skill/off",
                vec![
                    "agentic-coding-dogma",
                    "bloodbrowser-docs-scrape",
                    "security-audit-skill",
                    "skill-creator",
                    "ui-visual-check",
                    "vibecode-rescue",
                ],
            ),
            plugins: Catalog::new(
                "Plugin",
                "/home/mark/.config/opencode/plugins",
                "/home/mark/.config/opencode/plugins-off",
                vec!["enforce-edit.ts", "opencode-tray.js"],
            ),
            agents: Catalog::new(
                "Agents",
                "/home/mark/.config/opencode/agents",
                "/home/mark/.config/opencode/agents-off",
                vec![
                    "agentic-coding-dogma.md",
                    "bluefin-linux-pro.md",
                    "harness-auditor.md",
                    "harness-evolver.md",
                    "security-auditor.md",
                    "vibecode-rescue.md",
                    "vibe-phase-reviewer.md",
                ],
            ),
            sessions: vec![
                SessionRow {
                    live: true,
                    title: "Aggiornamento delle statistiche".into(),
                    action: "edit · src/stats.rs".into(),
                    signal: true,
                    project: "oc-router".into(),
                    path: "/home/mark/git/oc-router".into(),
                    model: "opencode/mimo-v2.6-flash-free".into(),
                    detail: "coding".into(),
                    seen: "ora".into(),
                    ..Default::default()
                },
                SessionRow {
                    live: true,
                    title: "Controllo dei segnali del plugin".into(),
                    project: "opencode_tray".into(),
                    path: "/home/mark/git/opencode_tray".into(),
                    model: "opencode/hy4-flash-free".into(),
                    detail: "subagenti".into(),
                    seen: "12s fa".into(),
                    ..Default::default()
                },
                SessionRow {
                    live: false,
                    project: "clone-batle/hello".into(),
                    path: "/home/mark/git/clone-batle/hello".into(),
                    model: "opencode/deepseek-v4.1-flash-free".into(),
                    detail: "review".into(),
                    seen: "2h fa".into(),
                    ..Default::default()
                },
                SessionRow {
                    live: false,
                    project: "rune".into(),
                    path: "/home/mark/git/rune".into(),
                    model: "opencode/muse-ember-1.1-free".into(),
                    detail: "misti".into(),
                    seen: "ieri".into(),
                    ..Default::default()
                },
            ],
        };
        if !snapshots {
            state.sessions.clear();
            let root = state.routing_dir.parent().unwrap();
            state.skills.connect(root, "skills", "backup-skill/off");
            state.plugins.connect(root, "plugins", "plugins-off");
            state.agents.connect(root, "agents", "agents-off");
            state.load_routing();
            if let Some(error) = install_error {
                state.routing_error = Some(error);
            }
        }
        state
    }
}

fn model_catalog(routing_dir: &Path, available: &[String]) -> Vec<Vec<String>> {
    TIERS
        .iter()
        .map(|(tier, _)| {
            let configured = SLOTS
                .iter()
                .filter_map(|slot| std::fs::read_to_string(routing_dir.join(tier).join(slot)).ok())
                .map(|model| model.trim().to_string())
                .filter(|model| !model.is_empty())
                .collect::<Vec<_>>();
            let providers = configured
                .iter()
                .filter_map(|model| model.split_once('/').map(|(provider, _)| provider))
                .collect::<Vec<_>>();
            let mut catalog = available
                .iter()
                .filter(|model| {
                    let provider = model.split_once('/').map(|(provider, _)| provider);
                    let configured_here = configured.iter().any(|entry| entry == *model);
                    let provider_matches =
                        provider.is_some_and(|provider| providers.contains(&provider));
                    let free = model.ends_with(":free") || model.ends_with("-free");
                    provider_matches && (*tier != "free" || free || configured_here)
                })
                .cloned()
                .collect::<Vec<_>>();
            for model in configured {
                if !catalog.contains(&model) {
                    catalog.push(model);
                }
            }
            catalog
        })
        .collect()
}

fn parse_model_list(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for line in output.lines() {
        let Some(token) = line.split_whitespace().find(|token| token.contains('/')) else {
            continue;
        };
        let candidate =
            token.trim_matches(|c: char| !c.is_ascii_alphanumeric() && !"._:/@+-".contains(c));
        if candidate.contains('/')
            && candidate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "._:/@+-".contains(c))
            && !models.iter().any(|model| model == candidate)
        {
            models.push(candidate.to_string());
        }
    }
    models
}

const BG: u32 = 0x1c1c1e;
const TEXT: u32 = 0xf2f2f2;
const MUTED: u32 = 0xb8b8b8;
const ACCENT: u32 = 0x3b82f6;
const PANEL: u32 = 0x252528;
const BORDER: u32 = 0x3a3a3d;
const SELECTED: u32 = 0x2a2f3a;
// In Rune il bordo viene disegnato all'interno del padding.
const INSET: f32 = 20. + 1.;
const CARD_X: f32 = 12. + 1.;
const SLOT_GAP: f32 = 12.;

fn rgb(hex: u32) -> Color {
    Color::srgb_u8((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

fn label(value: impl Into<String>, size: f32, weight: f32, color: u32) -> El {
    text(value.into())
        .font(TextStyle {
            line_height: size * 1.2,
            ..TextStyle::new(size, weight)
        })
        .color(rgb(color))
}
fn body(value: &str) -> El {
    label(value, 13., 400., TEXT)
}
fn heading(value: impl Into<String>) -> El {
    label(value, 13., 600., TEXT)
}
fn note(value: &str) -> El {
    label(value, 12., 400., 0x888888).wrap().w_full()
}
fn section(title: &str) -> El {
    col()
        .w_full()
        .pt(6.)
        .child(heading(title).min_h(17.))
        .child(el().h(8.))
}
fn card(layout: El) -> El {
    layout
        .w_full()
        .px(CARD_X)
        .py(10. + 1.)
        .radius(8.)
        .fill(rgb(PANEL))
        .border(1., rgb(BORDER))
}

fn detail_color(kind: &str) -> (u32, u32) {
    match kind {
        "coding" => (0x1e3a5f, 0x8ec5ff),
        "coding-fast" => (0x3a2a12, 0xffcc7a),
        "review" => (0x2a1f4a, 0xc3a6ff),
        "search" => (0x123a2a, 0x7ee0b0),
        "subagenti" => (0x3a1a2a, 0xff9fc0),
        "misti" => (0x3a3520, 0xf0e08a),
        _ => (0x333333, 0xeeeeee),
    }
}

fn chip(kind: &str) -> El {
    let (bg, fg) = detail_color(kind);
    row()
        .px(10.)
        .py(4.)
        .radius(999.)
        .fill(rgb(bg))
        .child(label(kind, 13., 600., fg))
}

fn status_badge(sess: &SessionRow) -> El {
    let (name, bg, fg) = match sess.status.as_str() {
        "in attesa" => ("In attesa", 0x443620, 0xffd28a),
        "quota esaurita" => ("Quota", 0x4b222b, 0xff99a1),
        "esecuzione" => ("Esecuzione", 0x362653, 0xc3a6ff),
        "errore" => ("Errore", 0x4b222b, 0xff99a1),
        _ if sess.live => ("In corso", 0x1f4d2a, 0x9be3a6),
        _ => ("Inattiva", BORDER, 0xcfcfcf),
    };
    row()
        .px(8.)
        .py(3.)
        .radius(999.)
        .fill(rgb(bg))
        .child(label(name, 11., 500., fg))
}

fn short(value: &str) -> El {
    body(value)
        .w_full()
        .wrap_anywhere()
        .max_lines(1)
        .ellipsis("…")
        .help(value.to_owned())
}
fn refresh_button() -> El {
    static ICON: std::sync::LazyLock<Pixels> =
        std::sync::LazyLock::new(|| icon(include_str!("../ICONS/refresh.svg"), false));
    el().key("refresh-sessions")
        .size(26., 26.)
        .radius(6.)
        .center()
        .role("button")
        .label("Aggiorna sessioni")
        .help("Aggiorna sessioni")
        .focusable(true)
        .border(1., rgb(BORDER))
        .fill(rgb(PANEL))
        .hover_fill(rgb(0x36435a))
        .on_press(|st: &mut State| live::refresh_sessions(st))
        .child(el().size(16., 16.).pixels_fit(&ICON, SurfaceFit::Fit))
}
fn sessions_page(s: &State) -> El {
    let Some(sess) = s.sessions.get(s.selected_session) else {
        let mut welcome = card(col())
            .gap(12.)
            .child(
                row()
                    .w_full()
                    .items_center()
                    .child(label("Sessioni di OpenCode", 16., 600., TEXT).grow(1.))
                    .child(refresh_button()),
            )
            .child(
                body(
                    s.live
                        .error
                        .as_deref()
                        .unwrap_or("Avvia una sessione in OpenCode per vederla qui."),
                )
                .w_full()
                .wrap(),
            );
        if let Some(error) = &s.live.catalog_error {
            welcome = welcome.child(label(error, 13., 500., 0xffcc7a).w_full().wrap_anywhere());
        }
        let help = if s.enabled {
            "Scegli il profilo e i modelli in OC Router."
        } else {
            "Per attivare il routing usa l’interruttore Worker in alto a destra, poi scegli il profilo e i modelli."
        };
        return col().w_full().gap(12.).child(welcome)
            .child(card(col()).gap(12.)
                .child(heading("Routing e analisi"))
                .child(body(help).w_full().wrap())
                .child(label("La chiave OpenRouter è facoltativa. Puoi aggiungerla in Impostazioni per analizzare le sessioni con OpenRouter.", 13., 400., MUTED).w_full().wrap())
                .child(row().gap(10.)
                    .child(settings::action("open-router", "Apri OC Router", true, |st| st.navigate(Page::Router)))
                    .child(settings::action("open-settings", "Configura OpenRouter", false, |st| st.navigate(Page::Settings)))));
    };
    let mut projects = Vec::<(usize, usize, usize)>::new();
    let mut positions = std::collections::HashMap::new();
    for (i, item) in s.sessions.iter().enumerate() {
        let idx = *positions.entry(&item.path).or_insert_with(|| {
            projects.push((i, 0, 0));
            projects.len() - 1
        });
        projects[idx].1 += 1;
        projects[idx].2 += usize::from(item.live);
    }
    let mut left = col()
        .w_full()
        .gap(4.)
        .h(220.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .key("projects");
    let mut right = col()
        .w_full()
        .h(220.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .key(format!("sessions-{}", sess.path));
    let mut group_count = 0;
    for &(i, count, active) in &projects {
        let item = &s.sessions[i];
        let selected = item.path == sess.path;
        if selected {
            group_count = count
        }
        let badge = if active == 1 {
            "1 attiva".into()
        } else if active > 0 {
            format!("{active} attive")
        } else {
            count.to_string()
        };
        left = left.child(
            row()
                .w_full()
                .h(38.)
                .items_center()
                .gap(6.)
                .px(8.)
                .radius(6.)
                .key(if item.id.is_empty() {
                    item.project.clone()
                } else {
                    format!("project-{}", item.path)
                })
                .checked(selected)
                .focusable(true)
                .help(item.path.clone())
                .fill(rgb(if selected { SELECTED } else { PANEL }))
                .hover_fill(rgb(0x36435a))
                .on_press(move |st: &mut State| st.select_session(i))
                .child(el().size(7., 7.).radius(4.).fill(rgb(if active > 0 {
                    0x7ee0b0
                } else {
                    0x68686e
                })))
                .child(col().w(0.).grow(1.).child(short(&item.project)))
                .child(label(
                    badge,
                    11.,
                    500.,
                    if active > 0 { 0x9be3a6 } else { MUTED },
                )),
        );
    }
    for (i, item) in s
        .sessions
        .iter()
        .enumerate()
        .filter(|(_, r)| r.path == sess.path)
    {
        let selected = i == s.selected_session;
        let title = if item.title.is_empty() {
            &item.project
        } else {
            &item.title
        };
        let key = if item.id.is_empty() {
            format!("demo-{i}")
        } else {
            item.id.clone()
        };
        let mut line = row()
            .w_full()
            .h(43.)
            .items_center()
            .gap(8.)
            .px(9.)
            .radius(6.)
            .key(key)
            .checked(selected)
            .focusable(true)
            .hover_fill(rgb(0x36435a))
            .on_press(move |st: &mut State| st.select_session(i))
            .child(status_badge(item))
            .child(col().w(0.).grow(1.).child(short(title)));
        if item.live {
            line = line.child(chip(&item.detail))
        }
        right = right.child(
            line.child(label(&item.seen, 11., 400., MUTED))
                .fill(rgb(if selected { SELECTED } else { BG })),
        );
    }
    let mut list = col().w_full().gap(10.);
    if let Some(err) = &s.live.error {
        list = list.child(note(err))
    }
    list = list.child(
        row()
            .w_full()
            .gap(14.)
            .child(
                col()
                    .w(224.)
                    .gap(9.)
                    .child(heading(format!("Progetti · {}", projects.len())))
                    .child(left),
            )
            .child(
                col()
                    .w(0.)
                    .grow(1.)
                    .gap(9.)
                    .child(
                        row()
                            .w_full()
                            .items_center()
                            .gap(8.)
                            .child(
                                col().w(0.).grow(1.).child(
                                    heading(format!("Sessioni · {group_count}    {}", sess.path))
                                        .w_full()
                                        .wrap_anywhere()
                                        .max_lines(1)
                                        .ellipsis("…"),
                                ),
                            )
                            .child(refresh_button()),
                    )
                    .child(right),
            ),
    );
    let mut top = col()
        .w_full()
        .gap(5.)
        .child(
            heading(if sess.title.is_empty() {
                sess.project.clone()
            } else {
                sess.title.clone()
            })
            .w_full()
            .ellipsis("…"),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .gap(8.)
                .child(chip(&sess.detail))
                .child(heading(if sess.status.is_empty() {
                    if sess.live { "in corso" } else { "inattiva" }
                } else {
                    &sess.status
                }))
                .child(
                    body(&sess.action)
                        .grow(1.)
                        .wrap_anywhere()
                        .max_lines(1)
                        .ellipsis("…"),
                )
                .child(label(
                    if sess.signal { "Plugin" } else { "Database" },
                    11.,
                    500.,
                    MUTED,
                ))
                .child(label(&sess.model, 12., 500., MUTED)),
        );
    if !sess.subs.is_empty() {
        top = top.child(
            label(format!("Subagenti · {}", sess.subs), 12., 400., MUTED)
                .w_full()
                .wrap(),
        )
    }
    let suggest = s.worker_ready()
        && sess.edited
        && !sess.live
        && !s
            .live
            .reports
            .get(&sess.id)
            .is_some_and(|report| report.starts_with("Review"));
    if suggest {
        top = top.child(label(
            "Modifiche rilevate nell’ultimo turno. Review consigliata prima del commit.",
            12.,
            500.,
            0x9be3a6,
        ))
    }
    let mut buttons = row().gap(10.).items_center();
    use live::ReportKind;
    let primary = if suggest {
        ReportKind::Review
    } else {
        ReportKind::Local
    };
    for (name, key, kind) in [
        ("Riassunto", "summary", ReportKind::Local),
        ("Analizza con il modello", "analyze", ReportKind::Analysis),
        ("Avvia review", "review", ReportKind::Review),
    ] {
        let review = kind == ReportKind::Review;
        buttons = buttons.child(
            row()
                .key(key)
                .role("button")
                .label(name)
                .focusable(s.worker_ready())
                .disabled(!s.worker_ready() || s.live.pending.is_some() || (review && sess.live))
                .opacity(if !s.worker_ready() || review && sess.live {
                    0.45
                } else {
                    1.
                })
                .help(if !s.worker_ready() {
                    "Richiede Worker ON"
                } else if review && sess.live {
                    "Attendi che la sessione e i subagenti abbiano finito"
                } else {
                    match kind {
                        ReportKind::Local => "Mostra i dati locali della sessione",
                        ReportKind::Analysis => "Invia gli estratti della sessione al modello per analizzare l’approccio seguito",
                        ReportKind::Review => name,
                    }
                })
                .px(16.)
                .h(32.)
                .items_center()
                .radius(6.)
                .fill(rgb(if kind == primary {
                    0x2764bd
                } else {
                    0x374051
                }))
                .hover_fill(rgb(0x3c76c8))
                .on_press(move |st: &mut State| live::report(st, kind))
                .child(heading(name)),
        );
    }
    if s.worker_ready() && !s.live.review_model.is_empty() {
        let model = &s.live.review_model;
        buttons = buttons.child(
            label(
                if sess.live {
                    "Review disponibile a fine lavoro".to_owned()
                } else {
                    format!("Review · {model}")
                },
                12.,
                400.,
                MUTED,
            )
            .grow(1.)
            .ellipsis("…"),
        );
    }
    let panel = card(col())
        .gap(8.)
        .child(top)
        .child(el().w_full().h(1.).fill(rgb(BORDER)))
        .child(buttons);
    list = list.child(panel);
    let local = s.live.local_summaries.get(&sess.id);
    if let Some(text) = local {
        list = list.child(el().h(8.)).child(
            card(col())
                .key("summary-local")
                .gap(6.)
                .child(heading("Riassunto locale · ultimi aggiornamenti"))
                .child(body(text).w_full().wrap_anywhere()),
        );
    }
    if let Some(text) = s.live.reports.get(&sess.id) {
        let mut report = card(col());
        let mut content = text.as_str();
        if local.is_some() {
            report = report
                .key("summary-model")
                .gap(6.)
                .child(heading("Analisi del modello"));
            if let Some((model, analysis)) = text.split_once('\n') {
                report = report
                    .child(label(model, 12., 400., MUTED).w_full().wrap_anywhere())
                    .child(heading("Approccio seguito"));
                content = analysis;
            }
        }
        list = list
            .child(el().h(8.))
            .child(report.child(body(content).w_full().wrap_anywhere()));
    }
    list
}

fn icon(svg: &str, active: bool) -> Pixels {
    let source = svg.replace("currentColor", if active { "#f2f2f2" } else { "#b8b8b8" });
    let (w, h, rgba) = rune::svg_rgba_with_options(source.as_bytes(), &SvgRasterOptions::new(40))
        .expect("SVG della navigazione");
    Pixels::from_rgba(w, h, rgba)
}

fn switch(on: bool) -> El {
    el().size(42., 24.)
        .radius(12.)
        .fill(rgb(if on { ACCENT } else { 0x555555 }))
        .child(
            el().key("knob")
                .size(18., 18.)
                .radius(9.)
                .fill(rgb(0xffffff))
                .frame_motion(Curve::tween(0.15, Easing::EASE))
                .absolute(if on { 21. } else { 3. }, 3.),
        )
}

fn header(s: &State) -> El {
    static ICONS: std::sync::LazyLock<Vec<[Pixels; 2]>> = std::sync::LazyLock::new(|| {
        NAV.iter()
            .map(|(_, _, svg)| [icon(svg, false), icon(svg, true)])
            .collect()
    });
    let mut nav = row().gap(6.).role("tablist");
    let mut title = "Impostazioni";
    for (&(page, name, _), images) in NAV.iter().zip(ICONS.iter()) {
        let active = s.page == page;
        if active {
            title = name;
        }
        let button = el()
            .key(format!("tab-{page:?}"))
            .size(36., 36.)
            .radius(8.)
            .center()
            .label(name)
            .help(name)
            .role("tab")
            .checked(active)
            .focusable(true)
            .border(1., rgb(if active { 0x4b6ea8 } else { BORDER }))
            .on_press(move |st: &mut State, tx: &mut Tx| {
                tx.instant();
                st.navigate(page);
            })
            .child(
                el().size(20., 20.)
                    .pixels_fit(&images[active as usize], SurfaceFit::Fit),
            );
        nav = nav.child(if active {
            button.fill(rgb(SELECTED))
        } else {
            button
        });
    }
    row()
        .w_full()
        .items_center()
        .gap(14.)
        .child(nav)
        .child(label(title, 20., 600., TEXT).grow(1.))
        .child(settings::button(s.page == Page::Settings))
        .child(
            row()
                .key("routing")
                .gap(10.)
                .items_center()
                .role("switch")
                .label("Routing")
                .checked(s.enabled)
                .disabled(s.live.switching || s.linked)
                .focusable(!s.live.switching && !s.linked)
                .on_press(State::toggle)
                .child(body(if s.live.switching {
                    "Ricarica…"
                } else if s.enabled {
                    "Worker ON"
                } else {
                    "Worker OFF"
                }))
                .child(switch(s.enabled).key("toggle")),
        )
}

fn catalog_page(catalog: &Catalog, width: f32) -> El {
    const GAP: f32 = 10.;
    const MIN_WIDTH: f32 = 260.;
    let columns = ((width + GAP) / (MIN_WIDTH + GAP)).floor().max(1.) as usize;
    let mut grid = col().w_full().equal_columns(columns).gap(GAP);
    for (items, on) in [(&catalog.on, true), (&catalog.off, false)] {
        for name in items {
            let target = name.clone();
            let control = switch(on)
                .key(name.clone())
                .role("switch")
                .checked(on)
                .label(name.clone())
                .help(if on { "ON" } else { "OFF" })
                .focusable(true)
                .on_press(move |st: &mut State, tx: &mut Tx| {
                    // Il riordino ON/OFF può spostare la scheda su un'altra riga.
                    tx.instant();
                    st.toggle_item(&target);
                });
            grid = grid.child(
                card(row())
                    .key(format!("card-{name}"))
                    .items_center()
                    .gap(GAP)
                    .opacity(if on { 1. } else { 0.55 })
                    .child(heading(name).grow(1.).wrap_anywhere())
                    .child(control),
            );
        }
    }
    let paths = format!("ON: {} · OFF: {}", catalog.on_path, catalog.off_path);
    let mut page = section(catalog.title)
        .child(label(paths, 12., 400., MUTED).wrap().w_full().min_h(18.))
        .child(el().h(8.))
        .child(grid)
        .child(el().h(4.));
    if let Some(action) = &catalog.action {
        page = page.child(note(action)).child(el().h(4.));
    }
    if catalog.on.is_empty() && catalog.off.is_empty() {
        page = page.child(note("Nessun elemento trovato."))
    }
    page
}

impl State {
    fn navigate(&mut self, page: Page) {
        if !cfg!(test) && !snapshot_mode() {
            match page {
                Page::Skills => self.skills.refresh(),
                Page::Plugins => self.plugins.refresh(),
                Page::Agents => self.agents.refresh(),
                _ => {}
            }
        }
        if page == Page::Stats {
            self.stats.refresh = true;
        }
        if self.page != page {
            if page == Page::Settings {
                self.settings.open();
            } else if self.page == Page::Settings {
                self.settings.close();
            }
        }
        self.page = page;
        self.open_slot = None;
    }
    fn worker_ready(&self) -> bool {
        self.enabled && !self.live.switching && !self.linked
    }

    fn toggle(&mut self) {
        self.open_slot = None;
        if cfg!(test) || snapshot_mode() {
            self.enabled = !self.enabled;
        } else {
            live::route(self, routing::Change::Worker(!self.enabled));
        }
    }
    fn toggle_item(&mut self, name: &str) {
        match self.page {
            Page::Skills => self.skills.toggle(name),
            Page::Plugins => self.plugins.toggle(name),
            Page::Agents => self.agents.toggle(name),
            Page::Sessions | Page::Router | Page::Stats | Page::Settings => {}
        }
    }
    fn select_session(&mut self, index: usize) {
        if index < self.sessions.len() {
            self.selected_session = index;
        }
    }
    fn load_routing(&mut self) {
        self.enabled = match routing::worker_enabled(&self.routing_dir) {
            Ok(enabled) => enabled,
            Err(error) => {
                self.routing_error = Some(error);
                false
            }
        };
        if let Ok(name) = routing::active(&self.routing_dir)
            && let Some(index) = TIERS.iter().position(|tier| tier.0 == name)
        {
            if index != self.tier_idx {
                self.open_slot = None;
            }
            self.tier_idx = index;
        }
        if !self.enabled {
            self.open_slot = None;
            self.live.review_model.clear();
        } else {
            self.live.review_model = std::fs::read_to_string(
                self.routing_dir.join(TIERS[self.tier_idx].0).join("review"),
            )
            .unwrap_or_default()
            .trim()
            .into();
        }
        for (tier_idx, (tier, _)) in TIERS.iter().enumerate() {
            for (slot_idx, slot) in SLOTS.iter().enumerate() {
                if let Ok(value) = std::fs::read_to_string(self.routing_dir.join(tier).join(slot)) {
                    let model = value.trim();
                    let catalog = &mut self.models_by_tier[tier_idx];
                    let index = catalog
                        .iter()
                        .position(|candidate| candidate == model)
                        .unwrap_or_else(|| {
                            catalog.push(model.to_owned());
                            catalog.len() - 1
                        });
                    self.slot_model_idx[tier_idx][slot_idx] = index;
                }
            }
        }
    }

    fn select_tier(&mut self, index: usize) {
        if !self.worker_ready() || index >= TIERS.len() {
            return;
        }
        if cfg!(test) || snapshot_mode() {
            self.tier_idx = index;
            self.open_slot = None;
            return;
        }
        live::route(self, routing::Change::Tier(TIERS[index].0));
    }
    fn models(&self) -> &[String] {
        &self.models_by_tier[self.tier_idx]
    }
    fn open(&mut self, slot: usize) {
        if self.worker_ready() && self.page == Page::Router && slot < SLOTS.len() {
            self.open_slot = Some(slot);
        }
    }
    fn choose(&mut self, index: usize) {
        if let Some(slot) = self.open_slot
            && self.worker_ready()
            && index < self.models().len()
        {
            let model = self.models()[index].clone();
            if cfg!(test) || snapshot_mode() {
                self.slot_model_idx[self.tier_idx][slot] = index;
                self.open_slot = None;
                return;
            }
            live::route(
                self,
                routing::Change::Model {
                    tier: TIERS[self.tier_idx].0,
                    slot: SLOTS[slot],
                    model,
                },
            );
            self.open_slot = None;
        }
    }
}

fn model_menu(s: &State, slot: usize, width: f32) -> El {
    let mut menu = col()
        .w((width - SLOT_GAP) / 2. - 2. * CARD_X)
        .radius(6.)
        .padding(3.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .anchored(SLOTS[slot], rune::Side::Bottom, rune::Align::Start, 2.)
        .role("listbox")
        .modal(true, |s: &mut State| s.open_slot = None);
    for (i, model) in s.models().iter().enumerate() {
        let selected = i == s.slot_model_idx[s.tier_idx][slot];
        let option = row()
            .key(format!("model-{i}"))
            .role("option")
            .checked(selected)
            .w_full()
            .px(8.)
            .py(6.)
            .radius(4.)
            .hover_fill(rgb(0x36435a))
            .focusable(true)
            .on_press(move |st: &mut State| st.choose(i))
            .child(body(model));
        menu = menu.child(if selected {
            option.fill(rgb(SELECTED))
        } else {
            option
        });
    }
    menu
}

fn slot_card(s: &State, slot: usize) -> El {
    let model = s
        .models()
        .get(s.slot_model_idx[s.tier_idx][slot])
        .map(String::as_str)
        .unwrap_or("Nessun modello disponibile");
    let chevron = Shape::new().stroke([[1., 3.], [4.5, 7.], [8., 3.]], 1.25, rgb(TEXT));
    let select = row()
        .key(SLOTS[slot])
        .w_full()
        .h(32.)
        .items_center()
        .pl(9.)
        .pr(5.)
        .radius(6.)
        .fill(rgb(0x1a1a1c))
        .border(1., rgb(0x555555))
        .role("combobox")
        .label(SLOTS[slot])
        .focusable(s.worker_ready())
        .disabled(!s.worker_ready())
        .on_press(move |st: &mut State| st.open(slot))
        .child(body(model).grow(1.))
        .child(el().size(9., 10.).shape(chevron));
    card(col())
        .gap(6.)
        .child(heading(SLOTS[slot]).min_h(18.))
        .child(label("Modello", 12., 400., MUTED).min_h(17.))
        .child(select)
}

fn slot_grid(s: &State, advanced: bool) -> El {
    let mut grid = col().w_full().equal_columns(2).gap(SLOT_GAP);
    for (slot, &name) in SLOTS.iter().enumerate() {
        if matches!(name, "coding-hard" | "review-final") == advanced {
            grid = grid.child(slot_card(s, slot));
        }
    }
    grid
}

fn router_page(s: &State) -> El {
    let mut options = row().gap(16.).role("radiogroup").label("Tier");
    for (i, &(id, name)) in TIERS.iter().enumerate() {
        let checked = i == s.tier_idx;
        let ring = el()
            .size(14., 14.)
            .radius(7.)
            .center()
            .fill(rgb(if s.enabled { 0xffffff } else { 0x888888 }))
            .border(
                1.,
                rgb(if checked && s.enabled {
                    ACCENT
                } else {
                    0x888888
                }),
            );
        let radio = if checked {
            let dot = if s.enabled { ACCENT } else { MUTED };
            ring.child(el().size(7., 7.).radius(3.5).fill(rgb(dot)))
        } else {
            ring
        };
        options = options.child(
            row()
                .key(id)
                .pl(5.)
                .gap(9.)
                .min_h(18.)
                .items_center()
                .role("radio")
                .checked(checked)
                .focusable(s.worker_ready())
                .disabled(!s.worker_ready())
                .on_press(move |st: &mut State| st.select_tier(i))
                .child(radio)
                .child(body(name)),
        );
    }
    let arrow = if s.advanced_open {
        [[1., 3.], [5., 7.], [9., 3.]]
    } else {
        [[3., 1.], [7., 5.], [3., 9.]]
    };
    let advanced = row()
        .key("advanced")
        .role("button")
        .label("Avanzate")
        .checked(s.advanced_open)
        .focusable(true)
        .w_full()
        .h(32.)
        .px(8.)
        .gap(9.)
        .items_center()
        .radius(6.)
        .hover_fill(rgb(SELECTED))
        .on_press(|st: &mut State| st.advanced_open = !st.advanced_open)
        .child(
            el().size(10., 10.)
                .shape(Shape::new().stroke(arrow, 1.5, rgb(MUTED))),
        )
        .child(heading("Avanzate"))
        .child(el().grow(1.).h(1.).fill(rgb(BORDER)));
    let mut page = col()
        .w_full()
        .opacity(if s.enabled { 1. } else { 0.45 })
        .child(heading("Tier").min_h(18.))
        .child(el().h(6.))
        .child(options)
        .child(el().h(10.))
        .child(heading(format!("Modelli per slot (tier: {})", TIERS[s.tier_idx].1)).min_h(18.))
        .child(el().h(6.))
        .child(slot_grid(s, false))
        .child(el().h(6.))
        .child(advanced);
    if s.advanced_open {
        page = page.child(el().h(6.)).child(slot_grid(s, true));
    }
    page.child(el().h(4.))
        .child(note(s.live.catalog_error.as_deref().unwrap_or(
            "Catalogo da `opencode models`; i modelli dei file routing restano sempre disponibili.",
        )))
}

fn view(s: &State, cx: &mut Cx<State>) -> El {
    cx.press_cursor(Cursor::Pointer);
    let width = cx.window_width() - 2. * INSET;
    let page = match s.page {
        Page::Sessions => sessions_page(s),
        Page::Stats => stats::page(s),
        Page::Settings => settings::page(s),
        Page::Router => router_page(s),
        Page::Skills => catalog_page(&s.skills, width),
        Page::Plugins => catalog_page(&s.plugins, width),
        Page::Agents => catalog_page(&s.agents, width),
    };
    let viewport = col()
        .key(format!("{:?}", s.page))
        .w_full()
        .grow(1.)
        .min_h(0.)
        .scroll(ScrollSpec {
            stick_bottom: false,
        })
        .child(page);
    let root = col()
        .w_full()
        .h_full()
        .padding(INSET)
        .gap(14.)
        .fill(rgb(BG))
        .border(1., rgb(0x333333))
        .child(header(s));
    let root = if s.linked {
        root.child(
            card(row()).gap(12.).items_center()
                .child(body(s.routing_error.as_deref().unwrap_or(
                    "Configurazione collegata. Crea copie locali per gestire il routing."
                )).grow(1.).wrap())
                .child(settings::action("migrate", "Crea copie locali", true, |st| {
                    st.routing_error = routing::prepare(&st.routing_dir, true).err();
                    st.linked = routing::linked(&st.routing_dir);
                    st.load_routing();
                }).help("Sostituisce i collegamenti a opencode.jsonc e routing con copie locali dei profili. Gli originali rimangono invariati."))
        )
    } else if let Some(error) = &s.routing_error {
        root.child(label(error, 12., 500., 0xff9999).w_full().wrap())
    } else {
        root
    }
    .child(viewport);
    if let Some(slot) = s.open_slot {
        root.child(model_menu(s, slot, width))
    } else {
        root
    }
}

fn main() {
    if tier::requested() {
        if let Err(error) = tier::run() {
            eprintln!("oc-tier · {error}");
            std::process::exit(1);
        }
        return;
    }
    rune::run(AppSpec::<State> {
        setup: Some(live::setup),
        poll: Some(live::poll),
        min_size: Some((940., 460.)),
        scenes: &[
            ("sessions", |s| s.navigate(Page::Sessions)),
            ("working", |s| s.navigate(Page::Sessions)),
            ("router", |s| s.navigate(Page::Router)),
            ("skills", |s| s.navigate(Page::Skills)),
            ("plugins", |s| s.navigate(Page::Plugins)),
            ("stats", |s| s.navigate(Page::Stats)),
            ("settings", |s| s.navigate(Page::Settings)),
            ("agents", |s| s.navigate(Page::Agents)),
            ("off", |s| {
                s.navigate(Page::Router);
                s.enabled = false;
            }),
        ],
        ..AppSpec::new("OC Router", (940., 560.), State::default, view)
    });
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_models_non_empty() {
        let state = State::default();
        for tier in 0..TIERS.len() {
            assert!(!state.models_by_tier[tier].is_empty());
        }
    }

    #[test]
    fn model_search_output_keeps_provider_ids() {
        assert_eq!(
            parse_model_list(
                "opencode/mimo-v2.6-free  Mimo\n• console-openrouter/nvidia/nemotron:free\nProvider catalog"
            ),
            [
                "opencode/mimo-v2.6-free",
                "console-openrouter/nvidia/nemotron:free"
            ]
        );
    }

    #[test]
    fn detail_colors_known() {
        for k in [
            "coding",
            "coding-fast",
            "review",
            "search",
            "subagenti",
            "misti",
        ] {
            let (bg, fg) = detail_color(k);
            assert_ne!(format!("{bg:?}"), format!("{fg:?}"));
        }
    }
}

#[cfg(test)]
mod interaction_tests {
    use super::*;

    #[test]
    fn session_selection_survives_navigation() {
        let mut s = State::default();
        assert_eq!(s.page, Page::Sessions);
        assert!(s.enabled);
        assert_eq!(s.selected_session, 0);
        s.select_session(2);
        s.select_session(usize::MAX);
        for &(page, _, _) in NAV {
            s.navigate(page);
            assert_eq!(s.page, page);
            assert_eq!(s.selected_session, 2);
        }
    }

    #[test]
    fn disabled_router_rejects_changes() {
        let mut s = State::default();
        s.navigate(Page::Router);
        let before = s.slot_model_idx;
        s.open(0);
        s.toggle();
        assert!(!s.enabled);
        assert_eq!(s.open_slot, None);
        s.select_tier(1);
        s.open(0);
        s.choose(1);
        assert_eq!(s.tier_idx, 0);
        assert_eq!(s.slot_model_idx, before);
    }

    #[test]
    fn models_are_independent_per_tier_and_slot() {
        let mut s = State::default();
        s.navigate(Page::Router);
        let mut expected = s.slot_model_idx;
        for tier in 0..TIERS.len() {
            s.select_tier(tier);
            for slot in 0..SLOTS.len() {
                s.open(slot);
                assert_eq!(s.open_slot, Some(slot));
                let next = (expected[tier][slot] + 1) % s.models().len();
                s.choose(next);
                expected[tier][slot] = next;
                assert_eq!(s.open_slot, None);
                assert_eq!(s.slot_model_idx, expected);
            }
        }
        s.select_tier(0);
        assert_eq!(s.slot_model_idx, expected);
    }

    #[test]
    fn review_final_defaults_match_review() {
        let mut s = State::default();
        for tier in 0..TIERS.len() {
            s.select_tier(tier);
            let models = s.slot_model_idx[tier];
            assert_eq!(SLOTS[4], "review-final");
            assert_eq!(s.models()[models[4]], s.models()[models[2]]);
        }
    }

    #[test]
    fn nav_rasterizes_in_both_colors() {
        let assets = NAV.iter().map(|entry| entry.2).chain([
            include_str!("../ICONS/ad-2.svg"),
            include_str!("../ICONS/puzzle.svg"),
            include_str!("../ICONS/bot-id.svg"),
        ]);
        for svg in assets {
            for (active, gray) in [(true, 242), (false, 184)] {
                let pixels = icon(svg, active);
                assert_eq!(pixels.size(), (40, 40));
                assert!(
                    pixels
                        .rgba()
                        .chunks_exact(4)
                        .any(|p| p == [gray, gray, gray, 255])
                );
            }
        }
    }
}
