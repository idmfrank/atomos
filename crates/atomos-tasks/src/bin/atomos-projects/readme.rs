//! Generate documentation only from the files already selected for this result.
//! Never load the owner's working copy, chat, project label or review feedback.
use super::{check, repository, Result};
use std::{collections::BTreeMap, path::Path};

type Files = BTreeMap<String, String>;

// The privileged offline verifier supplies only a pinned PNG. Keep the wire
// representation textual and reject extra chunks (including text and EXIF).
pub(super) fn png(hex: &str) -> Result<Vec<u8>> {
    check(
        (114..=49152).contains(&hex.len())
            && hex.len() % 2 == 0
            && hex.bytes().all(|b| b.is_ascii_hexdigit()),
    )?;
    let bytes = (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    check(bytes.starts_with(b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR"))?;
    let number = |v: &[u8]| u32::from_be_bytes(v.try_into().unwrap()) as usize;
    check(
        (1..=2048).contains(&number(&bytes[16..20]))
            && (1..=2048).contains(&number(&bytes[20..24]))
            && bytes[24] == 8
            && matches!(bytes[25], 2 | 6)
            && bytes[26..29] == [0, 0, 0],
    )?;
    let mut rest = &bytes[33..];
    let mut data = 0;
    while rest.len() >= 12 && &rest[4..8] == b"IDAT" {
        let size = number(&rest[..4]);
        check(size <= rest.len() - 12)?;
        data += size;
        rest = &rest[12 + size..];
    }
    check(data > 0 && rest == b"\x00\x00\x00\x00IEND\xaeB`\x82")?;
    Ok(bytes)
}

fn literal(text: &str) -> String {
    let mut clean = String::new();
    for c in text.chars() {
        if c.is_ascii_punctuation() && !".,!?;:'-".contains(c) {
            clean.push('\\');
        }
        clean.push(if c.is_control() { ' ' } else { c });
    }
    clean
}

fn render(files: &Files) -> Result<String> {
    let mut doc = String::new();
    if files.contains_key("expense-tracker/index.html") {
        doc.push_str("# Expense tracker\n\nRecord expenses and compare spending by month and category in one browser profile.\n\n[Setup and use](expense-tracker/README.md) · [OpenSpec requirements and scenarios](expense-tracker/openspec/specs/ledger/spec.md)\n\nRun `node tests.js` inside `expense-tracker/`.\n");
    } else if files.contains_key("brief/task-1.md")
        || files.contains_key("app/index.html")
        || files.contains_key("program/main.py")
    {
        let app = files.contains_key("app/index.html");
        let preview = files.contains_key("index.html");
        let program = files.contains_key("program/main.py");
        let prefix = if program {
            "program"
        } else if app {
            "app"
        } else {
            "brief"
        };
        let (title, usage) = if files.contains_key("program/run.py") {
            ("Local command-line application","Use unprivileged Linux with Landlock ABI 6, Python and libseccomp. Run `python3 -I -S -B program/run.py --test` for the [examples](program/examples.json). Omit `--test` and pipe one JSON value to the command to get a JSON result. Review untrusted code before use.")
        } else if program {
            ("Local Python program", "The entry point is `solve(value)` in [main.py](program/main.py). [Examples](program/examples.json) list input and expected output for each task. Only run untrusted source in an isolated test environment.")
        } else if app {
            (
                "Local records application",
                "[Open the setup guide](app/README.md) and run `node tests.js` inside `app/`.",
            )
        } else if preview {
            ("Browser preview", "Open [the application](index.html) in an isolated browser with sample data. Review [the checks](tests.cjs) before running them in an isolated test environment.")
        } else {
            (
                "Project guide",
                "Read the numbered documents alongside their acceptance criteria.",
            )
        };
        doc.push_str(&format!("# {title}\n\n"));
        let mut details = String::new();
        for n in 1..=12 {
            let path = format!("{prefix}/openspec/specs/task-{n}/spec.md");
            let Some(spec) = files.get(&path) else { break };
            let action = spec
                .lines()
                .find_map(|s| s.strip_prefix("    "))
                .ok_or("task action")?;
            doc.push_str(&format!("- {}\n", literal(action)));
            details.push_str(&format!("- [Task {n} requirements and check]({path})"));
            if !app && !program {
                details.push_str(&format!(" · [Document {n}](brief/task-{n}.md)"));
            }
            details.push('\n');
        }
        check(!details.is_empty())?;
        doc.push_str(&format!("\n{usage}\n"));
        if files.contains_key("preview.png") {
            doc.push_str("\n![Application preview using sample data](preview.png)\n");
        }
        doc.push_str(&format!("\n## OpenSpec\n\nEach specification records the action, prerequisites and acceptance scenario.\n\n{details}"));
    } else {
        let (path, spec) = files
            .iter()
            .find(|(path, _)| path.ends_with("/spec.md"))
            .ok_or("rule spec")?;
        let (folder, tail) = path.split_once("/specs/").ok_or("capability")?;
        let key = tail.split('/').next().ok_or("rule")?;
        check(
            !key.is_empty()
                && key
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')),
        )?;
        let requirement = spec
            .lines()
            .find_map(|s| s.strip_prefix("The project SHALL "))
            .ok_or("requirement")?;
        let package = files
            .keys()
            .find_map(|p| p.strip_suffix("/tests.py"))
            .ok_or("tests")?;
        doc.push_str(&format!("# {}\n\nThis rule must {}\n\n[Implementation]({package}/__init__.py) · [Test cases]({package}/tests.py)\n\n## OpenSpec\n\n[Proposal]({folder}/proposal.md) · [Design]({folder}/design.md) · [Tasks]({folder}/tasks.md) · [Requirement and scenario]({path})\n", literal(&key.replace('-', " ")),literal(requirement)));
    }
    check(doc.len() <= 8192)?;
    Ok(doc)
}

pub(super) fn present(repo: &Path, tree: &str, name: &str) -> Result<bool> {
    Ok(tree != "unborn"
        && !repository::output(
            repo,
            &["--no-replace-objects", "ls-tree", "-z", tree, "--", name],
            Some(512),
        )?
        .is_empty())
}

// Reconstruct older deliveries without changing their approved file list.
// A README inherited from a tracked base is always the owner's document.
pub(super) fn add(repo: &Path, base: &str, saved: Option<&str>, files: &mut Files) -> Result<()> {
    const NAME: &str = "README.md";
    if present(repo, base, NAME)? {
        return Ok(());
    }
    if let Some(oid) = saved {
        if !present(repo, oid, NAME)? {
            return Ok(());
        }
    }
    let doc = render(files)?;
    if let Some(oid) = saved {
        check(
            repository::output(
                repo,
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{oid}:{NAME}"),
                ],
                Some(8192),
            )? == doc,
        )?;
    }
    check(files.insert(NAME.into(), doc).is_none())
}
