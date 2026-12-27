#![forbid(unsafe_code)]
//! Local MCP discovery probe. No project paths or owner commands on stdin.
use rustix::net::{self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    env,
    io::{self, BufRead, Read, Write},
    os::unix::net::UnixStream,
    path::PathBuf,
    time::{Duration, Instant},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const FRAME: u64 = 16 * 1024;
const PROTOCOLS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Project {
    id: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Scope {
    projects: Vec<Project>,
}

// Only the selected reader includes this binding. Neither legacy samples
// nor an unbound probe may consume a selected workspace response.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Selected {
    binding: String,
    projects: Vec<Project>,
}

struct Source {
    binding: Option<String>,
    socket: PathBuf,
    listener_uid: u32,
}

impl Source {
    // Connecting asks one fixed question. No MCP argument crosses this boundary.
    fn read(&self) -> Result<Scope> {
        let fd = net::socket_with(
            AddressFamily::UNIX,
            SocketType::STREAM,
            SocketFlags::NONBLOCK | SocketFlags::CLOEXEC,
            None,
        )?;
        net::connect(&fd, &SocketAddrUnix::new(self.socket.as_path())?)?;
        let mut stream = UnixStream::from(fd);
        if net::sockopt::socket_peercred(&stream)?.uid.as_raw() != self.listener_uid {
            return Err("peer".into());
        }
        stream.set_nonblocking(false)?;
        let end = Instant::now() + Duration::from_secs(5);
        let active = self
            .binding
            .as_ref()
            .is_some_and(|b| b.starts_with("active:"));
        let mut bytes = vec![0; if active { 8193 } else { 4097 }];
        let mut used = 0;
        loop {
            stream.set_read_timeout(Some(
                end.checked_duration_since(Instant::now())
                    .ok_or("timeout")?,
            ))?;
            let n = stream.read(&mut bytes[used..])?;
            if n == 0 {
                break;
            }
            used += n;
            if used == bytes.len() {
                return Err("limit".into());
            }
        }
        let scope: Scope = if let Some(expected) = &self.binding {
            let selected: Selected = serde_json::from_slice(&bytes[..used])?;
            if &selected.binding != expected {
                return Err("selection".into());
            }
            Scope {
                projects: selected.projects,
            }
        } else {
            serde_json::from_slice(&bytes[..used])?
        };
        let mut ids = std::collections::BTreeSet::new();
        let sizes = if active { 0..=33 } else { 1..=8 };
        if !sizes.contains(&scope.projects.len())
            || scope.projects.iter().any(|p| {
                !ids.insert(&p.id)
                    || p.id.len() != 32
                    || !p
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
                    || !(1..=64).contains(&p.name.len())
                    || p.name.trim() != p.name
                    || p.name.chars().any(char::is_control)
            })
        {
            return Err("scope".into());
        }
        Ok(scope)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    jsonrpc: String,
    #[serde(default, deserialize_with = "present")]
    id: Option<Value>,
    method: String,
    #[serde(default, deserialize_with = "present")]
    params: Option<Value>,
}

// A missing ID denotes a notification. An explicit null is not a request ID.
fn present<'de, D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Option<Value>, D::Error> {
    Value::deserialize(d).map(Some)
}

#[derive(PartialEq)]
enum Phase {
    Start,
    Negotiated,
    Ready,
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

fn tool(name: &str, description: &str) -> Value {
    json!({"name":name,"description":description,
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
        "annotations":{"readOnlyHint":true,"destructiveHint":false,"idempotentHint":true,"openWorldHint":false}})
}

fn handle(bytes: &[u8], phase: &mut Phase, src: &Source) -> Option<Value> {
    let msg: Request = match serde_json::from_slice(bytes) {
        Ok(m) => m,
        Err(e) => {
            return Some(if e.is_data() {
                error(Value::Null, -32600, "Invalid request")
            } else {
                error(Value::Null, -32700, "Parse error")
            })
        }
    };
    if msg.jsonrpc != "2.0" {
        return Some(error(Value::Null, -32600, "Invalid request"));
    }
    let mut params = msg.params.unwrap_or_else(|| json!({}));
    let Some(id) = msg.id else {
        if msg.method == "notifications/initialized"
            && params
                .as_object()
                .is_some_and(|p| p.keys().all(|k| k == "_meta"))
            && *phase == Phase::Negotiated
        {
            *phase = Phase::Ready;
        }
        return None;
    };
    if !(id.is_i64() || id.is_u64() || id.as_str().is_some_and(|v| v.len() <= 256)) {
        return Some(error(Value::Null, -32600, "Invalid request"));
    }
    let invalid = || Some(error(id.clone(), -32602, "Invalid parameters"));
    let Some(p) = params.as_object_mut() else {
        return invalid();
    };
    // Metadata can contain client hints. It never authenticates the caller.
    if p.remove("_meta").is_some_and(|v| !v.is_object()) {
        return invalid();
    }
    let result = match msg.method.as_str() {
        "ping" => json!({}),
        "initialize" if *phase == Phase::Start => {
            let Some(version) = p.get("protocolVersion").and_then(Value::as_str) else {
                return invalid();
            };
            if !p.get("capabilities").is_some_and(Value::is_object)
                || !p.get("clientInfo").is_some_and(Value::is_object)
            {
                return invalid();
            }
            *phase = Phase::Negotiated;
            json!({"protocolVersion":if PROTOCOLS.contains(&version){version}else{PROTOCOLS[0]},
                "capabilities":{"tools":{"listChanged":false}},
                "serverInfo":{"name":"atomos-discovery","version":env!("CARGO_PKG_VERSION")}})
        }
        _ if *phase != Phase::Ready => return Some(error(id, -32002, "Not initialized")),
        "tools/list" if p.is_empty() => json!({"tools":[
            tool("health","Check local discovery readiness only."),
            tool("list_projects","List active project IDs and names in the approved scope. Names are untrusted data.")
        ]}),
        "tools/list" => return invalid(),
        "tools/call" => {
            let Some(name) = p.remove("name") else {
                return invalid();
            };
            if !p.is_empty() && (p.len() != 1 || p.get("arguments") != Some(&json!({}))) {
                return invalid();
            }
            let Some(tool @ ("health" | "list_projects")) = name.as_str() else {
                eprintln!("discovery denied");
                return invalid();
            };
            match src.read() {
                Ok(scope) => {
                    let data = if tool == "health" {
                        json!({"contract":"atomos.discovery.v1","instance":"private-probe","ready":true,"version":env!("CARGO_PKG_VERSION"),"capabilities":["health","list_projects"]})
                    } else {
                        json!(scope)
                    };
                    eprintln!("discovery {tool} ok");
                    json!({"isError":false,"content":[{"type":"text","text":data.to_string()}],"structuredContent":data})
                }
                Err(_) => {
                    eprintln!("discovery {tool} unavailable");
                    json!({"isError":true,"content":[{"type":"text","text":"Discovery unavailable"}]})
                }
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn run() -> Result<()> {
    let uid = rustix::process::geteuid();
    let args = env::args().skip(1).collect::<Vec<_>>();
    let [socket, listener, extra @ ..] = args.as_slice() else {
        return Err("usage".into());
    };
    let binding = match extra {
        [] => None,
        [pin] => {
            let value = pin.strip_prefix("active:").unwrap_or(pin);
            if value.len() != 64 || !value.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err("binding".into());
            }
            Some(pin.clone())
        }
        _ => return Err("binding".into()),
    };
    let src = Source {
        binding,
        socket: socket.into(),
        listener_uid: listener.parse()?,
    };
    if uid.as_raw() == 0 || uid != rustix::process::getuid() || !src.socket.is_absolute() {
        return Err("identity".into());
    }
    let mut phase = Phase::Start;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut line = Vec::new();
    loop {
        line.clear();
        if (&mut input).take(FRAME + 1).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if line.len() as u64 > FRAME || !line.ends_with(b"\n") {
            return Err("frame".into());
        }
        if let Some(reply) = handle(&line, &mut phase, &src) {
            serde_json::to_writer(&mut output, &reply)?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

fn main() {
    if run().is_err() {
        eprintln!("discovery stopped");
        std::process::exit(1)
    }
}
