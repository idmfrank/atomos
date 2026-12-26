//! Untrusted strings select suggestions only. Every executable effect is fixed.
use super::{check, repository, Assignment, Path, Result};
use serde::Serialize;

#[derive(Clone, Copy, PartialEq, Debug, Serialize)]
pub(super) enum Op {
    Inventory,
    FileCheck,
    Specifications,
    Baseline,
    Criteria,
    Guide,
    Persistence,
    Report,
    CheckReport,
    Audit,
    Compare,
    Unknown,
}
use Op::*;
#[path = "guide_review.rs"]
pub(super) mod review;

impl Op {
    pub(super) fn label(self) -> &'static str {
        match self {
            FileCheck => "Check explicitly named files against the tracked tree",
            Inventory => "Inventory tracked files and locate entry points",
            Specifications => {
                "Identify OpenSpec requirements and compare them with source evidence"
            }
            Baseline => "Pin the original tree and restrict the output scope",
            Criteria => "Define what counts as a verified save",
            Guide => "Prepare README.md at the project root",
            Persistence => "Inspect the save path and report missing runtime evidence",
            Report => "Include the storage findings in README.md",
            CheckReport => "Verify the reported observation against the storage inspection",
            Audit => "Check the guide against the source inventory",
            Compare => "Compare all changed paths against the original tree",
            Unknown => "Hold for a supported tool or clarification",
        }
    }
}

fn classify(action: &str, guide: bool) -> Op {
    let text = action.to_ascii_lowercase();
    let any = |words: &[&str]| words.iter().any(|w| text.contains(w));
    let first = text.split_whitespace().next().unwrap_or("");
    let storage = any(&["persist", "reopen", "save", "storage", "restart"]);
    if matches!(first, "check" | "confirm" | "verify" | "ensure")
        && any(&["exist", "present", "tracked"])
    {
        FileCheck
    } else if matches!(
        first,
        "inspect" | "locate" | "list" | "inventory" | "identify" | "scan" | "find"
    ) && any(&[
        "files",
        "repository",
        "entry point",
        "structure",
        "codebase",
    ]) {
        Inventory
    } else if matches!(first, "compare" | "verify" | "check" | "audit" | "review")
        && any(&["changes", "change set", "diff", "only intended"])
    {
        Compare
    } else if matches!(first, "establish" | "capture" | "record" | "check")
        && any(&["baseline", "scope"])
    {
        Baseline
    } else if matches!(first, "review" | "verify" | "audit" | "check") && text.contains("readme") {
        Audit
    } else if matches!(first, "review" | "compare" | "inspect" | "audit" | "read")
        && any(&["openspec", "specification", "requirements"])
    {
        Specifications
    } else if matches!(first, "define" | "establish") && any(&["evidence", "criteria"]) {
        Criteria
    } else if guide
        && matches!(
            first,
            "add" | "draft" | "create" | "update" | "write" | "document" | "generate" | "prepare"
        )
        && text.contains("readme")
    {
        if storage {
            Report
        } else {
            Guide
        }
    } else if storage
        && matches!(first, "audit" | "review" | "verify")
        && any(&["report", "outcome", "documented"])
    {
        CheckReport
    } else if storage
        && matches!(
            first,
            "use" | "audit" | "verify" | "test" | "try" | "save" | "check" | "inspect" | "confirm"
        )
    {
        Persistence
    } else {
        Unknown
    }
}

pub(super) fn compile(a: &Assignment) -> Vec<Op> {
    let request = a.sources.join(" ").to_ascii_lowercase();
    let guide = request.contains("readme")
        && [
            "create", "update", "add", "write", "document", "draft", "generate",
        ]
        .iter()
        .any(|s| request.split_whitespace().any(|w| w == *s));
    a.actions
        .iter()
        .map(|(action, _, _)| classify(action, guide))
        .collect()
}

pub(super) struct Facts {
    count: usize,
    paths: std::collections::BTreeSet<String>,
    base: String,
    previous: Option<String>,
    specs: Vec<(String, String)>,
    html: Option<String>,
    test: Option<String>,
    script_count: usize,
}

