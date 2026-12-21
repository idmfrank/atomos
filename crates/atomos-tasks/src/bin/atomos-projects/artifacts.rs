//! Fixed OpenSpec 2.4.1 add-only projection. Never run a checkout tool.
use super::{
    check, mkdir,
    repository::{self, directory},
    space, Result,
};
use atomos_spec::Draft;
use rustix::fs::{renameat_with, RenameFlags, CWD};
use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::{Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::Path,
};

pub(super) struct Bundle {
    pub path: String,
    pub files: BTreeMap<String, String>,
    key: String,
}

pub(super) fn missing(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(_) => Ok(false),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(true),
        Err(e) => Err(e.into()),
    }
}

fn parents(root: &Path, parts: &[&str], create: bool) -> Result<()> {
    for part in parts {
        let path = root.join(part);
        if missing(&path)? {
            if !create {
                return Ok(());
            }
            mkdir(&path)?;
        }
        directory(&path)?;
        check(missing(&path.join(".git"))?)?;
    }
    Ok(())
}

impl Bundle {
    pub fn new(d: &Draft) -> Self {
        // Do not interpolate the conversation, objective, constraint or decision.
        let key = d.key();
        let req = d.requirement();
        let (when, then) = d.criterion();
        let proposal=format!("# Add {key}\n\n## Why\n\nThe proposed behavior needs a testable contract.\n\n## What Changes\n\n- Require the project to {req}\n\n## Capabilities\n\n### New Capabilities\n\n- `{key}` captures the new behavior.\n\n### Modified Capabilities\n\nNone.\n\n## Impact\n\nAdds a proposed specification. Runtime changes require separate work.\n");
        let design=format!("## Context\n\nFor {key}, the triggering condition is that {when}.\n\n## Goals / Non-Goals\n\nEnsure that {then}\n\n## Decisions\n\nUse the observable outcome as the acceptance check. Keep implementation and deployment separate.\n\n## Risks / Trade-offs\n\nA single scenario may omit edge cases. Review them before implementation.\n");
        let tasks=format!("## 1. Implement {key}\n\n- [ ] 1.1 Update the project to {req}\n- [ ] 1.2 Test that when {when}, {then}\n");
        let spec=format!("## ADDED Requirements\n\n### Requirement: {key}\n\nThe project SHALL {req}\n\n#### Scenario: Check {key}\n\n- **WHEN** {when}\n- **THEN** {then}\n");
        Self {
            key: key.into(),
            path: format!("openspec/changes/add-{key}"),
            files: BTreeMap::from([
                ("proposal.md".into(), proposal),
                ("design.md".into(), design),
                ("tasks.md".into(), tasks),
                (format!("specs/{key}/spec.md"), spec),
            ]),
        }
    }

    pub fn available(&self, checkout: &Path) -> Result<()> {
        parents(checkout, &["openspec", "openspec/changes"], false)?;
        parents(checkout, &["openspec", "openspec/specs"], false)?;
        let capability = format!("openspec/specs/{}", self.key);
        check(missing(&checkout.join(&capability))? && missing(&checkout.join(&self.path))?)?;
        repository::untracked(checkout, &self.path, &capability)
    }

    pub fn prepare(&self, stage: &Path) -> Result<String> {
        mkdir(stage)?;
        let pin = directory(stage)?;
        parents(stage, &["specs", &format!("specs/{}", self.key)], true)?;
        write_files(stage, &self.files)?;
        for part in [format!("specs/{}", self.key), "specs".into(), "".into()] {
            File::open(stage.join(part))?.sync_all()?;
        }
        self.matches(stage, &pin)?;
        Ok(pin)
    }

    fn matches(&self, path: &Path, pin: &str) -> Result<()> {
        check(directory(path)? == pin)?;
        for (dir, count) in [
            (path.to_owned(), 4),
            (path.join("specs"), 1),
            (path.join("specs").join(&self.key), 1),
        ] {
            directory(&dir)?;
            let entries = fs::read_dir(dir)?
                .take(count + 1)
                .collect::<std::io::Result<Vec<_>>>()?;
            check(entries.len() == count)?;
        }
        check_files(path, &self.files)
    }

    pub fn verify(&self, checkout: &Path, pin: &str) -> Result<()> {
        parents(checkout, &["openspec", "openspec/changes"], false)?;
        self.matches(&checkout.join(&self.path), pin)
    }

    pub fn install(
        &self,
        checkout: &Path,
        stage: &Path,
        pin: &str,
        base: &(String, String),
    ) -> Result<()> {
        let destination = checkout.join(&self.path);
        if !missing(stage)? {
            self.matches(stage, pin)?;
            space(checkout)?;
            check(checkout.metadata()?.dev() == stage.metadata()?.dev())?;
            self.available(checkout)?;
            parents(checkout, &["openspec", "openspec/changes"], true)?;
            check(&repository::base(checkout)? == base)?;
            renameat_with(CWD, stage, CWD, &destination, RenameFlags::NOREPLACE)?;
        }
        // Recovery after a lost reply accepts only the original staged directory.
        self.verify(checkout, pin)?;
        File::open(destination.parent().ok_or("destination")?)?.sync_all()?;
        File::open(stage.parent().ok_or("stage")?)?.sync_all()?;
        Ok(())
    }
}

pub(super) fn write_files(stage: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    for (path, content) in files {
        let mut f = File::options()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(stage.join(path))?;
        f.write_all(content.as_bytes())?;
        f.sync_all()?;
    }
    Ok(())
}
pub(super) fn check_files(path: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    for (name, expected) in files {
        let file = path.join(name);
        let m = file.symlink_metadata()?;
        check(
            m.is_file()
                && m.nlink() == 1
                && m.uid() == rustix::process::geteuid().as_raw()
                && m.mode() & 0o022 == 0
                && m.len() == expected.len() as u64,
        )?;
        let mut data = Vec::new();
        File::open(file)?.take(m.len() + 1).read_to_end(&mut data)?;
        check(data == expected.as_bytes())?;
    }
    Ok(())
}
