//! Read committed blobs only. Never dereference a working-tree path, run a
//! filter or allow a caller to choose an object that isn't in this snapshot.
use super::{check, json, repository, Path, Result, Value};

const PAGE: usize = 48;
const MAX_FILE: usize = 16 * 1024;

fn category(path: &str) -> Option<&'static str> {
    if path.len() > 240
        || path
            .split('/')
            .any(|part| part.is_empty() || part.starts_with('.'))
        || !path
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"_-./ ".contains(&c))
    {
        return None;
    }
    let lower = path.to_ascii_lowercase();
    if [
        "credential",
        "secret",
        "password",
        "private_key",
        "id_rsa",
        ".pem",
        ".env",
    ]
    .iter()
    .any(|v| lower.contains(v))
    {
        return None;
    }
    let ext = lower.rsplit('.').next()?;
    Some(match ext {
        "md" if lower.starts_with("openspec/") => "OpenSpec",
        "md" | "rst" | "txt" => "Documentation",
        "rs" | "py" | "go" | "js" | "ts" | "tsx" | "jsx" | "mjs" | "java" | "c" | "cpp" | "h"
        | "cs" | "rb" | "sh" => "Source",
        "html" | "css" | "vue" | "svelte" => "Interface",
        "toml" | "yaml" | "yml" | "json" => "Configuration",
        _ => return None,
    })
}

fn describe(content: &str) -> Value {
    let mut outline = Vec::new();
    let (mut requirements, mut scenarios, mut pending) = (0, 0, 0);
    for (i, line) in content.lines().enumerate() {
        let l = line.trim_start();
        requirements += usize::from(l.starts_with("### Requirement:"));
        scenarios += usize::from(l.starts_with("#### Scenario:"));
        pending += usize::from(l.starts_with("- [ ] "));
        if outline.len() < 20
            && [
                "# ",
                "## ",
                "### ",
                "#### ",
                "fn ",
                "pub fn ",
                "struct ",
                "pub struct ",
                "class ",
                "def ",
                "async def ",
                "function ",
                "export function ",
                "func ",
            ]
            .iter()
            .any(|v| l.starts_with(v))
        {
            outline.push(json!({"line":i+1,"title":l.chars().take(100).collect::<String>()}));
        }
    }
    json!({"lines":content.lines().count(),"outline":outline,"requirements":requirements,"scenarios":scenarios,"unchecked":pending})
}

// Compare names with the four-part change layout. Report structural gaps
// without loading a project's validator, configuration or scripts.
fn coverage(files: &[(&str, &str)]) -> Value {
    let mut changes = std::collections::BTreeMap::new();
    let required = ["proposal.md", "design.md", "tasks.md", "spec delta"];
    let mut baseline = 0;
    for (path, _) in files {
        let pieces = path.split('/').collect::<Vec<_>>();
        match pieces.as_slice() {
            ["openspec", "specs", _, "spec.md"] => baseline += 1,
            ["openspec", "changes", name, tail @ ..] if *name != "archive" && !tail.is_empty() => {
                let present = changes.entry(*name).or_insert([false; 4]);
                match tail {
                    ["proposal.md"] => present[0] = true,
                    ["design.md"] => present[1] = true,
                    ["tasks.md"] => present[2] = true,
                    ["specs", _, "spec.md"] => present[3] = true,
                    _ => {}
                }
            }
            _ => {}
        }
    }
    let mut examples = Vec::new();
    let mut incomplete = 0;
    for (name, present) in &changes {
        if present.contains(&false) {
            incomplete += 1;
            if examples.len() < 8 {
                let missing: Vec<_> = required
                    .iter()
                    .zip(present)
                    .filter_map(|(file, seen)| (!seen).then_some(file))
                    .collect();
                examples.push(json!({"change":name,"missing":missing}));
            }
        }
    }
    json!({"baseline":baseline,"changes":changes.len(),"incomplete":incomplete,"examples":examples})
}

pub(super) fn base(db: &rusqlite::Connection, id: &str, root: &Path) -> Result<(String, String)> {
    if let Some(base) = super::implementation::commit::github_sync::current(db, id, root)? {
        return Ok(base);
    }
    repository::base(root)
}

pub(super) fn read(
    db: &rusqlite::Connection,
    id: &str,
    root: &Path,
    offset: usize,
    selection: Option<(String, String)>,
) -> Result<Value> {
    let (reference, commit) = base(db, id, root)?;
    if let Some((wanted, _)) = &selection {
        check(wanted == &commit)?;
    }
    let tree = if commit == "unborn" {
        String::new()
    } else {
        repository::output(
            root,
            &["--no-replace-objects", "ls-tree", "-rz", &commit],
            Some(512 * 1024),
        )?
    };
    let mut files = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    let mut total = 0;
    for row in tree.split_terminator('\0') {
        total += 1;
        check(total <= 4096)?;
        let (meta, path) = row.split_once('\t').ok_or("entry")?;
        let mut parts = meta.split_whitespace();
        if !matches!(parts.next(), Some("100644" | "100755")) || parts.next() != Some("blob") {
            continue;
        }
        let blob = parts.next().ok_or("object")?;
        check(blob.len() == 40 && blob.bytes().all(|c| c.is_ascii_hexdigit()))?;
        let Some(kind) = category(path) else { continue };
        if selection.as_ref().is_some_and(|(_, name)| name == path) {
            let size = repository::output(
                root,
                &["--no-replace-objects", "cat-file", "-s", blob],
                Some(32),
            )?
            .trim()
            .parse::<usize>()?;
            check(size <= MAX_FILE)?;
            let content = repository::output(
                root,
                &["--no-replace-objects", "cat-file", "blob", blob],
                Some(MAX_FILE),
            )?;
            check(
                content.len() == size
                    && !content
                        .chars()
                        .any(|c| c.is_control() && !matches!(c, '\t' | '\n' | '\r')),
            )?;
            check(base(db, id, root)? == (reference, commit.clone()))?;
            return Ok(
                json!({"commit":commit,"path":path,"category":kind,"summary":describe(&content),"content":content}),
            );
        }
        *counts.entry(kind).or_insert(0usize) += 1;
        files.push((path, kind));
    }
    check(selection.is_none() && offset <= files.len() && offset % PAGE == 0)?;
    let page: Vec<_> = files
        .iter()
        .skip(offset)
        .take(PAGE)
        .map(|(path, kind)| json!({"path":path,"category":kind}))
        .collect();
    check(base(db, id, root)? == (reference.clone(), commit.clone()))?;
    Ok(
        json!({"commit":commit,"reference":reference,"total":total,"counts":counts,"eligible":files.len(),"coverage":coverage(&files),"files":page,"offset":offset,"more":offset+PAGE<files.len()}),
    )
}
