//! Validate the delivered guide as a reader. Do not use a regenerated
//! document, keyword similarity or a model's assertion as the only oracle.
use super::{check, repository, Assignment, Facts, Op, Path, Result};

// This reviewer covers source-backed documentation and reporting only.
// Unknown obligations must not disappear inside an otherwise familiar step.
pub(in crate::work) fn scope(
    a: &Assignment,
    ops: &[Op],
    finding: bool,
    project: &str,
) -> Result<()> {
    let has = |op| ops.contains(&op);
    check(has(Op::Guide) || has(Op::Report))?;
    check(has(Op::Persistence) == finding && has(Op::Report) == finding)?;
    for ((src, op), (action, _, _)) in a.sources.iter().zip(ops).zip(&a.actions) {
        let lower = src.to_ascii_lowercase();
        let text = lower.trim();
        let has_any = |keys: &[&str]| keys.iter().any(|k| text.contains(k));
        if !finding {
            check(!has_any(&[
                "storag", "save", "persist", "reopen", "restart",
            ]))?;
        }
        let intent = match op {
            Op::Inventory | Op::Guide | Op::Audit => {
                has_any(&["readme", "inspect", "inventory", "document", "review"])
            }
            Op::Specifications => has_any(&["openspec", "specification"]),
            Op::Compare | Op::Baseline => has_any(&["changes", "diff", "scope", "baseline"]),
            Op::Criteria | Op::Report | Op::CheckReport | Op::Persistence => {
                finding
                    && has_any(&[
                        "persist",
                        "save",
                        "reopen",
                        "test steps",
                        "storage",
                        "unsupported",
                    ])
            }
            _ => false,
        };
        check(intent)?;
        // Require the actual source segment to be limited to supported
        // topics. Routing a long request to a known verb is insufficient.
        let request = text
            .strip_prefix("inbox #")
            .and_then(|s| s.split_once(char::is_whitespace))
            .filter(|(n, _)| n.parse::<u64>().is_ok())
            .map_or(text, |(_, s)| s);
        let project = project.to_ascii_lowercase();
        let normalized = request.replacen(&format!(" for {project} "), " ", 1);
        check(limited_to_topics(&normalized, finding))?;
        let action = action.to_ascii_lowercase();
        check(
            !action.split(|c: char| !c.is_ascii_alphanumeric()).any(|w| {
                matches!(
                    w,
                    "push"
                        | "publish"
                        | "deploy"
                        | "upload"
                        | "install"
                        | "execute"
                        | "commit"
                        | "delete"
                        | "implement"
                        | "rewrite"
                        | "fix"
                        | "repair"
                        | "benchmark"
                        | "screenshot"
                        | "run"
                )
            }),
        )?;
        check(
            super::filenames(src)
                .iter()
                .all(|name| name.eq_ignore_ascii_case("readme.md") || *name == "index.html"),
        )?;
    }
    Ok(())
}

// Conservative vocabulary for an unattended documentation review. Limit
// ambiguous verbs by topic. In particular, exclusions are not deliverables.
fn limited_to_topics(source: &str, finding: bool) -> bool {
    const COMMON:&str="a an the this that and or for in of on to from at by if as is are it with only any all one same its then than rather when whether using into after";
    const SUBJECT:&str="app application project repository files source entry existing root readme md openspec specification specifications requirements implementation actual matches index html exists tracked";
    const DOCUMENT:&str="create write generate draft prepare update document describe include inventory inspect review list check audit verify confirm compare structure constraint task base documentation purpose launch steps controls limitations test tests command available user interface";
    const OBSERVATION:&str="record exact observed result outcome behavior evidence report reported documented failure unsupported storage persistence save saved supported item representative survives survive reopen reopening restart fully close remains flow pass inventing";
    const SCOPE: &str = "no unrelated changes code publication diff scope baseline";
    let exclusion = source.starts_with("no ")
        || source.starts_with("constraint: no ")
        || source.starts_with("check: no ");
    // Do not let a documentation verb absorb a second requested edit.
    let words: Vec<_> = source.split_whitespace().collect();
    for pair in words.windows(2) {
        if matches!(
            pair[0],
            "create" | "write" | "update" | "generate" | "draft" | "prepare"
        ) && !matches!(
            pair[1].trim_end_matches('.'),
            "a" | "an" | "the" | "or" | "root" | "readme" | "readme.md" | "documentation"
        ) {
            return false;
        }
    }
    if source.matches("readme").count() > 1
        || source.contains("no changes")
        || source.contains("no documentation")
        || source.contains("no readme")
    {
        return false;
    }
    let topics = [
        COMMON,
        SUBJECT,
        DOCUMENT,
        if finding { OBSERVATION } else { "" },
        if exclusion { SCOPE } else { "" },
    ];
    source
        .split(|c: char| c.is_ascii_whitespace() || ",.:".contains(c))
        .filter(|w| !w.is_empty())
        .all(|w| {
            topics
                .iter()
                .any(|t| t.split_whitespace().any(|term| term == w))
        })
}

impl Facts {
    pub(in crate::work) fn tracked(&self, name: &str) -> bool {
        self.paths.contains(name)
    }

