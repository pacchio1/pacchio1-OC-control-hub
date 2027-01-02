use super::*;
use std::collections::BTreeMap;

type Counts = [u64; 5];
pub struct Usage {
    pub(super) bucket: usize,
    pub(super) root: String,
    pub(super) sid: String,
    pub(super) model: String,
    pub(super) agent: String,
    pub(super) title: String,
    pub(super) counts: Counts,
    pub(super) day: String,
    pub(super) savings: Option<f64>,
}
pub fn parse(data: String) -> Result<Vec<Usage>, String> {
    data.lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let mut next = || fields.next().ok_or("Statistiche incomplete");
            let bucket = next()?.parse().map_err(|_| "Periodo non valido")?;
            let (root, sid, model, agent, title) = (
                next()?.into(),
                next()?.into(),
                next()?.into(),
                next()?.into(),
                next()?.into(),
            );
            let mut counts = [0; 5];
            for value in &mut counts {
                *value = next()?.parse().map_err(|_| "Conteggio non valido")?;
            }
            Ok(Usage {
                bucket,
                root,
                sid,
                model,
                agent,
                title,
                counts,
                day: next()?.into(),
                savings: next()?.parse().ok(),
            })
        })
        .collect()
}
pub struct Stats {
    period: usize,
    group: usize,
    selected: bool,
    pair: [String; 2],
    pub data: Option<Result<Vec<Usage>, String>>,
    pub refresh: bool,
    pub loading: bool,
    pub last: f64,
}
impl Default for Stats {
    fn default() -> Self {
        Self {
            period: 1,
            group: 0,
            selected: false,
            pair:Default::default(),
            data: snapshot_mode().then(||parse(concat!(
                "0\toc-router\toc-router\topencode/mimo-v2.6-flash-free\tbuild\toc-router\t12650\t1540\t340\t18500\t0\t2027-01-01\t0\n",
                "1\toc-router\tchild\topencode/hy4-flash-free\texplore\toc-router\t2010\t124\t60\t850\t0\t2026-12-30\t0.002\n", "2\tbaseline\tbaseline\topencode/demo\tbuild\tBase\t20000\t1000\t100\t0\t0\t2026-12-17\t0"
            ).into())),
            refresh: true,
            loading: false,
            last: 0.,
        }
    }
}

fn number(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.')
        }
        out.push(c)
    }
    out
}
fn add(total: &mut Counts, values: Counts) {
    for (sum, n) in total.iter_mut().zip(values) {
        *sum += n
    }
}
fn volume(c: &Counts) -> u64 {
    c[0] + c[1]
}
fn choice(key: String, title: &str, active: bool, click: impl Fn(&mut State) + 'static) -> El {
    row()
        .key(key)
        .role("button")
        .label(title.to_owned())
        .checked(active)
        .focusable(true)
        .h(30.)
        .items_center()
        .px(11.)
        .radius(6.)
        .fill(rgb(if active { SELECTED } else { PANEL }))
        .border(1., rgb(if active { 0x4b6ea8 } else { BORDER }))
        .hover_fill(rgb(0x36435a))
        .on_press(click)
        .child(label(title, 13., 500., if active { TEXT } else { MUTED }))
}
const METRICS: [&str; 5] = [
    "Input",
    "Output",
    "Reasoning",
    "Cache letta",
    "Cache scritta",
];
const COLORS: [u32; 5] = [0x8ec5ff, 0x7ee0b0, 0xc3a6ff, 0xffcc7a, 0xff9fc0];

#[derive(Default)]
struct Session<'a> {
    title: &'a str,
    models: std::collections::BTreeSet<&'a str>,
    tokens: u64,
    latest: &'a str,
}
type Sessions<'a> = BTreeMap<&'a str, Session<'a>>;

fn percent(a: u64, b: u64) -> String {
    if b == 0 {
        return "—".into();
    }
    format!("{:.1}%", 100. * a as f64 / b as f64).replace('.', ",")
}

fn saving(stats: &Stats, sessions: &Sessions) -> (String, String) {
    let [base, run] = &stats.pair;
    let (Some(a), Some(b)) = (sessions.get(base.as_str()), sessions.get(run.as_str())) else {
        return ("Da confrontare".into(), "Scegli due sessioni".into());
    };
    if a.tokens == 0 || b.tokens == 0 || base == run {
        return ("—".into(), "Confronto non valido".into());
    }
    let delta = a.tokens.abs_diff(b.tokens);
    let sign = if b.tokens > a.tokens {
        "−"
    } else if b.tokens < a.tokens {
        "+"
    } else {
        ""
    };
    (
        format!("{sign}{}", percent(delta, a.tokens)),
        format!("{sign}{} token · sessioni intere", number(delta)),
    )
}

