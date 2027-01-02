use super::*;
use serde_json::json;

fn sample() -> History {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch(include_str!("../../tests/history.sql"))
        .unwrap();
    History::load(db, 6000, HashMap::new()).unwrap()
}

#[test]
fn separate_local_summary_and_public_excerpts() {
    let db = sample();
    let (text, empty) = db.report("main", false).unwrap();
    assert!(empty.is_empty());
    assert!(text.contains("Modello · opencode/primary"));
    assert!(text.contains("Richiesta · Filtra per data"));
    assert!(text.contains("Risposta · Uso UTC per confrontare le date"));
    assert!(text.contains("Subagente · Verifica · errore · bash · Test UTC (errore)"));
    assert!(!text.contains("Escluso"));
    let (local, context) = db.report("main", true).unwrap();
    assert_eq!(text, local);
    for expected in [
        "Filtra per data",
        "Uso UTC",
        "Subagente · Verifica",
        "Test UTC · error",
        "src/test.rs",
    ] {
        assert!(context.contains(expected));
    }
    assert!(!context.contains("Escluso"));
}

#[test]
fn active_children_and_stale_tray_signals() {
    let mut db = sample();
    let rows = db.list().unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "main");
    assert_eq!(rows[0].model, "opencode/demo");
    assert!(!rows[0].live);
    assert!(rows[0].edited);
    let home = tempfile::tempdir().unwrap();
    for (ts, state) in [
        (25_000, "idle"),
        (49_000, "working"),
        (50_000, "quota"),
        (51_000, "shell"),
    ] {
        let signal = json!({"ts":ts,"rows":[{"id":"child","reason":"Limite","state":state}]});
        fs::write(
            home.path().join(format!("router-live-{ts}.json")),
            signal.to_string(),
        )
        .unwrap();
    }
    db.signals = tray_signals(home.path(), 50_000);
    let rows = db.list().unwrap();
    assert!(rows[0].signal && rows[0].live);
    assert_eq!(rows[0].detail, "subagenti");
    assert_eq!(rows[0].status, "quota esaurita");
    assert_eq!(rows[0].action, "explore · Limite");
    assert!(tray_signals(home.path(), 76_000).is_empty());
}

#[test]
fn usage_counts_replies_once_and_accounts_for_price_uncertainty() {
    let mut history = sample();
    let prices = json!({"opencode":{"models":{"primary":{"cost":{
        "input":1.0, "output":2.0, "cache_write":0.2
    }}}}});
    let stats = history.statistics(&prices).unwrap();
    assert_eq!(stats.len(), 2);
    let root = stats.iter().find(|r| r.sid == "main").unwrap();
    assert_eq!(root.counts, [1000, 210, 8, 42, 0]);
    assert_eq!(root.bucket, 0);
    let sub = stats.iter().find(|r| r.sid == "child").unwrap();
    assert_eq!(sub.counts, [500, 15, 1, 0, 5]);
    assert_eq!(sub.root, "main");
    assert_eq!(sub.agent, "explore");
    assert!((sub.savings.unwrap() - 0.000533).abs() < 1e-10);
    history.now += 7 * 86_400_000;
    let stats = history.statistics(&Value::Null).unwrap();
    let sub = stats.iter().find(|r| r.sid == "child").unwrap();
    assert_eq!(sub.savings, None);
    assert_eq!(sub.bucket, 2);
}
