//! Execução do jogo: monta os argumentos, abre o processo, grava a saída em
//! `game.log` e avisa a interface quando o jogo termina.

use crate::lua_engine::LuaEngine;
use crate::paths::Paths;
use crate::settings::{InstalledState, Settings};
use crate::util::{now_unix, utc_hms};
use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Clone, Debug)]
pub enum GameEvent {
    Output(String),
    Exited { code: Option<i32>, success: bool },
}

type SharedLog = Arc<Mutex<Option<File>>>;

fn log_line(log: &SharedLog, line: &str) {
    if let Ok(mut guard) = log.lock() {
        if let Some(file) = guard.as_mut() {
            let _ = writeln!(file, "{line}");
        }
    }
}

/// Inicia o jogo e devolve o PID. Os eventos chegam pelo canal `tx`.
pub fn launch_game(
    installed: &InstalledState,
    paths: &Paths,
    settings: &Settings,
    lua: &LuaEngine,
    tx: Sender<GameEvent>,
) -> Result<u32, String> {
    let exe = installed.exe_path(paths);
    if !exe.is_file() {
        return Err(format!(
            "executável do jogo não encontrado em {}",
            exe.display()
        ));
    }
    let version_dir = installed.version_dir(paths);
    let mut args = installed.args.clone();
    match lua.build_launch_args(settings, &installed.version) {
        Ok(extra) => args.extend(extra),
        Err(e) => return Err(format!("falha ao montar os argumentos: {e}")),
    }

    let log_path = paths.game_log();
    if let Some(parent) = log_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let log_file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .ok();
    let log: SharedLog = Arc::new(Mutex::new(log_file));
    log_line(
        &log,
        &format!(
            "\n=== Mortalha {} — {} UTC ===",
            installed.version,
            utc_hms(now_unix())
        ),
    );
    log_line(
        &log,
        &format!("comando: {} {}", exe.display(), args.join(" ")),
    );

    let mut cmd = Command::new(&exe);
    cmd.current_dir(&version_dir)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("MORTALHA_LAUNCHER", env!("CARGO_PKG_VERSION"));

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("não foi possível executar {}: {e}", exe.display()))?;
    let pid = child.id();
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();

    let spawn_reader = |stream: Option<Box<dyn std::io::Read + Send>>, tx: Sender<GameEvent>, log: SharedLog| {
        thread::spawn(move || {
            let Some(stream) = stream else { return };
            let reader = BufReader::new(stream);
            for line in reader.lines() {
                match line {
                    Ok(line) => {
                        log_line(&log, &line);
                        let _ = tx.send(GameEvent::Output(line));
                    }
                    Err(_) => break,
                }
            }
        })
    };
    let t_out = spawn_reader(
        stdout.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        tx.clone(),
        log.clone(),
    );
    let t_err = spawn_reader(
        stderr.map(|s| Box::new(s) as Box<dyn std::io::Read + Send>),
        tx.clone(),
        log.clone(),
    );

    thread::spawn(move || {
        let status = child.wait();
        let _ = t_out.join();
        let _ = t_err.join();
        let (code, success) = match status {
            Ok(s) => (s.code(), s.success()),
            Err(_) => (None, false),
        };
        log_line(
            &log,
            &format!(
                "=== jogo encerrado — código {} ===",
                code.map(|c| c.to_string()).unwrap_or_else(|| "desconhecido".into())
            ),
        );
        let _ = tx.send(GameEvent::Exited { code, success });
    });

    Ok(pid)
}
