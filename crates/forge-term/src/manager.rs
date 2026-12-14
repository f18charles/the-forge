use crate::task::{CommandResult, OutputAnalyzer};
use forge_protocol::{
    CoreEvent, ErrorItem, ErrorSource, ForgeError, ForgeResult, ProcessInfo, ProcessState,
    TerminalOutput,
};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::broadcast;
use uuid::Uuid;

struct ProcHandle {
    info: ProcessInfo,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    child: Arc<Mutex<Box<dyn Child + Send + Sync>>>,
    stop: Arc<AtomicBool>,
    error_count: Arc<Mutex<u32>>,
}

pub struct TermManager {
    root: RwLock<PathBuf>,
    procs: Arc<Mutex<HashMap<String, ProcHandle>>>,
    tx: broadcast::Sender<CoreEvent>,
}

impl TermManager {
    pub fn new(root: PathBuf, tx: broadcast::Sender<CoreEvent>) -> Self {
        Self {
            root: RwLock::new(root),
            procs: Arc::new(Mutex::new(HashMap::new())),
            tx,
        }
    }

    pub fn set_root(&self, root: PathBuf) {
        if let Ok(mut g) = self.root.write() {
            *g = root;
        }
    }

    fn root(&self) -> PathBuf {
        self.root
            .read()
            .map(|g| g.clone())
            .unwrap_or_else(|_| PathBuf::from("."))
    }

    pub fn open(&self, label: &str, command: &str) -> ForgeResult<ProcessInfo> {
        let mut cmd = build_command(command);
        cmd.cwd(self.root());
        self.spawn(label, command.to_string(), cmd)
    }

    /// Spawn a shell profile binary directly (no shell wrapper), in the project root.
    pub fn open_profile(
        &self,
        label: &str,
        path: &str,
        args: &[String],
    ) -> ForgeResult<ProcessInfo> {
        let mut cmd = CommandBuilder::new(path);
        cmd.args(args.iter().cloned());
        cmd.cwd(self.root());
        self.spawn(label, path.to_string(), cmd)
    }

