//! The server of the control socket: the Unix socket, the TCP port with
//! its TLS, and the tasks of each connection.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use paw_proto::dirs::Dirs;
pub use paw_proto::tls::known_file;
pub use paw_proto::{Connection, Wire};
use paw_proto::{proof, sha256};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream, UnixListener};
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

use super::{ClientId, VERSION};
use crate::kernel::{KernelMsg, KernelSender};

/// How much may wait to be written to one connection. One that does not
/// read what it asked for (a program that stopped, a network that went
/// away without saying) is closed when this much is waiting for it,
/// instead of being kept for in memory without end.
const MAX_WAITING: usize = 32 << 20;

/// The longest request listened to: from a connection that has shown the
/// token (or needs none), and from one that has not yet.
const MAX_REQUEST: u64 = 64 << 20;
const MAX_HELLO: u64 = 4096;

/// How long a network connection has for the TLS handshake, and for each
/// line it sends until it has shown the token.
const HELLO_TIME: std::time::Duration = std::time::Duration::from_secs(10);

/// How long a connection to a TLS port may stay quiet before it is taken
/// for a client that waits to be greeted in the clear, as those from before
/// TLS do. A TLS client speaks at once.
const PLAIN_WAIT: std::time::Duration = std::time::Duration::from_millis(1500);

/// What a client that does not speak TLS is told by a port that only does.
const TLS_ONLY: &str = "this instance takes network connections in TLS only (protocol 3): \
    connect with a paw as new as it, or start the instance with --no-tls";

/// One connection's way out.
struct Out {
    lines: mpsc::UnboundedSender<String>,
    /// The bytes queued and not yet written.
    waiting: Arc<AtomicUsize>,
    /// Ends the connection from this side.
    close: watch::Sender<bool>,
}

/// Every open connection's way out. Cheap to clone; the kernel keeps one to
/// push events with.
#[derive(Clone, Default)]
pub struct Clients {
    out: Arc<Mutex<HashMap<ClientId, Out>>>,
    next: Arc<AtomicU64>,
}

impl Clients {
    fn add(&self, out: Out) -> ClientId {
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        self.out.lock().expect("a thread panicked while it held the lock").insert(id, out);
        id
    }

    fn remove(&self, id: ClientId) {
        self.out.lock().expect("a thread panicked while it held the lock").remove(&id);
    }

    /// Queue a line for a connection. False when it is gone, or when it has
    /// let too much wait and is closed for it.
    pub fn send(&self, id: ClientId, line: String) -> bool {
        let mut all = self.out.lock().expect("a thread panicked while it held the lock");
        let Some(out) = all.get(&id) else {
            return false;
        };
        let length = line.len();
        let waiting = out.waiting.fetch_add(length, Ordering::Relaxed) + length;
        if waiting > MAX_WAITING || out.lines.send(line).is_err() {
            out.close.send_replace(true);
            all.remove(&id);
            return false;
        }
        true
    }

    /// Push an event to a connection. False when it is gone.
    pub fn push(&self, id: ClientId, event: &str, payload: &Value) -> bool {
        self.send(id, json!({ "event": event, "payload": payload }).to_string())
    }

    /// The connections that are open.
    pub fn ids(&self) -> Vec<ClientId> {
        let mut ids: Vec<ClientId> = self.out.lock().expect("a thread panicked while it held the lock").keys().copied().collect();
        ids.sort_unstable();
        ids
    }
}

/// Removes the socket file when the server goes away.
pub struct Server {
    path: PathBuf,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Where the control socket of this process lives unless told otherwise:
/// its own file in the folder of the sockets, which only the user may
/// open.
pub fn default_path(dirs: &Dirs) -> PathBuf {
    dirs.listen_socket(std::process::id())
}

/// Listen on `path` and forward calls to the kernel. A path where another
/// instance listens stops the start.
pub fn serve(path: &Path, kernel: KernelSender, clients: Clients) -> Result<Server> {
    if path.exists() {
        if UnixStream::connect(path).is_ok() {
            bail!(
                "another instance listens on {}: give another --listen path",
                path.display()
            );
        }
        // Left behind by an instance that did not shut down cleanly.
        std::fs::remove_file(path)?;
    }
    if let Some(folder) = path.parent() {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(folder).with_context(|| format!("making {}", folder.display()))?;
    }
    let listener = std::os::unix::net::UnixListener::bind(path)
        .with_context(|| format!("listening on {}", path.display()))?;
    listener.set_nonblocking(true)?;
    let runtime = crate::io_runtime::handle()?;
    let listener = {
        let _inside = runtime.enter();
        UnixListener::from_std(listener)?
    };
    runtime.spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let (reader, writer) = stream.into_split();
            tokio::spawn(connection(reader, writer, kernel.clone(), clients.clone(), None));
        }
    });
    Ok(Server {
        path: path.to_path_buf(),
    })
}

