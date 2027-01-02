use super::*;

impl History {
    pub(super) fn report(&self, id: &str, analyze: bool) -> Result<(String, String)> {
        let session = &self.rows[id];
        let parts = self.recent(id, 12)?;
        let info = self.info(id, &parts);
        let request = self
            .db
            .query_row(
                "SELECT data->>'$.text' FROM session_message
            WHERE session_id=? AND type='user' ORDER BY seq DESC LIMIT 1",
                [id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        let reply = parts
            .iter()
            .find(|p| p.kind == "text")
            .map(|p| clean(string(&p.data["text"]), 700))
            .unwrap_or_default();
        let states: Vec<_> = parts
            .iter()
            .filter(|p| p.kind == "tool")
            .map(|p| string(&p.data["state"]["status"]))
            .collect();
        let agent = if session.agent.is_empty() {
            "Sessione"
        } else {
            &session.agent
        };
        let activity = if info.action == "modello" {
            "elaborazione"
        } else {
            &info.action
        };
        let mut local = vec![
            format!("{agent} · {} · {} · {activity}", info.status, info.detail),
            format!("Modello · {}", self.model(id, true)?),
        ];
        if !states.is_empty() {
            let errors = states
                .iter()
                .filter(|&&s| matches!(s, "error" | "failed"))
                .count();
            let done = states.iter().filter(|&&s| s == "completed").count();
            local.push(format!(
                "Ultime operazioni · {done} riuscite, {errors} errori"
            ));
        }
        local.push(format!(
            "Richiesta · {}",
            clean(request.as_deref().unwrap_or(&session.title), 280)
        ));
        local.push(format!(
            "Risposta · {}",
            if reply.is_empty() {
                "Nessuna risposta testuale recente."
            } else {
                &reply
            }
        ));
        let mut context = Vec::new();
        if analyze {
            context.push(format!(
                "Sessione · {} · {} · {} · {}",
                session.title, info.status, info.detail, info.action
            ));
            context.push(self.excerpts(id, false)?);
        }
        let children = self.descendants(id);
        for (i, &sid) in children.iter().enumerate() {
            let sub = self.info(sid, &self.recent(sid, 3)?);
            let line = format!(
                "Subagente · {} · {} · {}",
                self.rows[sid].title, sub.status, sub.action
            );
            if analyze && i < 6 {
                context.push(line.clone());
                context.push(self.excerpts(sid, true)?);
            }
            local.push(line);
        }
        if analyze && children.len() > 6 {
            context.push(format!("Altri {} subagenti omessi.", children.len() - 6));
        }
        Ok((local.join("\n"), context.join("\n")))
    }

    fn excerpts(&self, id: &str, child: bool) -> Result<String> {
        let mut events = Vec::new();
        let mut statement = self.db.prepare(
            "SELECT seq,data->>'$.text' FROM session_message
            WHERE session_id=? AND type='user' ORDER BY seq DESC LIMIT ?",
        )?;
        let mut requests = statement
            .query_map((id, if child { 1 } else { 4 }), |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .collect::<Result<Vec<_>>>()?;
        if requests.len() == 4 {
            let first = self.db.query_row(
                "SELECT seq,data->>'$.text' FROM session_message
                WHERE session_id=? AND type='user' ORDER BY seq LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if first.0 != requests.last().unwrap().0 {
                requests.push(first);
            }
        }
        for (seq, text) in requests {
            if let Some(value) = text.filter(|v| !v.is_empty()) {
                events.push((
                    seq,
                    format!(
                        "Richiesta · {}",
                        clean(&value, if child { 400 } else { 900 })
                    ),
                ));
            }
        }
        // Solo testo pubblico e descrizione dell'operazione. Escludi ragionamento e output degli strumenti.
        for part in self.recent(id, if child { 5 } else { 24 })?.iter().rev() {
            let line = if part.kind == "text" {
                format!(
                    "Assistente · {}",
                    clean(string(&part.data["text"]), if child { 350 } else { 800 })
                )
            } else {
                let state = clean(string(&part.data["state"]["status"]), 180);
                let state = if state.is_empty() {
                    "esito ignoto"
                } else {
                    &state
                };
                format!("Operazione · {} · {state}", activity(&part.data))
            };
            events.push((part.seq, line));
        }
        events.sort_by_key(|(seq, _)| *seq);
        let text = events
            .into_iter()
            .map(|(_, line)| line)
            .collect::<Vec<_>>()
            .join("\n");
        let (budget, start) = if child { (1400, 450) } else { (14000, 950) };
        let len = text.chars().count();
        if len <= budget {
            return Ok(text);
        }
        let first = text.chars().take(start).collect::<String>();
        let last = text.chars().skip(len - budget + start).collect::<String>();
        Ok(format!("{first}\n[…]\n{last}"))
    }
}
