//! One request per verifier process. Only an authenticated channel may carry frames.
//! The server signs an index it reads itself. No generic signing or task endpoint.
use super::{check, directory, execute, input, name, records, Request, Result, LIMIT};
use atomos_spec::interaction::{classify, presentation, Binding, Label, Source, Tone};
use atomos_tools::digest;
use ring::{
    rand::{SecureRandom, SystemRandom},
    signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519},
};
use rustix::process::{geteuid, getuid};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Read as _, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
    time::{Duration, Instant},
};

const KEY: &str = "instance.pk8";
const DOMAIN: &[u8] = b"atomos/open-work/v1\0";
const TTL: Duration = Duration::from_secs(5);
type Id = [u8; 32];

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Pin {
    public: Id,
    instance: String,
    owner: u32,
    project: String,
    scope: String,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Challenge {
    pin: Pin,
    session: Id,
    request: Id,
    operation: Operation,
}

#[derive(Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
enum Operation {
    OpenWorkV1,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Read {
    challenge: Challenge,
    generation: i64,
    items: BTreeMap<String, i64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reply {
    read: Read,
    signature: Vec<u8>,
}

fn owner() -> Result<u32> {
    let uid = geteuid().as_raw();
    check(uid != 0 && uid == getuid().as_raw())?;
    Ok(uid)
}

fn private(path: &Path, limit: usize) -> Result<Vec<u8>> {
    let m = fs::symlink_metadata(path)?;
    check(m.is_file() && m.len() <= limit as u64)?;
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags((rustix::fs::OFlags::NOFOLLOW | rustix::fs::OFlags::NONBLOCK).bits() as i32)
        .open(path)?;
    let actual = file.metadata()?;
    check(
        actual.dev() == m.dev()
            && actual.ino() == m.ino()
            && actual.uid() == owner()?
            && actual.mode() & 0o7777 == 0o600
            && actual.nlink() == 1,
    )?;
    let mut data = Vec::new();
    file.take(limit as u64 + 1).read_to_end(&mut data)?;
    check(data.len() as u64 == m.len())?;
    Ok(data)
}

fn enroll() -> Result<()> {
    let root = env::current_dir()?;
    directory(&root, owner()?)?;
    let guard = fs::File::open(&root)?;
    rustix::fs::flock(&guard, rustix::fs::FlockOperation::NonBlockingLockExclusive)?;
    check(fs::read_dir(&root)?.next().is_none())?;
    let secret = Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).map_err(|_| "generate")?;
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(KEY)?;
    file.write_all(secret.as_ref())?;
    file.sync_all()?;
    guard.sync_all()?;
    emit(&json!({"enrolled":true}))
}

fn identity(root: &Path, project: String) -> Result<(Pin, Ed25519KeyPair)> {
    name(&project)?;
    check(root.is_absolute() && root.canonicalize()? == root)?;
    let uid = owner()?;
    let m = directory(root, uid)?;
    let key = Ed25519KeyPair::from_pkcs8(&private(&root.join(KEY), 128)?).map_err(|_| "key")?;
    let public = key.public_key().as_ref().try_into()?;
    let instance = digest(
        format!(
            "instance-v1:{uid}:{}:{}:{}",
            m.dev(),
            m.ino(),
            digest(key.public_key().as_ref())
        )
        .as_bytes(),
    );
    let selection = execute(Request::Open {
        project: project.clone(),
    })?;
    let scope = selection["scope"].as_str().ok_or("scope")?.to_owned();
    Ok((
        Pin {
            public,
            instance,
            owner: uid,
            project,
            scope,
        },
        key,
    ))
}

fn emit(value: &impl Serialize) -> Result<()> {
    let mut frame = serde_json::to_vec(value)?;
    frame.push(b'\n');
    check(frame.len() <= LIMIT)?;
    let mut out = io::stdout().lock();
    out.write_all(&frame)?;
    out.flush()?;
    Ok(())
}

fn message(read: &Read) -> Result<Vec<u8>> {
    let mut bytes = DOMAIN.to_vec();
    serde_json::to_writer(&mut bytes, read)?;
    Ok(bytes)
}

fn attest(root: &Path, project: &str) -> Result<()> {
    let challenge: Challenge = serde_json::from_slice(&input::read_frame(LIMIT)?)?;
    let (pin, key) = identity(root, project.to_owned())?;
    check(challenge.pin == pin && challenge.session != [0; 32] && challenge.request != [0; 32])?;
    let result = execute(Request::Records {
        project: pin.project,
        scope: pin.scope,
        action: records::Action::List {
            view: records::View::Open,
        },
    })?;
    let read = Read {
        challenge,
        generation: result["generation"].as_i64().ok_or("generation")?,
        items: serde_json::from_value(result["items"].clone())?,
    };
    let signature = key.sign(&message(&read)?).as_ref().to_vec();
    emit(&Reply { read, signature })
}

fn random() -> Result<Id> {
    let mut id = [0; 32];
    SystemRandom::new().fill(&mut id).map_err(|_| "random")?;
    check(id != [0; 32])?;
    Ok(id)
}

impl Challenge {
    fn binding(&self) -> Binding {
        let hash = |bytes: &[u8]| -> Id {
            ring::digest::digest(&ring::digest::SHA256, bytes)
                .as_ref()
                .try_into()
                .unwrap()
        };
        Binding {
            instance: hash(self.pin.instance.as_bytes()),
            owner: hash(&self.pin.owner.to_be_bytes()),
            project: hash(self.pin.scope.as_bytes()),
            session: self.session,
            request: self.request,
        }
    }
}

struct Pending {
    expected: Challenge,
    started: Instant,
}

impl Pending {
    fn new() -> Result<Self> {
        directory(&env::current_dir()?, owner()?)?;
        let pin: Pin = serde_json::from_slice(&private(Path::new("pin.json"), 1024)?)?;
        name(&pin.project)?;
        for value in [&pin.scope, &pin.instance] {
            check(value.len() == 64 && value.bytes().all(|c| c.is_ascii_hexdigit()))?;
        }
        check(pin.owner != 0 && pin.public != [0; 32])?;
        Ok(Self {
            expected: Challenge {
                pin,
                session: random()?,
                request: random()?,
                operation: Operation::OpenWorkV1,
            },
            started: Instant::now(),
        })
    }

    // Consuming self prevents a second attempt even after a malformed response.
    fn finish(self, frame: &[u8]) -> Result<Value> {
        let reply: Reply = serde_json::from_slice(frame)?;
        check(serde_json::to_vec(&reply)? == frame.strip_suffix(b"\n").ok_or("frame")?)?;
        let read = reply.read;
        check(read.challenge == self.expected)?;
        UnparsedPublicKey::new(&ED25519, self.expected.pin.public)
            .verify(&message(&read)?, &reply.signature)
            .map_err(|_| "signature")?;
        let expected = self.expected.binding();
        check(
            classify(Some(&expected), Source::Memory(&read.challenge.binding()))
                == Label::ProjectMemory,
        )?;
        let mut result = json!({"source":"project_memory","operation":"open_work_v1",
            "project":self.expected.pin.project,"generation":read.generation,"items":read.items});
        if let Some(hint) = hint(&self.expected.pin.instance) {
            result["presentation"] = hint;
        }
        Ok(result)
    }
}

fn hint(instance: &str) -> Option<Value> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Preference {
        instance: String,
        display: String,
        tone: String,
    }
    let pref: Preference =
        serde_json::from_slice(&private(Path::new("display.json"), 256).ok()?).ok()?;
    if pref.instance != instance {
        return None;
    }
    let tone = match pref.tone.as_str() {
        "direct" => Tone::Direct,
        "formal" => Tone::Formal,
        "friendly" => Tone::Friendly,
        _ => return None,
    };
    serde_json::from_str(&presentation(&pref.display, tone)?).ok()
}

fn verify() -> std::result::Result<Value, Label> {
    let pending = Pending::new().map_err(|_| Label::ReviewRequired)?;
    let started = pending.started;
    emit(&pending.expected).map_err(|_| Label::Unavailable)?;
    let frame = input::read_frame(LIMIT).map_err(|e| {
        if e.kind() == io::ErrorKind::InvalidData {
            Label::ReviewRequired
        } else {
            Label::Unavailable
        }
    })?;
    if frame.is_empty() || started.elapsed() >= TTL {
        return Err(Label::Unavailable);
    }
    let result = pending.finish(&frame).map_err(|_| Label::ReviewRequired)?;
    if started.elapsed() >= TTL {
        return Err(Label::Unavailable);
    }
    Ok(result)
}

pub(super) fn run() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    match args.as_slice() {
        [mode] if mode == "--enroll" => enroll(),
        [mode, root, project] if mode == "--pin" => emit(
            &identity(
                Path::new(root),
                project.to_str().ok_or("project")?.to_owned(),
            )?
            .0,
        ),
        [mode, root, project] if mode == "--attest-open" => {
            attest(Path::new(root), project.to_str().ok_or("project")?)
        }
        [mode] if mode == "--verify-open" => match verify() {
            Ok(value) => emit(&value),
            Err(reason) => {
                emit(
                    &json!({"source":if reason==Label::Unavailable {"unavailable"} else {"review_required"}}),
                )?;
                Err("refused".into())
            }
        },
        _ => Err("arguments".into()),
    }
}
