//! Only project messages enter the bounded catalog child. Browser unlock uses
//! a separate private socket, with neither command line nor catalog storage.
use super::Error;
use std::{
    path::{Path, PathBuf},
    process::Stdio,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};
use zeroize::Zeroizing;

pub(super) struct Bridge {
    bin: PathBuf,
    catalog: PathBuf,
    id: String,
    pub workspace: bool,
}

impl Bridge {
    pub fn new(bin: PathBuf, catalog: &Path, id: &str) -> Result<Self, Error> {
        if !bin.is_absolute()
            || !bin.is_file()
            || !catalog.is_absolute()
            || catalog.canonicalize().as_deref().ok() != Some(catalog)
            || id.len() != 32
            || !id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(Error::Denied);
        }
        Ok(Self {
            bin,
            catalog: catalog.into(),
            id: id.into(),
            workspace: false,
        })
    }

    pub async fn request(&self, body: &[u8]) -> std::io::Result<Zeroizing<String>> {
        let mut child = Command::new(&self.bin)
            .env_clear()
            .current_dir(&self.catalog)
            .args([
                if self.workspace {
                    "--workspace"
                } else {
                    "--offline-chat"
                },
                &self.id,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()?;
        let mut input = child.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        input.write_all(body).await?;
        drop(input);
        let mut reply = Zeroizing::new(String::new());
        child
            .stdout
            .take()
            .ok_or(std::io::ErrorKind::BrokenPipe)?
            .take(65537)
            .read_to_string(&mut reply)
            .await?;
        if reply.is_empty() || reply.len() > 65536 || !child.wait().await?.success() {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        Ok(reply)
    }
}

// A supervisor can create the private listener for the web user. Once the
// account service calls listen again, Linux reports that service as the peer.
#[cfg(feature = "browser-session")]
fn trusted_peer(peer: u32, owner: u32, configured: Option<&std::ffi::OsStr>) -> bool {
    let Some(raw) = configured else {
        return peer == 0 || peer == owner;
    };
    let Some(uid) = raw.to_str().and_then(|s| s.parse::<u32>().ok()) else {
        return false;
    };
    uid != 0 && uid != u32::MAX && uid != owner && (peer == 0 || peer == uid)
}

// One short exchange per control action. Bind to a project and an independent
// login nonce. Never forward session cookies or CSRF tokens to the broker.
#[cfg(feature = "browser-session")]
impl Bridge {
    pub async fn control(&self, binding: &str, body: &[u8]) -> std::io::Result<Zeroizing<String>> {
        use std::{
            io::ErrorKind,
            os::unix::fs::{FileTypeExt, MetadataExt},
        };
        let (id, body) = if self.workspace {
            if body.len() < 32
                || !body[..32]
                    .iter()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b))
            {
                return Err(ErrorKind::InvalidInput.into());
            }
            body.split_at(32)
        } else {
            (self.id.as_bytes(), body)
        };
        let path = self.catalog.join(if self.workspace {
            "workspace.sock"
        } else {
            "session.sock"
        });
        let meta = std::fs::symlink_metadata(&path)?;
        if !meta.file_type().is_socket() || meta.mode() & 0o077 != 0 {
            return Err(ErrorKind::PermissionDenied.into());
        }
        let mut stream = tokio::net::UnixStream::connect(&path).await?;
        let broker = if self.workspace {
            std::env::var_os("ATOMOS_WORKSPACE_BROKER_UID")
        } else {
            None
        };
        if !trusted_peer(stream.peer_cred()?.uid(), meta.uid(), broker.as_deref()) {
            return Err(ErrorKind::PermissionDenied.into());
        }
        stream.write_all(id).await?;
        stream.write_all(binding.as_bytes()).await?;
        stream.write_all(body).await?;
        stream.shutdown().await?;
        let mut reply = Zeroizing::new(String::new());
        stream.take(257).read_to_string(&mut reply).await?;
        if reply.is_empty()
            || reply.len() > 256
            || !reply
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' ')
        {
            return Err(ErrorKind::InvalidData.into());
        }
        Ok(reply)
    }
}

#[cfg(all(test, feature = "browser-session"))]
#[test]
fn workspace_peer_after_socket_activation() {
    let broker = Some(std::ffi::OsStr::new("82"));
    assert!(trusted_peer(0, 81, broker));
    assert!(trusted_peer(82, 81, broker));
    assert!(!trusted_peer(81, 81, broker));
    assert!(!trusted_peer(83, 81, broker));
    for invalid in ["", "root", "0", "81", "4294967295", "4294967296"] {
        for peer in [0, 81, 82] {
            assert!(!trusted_peer(peer, 81, Some(invalid.as_ref())));
        }
    }
    assert!(trusted_peer(0, 81, None));
    assert!(trusted_peer(81, 81, None));
    assert!(!trusted_peer(82, 81, None));
}
