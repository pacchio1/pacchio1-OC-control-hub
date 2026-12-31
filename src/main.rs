//! OC Router UI (rune) - layout allineato alla preview HTML.
//! Logica routing modellata in Blood in ../clone-batle/hello/main.blood.

#![forbid(unsafe_code)]

use rune::tok::{self, motion, type_};
use rune::{AppSpec, Cx, El, col, el, row, text};

// shortcut: liste modello da config reale; upgrade leggendo ~/.config/opencode/routing a runtime.
const OPENCODE_MODELS: &[&str] = &[
    "opencode/mimo-v2.6-flash-free",
    "opencode/muse-ember-1.1-free",
    "opencode/deepseek-v4.1-flash-free",
    "opencode/hy4-flash-free",
];
const OPENROUTER_MODELS: &[&str] = &[
    "console-openrouter/xiaomi/mimo-v2.6-flash",
    "console-openrouter/meta/muse-ember-1.1",
    "console-openrouter/deepseek/deepseek-v4.1-flash-1214",
    "console-openrouter/tencent/hy4.1-flash",
];
const FREE_MODELS: &[&str] = &[
    "opencode/subq-savant-1.4-free",
    "console-openrouter/nvidia/nemotron-3.5-lightning:free",
];

const TIERS: &[(&str, &str)] = &[
    ("opencode", "OpenCode"),
    ("openrouter", "OpenRouter"),
    ("free", "complete free"),
];
const SLOTS: &[(&str, &str)] = &[
    ("coding", "coding"),
    ("coding-fast", "coding-fast"),
    ("review", "review"),
    ("search", "search"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Router,
    Sessions,
}

#[derive(Clone, Debug)]
struct SessionRow {
    live: bool,
    project: &'static str,
    path: &'static str,
    model: &'static str,
    detail: &'static str,
    seen: &'static str,
}

#[derive(Clone, Debug)]
struct State {
    enabled: bool,
    page: Page,
    tier_idx: usize,
    // per slot: index modello nel tier corrente (semplice; shortcut vs mappa per-tier completa)
    slot_model_idx: [usize; 4],
    selected_session: usize,
    sessions: Vec<SessionRow>,
}

impl Default for State {
    fn default() -> Self {
        Self {
            enabled: true,
            page: Page::Router,
            tier_idx: 0,
            slot_model_idx: [0, 1, 2, 3],
            selected_session: 0,
            sessions: vec![
                SessionRow { live: true, project: "oc-router", path: "/home/mark/git/oc-router", model: "opencode/mimo-v2.6-flash-free", detail: "coding", seen: "ora" },
                SessionRow { live: true, project: "opencode_tray", path: "/home/mark/git/opencode_tray", model: "opencode/hy4-flash-free", detail: "subagenti", seen: "12s fa" },
                SessionRow { live: false, project: "clone-batle/hello", path: "/home/mark/git/clone-batle/hello", model: "opencode/deepseek-v4.1-flash-free", detail: "review", seen: "2h fa" },
                SessionRow { live: false, project: "rune", path: "/home/mark/git/rune", model: "opencode/muse-ember-1.1-free", detail: "misti", seen: "ieri" },
            ],
        }
    }
}

fn models_for_tier(tier_id: &str) -> &'static [&'static str] {
    match tier_id {
        "opencode" => OPENCODE_MODELS,
        "openrouter" => OPENROUTER_MODELS,
        "free" => FREE_MODELS,
        _ => OPENCODE_MODELS,
    }
}

fn detail_color(kind: &str) -> (rune::Color, rune::Color) {
    match kind {
        "coding" => (rune::Color::srgb_u8(0x1e, 0x3a, 0x5f), rune::Color::srgb_u8(0x8e, 0xc5, 0xff)),
        "coding-fast" => (rune::Color::srgb_u8(0x3a, 0x2a, 0x12), rune::Color::srgb_u8(0xff, 0xcc, 0x7a)),
        "review" => (rune::Color::srgb_u8(0x2a, 0x1f, 0x4a), rune::Color::srgb_u8(0xc3, 0xa6, 0xff)),
        "search" => (rune::Color::srgb_u8(0x12, 0x3a, 0x2a), rune::Color::srgb_u8(0x7e, 0xe0, 0xb0)),
        "subagenti" => (rune::Color::srgb_u8(0x3a, 0x1a, 0x2a), rune::Color::srgb_u8(0xff, 0x9f, 0xc0)),
        "misti" => (rune::Color::srgb_u8(0x3a, 0x35, 0x20), rune::Color::srgb_u8(0xf0, 0xe0, 0x8a)),
        _ => (rune::Color::srgb_u8(0x33, 0x33, 0x33), rune::Color::srgb_u8(0xee, 0xee, 0xee)),
    }
}

