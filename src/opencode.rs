//! Esecuzione della CLI OpenCode senza dipendere da una shell Unix.
use crate::files;
use std::{
    env,
    io::{Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn executable() -> PathBuf {
    let program = if cfg!(windows) {
        "opencode.exe"
    } else {
        "opencode"
    };
    let home = files::home();
    let mut dirs = vec![home.join(".opencode/bin"), home.join(".local/bin")];
    if let Some(path) = env::var_os("PATH") {
        dirs.extend(env::split_paths(&path).filter(|p| p.is_absolute()));
    }
    #[cfg(windows)]
    if let Some(npm) = files::env_path("APPDATA").map(|dir| dir.join("npm")) {
        dirs.push(npm.join("node_modules/opencode-ai/node_modules/opencode-windows-x64/bin"));
        dirs.push(npm);
    }
    for dir in &dirs {
        let path = dir.join(program);
        if path.is_file() {
            return path;
        }
    }
    #[cfg(windows)]
    for dir in dirs {
        let path = dir.join("opencode.cmd");
        if path.is_file() {
            return path;
        }
    }
    program.into()
}

pub fn cli() -> Command {
    let mut command = Command::new(executable());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    command.env("NO_COLOR", "1");
    command
}

pub fn reload() -> Result<(), String> {
    run(cli().arg("reload"), None, 15)
        .map(|_| ())
        .map_err(|e| format!("Ricarica di OpenCode fallita · {e}"))
}

fn capture(mut pipe: impl Read + Send + 'static) -> mpsc::Receiver<String> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if pipe.read_to_end(&mut bytes).is_ok() {
            let _ = tx.send(String::from_utf8_lossy(&bytes).trim().to_owned());
        }
    });
    rx
}

pub fn run(cmd: &mut Command, input: Option<String>, seconds: u64) -> Result<String, String> {
    let timeout = || format!("Tempo scaduto dopo {seconds} secondi");
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut child = cmd
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                "OpenCode non trovato. Installa la CLI di OpenCode e riapri OC Router.".to_string()
            } else {
                e.to_string()
            }
        })?;
    let stdout = capture(child.stdout.take().unwrap());
    let stderr = capture(child.stderr.take().unwrap());
    if let Some(prompt) = input {
        let mut stdin = child.stdin.take().unwrap();
        thread::spawn(move || {
            let _ = stdin.write_all(prompt.as_bytes());
        });
    }
    let status = loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(timeout());
        }
        thread::sleep(Duration::from_millis(20));
    };
    let result = stdout
        .recv_timeout(deadline.saturating_duration_since(Instant::now()))
        .map_err(|_| timeout())?;
    if status.success() {
        Ok(result)
    } else {
        let error = stderr
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .unwrap_or_default();
        Err(error
            .lines()
            .chain(result.lines())
            .find(|s| !s.trim().is_empty())
            .unwrap_or("Operazione fallita")
            .chars()
            .take(350)
            .collect())
    }
}
