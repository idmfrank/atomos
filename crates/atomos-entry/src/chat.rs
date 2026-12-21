//! One bounded child per authenticated request. No shell, credential input or
//! general CLI passthrough. Only use a trusted sibling build and disposable data.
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
        })
    }

    pub async fn request(&self, body: &[u8]) -> std::io::Result<Zeroizing<String>> {
        let mut child = Command::new(&self.bin)
            .env_clear()
            .current_dir(&self.catalog)
            .args(["--offline-chat", &self.id])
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