/// Listen on a TCP address (`127.0.0.1:7700`, `0.0.0.0:7700`) for
/// connections that know `token`: in TLS with `tls`, else in the clear.
/// Returns the address bound, which says which port was given when the
/// address asked for port 0.
pub fn serve_tcp(
    address: &str,
    token: String,
    tls: Option<Arc<rustls::ServerConfig>>,
    kernel: KernelSender,
    clients: Clients,
) -> Result<std::net::SocketAddr> {
    if token.len() < 16 {
        bail!("the token for network connections is too short to be one: 16 characters at least");
    }
    let listener =
        std::net::TcpListener::bind(address).with_context(|| format!("listening on {address}"))?;
    let bound = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    let runtime = crate::io_runtime::handle()?;
    let listener = {
        let _inside = runtime.enter();
        TcpListener::from_std(listener)?
    };
    let tls = tls.map(tokio_rustls::TlsAcceptor::from);
    runtime.spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                continue;
            };
            let (kernel, clients, token) = (kernel.clone(), clients.clone(), token.clone());
            tokio::spawn(network(stream, tls.clone(), kernel, clients, token));
        }
    });
    Ok(bound)
}

/// Serve one network connection: in TLS when the port takes TLS, else in
/// the clear.
async fn network(
    stream: TcpStream,
    tls: Option<tokio_rustls::TlsAcceptor>,
    kernel: KernelSender,
    clients: Clients,
    token: String,
) {
    // Small messages both ways: do not wait to fill a packet.
    let _ = stream.set_nodelay(true);
    let Some(acceptor) = tls else {
        let (reader, writer) = stream.into_split();
        return connection(reader, writer, kernel, clients, Some(token)).await;
    };
    // A TLS client opens with a handshake record; anything else is told
    // what this port wants.
    if first_byte(&stream).await != Some(0x16) {
        return refuse_plain(stream).await;
    }
    // Whoever connects and says nothing does not keep a task.
    if let Ok(Ok(stream)) = timeout(HELLO_TIME, acceptor.accept(stream)).await {
        let (reader, writer) = tokio::io::split(stream);
        connection(reader, writer, kernel, clients, Some(token)).await;
    }
}

/// The first byte a new connection sends, or nothing when it waits to be
/// spoken to first (or goes away).
async fn first_byte(stream: &TcpStream) -> Option<u8> {
    let mut byte = [0u8; 1];
    let seen = matches!(timeout(PLAIN_WAIT, stream.peek(&mut byte)).await, Ok(Ok(1)));
    seen.then_some(byte[0])
}

/// Tell a client that speaks in the clear, on a port that only takes TLS,
/// why it will not be listened to: in the greeting it waits for, and in
/// the answer to its first request.
async fn refuse_plain(mut stream: TcpStream) {
    let hello = json!({ "event": "hello", "payload": { "version": VERSION, "error": TLS_ONLY } });
    if stream.write_all(format!("{hello}\n").as_bytes()).await.is_err() {
        return;
    }
    let mut line = Vec::new();
    let mut reader = BufReader::new((&mut stream).take(MAX_HELLO));
    if let Ok(Ok(_)) = timeout(HELLO_TIME, reader.read_until(b'\n', &mut line)).await
        && let Ok(request) = serde_json::from_slice::<Value>(&line)
    {
        let error = json!({ "id": request["id"], "error": TLS_ONLY });
        let _ = stream.write_all(format!("{error}\n").as_bytes()).await;
    }
    let _ = stream.shutdown().await;
}

/// Where the token for network connections is kept on this machine:
/// `$XDG_STATE_HOME/paw/token`.
pub fn token_path(dirs: &Dirs) -> PathBuf {
    dirs.paw_state().join("token")
}

