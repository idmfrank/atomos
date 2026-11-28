//! PAM lives in a short-lived, unprivileged child, with a hard parent deadline.
use pam_client::{conv_mock::Conversation, Context, Flag};
use serde::Deserialize;
use std::{io::Read, os::unix::fs::MetadataExt, process::Stdio};
use tokio::io::AsyncWriteExt;
use zeroize::{Zeroize, Zeroizing};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Login {
    pub username: String,
    pub password: String,
}
impl Drop for Login {
    fn drop(&mut self) {
        self.password.zeroize();
    }
}
pub fn valid(login: &Login, owner: &str) -> bool {
    login.username == owner
        && !login.password.is_empty()
        && login.password.len() <= 1024
        && !login.password.contains('\0')
}
pub fn pam_check() -> Result<(), ()> {
    if std::env::args().count() != 2 {
        return Err(());
    }
    let uid = std::fs::metadata("/proc/self").map_err(|_| ())?.uid();
    if uid == 0 {
        return Err(());
    }
    let mut bytes = Zeroizing::new(Vec::new());
    std::io::stdin()
        .take(8193)
        .read_to_end(&mut bytes)
        .map_err(|_| ())?;
    if bytes.len() > 8192 {
        return Err(());
    }
    let login: Login = serde_json::from_slice(&bytes).map_err(|_| ())?;
    let passwd = std::fs::read_to_string("/etc/passwd").map_err(|_| ())?;
    if !valid(&login, &login.username)
        || !passwd.lines().any(|l| {
            let p: Vec<_> = l.split(':').collect();
            p.len() == 7 && p[0] == login.username && p[2].parse::<u32>().ok() == Some(uid)
        })
    {
        return Err(());
    }
    let mut context = Context::new(
        "atomos-web",
        Some(&login.username),
        Conversation::with_credentials(&login.username, &login.password),
    )
    .map_err(|_| ())?;
    let flags = Flag::SILENT | Flag::DISALLOW_NULL_AUTHTOK;
    context.authenticate(flags).map_err(|_| ())?;
    context.acct_mgmt(flags).map_err(|_| ())?;
    // Reject unexpected username remapping; never open a shell/PAM session.
    if context.user().map_err(|_| ())? != login.username {
        return Err(());
    }
    Ok(())
}
pub async fn authenticate(login: &Login) -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let Ok(mut child) = tokio::process::Command::new(exe)
        .arg("--pam-check")
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
    else {
        return false;
    };
    let bytes = Zeroizing::new(
        serde_json::json!({"username":login.username,"password":login.password}).to_string(),
    );
    let result = tokio::time::timeout(std::time::Duration::from_secs(4), async {
        let mut input = child.stdin.take().ok_or(())?;
        input.write_all(bytes.as_bytes()).await.map_err(|_| ())?;
        drop(input);
        Ok::<_, ()>(child.wait().await.map_err(|_| ())?.success())
    })
    .await;
    if let Ok(Ok(success)) = result {
        return success;
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
    false
}