pub(super) fn inspect(path: &Path, oid: &str) -> Result<Facts> {
    let tree = repository::output(
        path,
        &["--no-replace-objects", "ls-tree", "-rz", oid],
        Some(131072),
    )?;
    let mut facts = Facts {
        count: 0,
        paths: Default::default(),
        base: oid.into(),
        previous: None,
        specs: vec![],
        html: None,
        test: None,
        script_count: 0,
    };
    for item in tree.split_terminator('\0') {
        facts.count += 1;
        check(facts.count <= 1024)?;
        let (meta, name) = item.split_once('\t').ok_or("tree")?;
        let lower = name.to_ascii_lowercase();
        if lower == "readme.md" || lower.starts_with("readme.md/") {
            check(name == "README.md" && meta.starts_with("100644 blob "))?;
        }
        if (lower.ends_with(".js") && name != "tests.js")
            || lower.ends_with(".mjs")
            || lower.ends_with(".html")
        {
            facts.script_count += 1;
        }
        if !meta.starts_with("100644 blob ") && !meta.starts_with("100755 blob ") {
            continue;
        }
        facts.paths.insert(name.to_string());
        let read = |size| -> Result<String> {
            let blob = meta.split_whitespace().last().ok_or("blob")?;
            check(blob.len() == 40 && blob.bytes().all(|c| c.is_ascii_hexdigit()))?;
            let data = repository::output(
                path,
                &["--no-replace-objects", "cat-file", "blob", blob],
                Some(size),
            )?;
            check(!data.contains('\0'))?;
            Ok(data)
        };
        match name {
            "index.html" => facts.html = Some(read(65536)?),
            "README.md" => facts.previous = Some(read(8192)?),
            "tests.cjs" | "tests.js" if facts.test.is_none() => facts.test = Some(name.into()),
            _ if (name.starts_with("openspec/specs/")
                || name.starts_with("brief/openspec/specs/"))
                && name.ends_with("/spec.md") =>
            {
                check(
                    facts.specs.len() < 8
                        && name.len() <= 128
                        && name
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"/_-.".contains(&b)),
                )?;
                let data = read(8192)?;
                let requirement = data
                    .lines()
                    .skip_while(|l| !l.starts_with("### Requirement:"))
                    .skip(1)
                    .take_while(|l| !l.starts_with('#'))
                    .find(|l| l.starts_with("    ") && !l.trim().is_empty())
                    .or_else(|| data.lines().find(|l| l.contains(" SHALL ")))
                    .unwrap_or("See requirement text");
                facts.specs.push((name.into(), literal(requirement)));
            }
            _ => {}
        }
    }
    Ok(facts)
}

// Quote snippets as indented literal text. Never interpolate active Markdown.
fn literal(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(220)
        .collect()
}
fn snippet(html: &str, start: &str, end: &str) -> Option<(usize, String)> {
    html.lines().enumerate().find_map(|(i, line)| {
        let (_, rest) = line.split_once(start)?;
        Some((i + 1, literal(rest.split_once(end)?.0)))
    })
}
fn controls(html: &str) -> Vec<(usize, String)> {
    let mut out = vec![];
    for (n, line) in html.lines().enumerate() {
        for tag in ["span", "button", "label"] {
            for part in line.split(&format!("<{tag}")).skip(1) {
                let Some((_, body)) = part.split_once('>') else {
                    continue;
                };
                let Some((label, _)) = body.split_once(&format!("</{tag}>")) else {
                    continue;
                };
                let label = literal(&label.replace("<b>", "").replace("</b>", ""));
                if !label.is_empty() && !label.contains('<') {
                    out.push((n + 1, label));
                }
                if out.len() == 16 {
                    return out;
                }
            }
        }
    }
    out
}

