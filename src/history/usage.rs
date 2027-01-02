use super::*;
use stats::Usage;

fn estimate(prices: &Value, model: &str, tokens: &[u64; 5], recorded: Option<f64>) -> Option<f64> {
    let (provider, id) = model.split_once('/')?;
    let rates = &prices[provider]["models"][id]["cost"];
    if !rates.is_object() {
        return ((model.ends_with("-free") || model.ends_with(":free")) && recorded == Some(0.))
            .then_some(0.);
    }
    if rates["tiers"]
        .as_array()
        .is_some_and(|tiers| !tiers.is_empty())
        || rates["context_over_200k"].is_object()
    {
        return None;
    }
    let mut cost = 0.;
    let fields = ["input", "output", "output", "cache_read", "cache_write"];
    for (&amount, field) in tokens.iter().zip(fields) {
        if amount > 0 {
            cost += rates[field].as_f64()? * amount as f64;
        }
    }
    Some(cost / 1_000_000.)
}

impl History {
    fn root<'a>(&'a self, id: &'a str) -> &'a str {
        let mut current = id;
        let mut seen = HashSet::new();
        while let Some(parent) = self.rows[current].parent.as_deref()
            && self.rows.contains_key(parent)
            && seen.insert(current)
        {
            current = parent;
        }
        current
    }

    pub(super) fn statistics(&self, prices: &Value) -> Result<Vec<Usage>> {
        // Raggruppa le singole risposte, perché una sessione può cambiare
        // modello e attraversare giorni diversi. Non sommare i totali di session_v2.
        let mut statement = self.db.prepare(
            "SELECT session_id, time_created, data->>'$.agent',
            data->>'$.model.providerID', coalesce(data->>'$.model.id',data->>'$.model.modelID'),
            data->'$.tokens', data->>'$.cost', date(time_created / 1000, 'unixepoch','localtime')
            FROM session_message WHERE type='assistant' ORDER BY time_created, seq",
        )?;
        let mut query = statement.query([])?;
        let mut totals = HashMap::new();
        let mut primary = HashMap::<String, (String, Option<f64>)>::new();
        while let Some(msg) = query.next()? {
            let text = |i: usize| {
                msg.get::<_, Option<String>>(i)
                    .map(Option::unwrap_or_default)
            };
            let id = text(0)?;
            let Some(session) = self.rows.get(&id) else {
                continue;
            };
            let tokens: Value = serde_json::from_str(&text(5)?).unwrap_or_default();
            if tokens.as_object().is_none_or(|obj| obj.is_empty()) {
                continue;
            }
            let root = self.root(&id);
            let age = self.now.saturating_sub(msg.get(1)?);
            let bucket = [1, 7, 30]
                .iter()
                .filter(|&&n| age >= n * 86_400_000i64)
                .count();
            let model = model_name(&text(3)?, &text(4)?);
            let model = if model.is_empty() {
                "Sconosciuto".into()
            } else {
                clean(&model, 180)
            };
            let mut agent = text(2)?;
            if agent.is_empty() {
                agent.clone_from(&session.agent);
            }
            if agent.is_empty() {
                agent = "Sconosciuto".into();
            }
            let day = text(7)?;
            let counts = [
                &tokens["input"],
                &tokens["output"],
                &tokens["reasoning"],
                &tokens["cache"]["read"],
                &tokens["cache"]["write"],
            ]
            .map(|v| v.as_u64().unwrap_or_default());
            let cost: Option<f64> = msg.get(6)?;
            if id == root {
                primary.insert(id.clone(), (model.clone(), cost));
            }
            let key = (
                bucket,
                id.clone(),
                model.clone(),
                agent.clone(),
                day.clone(),
            );
            let entry = totals.entry(key).or_insert_with(|| Usage {
                bucket,
                root: root.into(),
                sid: id.clone(),
                model: model.clone(),
                agent,
                day,
                title: self.rows[root].title.clone(),
                counts: [0; 5],
                savings: Some(0.),
            });
            for (sum, n) in entry.counts.iter_mut().zip(counts) {
                *sum += n;
            }
            if counts != [0; 5] && entry.savings.is_some() {
                entry.savings = entry.savings.and_then(|total| {
                    let (baseline, recorded) = primary.get(root)?;
                    if *baseline == model {
                        return Some(total);
                    }
                    let actual = estimate(prices, &model, &counts, cost)?;
                    let reference = estimate(prices, baseline, &counts, *recorded)?;
                    Some(total + reference - actual)
                });
            }
        }
        Ok(totals.into_values().collect())
    }
}