fn view(s: &State, _: &mut Cx<State>) -> El {
    let t = tok::theme(true);
    let panel = rune::Color::srgb_u8(0x25, 0x25, 0x28);
    let border = rune::Color::srgb_u8(0x3a, 0x3a, 0x3d);

    let title = match s.page {
        Page::Router => "OC Router",
        Page::Sessions => "INFO sessioni",
    };

    let nav_info = nav_button("i", s.page == Page::Sessions, t, |s: &mut State| s.page = Page::Sessions);
    let nav_router = nav_button("R", s.page == Page::Router, t, |s: &mut State| s.page = Page::Router);
    let title_el = text(title).font(type_::TITLE).color(t.text);

    let toggle_label = text(if s.enabled { "Routing attivo" } else { "Routing disattivato" })
        .font(type_::BODY)
        .color(t.text);
    let knob = el().key("knob").size(18.0, 18.0).radius(9.0).fill(t.knob)
        .absolute(if s.enabled { 18.0 } else { 2.0 }, 2.0);
    let toggle = el().key("toggle").role("switch").label("Routing").checked(s.enabled)
        .focusable(true).size(38.0, 22.0).radius(11.0)
        .fill(if s.enabled { tok::accent(0, true) } else { t.control_off })
        .motion(motion::SNAPPY)
        .on_press(|s: &mut State| s.enabled = !s.enabled)
        .child(knob);

    let top = row()
        .w_full()
        .gap(10.0)
        .child(row().gap(6.0).child(nav_info).child(nav_router))
        .child(title_el)
        .child(row().gap(10.0).child(toggle_label).child(toggle));

    let body = match s.page {
        Page::Router => router_page(s, t, panel, border),
        Page::Sessions => sessions_page(s, t, panel, border),
    };

    col().w_full().h_full().gap(14.0).px(20.0).py(20.0).fill(t.bg).child(top).child(body)
}

fn nav_button<F>(label: &str, active: bool, t: tok::Theme, on_press: F) -> El
where
    F: Fn(&mut State) + 'static,
{
    el()
        .size(36.0, 36.0)
        .radius(8.0)
        .fill(if active { rune::Color::srgb_u8(0x2a, 0x2f, 0x3a) } else { rune::Color::srgba_u8(0, 0, 0, 0) })
        .border(1.0, if active { rune::Color::srgb_u8(0x4b, 0x6e, 0xa8) } else { rune::Color::srgb_u8(0x3a, 0x3a, 0x3d) })
        .focusable(true)
        .on_press(on_press)
        .child(text(label).font(type_::LABEL).color(if active { t.text } else { rune::Color::srgb_u8(0xb8, 0xb8, 0xb8) }))
}

fn router_page(s: &State, t: tok::Theme, panel: rune::Color, border: rune::Color) -> El {
    let mut page = col().w_full().gap(12.0);
    let dim = if s.enabled { 1.0f32 } else { 0.45f32 };
    let text_color = t.text;

    let tier_title = text("Tier").font(type_::LABEL).color(text_color);
    let mut tier_row = row().gap(16.0);
    for (i, (_, label)) in TIERS.iter().enumerate() {
        let selected = i == s.tier_idx;
        tier_row = tier_row.child(radio_item(label, selected, t, move |st: &mut State| {
            st.tier_idx = i;
            // clamp slot indexes to new tier model list
            let models = models_for_tier(TIERS[i].0);
            for idx in st.slot_model_idx.iter_mut() {
                if *idx >= models.len() { *idx = 0; }
            }
        }));
    }

    let tier_name = TIERS[s.tier_idx].1;
    let slots_title = text(format!("Modelli per slot (tier: {tier_name})")).font(type_::LABEL).color(text_color);

    let mut slots_col = col().w_full().gap(10.0);
    for (slot_i, (_slot_id, slot_label)) in SLOTS.iter().enumerate() {
        let models = models_for_tier(TIERS[s.tier_idx].0);
        let mi = s.slot_model_idx[slot_i].min(models.len().saturating_sub(1));
        let model = models.get(mi).copied().unwrap_or("-");
        let card = row()
            .w_full()
            .gap(12.0)
            .px(12.0)
            .py(10.0)
            .radius(8.0)
            .fill(panel)
            .border(1.0, border)
            .child(text(*slot_label).font(type_::LABEL).color(text_color))
            .child(text("Modello:").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)))
            .child(select_like(model, t, move |st: &mut State| {
                let models = models_for_tier(TIERS[st.tier_idx].0);
                if !models.is_empty() {
                    st.slot_model_idx[slot_i] = (st.slot_model_idx[slot_i] + 1) % models.len();
                }
            }));
        slots_col = slots_col.child(card);
    }

    page = page.child(tier_title).child(tier_row).child(slots_title).child(slots_col);
    // dim whole page when disabled (visual only)
    if dim < 1.0 {
        page = page.child(text("(routing disattivato)").font(type_::SECTION).color(rune::Color::srgb_u8(0x99, 0x99, 0x99)));
    }
    page
}