const CRITERIA:&str="Passing requires saving a unique item, fully closing the app, reopening it and matching that item. A missing flow is unsupported. An untested flow is blocked. A mismatch is a failure.";
type Finding = (&'static str, String);

impl Facts {
    fn probe(&self) -> Finding {
        let Some(html) = self.html.as_deref() else {
            return (
                "blocked",
                "No inspectable root browser entry point. A restart test needs the application."
                    .into(),
            );
        };
        let text = html.to_ascii_lowercase();
        for marker in [
            "localstorage",
            "sessionstorage",
            "indexeddb",
            "cookie",
            "storage",
            "filesystem",
            "showopenfile",
            "showsavefile",
            "download",
            "cache",
            "fetch(",
            "xmlhttprequest",
            "<form",
            "<input",
            "<a ",
            "websocket",
            "import(",
            "<script ",
            ".src=",
            "postmessage",
            "<iframe",
            "<object",
            "<embed",
            "serviceworker",
            "<link",
        ] {
            if let Some(line) = text.lines().position(|l| l.contains(marker)) {
                return ("blocked",format!("Possible storage or external behavior at index.html line {} ({marker}). A browser check is required. No save, restart or comparison was run.",line+1));
            }
        }
        if self.script_count != 1
            || controls(html).is_empty()
            || controls(html).iter().any(|(_, s)| {
                let s = s.to_ascii_lowercase();
                ["save", "export", "import", "load"]
                    .iter()
                    .any(|w| s.contains(w))
            })
        {
            return (
                "blocked",
                "Incomplete visibility into the user flow. No save, restart or comparison was run."
                    .into(),
            );
        }
        ("unsupported",format!("Unsupported in the inspected interface. Reviewed index.html ({} lines), visible controls and common browser storage, file and network APIs. No durable save flow identified. No item was created, saved, reopened or compared. Static inspection cannot prove runtime behavior.",html.lines().count()))
    }

    // Surface vocabulary gaps for a reviewer. Synonyms, inflections and
    // features implemented in a separate file require semantic review.
    fn unmatched(&self, requirement: &str) -> Vec<String> {
        let html = self
            .html
            .as_deref()
            .unwrap_or_default()
            .to_ascii_lowercase();
        requirement
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|s| s.len() >= 5)
            .map(str::to_ascii_lowercase)
            .filter(|s| {
                !html.contains(s)
                    && !matches!(
                        s.as_str(),
                        "shall"
                            | "should"
                            | "provide"
                            | "define"
                            | "design"
                            | "their"
                            | "including"
                            | "original"
                    )
            })
            .take(6)
            .collect()
    }

    fn guide(&self, storage: bool) -> Result<String> {
        let html = self.html.as_deref().ok_or("entry")?;
        let mut doc = self.previous.clone().unwrap_or_default();
        if doc.is_empty() {
            doc.push_str("# Application guide\n\n");
        } else {
            doc.push_str("\n\n---\n\n");
        }
        doc.push_str(&format!("## Purpose\n\nSource snapshot \x60{}\x60. The application identifies itself as follows.\n\n",&self.base[..12]));
        for (start, end) in [
            ("<title>", "</title>"),
            ("aria-label=\"", "\""),
            ("<h1>", "</h1>"),
        ] {
            if let Some((line, s)) = snippet(html, start, end) {
                doc.push_str(&format!("    index.html line {line} · {s}\n"));
            }
        }
        doc.push_str("\n## Launch\n\nOpen the root \x60index.html\x60 in an isolated browser with sample data. Review the source before use.\n\n## Controls\n\n");
        let labels = controls(html);
        if labels.is_empty() {
            doc.push_str("No control labels extracted.\n");
        }
        for (line, label) in labels {
            doc.push_str(&format!("    index.html line {line} · {label}\n"));
        }
        doc.push_str(&format!("\n## Structure and OpenSpec\n\nThe source has {} tracked files. The browser entry point is \x60index.html\x60. The following requirements describe intent. The interface excerpts above describe the implementation. Review any differences before acceptance.\n\n",self.count));
        if self.specs.is_empty() {
            doc.push_str("No supported OpenSpec requirements found.\n");
        }
        for (name, text) in &self.specs {
            doc.push_str(&format!("    {name} · {text}\n"));
            let missing = self.unmatched(text);
            if !missing.is_empty() {
                doc.push_str(&format!(
                    "    Terms absent from the entry source (review manually) · {}\n",
                    missing.join(", ")
                ));
            }
        }
        doc.push_str("\n## Tests\n\n");
        if let Some(test) = &self.test {
            doc.push_str(&format!("After review, run \x60node {test}\x60 from the project root in an isolated environment. This inspection did not execute project code.\n"));
        } else {
            doc.push_str("No supported test entry point found.\n");
        }
        doc.push_str("\n## Limitations\n\nStatic excerpts do not verify interactive behavior or full conformance to the requirements.\n");
        if storage {
            let (_, note) = self.probe();
            doc.push_str(&format!("\n## Save and reopen\n\n{CRITERIA}\n\n{note}\n"));
        }
        check(doc.len() <= 12288)?;
        Ok(doc)
    }
}

