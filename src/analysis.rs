use crate::{history, opencode, settings};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

const PROMPT: &str = include_str!("summary-prompt.txt");
const ENDPOINT: &str = "https://openrouter.ai/api/v1/chat/completions";

fn openrouter(model: &str, context: &str, key: &str) -> Result<String, String> {
    if key.is_empty() {
        return Err("Apri Impostazioni e inserisci la chiave API di OpenRouter.".into());
    }
    if !settings::valid_key(key) {
        return Err("Controlla la chiave API di OpenRouter in Impostazioni.".into());
    }
    let payload = json!({
        "model": model,
        "messages": [
            {"role": "system", "content": PROMPT},
            {"role": "user", "content": context}
        ]
    });
    let agent = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(120)))
        .max_redirects(0)
        .build()
        .new_agent();
    let mut response = agent
        .post(ENDPOINT)
        .header("Authorization", format!("Bearer {key}"))
        .header("Content-Type", "application/json")
        .send(payload.to_string().as_str())
        .map_err(|error| match error {
            ureq::Error::StatusCode(401) => {
                "OpenRouter · Controlla la chiave API in Impostazioni.".into()
            }
            ureq::Error::StatusCode(code) => format!("OpenRouter · Errore HTTP {code}"),
            _ => "OpenRouter · Connessione fallita o tempo scaduto".into(),
        })?;
    let text = response
        .body_mut()
        .with_config()
        .limit(2 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| "OpenRouter · Lettura della risposta fallita")?;
    parse_response(&text)
}

fn parse_response(text: &str) -> Result<String, String> {
    let data: Value = serde_json::from_str(text).map_err(|_| "OpenRouter · Risposta non valida")?;
    if !data["error"].is_null() {
        return Err("OpenRouter · Richiesta fallita".into());
    }
    data["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "OpenRouter · Nessuna risposta dal modello".into())
}

fn standalone(model: &str, context: &str) -> Result<String, String> {
    let work = tempfile::tempdir().map_err(|e| e.to_string())?;
    let config = r#"{"permission":"deny","agent":{"plan":{"permission":"deny"}}}"#;
    let result = opencode::run(
        opencode::cli()
            .current_dir(work.path())
            .env("OPENCODE_CONFIG_CONTENT", config)
            .args([
                "run",
                "--standalone",
                "--archived",
                "--title",
                history::SUMMARY_TITLE,
                "--agent",
                "plan",
                "--model",
                model,
            ]),
        Some(format!("{PROMPT}\n{context}")),
        120,
    )?;
    if result.is_empty() {
        return Err("Nessuna risposta dal modello".into());
    }
    Ok(result)
}

fn analyze(
    options: settings::Options,
    search: &str,
    context: &str,
    send: impl FnOnce(&str, &str, &str) -> Result<String, String>,
    run: impl FnOnce(&str, &str) -> Result<String, String>,
) -> Result<String, String> {
    let (source, model) = if !options.model.is_empty() {
        (
            ".env",
            format!("openrouter/{}", settings::model_id(&options.model)?),
        )
    } else if search.is_empty() {
        return Err("Controlla lo slot Search oppure scegli un modello in Impostazioni.".into());
    } else {
        ("Search", search.into())
    };
    let answer = match model.split_once('/') {
        Some(("openrouter" | "console-openrouter", id)) => {
            options.key.expose_secret(|key| send(id, context, key))?
        }
        _ => run(&model, context)?,
    };
    Ok(format!("{source} · {model}\n{answer}"))
}

pub fn run(
    id: &str,
    search: &str,
    path: &Path,
    on_local: impl FnOnce(String),
) -> Result<String, String> {
    let (local, context) = history::report(id, true)?;
    on_local(local);
    analyze(
        settings::read(path)?,
        search,
        &context,
        openrouter,
        standalone,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::SecretString;

    fn options(model: &str) -> settings::Options {
        settings::Options {
            key: SecretString::new("dummy-key"),
            model: model.into(),
        }
    }

    #[test]
    fn search_and_override_choose_the_right_provider() {
        for (search, model, expected) in [
            (
                "console-openrouter/demo/test:free",
                "",
                "Search · console-openrouter/demo/test:free",
            ),
            (
                "openrouter/demo/test:free",
                "",
                "Search · openrouter/demo/test:free",
            ),
            (
                "opencode/other",
                "demo/test:free",
                ".env · openrouter/demo/test:free",
            ),
            (
                "",
                "openrouter/demo/test:free",
                ".env · openrouter/demo/test:free",
            ),
        ] {
            let reply = analyze(
                options(model),
                search,
                "Filtro",
                |id, context, key| {
                    assert_eq!(id, "demo/test:free");
                    assert_eq!(key, "dummy-key");
                    assert_eq!(context, "Filtro");
                    Ok("Sintesi".into())
                },
                |_, _| panic!(),
            )
            .unwrap();
            assert_eq!(reply, format!("{expected}\nSintesi"));
        }
        let reply = analyze(
            options(""),
            "provider/team/search:free",
            "Filtro",
            |_, _, _| panic!(),
            |model, context| {
                assert_eq!(model, "provider/team/search:free");
                assert_eq!(context, "Filtro");
                Ok("Sintesi".into())
            },
        )
        .unwrap();
        assert_eq!(reply, "Search · provider/team/search:free\nSintesi");
    }

    #[test]
    fn configuration_errors_stop_before_network() {
        assert!(
            openrouter("demo/test", "Filtro", "")
                .unwrap_err()
                .contains("Impostazioni")
        );
        for model in ["", "invalid"] {
            assert!(
                analyze(
                    options(model),
                    "",
                    "Filtro",
                    |_, _, _| panic!(),
                    |_, _| panic!()
                )
                .is_err()
            );
        }
    }

    #[test]
    fn invalid_or_empty_replies_do_not_leak_the_response() {
        for s in [
            "non-json",
            r#"{"error":{"message":"private"}}"#,
            r#"{"choices":[]}"#,
        ] {
            assert!(!parse_response(s).unwrap_err().contains("private"));
        }
        assert_eq!(
            parse_response(r#"{"choices":[{"message":{"content":" Sintesi "}}]}"#).unwrap(),
            "Sintesi"
        );
    }
}