fn comparison(stats: &Stats, sessions: &Sessions) -> El {
    let mut list=col().w_full().gap(6.)
        .child(note("Scegli due esecuzioni dello stesso lavoro. Il confronto usa le sessioni intere, inclusi i subagenti, indipendentemente dai filtri."))
        .child(note("Base = un solo modello. Routing = esecuzione da valutare. Un valore negativo indica un consumo maggiore."));
    for (i, key) in stats.pair.iter().enumerate() {
        if let Some(session) = sessions.get(key.as_str()) {
            list = list.child(
                heading(format!(
                    "{} · {} · {} token",
                    if i == 0 { "Base" } else { "Routing" },
                    session.title,
                    number(session.tokens)
                ))
                .w_full()
                .wrap_anywhere(),
            );
        }
    }
    let mut ordered: Vec<_> = sessions.iter().collect();
    ordered.sort_by_key(|(_, s)| std::cmp::Reverse(s.latest));
    for (&id, session) in ordered {
        let mut line = row().w_full().gap(8.).items_center().py(4.).child(
            col()
                .w(0.)
                .grow(1.)
                .child(
                    body(session.title)
                        .w_full()
                        .wrap_anywhere()
                        .max_lines(1)
                        .ellipsis("…")
                        .help(id.to_owned()),
                )
                .child(label(
                    format!(
                        "{} · {} modelli · {} token",
                        session.latest,
                        session.models.len(),
                        number(session.tokens)
                    ),
                    12.,
                    400.,
                    MUTED,
                )),
        );
        for (i, name) in ["Base", "Routing"].iter().enumerate() {
            let key = id.to_owned();
            let disabled = stats.pair[1 - i] == id
                || (i == 0
                    && (session.models.len() != 1 || session.models.contains("Sconosciuto")))
                || session.tokens == 0;
            line = line.child(
                choice(
                    format!("pair-{i}-{id}"),
                    name,
                    stats.pair[i] == id,
                    move |s| {
                        if s.stats.pair[i] == key {
                            s.stats.pair[i].clear()
                        } else {
                            s.stats.pair[i] = key.clone()
                        }
                    },
                )
                .disabled(disabled)
                .opacity(if disabled { 0.35 } else { 1. }),
            );
        }
        list = list
            .child(line)
            .child(el().w_full().h(1.).fill(rgb(BORDER)));
    }
    list
}

fn daily(days: BTreeMap<&str, [u64; 2]>) -> El {
    let peak = days.values().map(|v| v[0] + v[1]).max().unwrap_or(0).max(1);
    let mut chart=col().w_full().gap(6.).child(row().gap(20.)
        .child(heading("Input + output per giorno"))
        .child(label("● Un modello",12.,500.,COLORS[0]))
        .child(label("● Più modelli",12.,500.,COLORS[1])))
        .child(note("Giorni con attività · sessioni raggruppate per numero di modelli osservati, inclusi i subagenti."));
    for (day, values) in days.into_iter().rev() {
        let mut bars = row().w(480.).h(10.).fill(rgb(BORDER));
        for (i, v) in values.iter().enumerate() {
            bars = bars.child(
                el().w(480. * (*v as f32 / peak as f32))
                    .h(10.)
                    .fill(rgb(COLORS[i])),
            );
        }
        chart = chart.child(
            row()
                .w_full()
                .gap(12.)
                .items_center()
                .py(5.)
                .child(body(day).w(90.))
                .child(bars)
                .child(label(number(values[0]), 13., 500., COLORS[0]).w(114.))
                .child(label(number(values[1]), 13., 500., COLORS[1])),
        );
    }
    chart
}