fn radio_item<F>(label: &str, selected: bool, t: tok::Theme, on_press: F) -> El
where
    F: Fn(&mut State) + 'static,
{
    let dot = el()
        .size(14.0, 14.0)
        .radius(7.0)
        .border(2.0, if selected { tok::accent(0, true) } else { rune::Color::srgb_u8(0x88, 0x88, 0x88) })
        .fill(if selected { tok::accent(0, true) } else { rune::Color::srgba_u8(0, 0, 0, 0) });
    row().gap(6.0).on_press(on_press).child(dot).child(text(label).font(type_::BODY).color(t.text))
}

fn select_like<F>(value: &str, t: tok::Theme, on_press: F) -> El
where
    F: Fn(&mut State) + 'static,
{
    el()
        .w_full()
        .h(32.0)
        .px(10.0)
        .radius(6.0)
        .fill(rune::Color::srgb_u8(0x1a, 0x1a, 0x1c))
        .border(1.0, rune::Color::srgb_u8(0x55, 0x55, 0x55))
        .focusable(true)
        .on_press(on_press)
        .child(text(format!("{value}  ▾")).font(type_::BODY).color(t.text))
}

fn sessions_page(s: &State, t: tok::Theme, panel: rune::Color, border: rune::Color) -> El {
    let mut list = col().w_full().gap(6.0);
    list = list.child(text("Sessioni OpenCode (attive e non)").font(type_::LABEL).color(t.text));
    // header
    list = list.child(row().w_full().gap(8.0).px(10.0)
        .child(text("Stato").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)))
        .child(text("Progetto").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)))
        .child(text("Path (sessione)").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)))
        .child(text("Cosa sta facendo").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)))
        .child(text("Ultimo segnale").font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8))));

    for (i, sess) in s.sessions.iter().enumerate() {
        let selected = i == s.selected_session;
        let (bg, fg) = detail_color(sess.detail);
        let status_bg = if sess.live { rune::Color::srgb_u8(0x1f, 0x4d, 0x2a) } else { rune::Color::srgb_u8(0x3a, 0x3a, 0x3d) };
        let status_fg = if sess.live { rune::Color::srgb_u8(0x9b, 0xe3, 0xa6) } else { rune::Color::srgb_u8(0xcf, 0xcf, 0xcf) };
        let row_bg = if selected { rune::Color::srgb_u8(0x2a, 0x2f, 0x3a) } else { panel };
        let r = row()
            .w_full()
            .gap(8.0)
            .px(10.0)
            .py(8.0)
            .radius(6.0)
            .fill(row_bg)
            .border(1.0, border)
            .on_press(move |st: &mut State| st.selected_session = i)
            .child(chip(if sess.live { "attiva" } else { "non attiva" }, status_bg, status_fg))
            .child(text(sess.project).font(type_::BODY).color(t.text))
            .child(text(sess.path).font(type_::SECTION).color(rune::Color::srgb_u8(0xc9, 0xc9, 0xc9)))
            .child(chip(sess.detail, bg, fg))
            .child(text(sess.seen).font(type_::SECTION).color(rune::Color::srgb_u8(0xb8, 0xb8, 0xb8)));
        list = list.child(r);
    }

    let detail = if let Some(sess) = s.sessions.get(s.selected_session) {
        let (bg, fg) = detail_color(sess.detail);
        col()
            .w_full()
            .gap(8.0)
            .px(12.0)
            .py(10.0)
            .radius(8.0)
            .fill(panel)
            .border(1.0, border)
            .child(text(format!("Dettaglio sessione: {} ({})", sess.project, sess.path)).font(type_::LABEL).color(t.text))
            .child(text(format!("Modello attivo: {}", sess.model)).font(type_::TITLE).color(t.text))
            .child(row().gap(10.0).child(text("Cosa sta facendo:").font(type_::TITLE).color(t.text)).child(chip(sess.detail, bg, fg)))
    } else {
        col().child(text("Nessuna sessione selezionata.").font(type_::BODY).color(t.text))
    };

    col().w_full().gap(12.0).child(list).child(detail)
}

fn chip(label: &str, bg: rune::Color, fg: rune::Color) -> El {
    el().px(10.0).py(4.0).radius(999.0).fill(bg).child(text(label).font(type_::LABEL).color(fg))
}

fn main() {
    rune::run(AppSpec::<State> {
        scenes: &[("sessions", |s| s.page = Page::Sessions)],
        ..AppSpec::new("OC Router", (980.0, 620.0), State::default, view)
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tier_models_non_empty() {
        for (id, _) in TIERS {
            assert!(!models_for_tier(id).is_empty());
        }
    }

    #[test]
    fn detail_colors_known() {
        for k in ["coding", "coding-fast", "review", "search", "subagenti", "misti"] {
            let (bg, fg) = detail_color(k);
            assert_ne!(format!("{bg:?}"), format!("{fg:?}"));
        }
    }
}
