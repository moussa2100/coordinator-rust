//! The run host: a background process that owns one agent's pseudo-terminal,
//! so the agent keeps running when the app closes.
//!
//! The app connects to the host over 127.0.0.1. Frames have the form
//! `[kind: u8][len: u32 little endian][payload]`.

use crate::path_env;
use crate::paths;
use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtyPair, PtySize};
use serde::{Deserialize, Serialize};
use std::collections::hash_map::RandomState;
use std::collections::VecDeque;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{self, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// App to host, must be the first frame. Payload is the token from host.json.
pub(crate) const HELLO: u8 = 1;
/// App to host. Payload is the bytes to send to the agent.
pub(crate) const INPUT: u8 = 2;
/// App to host. Payload is rows then cols, each u16 little endian.
pub(crate) const RESIZE: u8 = 3;
/// App to host. Kills the agent process. No payload.
pub(crate) const KILL: u8 = 4;
/// Host to app. Payload is bytes the agent wrote to its terminal.
pub(crate) const OUTPUT: u8 = 10;
/// Host to app. The agent has exited. No payload.
pub(crate) const EXIT: u8 = 11;

const HOST_FILE: &str = "host.json";
const LAUNCH_FILE: &str = "launch.json";
/// Newest output kept for a client that connects later.
const REPLAY_BYTES: usize = 4 * 1024 * 1024;
/// Largest payload accepted in one frame. Stops a corrupt length from allocating gigabytes.
const MAX_PAYLOAD: usize = 64 * 1024 * 1024;
/// How long a new client may take to send HELLO.
const HELLO_WAIT: Duration = Duration::from_secs(5);
/// How long the app waits for a new host to answer.
const HOST_START_WAIT: Duration = Duration::from_secs(5);
/// How long the host waits for the agent's last output before it sends EXIT.
const FINAL_OUTPUT_WAIT: Duration = Duration::from_secs(2);

/// What the host needs to start an agent. Saved as launch.json in the run folder.
#[derive(Serialize, Deserialize)]
pub(crate) struct HostLaunch {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub env: Vec<(String, String)>,
    pub rows: u16,
    pub cols: u16,
}

/// Where a running host listens. Saved as host.json in the run folder.
#[derive(Serialize, Deserialize)]
struct HostFile {
    port: u16,
    token: String,
    pid: u32,
}

/// State shared by the output thread, the accept thread and each client's input thread.
struct Shared {
    output: Mutex<Output>,
    master: Mutex<Box<dyn MasterPty + Send>>,
    writer: Mutex<Box<dyn Write + Send>>,
    killer: Mutex<Box<dyn ChildKiller + Send + Sync>>,
}

struct Output {
    /// The newest agent output, up to REPLAY_BYTES.
    replay: VecDeque<u8>,
    /// The connected client, if any.
    client: Option<TcpStream>,
}

/// Encodes one frame.
pub(crate) fn frame(kind: u8, payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(5 + payload.len());
    out.push(kind);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    out
}

/// Encodes a RESIZE frame.
pub(crate) fn resize_frame(rows: u16, cols: u16) -> Vec<u8> {
    frame(RESIZE, &[rows.to_le_bytes(), cols.to_le_bytes()].concat())
}

/// Reads one whole frame, blocking until it arrives.
pub(crate) fn read_frame(stream: &mut impl Read) -> io::Result<(u8, Vec<u8>)> {
    let mut header = [0u8; 5];
    stream.read_exact(&mut header)?;
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > MAX_PAYLOAD {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut payload = vec![0u8; len];
    stream.read_exact(&mut payload)?;
    Ok((header[0], payload))
}

/// Connects to the run's host, or starts one, and returns a connection that has sent HELLO.
pub(crate) fn attach_or_start(key: &str, launch: &HostLaunch) -> Result<TcpStream, String> {
    let dir = paths::run_dir(key);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let host_file = dir.join(HOST_FILE);
    if let Some(stream) = read_host_file(&host_file).and_then(|info| hello(&info)) {
        return Ok(stream);
    }
    // Nothing answered, so the file is left over from a host that has gone.
    let _ = fs::remove_file(&host_file);
    let body = serde_json::to_vec(launch).map_err(|e| e.to_string())?;
    fs::write(dir.join(LAUNCH_FILE), body).map_err(|e| e.to_string())?;
    let mut host = start_host(key).map_err(|e| format!("could not start the agent host: {e}"))?;
    let deadline = Instant::now() + HOST_START_WAIT;
    loop {
        if let Some(stream) = read_host_file(&host_file).and_then(|info| hello(&info)) {
            return Ok(stream);
        }
        if matches!(host.try_wait(), Ok(Some(_))) {
            return Err(format!("could not start {}", launch.program));
        }
        if Instant::now() >= deadline {
            return Err("the agent host did not start in time".to_string());
        }
        thread::sleep(Duration::from_millis(50));
    }
}

fn read_host_file(path: &Path) -> Option<HostFile> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(&text).ok()
}

/// Connects to a host and sends HELLO. Returns None when nothing listens at that port.
fn hello(info: &HostFile) -> Option<TcpStream> {
    let addr = SocketAddr::from(([127, 0, 0, 1], info.port));
    let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(1)).ok()?;
    let _ = stream.set_nodelay(true);
    stream.write_all(&frame(HELLO, info.token.as_bytes())).ok()?;
    Some(stream)
}