pub fn page(s: &State) -> El {
    let stats = &s.stats;
    let selected = s.sessions.get(s.selected_session);
    let mut filters = row()
        .w_full()
        .items_center()
        .gap(6.)
        .child(heading("Consumo token"))
        .child(el().grow(1.));
    for (i, title) in ["24 ore", "7 giorni", "30 giorni", "Sempre"]
        .iter()
        .enumerate()
    {
        filters = filters.child(choice(
            format!("period-{i}"),
            title,
            i == stats.period,
            move |s| s.stats.period = i,
        ));
    }
    filters = filters.child(el().w(8.)).child(choice(
        "scope".into(),
        if stats.selected {
            "Sessione selezionata"
        } else {
            "Tutte le sessioni"
        },
        stats.selected,
        |s| s.stats.selected = !s.stats.selected,
    ));
    let mut page = col().w_full().gap(12.).child(filters);
    if stats.selected {
        let Some(sess) = selected else {
            return page.child(note("Seleziona una sessione nella scheda INFO sessioni."));
        };
        page = page.child(
            heading(format!("{} · {}", sess.project, sess.title))
                .w_full()
                .wrap_anywhere()
                .max_lines(1)
                .ellipsis("…"),
        );
    }
    let data = match &stats.data {
        None => return page.child(note("Caricamento statistiche…")),
        Some(Err(e)) => return page.child(note(e)),
        Some(Ok(rows)) => rows,
    };
    let mut sessions = Sessions::new();
    for u in data {
        let session = sessions.entry(&u.root).or_default();
        session.title = &u.title;
        session.models.insert(&u.model);
        session.tokens += volume(&u.counts);
        session.latest = session.latest.max(&u.day);
    }
    let mut days = BTreeMap::new();
    let mut money = Some(0.);
    let mut total = [0; 5];
    let mut delegated = 0;
    let mut groups = BTreeMap::new();
    for u in data {
        if u.bucket > stats.period
            || (stats.selected
                && !selected
                    .is_some_and(|r| r.id == u.root || (r.id.is_empty() && r.project == u.root)))
        {
            continue;
        }
        add(&mut total, u.counts);
        money = money.zip(u.savings).map(|(a, b)| a + b);
        let multi = sessions[u.root.as_str()].models.len() > 1;
        days.entry(u.day.as_str()).or_insert([0u64; 2])[multi as usize] += volume(&u.counts);
        let child = u.root != u.sid;
        if child {
            delegated += volume(&u.counts)
        }
        let (key, title) = match stats.group {
            0 => (&u.model, &u.model),
            1 => (&u.root, &u.title),
            2 if !child => (&u.agent, &u.agent),
            3 if child => (&u.agent, &u.agent),
            _ => continue,
        };
        let entry = groups.entry(key).or_insert((title, [0; 5]));
        add(&mut entry.1, u.counts);
    }
    let mut cards = row().w_full().gap(9.);
    for i in 0..5 {
        cards = cards.child(
            col()
                .w(0.)
                .grow(1.)
                .padding(12.)
                .gap(6.)
                .radius(8.)
                .fill(rgb(PANEL))
                .border(1., rgb(BORDER))
                .child(label(METRICS[i], 12., 500., MUTED))
                .child(label(number(total[i]), 20., 600., COLORS[i])),
        );
    }
    let all = volume(&total);
    let mut indicators = row().w_full().gap(9.);
    let (saved, detail) = saving(stats, &sessions);
    let money_text = match money {
        Some(n) if all > 0 => format!("$ {n:.4}").replace('.', ","),
        _ => "N/D".into(),
    };
    for (i, (title, value, hint)) in [
        (
            "Token delegati",
            number(delegated),
            format!("{} di input + output", percent(delegated, all)),
        ),
        (
            "Risparmio stimato",
            money_text,
            if money.is_none() {
                "Listino incompleto"
            } else {
                "Rispetto al modello principale"
            }
            .into(),
        ),
        (
            "Efficienza cache",
            percent(total[3], total[0] + total[3] + total[4]),
            "Quota di input da cache".into(),
        ),
        ("Risparmio token", saved, detail),
    ]
    .into_iter()
    .enumerate()
    {
        indicators = indicators.child(
            col()
                .w(0.)
                .grow(1.)
                .gap(4.)
                .padding(11.)
                .radius(8.)
                .fill(rgb(PANEL))
                .border(1., rgb(BORDER))
                .child(label(title, 12., 500., MUTED))
                .child(label(value, 18., 600., COLORS[i]))
                .child(label(hint, 11., 400., MUTED).w_full().wrap()),
        );
    }
    let mut tabs = row().w_full().gap(6.).items_center();
    for (i, title) in [
        "Modelli",
        "Sessioni",
        "Agenti principali",
        "Subagenti",
        "Andamento",
        "Confronta",
    ]
    .iter()
    .enumerate()
    {
        tabs = tabs.child(choice(
            format!("group-{i}"),
            title,
            stats.group == i,
            move |s| s.stats.group = i,
        ));
    }
    page = page.child(cards).child(indicators).child(tabs);
    if stats.group == 5 {
        return page.child(comparison(stats, &sessions));
    }
    if stats.group == 4 && !days.is_empty() {
        return page.child(daily(days));
    }
    let mut rows: Vec<_> = groups.into_iter().collect();
    rows.sort_by_key(|(_, (_, counts))| std::cmp::Reverse(volume(counts)));
    if rows.is_empty() {
        return page.child(note("Nessun consumo registrato per questa selezione."));
    }
    let (_, (_, largest)) = rows[0];
    let max = volume(&largest).max(1);
    let mut header = row().w_full().px(10.).py(7.).fill(rgb(PANEL)).child(
        label(
            ["Modello", "Sessione e subagenti", "Agente", "Subagente"][stats.group],
            12.,
            600.,
            MUTED,
        )
        .grow(1.),
    );
    for name in METRICS {
        header = header.child(label(name, 12., 600., MUTED).w(110.))
    }
    let mut table = col().w_full().child(header);
    for (key, (title, counts)) in rows {
        let ratio = volume(&counts) as f32 / max as f32;
        let mut line = row().w_full().px(10.).py(8.).items_center().child(
            col()
                .w(0.)
                .grow(1.)
                .pr(12.)
                .gap(5.)
                .child(
                    body(title)
                        .w_full()
                        .wrap_anywhere()
                        .max_lines(1)
                        .ellipsis("…")
                        .help(format!("{title} · {key}")),
                )
                .child(el().h(3.).w(260. * ratio).radius(1.5).fill(rgb(ACCENT))),
        );
        for n in counts {
            line = line.child(body(&number(n)).w(110.))
        }
        table = table
            .child(line)
            .child(el().w_full().h(1.).fill(rgb(BORDER)));
    }
    page.child(note(
        "Barre ordinate per input + output. Reasoning e cache sono conteggiati separatamente.",
    ))
    .child(table)
}
