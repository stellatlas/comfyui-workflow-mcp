use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use comfyui_workflow_config::STELLATLAS_ENV_VARS;
use serde_json::Value as Json;
use tempfile::TempDir;

use super::fixtures::{write_config, xdg_config_home};

pub(crate) struct Session {
    pub(crate) responses: Vec<Json>,
    pub(crate) stderr: String,
}

// Tests set their own isolated paths; dev-shell isolation variables must not leak into the child.
pub(crate) fn binary() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_comfyui-workflow-mcp"));
    for name in STELLATLAS_ENV_VARS {
        command.env_remove(name);
    }
    command
}

pub(crate) fn session(requests: &[&str]) -> Session {
    let dir = TempDir::new().unwrap();
    write_config(dir.path());
    session_in(dir.path(), requests)
}

pub(crate) fn session_in(dir: &Path, requests: &[&str]) -> Session {
    let mut child = binary()
        .env("HOME", dir)
        .env("XDG_CONFIG_HOME", xdg_config_home(dir))
        .env("XDG_STATE_HOME", dir.join("state"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary should start");

    let mut stdin = child.stdin.take().unwrap();
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    let lines: Vec<String> = requests.iter().map(|r| (*r).to_string()).collect();
    std::thread::spawn(move || {
        for line in lines {
            writeln!(stdin, "{line}").unwrap();
        }
    });

    // stderr is read on its own thread: a full pipe would block the child.
    let stderr_reader = std::thread::spawn(move || {
        let mut buf = String::new();
        BufReader::new(stderr).read_to_string(&mut buf).unwrap();
        buf
    });

    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut buf = String::new();
        BufReader::new(stdout).read_to_string(&mut buf).unwrap();
        let _ = tx.send(buf);
    });

    let stdout_text = match rx.recv_timeout(Duration::from_secs(30)) {
        Ok(text) => text,
        Err(_) => {
            let _ = child.kill();
            panic!("stdout was not closed within 30s, the server may be stuck");
        }
    };

    let status = child.wait().unwrap();
    let stderr = stderr_reader.join().unwrap();
    assert!(status.success(), "exit code {status}; stderr:\n{stderr}");

    let responses = stdout_text
        .lines()
        .map(|line| {
            serde_json::from_str(line)
                .unwrap_or_else(|err| panic!("stdout contained a non-JSON line: {line:?} ({err})"))
        })
        .collect();

    Session { responses, stderr }
}

pub(crate) struct HttpRequest {
    pub(crate) method: String,
    pub(crate) path: String,
    pub(crate) body: Vec<u8>,
}

pub(crate) fn spawn_http_server(
    max_requests: usize,
    mut handler: impl FnMut(&HttpRequest) -> (u16, Vec<u8>) + Send + 'static,
) -> (SocketAddr, JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    listener.set_nonblocking(true).unwrap();

    let handle = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut handled = 0usize;
        while handled < max_requests && Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    handled += 1;
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    let Some(request) = read_request(&mut stream) else {
                        continue;
                    };
                    let (status, body) = handler(&request);
                    let reason = match status {
                        200 => "OK",
                        404 => "Not Found",
                        _ => "Internal Server Error",
                    };
                    let head = format!(
                        "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    let _ = stream.write_all(head.as_bytes());
                    let _ = stream.write_all(&body);
                    let _ = stream.flush();
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(_) => break,
            }
        }
    });

    (addr, handle)
}

fn read_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut reader = BufReader::new(stream.try_clone().ok()?);
    let mut request_line = String::new();
    if reader.read_line(&mut request_line).ok()? == 0 {
        return None;
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();

    let mut content_length = 0usize;
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).ok()? == 0 {
            break;
        }
        if line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((name, value)) = line.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().ok()?;
        }
    }

    let mut body = vec![0u8; content_length];
    if content_length > 0 {
        reader.read_exact(&mut body).ok()?;
    }
    Some(HttpRequest { method, path, body })
}

pub(crate) const INIT: &str = r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2026-07-28","capabilities":{},"clientInfo":{"name":"stdio-test","version":"0"}}}"#;
pub(crate) const LIST: &str = r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#;

pub(crate) fn call(id: u32, name: &str, arguments: Json) -> String {
    serde_json::json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    })
    .to_string()
}

pub(crate) fn ids(session: &Session) -> Vec<u64> {
    let mut ids: Vec<u64> = session
        .responses
        .iter()
        .map(|response| {
            response["id"]
                .as_u64()
                .expect("every response must carry an id")
        })
        .collect();
    ids.sort_unstable();
    ids
}

pub(crate) fn text_of(response: &Json) -> &str {
    response["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_else(|| panic!("no text content: {response}"))
}

// A schema with no required field omits the key entirely.
pub(crate) fn required_fields(tool: &Json) -> Vec<String> {
    tool["inputSchema"]["required"]
        .as_array()
        .map(|names| {
            names
                .iter()
                .map(|name| name.as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn body_of_response(response: &Json) -> Json {
    let body: Json = serde_json::from_str(text_of(response)).unwrap();
    assert_eq!(
        body, response["result"]["structuredContent"],
        "content text must mirror structuredContent"
    );
    body
}

pub(crate) fn errors_of(response: &Json) -> Vec<String> {
    body_of_response(response)["errors"]
        .as_array()
        .unwrap_or_else(|| panic!("no errors array: {response}"))
        .iter()
        .map(|error| error.as_str().unwrap().to_string())
        .collect()
}

pub(crate) fn body_of(session: &Session, id: u64) -> Json {
    let response = session
        .responses
        .iter()
        .find(|response| response["id"] == id)
        .expect("response for the requested id");
    body_of_response(response)
}

pub(crate) fn tool<'a>(session: &'a Session, name: &str) -> &'a Json {
    session
        .responses
        .iter()
        .find(|response| response["id"] == 2)
        .expect("tools/list response")["result"]["tools"]
        .as_array()
        .expect("tools is an array")
        .iter()
        .find(|tool| tool["name"] == name)
        .unwrap_or_else(|| panic!("no tool named {name}"))
}