    fn spawn(&self, label: &str, command: String, cmd: CommandBuilder) -> ForgeResult<ProcessInfo> {
        let id = Uuid::new_v4().to_string();
        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: 24,
                cols: 80,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| ForgeError::io(format!("openpty: {e}")))?;
        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| ForgeError::io(format!("spawn: {e}")))?;
        drop(pair.slave);
        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| ForgeError::io(format!("clone reader: {e}")))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| ForgeError::io(format!("take writer: {e}")))?;
        let info = ProcessInfo {
            id: id.clone(),
            label: label.to_string(),
            command,
            state: ProcessState::Running,
            port: None,
            error_count: 0,
            started_at: chrono_now_ms(),
        };
        let stop = Arc::new(AtomicBool::new(false));
        let error_count = Arc::new(Mutex::new(0u32));
        let handle = ProcHandle {
            info: info.clone(),
            master: Arc::new(Mutex::new(pair.master)),
            writer: Arc::new(Mutex::new(writer)),
            child: Arc::new(Mutex::new(child)),
            stop: stop.clone(),
            error_count: error_count.clone(),
        };
        self.procs.lock().unwrap().insert(id.clone(), handle);
        let _ = self.tx.send(CoreEvent::ProcessUpdated(info.clone()));

        // Reader thread.
        let tx = self.tx.clone();
        let procs = self.procs.clone();
        let id_for_thread = id.clone();
        let stop_for_thread = stop.clone();
        std::thread::spawn(move || {
            let mut analyzer = OutputAnalyzer::new();
            let mut last_error: Option<String> = None;
            let mut buf = vec![0u8; 4096];
            loop {
                if stop_for_thread.load(Ordering::Relaxed) {
                    break;
                }
                match reader.read(&mut buf) {
                    Ok(0) => break,
                    Ok(n) => {
                        let chunk = String::from_utf8_lossy(&buf[..n]).to_string();
                        let _ = tx.send(CoreEvent::TerminalOutput(TerminalOutput {
                            process_id: id_for_thread.clone(),
                            data: chunk.clone(),
                        }));
                        let out = analyzer.feed(&chunk);
                        for line in out.error_lines {
                            if last_error.as_deref() == Some(line.as_str()) {
                                continue;
                            }
                            last_error = Some(line.clone());
                            if let Some(h) = procs.lock().unwrap().get_mut(&id_for_thread) {
                                let mut ec = h.error_count.lock().unwrap();
                                *ec += 1;
                                h.info.error_count = *ec;
                                let _ = tx.send(CoreEvent::ProcessUpdated(h.info.clone()));
                            }
                            let _ = tx.send(CoreEvent::ErrorRaised(ErrorItem {
                                id: Uuid::new_v4().to_string(),
                                source: ErrorSource::Terminal,
                                title: "Terminal error".to_string(),
                                detail: line,
                                session_id: None,
                                process_id: Some(id_for_thread.clone()),
                                ts: chrono_now_ms(),
                            }));
                        }
                        if let Some(port) = out.port {
                            if let Some(h) = procs.lock().unwrap().get_mut(&id_for_thread) {
                                h.info.port = Some(port);
                                let _ = tx.send(CoreEvent::ProcessUpdated(h.info.clone()));
                            }
                        }
                    }
                    Err(_) => break,
                }
            }
            if let Some(h) = procs.lock().unwrap().get_mut(&id_for_thread) {
                h.info.state = ProcessState::Exited;
                let _ = tx.send(CoreEvent::ProcessUpdated(h.info.clone()));
            }
        });

        Ok(info)
    }

    pub fn input(&self, id: &str, data: &str) -> ForgeResult<()> {
        let h = self.procs.lock().unwrap();
        let p = h
            .get(id)
            .ok_or_else(|| ForgeError::not_found(format!("process {id}")))?;
        let mut w = p.writer.lock().unwrap();
        w.write_all(data.as_bytes())
            .map_err(|e| ForgeError::io(format!("write: {e}")))?;
        w.flush()
            .map_err(|e| ForgeError::io(format!("flush: {e}")))?;
        Ok(())
    }

    pub fn resize(&self, id: &str, cols: u16, rows: u16) -> ForgeResult<()> {
        let h = self.procs.lock().unwrap();
        let p = h
            .get(id)
            .ok_or_else(|| ForgeError::not_found(format!("process {id}")))?;
        p.master
            .lock()
            .unwrap()
            .resize(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| ForgeError::io(format!("resize: {e}")))?;
        Ok(())
    }

    pub fn close(&self, id: &str) -> ForgeResult<()> {
        let mut h = self.procs.lock().unwrap();
        let Some(p) = h.remove(id) else {
            return Err(ForgeError::not_found(format!("process {id}")));
        };
        p.stop.store(true, Ordering::Relaxed);
        let _ = p.child.lock().unwrap().kill();
        Ok(())
    }

    pub fn list(&self) -> Vec<ProcessInfo> {
        self.procs
            .lock()
            .unwrap()
            .values()
            .map(|p| p.info.clone())
            .collect()
    }

    /// Non-interactive run. Working dir = project root. Output capped at 64KB (keep tail).
    pub async fn run_to_completion(
        &self,
        command: &str,
        timeout: Duration,
    ) -> ForgeResult<CommandResult> {
        let cwd = self.root();
        let cmd = command.to_string();
        let handle = tokio::task::spawn_blocking(move || {
            let mut c = std::process::Command::new(shell_program());
            if cfg!(windows) {
                c.args(["/C", &cmd]);
            } else {
                c.args(["-lc", &cmd]);
            }
            c.current_dir(&cwd);
            c.stdin(std::process::Stdio::null());
            c.stdout(std::process::Stdio::piped());
            c.stderr(std::process::Stdio::piped());
            c.output()
        });
        let output = match tokio::time::timeout(timeout, handle).await {
            Ok(Ok(Ok(o))) => o,
            Ok(Ok(Err(e))) => return Err(ForgeError::io(format!("spawn: {e}"))),
            Ok(Err(e)) => return Err(ForgeError::internal(format!("join: {e}"))),
            Err(_) => {
                return Ok(CommandResult {
                    exit_code: None,
                    output: String::new(),
                    timed_out: true,
                });
            }
        };
        let mut combined = String::from_utf8_lossy(&output.stdout).to_string();
        combined.push_str(&String::from_utf8_lossy(&output.stderr));
        // Cap at 64KB, keeping the tail.
        const CAP: usize = 64 * 1024;
        if combined.len() > CAP {
            let drop = combined.len() - CAP;
            combined = combined.split_off(drop);
        }
        Ok(CommandResult {
            exit_code: output.status.code(),
            output: combined,
            timed_out: false,
        })
    }

    pub fn shutdown(&self) {
        let mut h = self.procs.lock().unwrap();
        for p in h.values() {
            p.stop.store(true, Ordering::Relaxed);
            let _ = p.child.lock().unwrap().kill();
        }
        h.clear();
    }
}

impl Drop for TermManager {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn shell_program() -> &'static str {
    if cfg!(windows) {
        "powershell.exe"
    } else {
        std::env::var("SHELL")
            .ok()
            .as_deref()
            .map(|_| "/bin/bash")
            .unwrap_or("/bin/bash")
    }
}

fn build_command(command: &str) -> CommandBuilder {
    if command.is_empty() {
        if cfg!(windows) {
            let mut c = CommandBuilder::new("powershell.exe");
            c.arg("-NoLogo");
            c
        } else {
            let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
            CommandBuilder::new(shell)
        }
    } else {
        let mut c = CommandBuilder::new(shell_program());
        if cfg!(windows) {
            c.args(["/C", command]);
        } else {
            c.args(["-lc", command]);
        }
        c
    }
}

fn chrono_now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}