/// Starts `fleet --host <key>` as a process that outlives this app.
fn start_host(key: &str) -> io::Result<std::process::Child> {
    let mut cmd = Command::new(std::env::current_exe()?);
    cmd.arg("--host")
        .arg(key)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(DETACHED_PROCESS | CREATE_NO_WINDOW);
    }
    cmd.spawn()
}

/// A random token for the HELLO check. RandomState is seeded by the OS, so each hash differs.
fn new_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let pid = std::process::id();
    (0..2)
        .map(|_| {
            let mut hasher = RandomState::new().build_hasher();
            hasher.write_u128(nanos);
            hasher.write_u32(pid);
            format!("{:016x}", hasher.finish())
        })
        .collect()
}

/// Writes host.json through a temp file, so a client never reads half of it.
fn write_host_file(dir: &Path, info: &HostFile) -> Result<(), String> {
    let text = serde_json::to_string(info).map_err(|e| e.to_string())?;
    let tmp = dir.join("host.json.tmp");
    fs::write(&tmp, text).map_err(|e| e.to_string())?;
    fs::rename(&tmp, dir.join(HOST_FILE)).map_err(|e| e.to_string())
}

/// Host entry point, run as `fleet --host <key>`. Returns the process exit code.
pub fn run_host(key: &str) -> i32 {
    host_main(key).unwrap_or(1)
}