    pub(in crate::work) fn verify_guide(
        &self,
        path: &Path,
        tree: &str,
        doc: &str,
        finding: bool,
    ) -> Result<String> {
        check(tree.len() == 40 && tree.bytes().all(|b| b.is_ascii_hexdigit()))?;
        let read = |args: &[&str], size| repository::output(path, args, Some(size));
        check(
            read(
                &[
                    "--no-replace-objects",
                    "diff-tree",
                    "--no-ext-diff",
                    "--no-renames",
                    "-r",
                    "-z",
                    "--name-only",
                    &self.base,
                    tree,
                ],
                128,
            )? == "README.md\0",
        )?;
        check(
            read(
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{tree}:README.md"),
                ],
                12288,
            )? == doc,
        )?;
        let entry = read(
            &["--no-replace-objects", "ls-tree", tree, "--", "README.md"],
            100,
        )?;
        check(entry.starts_with("100644 blob ") && entry.ends_with("\tREADME.md\n"))?;
        check(self.paths.len() == self.count)?;
        // An arbitrary earlier guide may contain conflicting prose.
        check(self.previous.as_deref().unwrap_or("").trim().is_empty())?;
        let html = self.html.as_ref().ok_or("missing entry")?;
        let lines: Vec<_> = html.lines().collect();
        let section = |name: &str| -> Result<&str> {
            let (_, tail) = doc
                .split_once(&format!("\n## {name}\n\n"))
                .ok_or("section")?;
            Ok(tail.split("\n## ").next().ok_or("empty section")?)
        };
        let cited = |name: &str| -> Result<usize> {
            let mut count = 0;
            for line in section(name)?
                .lines()
                .filter_map(|l| l.strip_prefix("    index.html line "))
            {
                let (number, quote) = line.split_once(" · ").ok_or("citation")?;
                let n = number.parse::<usize>()?.checked_sub(1).ok_or("line")?;
                let source = lines
                    .get(n)
                    .ok_or("source")?
                    .replace("<b>", "")
                    .replace("</b>", "");
                check(!quote.is_empty() && source.contains(quote) && !quote.contains(['<', '>']))?;
                if name == "Controls" {
                    check(
                        ["span", "label", "button"]
                            .iter()
                            .any(|tag| source.contains(&format!(">{quote}</{tag}>"))),
                    )?;
                }
                count += 1;
            }
            check(count > 0)?;
            Ok(count)
        };
        cited("Purpose")?;
        let controls = cited("Controls")?;
        check(
            controls < 16
                && section("Launch")?.contains("index.html")
                && self.paths.contains("index.html"),
        )?;
        check(section("Limitations")?.contains("Static excerpts do not verify"))?;
        let test = self.test.as_ref().ok_or("missing test entry")?;
        check(
            self.tracked(test)
                && section("Tests")?.contains(&format!("node {test}"))
                && section("Tests")?.contains("did not execute"),
        )?;
        let structure = section("Structure and OpenSpec")?;
        check(
            !self.specs.is_empty() && structure.contains(&format!("{} tracked files", self.count)),
        )?;
        for (name, quote) in &self.specs {
            let spec = read(
                &[
                    "--no-replace-objects",
                    "cat-file",
                    "blob",
                    &format!("{}:{name}", self.base),
                ],
                8192,
            )?;
            check(
                spec.contains("### Requirement:")
                    && spec.lines().any(|l| l.trim() == quote)
                    && structure.contains(&format!("{name} · {quote}")),
            )?;
            let gaps = self.unmatched(quote);
            if !gaps.is_empty() {
                check(structure.contains(&format!("(review manually) · {}", gaps.join(", "))))?;
            }
        }
        let mut note=format!("Verified the private README against {} source files, {} control labels, {} specification excerpts and the test entry point. Only README.md changed. The specification comparison covers source excerpts and wording differences only.", self.count,controls,self.specs.len());
        if finding {
            let report = section("Save and reopen")?;
            check(
                report.contains("No durable save flow identified")
                    && report.contains("No item was created, saved, reopened or compared."),
            )?;
            let compact: String = html
                .chars()
                .filter(|c| !c.is_whitespace())
                .flat_map(char::to_lowercase)
                .collect();
            check(
                ![
                    "storage",
                    "indexeddb",
                    "cookie",
                    "filesystem",
                    "fetch(",
                    "<scriptsrc",
                    "<input",
                    "<form",
                    "<ahref",
                    "localforage",
                    "showopenfile",
                    "showdirectory",
                    "window[",
                    "eval(",
                    "newfunction(",
                    "download",
                    "navigator.",
                    "import(",
                    ".src=",
                    "window.name",
                    "location.",
                    "history.",
                    "<textarea",
                    "postmessage",
                    "createobjecturl",
                    "saveitem",
                    "exportdata",
                    "<iframe",
                    "<object",
                    "<embed",
                    "<link",
                    "websocket",
                    "filepicker",
                ]
                .iter()
                .any(|s| compact.contains(s)),
            )?;
            check(
                !compact.contains(">save")
                    && !compact.contains(">load")
                    && !compact.contains(">export"),
            )?;
            check(self.paths.iter().all(|s| {
                s == "index.html" || s == test || s.ends_with(".md") || s.ends_with(".css")
            }))?;
            note.push_str(" The request allows reporting an unsupported save flow. No durable save control was identified. No save or reopen test ran. Persistence remains unverified.");
        }
        Ok(note)
    }
}