/// The token in `path`, made and written there (readable by its owner
/// alone) if there is none yet.
pub fn token_at(path: &Path) -> Result<String> {
    if let Ok(text) = std::fs::read_to_string(path) {
        let token = text.trim().to_string();
        if token.len() >= 16 {
            return Ok(token);
        }
    }
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    }
    let token = new_token();
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)
        .with_context(|| format!("writing {}", path.display()))?;
    writeln!(file, "{token}")?;
    Ok(token)
}

/// What a connection that has to show it knows the token is sent first,
/// and what it must answer with: see [`proof`].
fn nonce() -> String {
    let mut bytes = [0u8; 16];
    let read = std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut bytes));
    if read.is_err() {
        // No random device: the time and a counter still differ every time.
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = format!("{now}:{}", COUNT.fetch_add(1, Ordering::Relaxed));
        bytes.copy_from_slice(&sha256(seed.as_bytes())[..16]);
    }
    hex::encode(bytes)
}

/// A new token for network connections: 32 random hexadecimal digits.
pub(crate) fn new_token() -> String {
    nonce()
}

/// Compare without stopping at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

/// Waits until the kernel's side closes the connection (see
/// [`Clients::send`]). Never ends when the connection ends by itself.
async fn closed(mut close: watch::Receiver<bool>) {
    if close.wait_for(|&closed| closed).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// Write what the kernel queued for a connection, in order, until the
/// queue ends (after the lines already in it) or a write fails.
async fn write_out(
    mut writer: impl AsyncWrite + Unpin,
    mut queue: mpsc::UnboundedReceiver<String>,
    written: Arc<AtomicUsize>,
) {
    while let Some(line) = queue.recv().await {
        let sent = writer.write_all(line.as_bytes()).await.is_ok()
            && writer.write_all(b"\n").await.is_ok()
            && writer.flush().await.is_ok();
        written.fetch_sub(line.len(), Ordering::Relaxed);
        if !sent {
            break;
        }
    }
}

/// Serve one connection until it closes, from either side: its requests
/// go to the kernel in order, and whatever the kernel has for it goes out
/// through `writer`.
async fn connection(
    reader: impl AsyncRead + Unpin,
    writer: impl AsyncWrite + Unpin + Send + 'static,
    kernel: KernelSender,
    clients: Clients,
    token: Option<String>,
) {
    let (lines, queue) = mpsc::unbounded_channel();
    let (close, close_seen) = watch::channel(false);
    let waiting = Arc::new(AtomicUsize::new(0));
    let writing = write_out(writer, queue, waiting.clone());
    let stop_writing = closed(close_seen.clone());
    tokio::spawn(async move {
        tokio::select! {
            () = writing => {}
            () = stop_writing => {}
        }
    });
    let id = clients.add(Out {
        lines,
        waiting,
        close,
    });
    tokio::select! {
        () = requests(id, reader, &kernel, &clients, token) => {}
        () = closed(close_seen) => {}
    }
    clients.remove(id);
    let _ = kernel.send(KernelMsg::Gone(id));
}

/// Read a connection's requests and answer each in turn, until it closes,
/// says what cannot be listened to, or fails to show the token.
async fn requests(
    id: ClientId,
    reader: impl AsyncRead + Unpin,
    kernel: &KernelSender,
    clients: &Clients,
    token: Option<String>,
) {
    // Everything for this connection goes through its queue, counted.
    let out = |line: String| clients.send(id, line);
    // Over the network, nothing is listened to before the token is shown.
    let challenge = token.as_ref().map(|_| nonce());
    let mut trusted = token.is_none();
    if let Some(nonce) = &challenge {
        out(json!({ "event": "hello", "payload": { "version": VERSION, "nonce": nonce } })
            .to_string());
    }
    let mut reader = BufReader::new(reader);
    loop {
        // One line, and no more of it than a request may be long: what
        // has not shown the token gets to say very little, in HELLO_TIME.
        let limit = if trusted { MAX_REQUEST } else { MAX_HELLO };
        let mut bytes = Vec::new();
        let mut limited = (&mut reader).take(limit + 1);
        let read = limited.read_until(b'\n', &mut bytes);
        let read = if trusted {
            read.await
        } else {
            timeout(HELLO_TIME, read).await.unwrap_or(Ok(0))
        };
        if matches!(read, Ok(0) | Err(_)) {
            break;
        }
        if bytes.last() != Some(&b'\n') && bytes.len() as u64 > limit {
            out(json!({ "id": null, "error": "the request is too long" }).to_string());
            break;
        }
        let line = String::from_utf8_lossy(&bytes);
        if line.trim().is_empty() {
            continue;
        }
        let request = match serde_json::from_str::<Value>(&line) {
            Ok(request) => request,
            Err(err) => {
                out(json!({ "id": null, "error": format!("bad request: {err}") }).to_string());
                if !trusted {
                    break;
                }
                continue;
            }
        };
        let request_id = request["id"].clone();
        let method = request["method"].as_str().unwrap_or_default().to_string();
        let params = request.get("params").cloned().unwrap_or(json!([]));
        let outcome = if method == "hello" {
            // Who is there, and (over the network) the proof.
            let shown = params[0]["proof"].as_str().or(params["proof"].as_str());
            if let (Some(token), Some(nonce)) = (&token, &challenge) {
                trusted = shown.is_some_and(|shown| same(shown, &proof(token, nonce)));
            }
            if trusted {
                Ok(json!({ "version": VERSION, "client": id }))
            } else {
                Err("the token is not the right one".to_string())
            }
        } else if !trusted {
            Err("say `hello` with the proof of the token first".to_string())
        } else {
            let (reply, result) = tokio::sync::oneshot::channel();
            let sent = kernel.send(KernelMsg::Rpc {
                client: id,
                method,
                params,
                reply,
            });
            if sent.is_err() {
                break;
            }
            result
                .await
                .unwrap_or_else(|_| Err(paw_proto::KERNEL_GONE.to_string()))
        };
        let response = match outcome {
            Ok(result) => json!({ "id": request_id, "result": result }),
            Err(error) => json!({ "id": request_id, "error": error }),
        };
        if !out(response.to_string()) {
            break;
        }
        if !trusted {
            // One try: a wrong token ends the connection.
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_long_differ_and_compare_whole() {
        assert_ne!(new_token(), new_token());
        assert_eq!(new_token().len(), 32);
        let a = proof("0123456789abcdef", "n1");
        assert!(same(&a, &proof("0123456789abcdef", "n1")));
        assert!(!same(&a, &a[..63]));
        assert!(!same(&a, &proof("0123456789abcdef", "n2")));
    }

    #[test]
    fn two_instances_listen_on_two_sockets_and_a_client_must_name_one() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let dirs = Dirs { runtime: Some(dir.path().to_path_buf()), ..Dirs::default() };
        let _servers = [41, 42].map(|pid| serve(&dirs.listen_socket(pid), KernelSender::to_nowhere(), Clients::default()).expect("each instance listens"));
        std::fs::write(dirs.listen_socket(43), "").expect("a socket left over");
        std::fs::write(dirs.listen_socket(44), "").expect("a socket that does not listen yet");

        let live = dirs.live_sockets_by(|pid| pid != 43);

        assert_eq!(live.iter().map(|socket| socket.pid).collect::<Vec<_>>(), [41, 42], "the live sockets");
        assert!(!dirs.listen_socket(43).exists(), "the socket of a process that stopped goes");
        assert!(dirs.listen_socket(44).exists(), "the socket of a process that runs stays");
        let chosen = paw_proto::dirs::choose_socket(None, None, live.clone());
        assert_eq!(chosen, Err(paw_proto::dirs::NoSocket::Many(live)), "a client with no --socket stops");
    }

    /// A network connection that says nothing gets the greeting, and is let
    /// go when the time for its hello is over. The clock of the test moves
    /// by itself when every task waits.
    #[tokio::test(start_paused = true)]
    async fn a_network_connection_that_says_nothing_is_greeted_and_let_go() {
        use tokio::io::AsyncReadExt as _;
        let (mut client, server) = tokio::io::duplex(4096);
        let (reader, writer) = tokio::io::split(server);

        connection(reader, writer, KernelSender::to_nowhere(), Clients::default(), Some(new_token())).await;

        let mut said = String::new();
        client.read_to_string(&mut said).await.expect("the connection ends");
        assert!(said.starts_with(r#"{"event":"hello""#) && said.contains("nonce"), "it was greeted: {said}");
    }

}
