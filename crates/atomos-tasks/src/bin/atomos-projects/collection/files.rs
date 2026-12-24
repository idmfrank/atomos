//! Versioned offline document renderer. Keep historic HTML byte-for-byte intact.
use super::*;
const TOOLS: &str = include_str!("files.html");
const STORE: &str = include_str!("files.js");
const EVENTS: &str = include_str!("files-view.js");
const MIGRATE: &str = include_str!("previous.js");
const CHECKS: &str = include_str!("file-checks.js");
const GUIDE: &str = include_str!("file-guide.md");
pub(super) const STEP: (&str, &str) = ("Save to a local data file", "Opening the same data file restores edits and removals. An unverified save displays a warning.");
const REQUIREMENT: &str = "### Requirement: Save a local document\nThe application SHALL support saving and reopening an owner-selected file without depending on browser storage.\n\n#### Scenario: Open a saved collection\n- **WHEN** the owner edits one card, removes another and reopens the saved data file\n- **THEN** only the edited card remains and invalid or incompatible files cannot replace the current view\n";

pub(in super::super) fn version() -> String {
    digest(
        &serde_json::to_vec(&(
            "file-collection-v1",
            super::version(),
            TOOLS,
            STORE,
            EVENTS,
            MIGRATE,
            CHECKS,
            GUIDE,
            REQUIREMENT,
            STEP,
        ))
        .expect("embedded assets"),
    )
}

pub(super) fn render(
    original: &BTreeMap<String, String>,
    width: usize,
) -> Result<BTreeMap<String, String>> {
    let display = VIEW.split_once("function save(values)").ok_or("view")?.0;
    let before = original["app/index.html"]
        .strip_suffix(&format!("{VIEW}\n</script>\n</html>\n"))
        .ok_or("original")?;
    let page=before
        .replacen("<small>Local to this browser</small>",r#"<small id="location">Offline</small>"#,1)
        .replacen("<p role=\"alert\" id=\"notice\">",&format!("{TOOLS}<p role=\"alert\" id=\"notice\">"),1)
        .replacen("</style>","#storage[hidden]{display:none} #storage{margin-top:16px} #location{overflow-wrap:anywhere} #notice{color:var(--ink)}</style>",1);
    check(page.contains("id=\"storage\"") && page.contains("id=\"location\""))?;
    let mut delta = BTreeMap::new();
    delta.insert(
        "app/index.html".into(),
        format!("{page}{STORE}\n{MIGRATE}\n{display}{EVENTS}\n</script>\n</html>\n"),
    );
    delta.insert("app/tests.js".into(),format!("{MODEL}\n{STORE}\n{TESTS}\n{CHECKS}\nexercise({width});\nfileChecks({width}).catch(()=>process.exitCode=1);\n"));
    delta.insert("app/README.md".into(), GUIDE.into());
    let path = "app/openspec/specs/task-4/spec.md";
    let spec = original[path]
        .replace(STEPS[3].0, STEP.0)
        .replace(STEPS[3].1, STEP.1);
    delta.insert(path.into(), format!("{spec}\n{REQUIREMENT}"));
    Ok(delta)
}

// Recreate both browser stores being unavailable after a verified edit.
// This is a synthetic failure mode, never a diagnosis of a specific device.
pub(in super::super) fn diagnose(width: usize) -> Result<()> {
    test(&format!(
        r#"{MODEL}
{DURABLE}
{TESTS}
(async()=>{{
    let value;
    const open=()=>durableLibrary(async(before,next)=>{{
        if(next!==undefined)value=next;
        return value;
    }},()=>null,{width});
    const a=await open();
    const row=label=>Array({width}).fill(label);
    await a.change(-1,row("A"));
    await a.change(-1,row("B"));
    await a.change(1,row("Edited"));
    await a.change(0,null);
    assert.deepEqual((await open()).shown()[0].row,row("Edited"));
    value=undefined;
    assert.equal((await open()).shown().length,0);
}})().catch(()=>process.exitCode=1);
"#
    ))
}