fn host_main(key: &str) -> Result<i32, String> {
    let dir = paths::run_dir(key);
    let text = fs::read_to_string(dir.join(LAUNCH_FILE)).map_err(|e| e.to_string())?;
    let launch: HostLaunch = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let pair = native_pty_system()
        .openpty(PtySize {
            rows: launch.rows,
            cols: launch.cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(&launch.program);
    cmd.args(&launch.args);
    cmd.cwd(&launch.cwd);
    for (name, value) in &launch.env {
        cmd.env(name, value);
    }
    if let Some(path) = path_env::agent_path() {
        cmd.env("PATH", path);
    }
    let mut child = pair
        .slave
        .spawn_command(cmd)
        .map_err(|e| format!("could not start {}: {e}", launch.program))?;
    // Dropping the slave end lets the reader see EOF once the agent exits.
    let PtyPair { master, slave } = pair;
    drop(slave);
    let reader = master.try_clone_reader().map_err(|e| e.to_string())?;
    let writer = master.take_writer().map_err(|e| e.to_string())?;
    let killer = child.clone_killer();

    let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let token = new_token();
    write_host_file(
        &dir,
        &HostFile {
            port,
            token: token.clone(),
            pid: std::process::id(),
        },
    )?;

    let shared = Arc::new(Shared {
        output: Mutex::new(Output {
            replay: VecDeque::new(),
            client: None,
        }),
        master: Mutex::new(master),
        writer: Mutex::new(writer),
        killer: Mutex::new(killer),
    });
    let (pty_closed, pty_is_closed) = mpsc::channel::<()>();
    let output_shared = Arc::clone(&shared);
    thread::spawn(move || {
        pump_output(reader, &output_shared);
        let _ = pty_closed.send(());
    });
    let accept_shared = Arc::clone(&shared);
    thread::spawn(move || accept_clients(listener, token, accept_shared));

    let code = child.wait().map(|status| status.exit_code() as i32).unwrap_or(1);
    // Let the agent's last output reach the client first. The wait is bounded in case the pty never reports EOF.
    let _ = pty_is_closed.recv_timeout(FINAL_OUTPUT_WAIT);
    if let Ok(mut out) = shared.output.lock() {
        if let Some(mut client) = out.client.take() {
            let _ = client.write_all(&frame(EXIT, &[]));
        }
    }
    let _ = fs::remove_file(dir.join(HOST_FILE));
    Ok(code)
}

/// Copies the agent's output into the replay buffer and to the connected client.
fn pump_output(mut reader: Box<dyn Read + Send>, shared: &Shared) {
    let mut buf = [0u8; 8192];
    while let Ok(n) = reader.read(&mut buf) {
        if n == 0 {
            break;
        }
        publish(shared, &buf[..n]);
    }
}

fn publish(shared: &Shared, chunk: &[u8]) {
    let Ok(mut out) = shared.output.lock() else {
        return;
    };
    out.replay.extend(chunk);
    let excess = out.replay.len().saturating_sub(REPLAY_BYTES);
    if excess > 0 {
        out.replay.drain(..excess);
    }
    let failed = match out.client.as_mut() {
        Some(client) => client.write_all(&frame(OUTPUT, chunk)).is_err(),
        None => false,
    };
    if failed {
        out.client = None;
    }
}

/// Accepts clients one at a time. A client must open with HELLO carrying the token.
/// A new client replaces the one before it.
fn accept_clients(listener: TcpListener, token: String, shared: Arc<Shared>) {
    for mut stream in listener.incoming().flatten() {
        let _ = stream.set_nodelay(true);
        let _ = stream.set_read_timeout(Some(HELLO_WAIT));
        let Ok((kind, payload)) = read_frame(&mut stream) else {
            continue;
        };
        if kind != HELLO || payload != token.as_bytes() {
            continue;
        }
        let _ = stream.set_read_timeout(None);
        let Ok(input) = stream.try_clone() else {
            continue;
        };
        if attach(&shared, stream).is_err() {
            continue;
        }
        let client_shared = Arc::clone(&shared);
        thread::spawn(move || serve_input(input, &client_shared));
    }
}

/// Makes `client` the connected client and sends it the replay buffer first.
/// Both steps happen under one lock, so no output is lost or sent twice.
fn attach(shared: &Shared, mut client: TcpStream) -> io::Result<()> {
    let mut out = shared
        .output
        .lock()
        .map_err(|_| io::Error::other("output lock poisoned"))?;
    let (older, newer) = out.replay.as_slices();
    for part in [older, newer] {
        if !part.is_empty() {
            client.write_all(&frame(OUTPUT, part))?;
        }
    }
    if let Some(old) = out.client.replace(client) {
        let _ = old.shutdown(Shutdown::Both);
    }
    Ok(())
}

/// Applies one client's INPUT, RESIZE and KILL frames until the client goes away.
fn serve_input(mut input: TcpStream, shared: &Shared) {
    while let Ok((kind, payload)) = read_frame(&mut input) {
        match kind {
            INPUT => {
                let Ok(mut writer) = shared.writer.lock() else {
                    break;
                };
                if writer.write_all(&payload).and_then(|_| writer.flush()).is_err() {
                    break;
                }
            }
            RESIZE if payload.len() == 4 => {
                let rows = u16::from_le_bytes([payload[0], payload[1]]);
                let cols = u16::from_le_bytes([payload[2], payload[3]]);
                if let Ok(master) = shared.master.lock() {
                    let _ = master.resize(PtySize {
                        rows,
                        cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    });
                }
            }
            KILL => {
                if let Ok(mut killer) = shared.killer.lock() {
                    let _ = killer.kill();
                }
            }
            _ => break,
        }
    }
}