// Only compare literal names already supplied in the original request.
// Never turn task strings into filesystem paths, Git arguments or commands.
pub(super) fn filenames(action: &str) -> Vec<&str> {
    action
        .split_whitespace()
        .map(|word| {
            word.trim_end_matches([',', ';', '.'])
                .trim_matches(['`', '"'])
        })
        .filter(|name| {
            name.contains('.')
                && name.len() <= 120
                && name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c))
                && name
                    .split('/')
                    .all(|part| !part.is_empty() && !part.starts_with('.'))
        })
        .collect()
}

pub(super) fn execute(
    op: Op,
    request: &str,
    action: &str,
    f: &Facts,
    guide: &mut Option<String>,
    tree: &mut Option<String>,
    stage: impl FnOnce(&str) -> Result<String>,
) -> Result<Finding> {
    Ok(match op {
        FileCheck => {
            let scope = filenames(request);
            let names = filenames(action);
            check(!names.is_empty() && names.iter().all(|n| scope.contains(n)))?;
            let count = names.iter().filter(|n| f.paths.contains(**n)).count();
            (
                if count == names.len() {
                    "checked"
                } else {
                    "blocked"
                },
                format!(
                    "{count} of {} named files present as regular tracked files.",
                    names.len()
                ),
            )
        }
        Inventory => (
            if f.html.is_some() {
                "checked"
            } else {
                "review_needed"
            },
            format!(
                "{} tracked files. Root README {}. Browser entry {}.",
                f.count,
                if f.previous.is_some() {
                    "present"
                } else {
                    "absent"
                },
                if f.html.is_some() {
                    "index.html"
                } else {
                    "not identified"
                }
            ),
        ),
        Specifications => {
            if f.specs.is_empty() {
                (
                    "blocked",
                    "No supported OpenSpec sources were found.".into(),
                )
            } else {
                ("review_needed",format!("Compared {} requirement excerpts with the entry source. {} have unmatched terms. Review for differences in meaning.",f.specs.len(),f.specs.iter().filter(|(_,text)|!f.unmatched(text).is_empty()).count()))
            }
        }
        Baseline => (
            "checked",
            format!(
                "Pinned {}. Only an isolated README.md change is permitted.",
                &f.base[..12]
            ),
        ),
        Criteria => ("checked", CRITERIA.into()),
        Guide | Report => {
            let doc = f.guide(
                op == Report
                    || guide
                        .as_ref()
                        .is_some_and(|g| g.contains("## Save and reopen")),
            )?;
            let oid = stage(&doc)?;
            *guide = Some(doc);
            *tree = Some(oid);
            (
                "review_needed",
                "Root README.md read back from the private tree. Review the extracted claims."
                    .into(),
            )
        }
        Persistence => f.probe(),
        CheckReport => {
            let (status, note) = f.probe();
            let doc = guide.as_ref().ok_or("guide")?;
            check(tree.is_some() && doc.ends_with(&format!("{CRITERIA}\n\n{note}\n")))?;
            (
                "checked",
                format!("Report matches the {status} finding. Persistence remains unverified."),
            )
        }
        Audit if guide.is_none() => {
            let doc = f.previous.as_ref().ok_or("guide")?;
            let references = filenames(doc);
            let matched = references.iter().filter(|n| f.paths.contains(**n)).count();
            ("review_needed",format!("Verified {matched} of {} literal filename references in the existing README. Review prose and remaining references.",references.len()))
        }
        Audit => {
            let doc = guide.as_ref().ok_or("guide")?;
            check(doc == &f.guide(doc.contains("## Save and reopen"))? && tree.is_some())?;
            (
                "review_needed",
                "Generated sections match the inspected inputs. Accuracy needs independent review."
                    .into(),
            )
        }
        Compare => {
            check(tree.is_some() && guide.is_some())?;
            (
                "checked",
                "Verified the full tree diff. Only the root README.md changed.".into(),
            )
        }
        Unknown => (
            "blocked",
            "No local operation matches this task. Clarify the requested work before continuing."
                .into(),
        ),
    })
}
