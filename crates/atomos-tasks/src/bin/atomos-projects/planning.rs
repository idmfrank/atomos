//! Local planning over a selected owner note. No writes, repository reads or provider.
use super::super::super::{artifacts::Bundle, digest};
use super::{check, rules, Result};
use atomos_spec::Draft;
use serde_json::{json, Value};

fn instruction(step: &str) -> Option<(&'static str, String)> {
    // Normalize only the leading verb of a single clause. Every remaining word must match.
    let mut phrase = None;
    if let Some((verb, rest)) = step.split_once(' ') {
        if let Some(base) = verb.strip_suffix('s') {
            if matches!(
                base,
                "add"
                    | "subtract"
                    | "double"
                    | "triple"
                    | "trim"
                    | "convert"
                    | "collapse"
                    | "join"
                    | "reverse"
                    | "cap"
            ) {
                phrase = Some(format!("{base} {rest}"));
            }
        }
    }
    let step = phrase.as_deref().unwrap_or(step);
    let numeric = |s: &str| Some(("numbers", s.to_owned()));
    let text = |s: &str| Some(("text", s.to_owned()));
    match step {
        "double the input" | "double a number" | "double the number" | "double it"
        | "double the score" => numeric("multiply by 2"),
        "triple the input" | "triple it" => numeric("multiply by 3"),
        "absolute value" | "take the absolute value" | "return the absolute value" => {
            numeric("absolute value")
        }
        "never let it fall below zero" | "keep it nonnegative" => numeric("at least 0"),
        "trim" | "trim the text" | "trim whitespace" => text("trim"),
        "lowercase"
        | "lowercase the text"
        | "convert to lowercase"
        | "convert it to lowercase"
        | "make it lowercase" => text("lowercase"),
        "uppercase"
        | "uppercase the text"
        | "convert to uppercase"
        | "convert it to uppercase"
        | "make it uppercase" => text("uppercase"),
        "collapse spaces" | "collapse repeated spaces" => text("collapse spaces"),
        "hyphenate" | "hyphenate the words" | "join the words with hyphens" => text("hyphenate"),
        "reverse" | "reverse the text" | "reverse it" => text("reverse"),
        _ => {
            for (prefix, op) in [
                ("add ", "add"),
                ("subtract ", "subtract"),
                ("multiply by ", "multiply by"),
                ("multiply the input by ", "multiply by"),
                ("multiply it by ", "multiply by"),
                ("at least ", "at least"),
                ("keep it at least ", "at least"),
                ("at most ", "at most"),
                ("cap it at ", "at most"),
                ("cap the result at ", "at most"),
            ] {
                if let Some(value) = step.strip_prefix(prefix) {
                    let n = match op {
                        "add" => value
                            .strip_suffix(" to the input")
                            .or_else(|| value.strip_suffix(" points to the score"))
                            .unwrap_or(value),
                        "subtract" => value.strip_suffix(" from the input").unwrap_or(value),
                        _ => value,
                    };
                    let words = [
                        "zero", "one", "two", "three", "four", "five", "six", "seven", "eight",
                        "nine", "ten",
                    ];
                    if let Some(i) = words.iter().position(|word| *word == n) {
                        return numeric(&format!("{op} {i}"));
                    }
                    if n.parse::<i32>().is_ok() {
                        return numeric(&format!("{op} {n}"));
                    }
                }
            }
            None
        }
    }
}

fn rule(s: &str) -> Option<(String, Vec<String>)> {
    let s = s
        .replace(", and then ", " then ")
        .replace(", then ", " then ")
        .replace(", and ", " then ")
        .replace(" and then ", " then ")
        .replace(" and ", " then ")
        .replace(", ", " then ");
    let mut steps = Vec::new();
    let mut domain = None;
    for clause in s.split(" then ") {
        let (kind, step) = instruction(clause)?;
        if steps.len() == 4 || domain.is_some_and(|k| k != kind) {
            return None;
        }
        domain = Some(kind);
        steps.push(step);
    }
    Some((domain?.to_owned(), steps))
}

fn examples(raw: &str) -> Option<(Vec<String>, Vec<String>)> {
    let mut inputs = vec![];
    let mut outputs = vec![];
    for pair in raw.split(',') {
        let (x, y) = pair.split_once("->")?;
        inputs.push(x.trim().to_owned());
        outputs.push(y.trim().to_owned());
    }
    Some((inputs, outputs))
}

// Reuse the worker's boundary oracle, never Python or model-generated code.
fn predict(steps: &[String], numeric: bool, inputs: &[String]) -> Result<Vec<String>> {
    if numeric {
        let mut cases = inputs
            .iter()
            .map(|x| x.parse::<i64>())
            .collect::<std::result::Result<Vec<_>, _>>()?;
        check(cases.iter().all(|n| (-1000000..=1000000).contains(n)))?;
        for step in steps {
            rules::numbers(step, &mut cases)?;
        }
        Ok(cases.iter().map(i64::to_string).collect())
    } else {
        let mut cases = inputs.to_vec();
        for step in steps {
            rules::strings(step, &mut cases)?;
        }
        Ok(cases)
    }
}

fn draft(requirement: &str, when: &str, then: &str, constraint: &str) -> Option<Draft> {
    let title = if requirement.starts_with("ensure ") {
        then
    } else {
        requirement
    };
    let name = title
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join("-")
        .to_ascii_lowercase();
    let name = name.get(..name.len().min(20))?.trim_end_matches('-');
    let suffix = digest(format!("{requirement}\n{when}\n{then}").as_bytes());
    serde_json::from_value(json!({"key":format!("{name}-{}", &suffix[..8]),
        "objective":format!("Implement {requirement}"),"constraint":constraint,
        "requirement":requirement,"when":when,"then":then}))
    .ok()
}

fn plan(d: Draft, route: &str, generated: bool) -> Value {
    let bundle = Bundle::new(&d);
    json!({"draft":d,"route":route,"generated":generated,"tasks":bundle.files["tasks.md"]})
}

// A follow-up is a new, self-contained owner note. The question is derived
// locally, never trusted from a client or recovered from adjacent chat turns.
fn ask(field: &str, question: &str) -> Value {
    json!({"route":"clarify","reason":"behavior","field":field,"question":question})
}

fn scenario(goal: &str, trigger: &str, outcome: &str) -> Option<Value> {
    let mut value = serde_json::to_value(draft(
        &format!("ensure that when {trigger}, {outcome}"),
        trigger,
        outcome,
        "Specification only. Implementation requires separate work",
    )?)
    .ok()?;
    value["objective"] = json!(goal);
    Some(plan(
        serde_json::from_value(value).ok()?,
        "specification",
        false,
    ))
}

fn piece(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 160
        && s.trim() == s
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ,.'-".contains(&b))
        && !s.to_ascii_lowercase().contains("www.")
}

fn project(goal: &str, parts: &[&str]) -> Option<Value> {
    if !piece(goal) {
        return None;
    }
    match parts {
        [] => Some(ask("when","What should start the first behavior? Describe a user action or event, or give one complete rule.")),
        [w] => {
            let when = w.strip_prefix("When: ")?;
            if !piece(when) || when.len()>125 {return None}
            Some(ask("then",&format!("When {when}, what should the project do? Give one result you can check.")))
        }
        [w,t] => {
            let when=w.strip_prefix("When: ")?;
            let then=t.strip_prefix("Then: ")?;
            if !piece(when) || !piece(then) {return None}
            scenario(goal,when,then)
        }
        _ => None,
    }
}

pub(crate) fn preview(message: &str) -> Value {
    let format = || json!({"route":"clarify","reason":"format"});
    if message.len() > 2048 || message.trim().is_empty() {
        return format();
    }
    // Preserve the entire owner request. A planning referral is never
    // authority to send data, save an executable rule or start a job.
    if message.starts_with("Review application feedback for build ") {
        return referral();
    }
    if message.len() > 512 || !message.is_ascii() {
        return if needs_planner(message) {
            referral()
        } else {
            format()
        };
    }
    if let Some(rest) = message.strip_prefix("Goal: ") {
        let mut lines = rest.split('\n');
        let goal = lines.next().unwrap_or_default();
        let parts = lines.collect::<Vec<_>>();
        if let [line] = parts.as_slice() {
            if let Some(rule) = line.strip_prefix("Rule: ") {
                if !piece(goal) {
                    return format();
                }
                let mut result = single(rule);
                if let Some(d) = result.get_mut("draft") {
                    d["objective"] = json!(goal);
                    if serde_json::from_value::<Draft>(d.clone()).is_err() {
                        return format();
                    }
                }
                return result;
            }
        }
        return project(goal, &parts).unwrap_or_else(format);
    }
    if message.contains(['\n', '\r']) {
        return if needs_planner(message) {
            referral()
        } else {
            format()
        };
    }
    let result = single(message);
    if matches!(result["reason"].as_str(), Some("behavior" | "scenario")) && needs_planner(message)
    {
        return referral();
    }
    if result["reason"] == "behavior" {
        if let Some(q) = project(message.trim(), &[]) {
            return q;
        }
    }
    if result["reason"] == "scenario" {
        if let Some(when) = unfinished(message) {
            if let Some(q) = project(message.trim(), &[&format!("When: {when}")]) {
                return q;
            }
        }
    }
    result
}

fn referral() -> Value {
    json!({"route":"assisted","state":"needs_planner","authorized_requests":0})
}

// Prefer exact local operations. A short, open-ended goal still gets a
// local question. Never reduce a compound request to one guessed rule.
fn needs_planner(message: &str) -> bool {
    let s = message.trim().to_ascii_lowercase();
    let words = s.split_whitespace().count();
    if s.starts_with("goal: ")
        || s.contains(" examples:")
        || s.matches(" then ").count() >= 4
        || s.starts_with("create a function ")
        || s.starts_with("write a function ")
        || s.starts_with("when ")
        || s.contains(" when ")
    {
        return false;
    }
    words >= 3
        && (s.len() > 160
            || s.contains(". ")
            || s.contains('\n')
            || (words >= 8
                && (s.contains(',')
                    || s.contains(" and ")
                    || s.contains(" with ")
                    || s.contains(" that ")
                    || s.contains(" to ")))
            || words >= 14)
}

fn unfinished(message: &str) -> Option<&str> {
    let s = message.trim();
    if !s.to_ascii_lowercase().starts_with("when ") || s.contains(',') {
        return None;
    }
    Some(s[5..].trim_end_matches('.'))
}

fn single(message: &str) -> Value {
    let mut result = parse_request(message);
    if result["reason"] == "conflict" || result["reason"] == "examples" {
        let base = before_examples(message);
        let check = parse_request(base);
        if check["route"] == "local" || check["reason"] == "examples" {
            result["field"] = json!("examples");
            result["question"]=json!("What are two to eight distinct inputs and their expected results? Use pairs like 2 -> 4, 3 -> 9.");
        }
    }
    result
}

fn before_examples(message: &str) -> &str {
    let end = message
        .to_ascii_lowercase()
        .find(" examples: ")
        .unwrap_or(message.len());
    message[..end].trim_end_matches('.')
}

pub(crate) fn answer(message: &str, field: &str, text: &str) -> Option<String> {
    let current = preview(message);
    let text = text.trim();
    if current["field"] != field
        || text.is_empty()
        || text.len() > 256
        || !text.bytes().all(|b| b.is_ascii_graphic() || b == b' ')
    {
        return None;
    }
    let goal = message.strip_prefix("Goal: ").unwrap_or(message).trim();
    let note = match field {
        "when" => {
            let result = single(text);
            if result["reason"] == "behavior" && needs_planner(text) {
                // Keep both parts of an over-specified follow-up. Do not
                // reinterpret a whole feature list as one trigger.
                let combined = format!("{goal}\n{text}");
                if needs_planner(&combined) {
                    return Some(combined);
                }
            }
            if result["route"] == "specification" {
                let d = &result["draft"];
                format!(
                    "Goal: {goal}\nWhen: {}\nThen: {}",
                    d["when"].as_str()?,
                    d["then"].as_str()?
                )
            } else if result.get("draft").is_some() || result.get("field").is_some() {
                format!("Goal: {goal}\nRule: {text}")
            } else {
                let trigger = unfinished(text).unwrap_or(text).trim_end_matches('.');
                if result["reason"] != "behavior" && unfinished(text).is_none() {
                    return None;
                }
                format!("Goal: {goal}\nWhen: {trigger}")
            }
        }
        "then" => {
            let result = text
                .strip_prefix("Then ")
                .or_else(|| text.strip_prefix("then "))
                .unwrap_or(text)
                .trim_end_matches('.');
            let context = if let Some(trigger) = unfinished(message) {
                format!("Goal: {goal}\nWhen: {trigger}")
            } else {
                message.to_string()
            };
            format!("{context}\nThen: {result}")
        }
        "examples" => {
            let (prefix, rule) = message
                .split_once("\nRule: ")
                .map_or(("", message), |(p, r)| (&message[..p.len() + 7], r));
            let pairs = text.strip_prefix("Examples: ").unwrap_or(text);
            format!("{prefix}{}. Examples: {pairs}", before_examples(rule))
        }
        _ => return None,
    };
    let next = preview(&note);
    (next.get("draft").is_some() || next.get("field").is_some() && next["field"] != field)
        .then_some(note)
}

fn parse_request(message: &str) -> Value {
    let clarify = |reason: &str| json!({"route":"clarify","reason":reason});
    if !message.is_ascii() || message.len() > 512 {
        return clarify("format");
    }
    // Preserve internal spaces in text examples and acceptance criteria.
    let normalized = message.trim();
    let raw = normalized.strip_suffix('.').unwrap_or(normalized);
    let lower = raw.to_ascii_lowercase();
    let (request, supplied) = if let Some((s, _)) = lower.split_once(" examples: ") {
        let Some(pairs) = examples(&raw[s.len() + " examples: ".len()..]) else {
            return clarify("examples");
        };
        (s.strip_suffix('.').unwrap_or(s), Some(pairs))
    } else {
        (lower.as_str(), None)
    };
    let request = request.strip_prefix("please ").unwrap_or(request);
    let original = &raw[raw.len() - request.len()..];
    if request.starts_with("when ") || request.contains(" when ") {
        if supplied.is_some() || request.contains(". ") || request.matches("when ").count() != 1 {
            return clarify("scenario");
        }
        let (trigger, action) = if request.starts_with("when ") {
            let Some((trigger, action)) = original[5..].split_once(", ") else {
                return clarify("scenario");
            };
            let action = if action.to_ascii_lowercase().starts_with("then ") {
                &action[5..]
            } else {
                action
            };
            (trigger, action)
        } else {
            let Some(i) = request.find(" when ") else {
                return clarify("scenario");
            };
            (&original[i + 6..], &original[..i])
        };
        if action.is_empty() || trigger.is_empty() || action.contains(',') || trigger.contains(',')
        {
            return clarify("scenario");
        }
        return match draft(
            &format!("ensure that when {trigger}, {action}"),
            trigger,
            action,
            "Specification only. Implementation requires separate work",
        ) {
            Some(d) => plan(d, "specification", false),
            None => clarify("scenario"),
        };
    }

    let request = [
        "create a function that ",
        "write a function that ",
        "create a function to ",
        "write a function to ",
    ]
    .iter()
    .find_map(|prefix| request.strip_prefix(prefix))
    .unwrap_or(request);
    let (kind, steps) = match rule(request) {
        Some(r) => r,
        None => match request {
            "square the input" | "cube the input" | "square the number" => {
                ("numbers".into(), vec![])
            }
            "convert to title case" | "capitalize the text" | "swap case" => {
                ("text".into(), vec![])
            }
            _ => return clarify("behavior"),
        },
    };
    let numeric = kind == "numbers";
    let generated = supplied.is_none();
    let (inputs, outputs) = if let Some(pairs) = supplied {
        pairs
    } else {
        if steps.is_empty() {
            return clarify("examples");
        }
        let values = if numeric {
            ["-10", "0", "10"]
        } else {
            ["Blue  Sky", "north", "MiX 12"]
        };
        let inputs = values.map(str::to_owned).to_vec();
        let Ok(outputs) = predict(&steps, numeric, &inputs) else {
            return clarify("limits");
        };
        (inputs, outputs)
    };
    let behavior = if steps.is_empty() {
        request.to_owned()
    } else {
        steps.join(" then ")
    };
    let Some(d) = draft(
        &format!("{kind} {behavior}"),
        &format!("inputs {}", inputs.join(", ")),
        &format!("outputs {}", outputs.join(", ")),
        if numeric {
            "Use whole numbers"
        } else {
            "Use ASCII text"
        },
    ) else {
        return clarify("format");
    };
    if rules::approved(&d, numeric).is_err() {
        return clarify("examples");
    }
    if steps.is_empty() {
        return plan(d, "codex", false);
    }
    if rules::compile(&d).is_err() {
        return clarify("limits");
    }
    if !generated && predict(&steps, numeric, &inputs).ok() != Some(outputs) {
        return clarify("conflict");
    }
    plan(d, "local", generated)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn route_by_coverage_without_spending() {
        for request in [
            "Build a personal expense tracker that lets me record expenses, categorize them, and generate monthly spending summaries. Store the data locally and include automated tests.",
            "Make a spending journal with categories, monthly totals, local storage and tests.",
            "Build a library with lending, returns and a searchable catalog.",
            "Double the input and save the result in an expense report.",
        ] {
            assert_eq!(preview(request), referral());
            assert!(answer(request,"when","Drop the rest").is_none());
        }
        assert_eq!(
            preview("Trim whitespace and convert to lowercase")["route"],
            "local"
        );
        assert_eq!(
            preview("Add 3. Examples: 1 -> 4, 2 -> 8.")["reason"],
            "conflict"
        );
        assert_eq!(preview("Build a reading tracker.")["field"], "when");
        let detail = "Trim extra spaces, lowercase the project name and join the words with a single hyphen.";
        let note = answer("Build a release formatter.", "when", detail).unwrap();
        assert!(note.contains(detail));
        assert_eq!(preview(&note), referral());
    }

    #[test]
    fn compile_complete_requests_only() {
        for (message, expected) in [
            (
                "Create a function that doubles a number and adds one.",
                "outputs -19, 1, 21",
            ),
            (
                "Please add seven points to the score and never let it fall below zero.",
                "outputs 0, 7, 17",
            ),
            (
                "Multiply the input by -2, then subtract 1 and take the absolute value.",
                "outputs 19, 1, 21",
            ),
            (
                "Trim whitespace, collapse spaces and convert to uppercase.",
                "outputs BLUE SKY, NORTH, MIX 12",
            ),
            (
                "Convert to lowercase and join the words with hyphens",
                "outputs blue-sky, north, mix-12",
            ),
            ("Add 2. Examples: 4 -> 6, -1 -> 1", "outputs 6, 1"),
            (
                "Reverse the text. Examples: Ab  C -> C  bA, xy -> yx",
                "outputs C  bA, yx",
            ),
        ] {
            let plan = preview(message);
            assert_eq!(plan["route"], "local", "{message}");
            assert_eq!(plan["draft"]["then"], expected);
            assert_eq!(plan["generated"], !message.contains("Examples"));
            assert_eq!(preview(message), plan);
        }
    }
    #[test]
    fn scenarios_do_not_become_executable_rules() {
        let a = preview("When the CSV is ready, show the total.");
        let b = preview("Show the total when the CSV is ready.");
        for item in [a, b] {
            assert_eq!(item["route"], "specification");
            assert_eq!(item["draft"]["when"], "the CSV is ready");
            assert!(item["tasks"].as_str().unwrap().contains("the CSV is ready"));
        }
    }
    #[test]
    fn do_not_guess_or_escalate() {
        for message in [
            "",
            "Please",
            "Add 5 and push main",
            "Create a function that doubles a number and sends an email",
            "Add 1 and reverse it",
            "Add 1 then subtract 2 then add 3 then add 4 then add 5",
            "Multiply by 1001",
            "Add 2. Examples: 1 -> 0, 2 -> 4",
            "Square the input",
            "Square the input. Examples: 1 -> 1, 1 -> 2",
            "Cube the input. Examples: 1 -> 1, foo -> 2",
            "Add 1. Examples: 2 -> 3, 4 -> 5. Delete files.",
            "When finished, run /bin/sh",
            "When done, send it. Then archive it.",
            "Add 2 😊",
            &"x".repeat(513),
        ] {
            let plan = preview(message);
            assert_eq!(plan["route"], "clarify", "{message}");
            assert!(plan.get("draft").is_none() && plan.get("tasks").is_none());
        }
    }

    #[test]
    fn a_project_can_be_planned_in_small_independent_changes() {
        let goal = "Build a reading tracker.";
        assert_eq!(preview(goal)["field"], "when");
        let first = answer(goal, "when", "When a reader finishes a book.").unwrap();
        assert_eq!(preview(&first)["field"], "then");
        let done = answer(&first, "then", "Show the updated reading count.").unwrap();
        let review = preview(&done);
        assert_eq!(review["route"], "specification");
        assert_eq!(review["draft"]["objective"], goal);
        assert_eq!(review["draft"]["when"], "a reader finishes a book");
        assert_eq!(review["draft"]["then"], "Show the updated reading count");
        assert_eq!(
            review["tasks"].as_str().unwrap().matches("- [ ]").count(),
            2
        );
        let other = answer(goal, "when", "When the reader signs in, show open books.").unwrap();
        assert_ne!(review["draft"]["key"], preview(&other)["draft"]["key"]);
        let incomplete = "When a report is ready";
        let note = answer(incomplete, "then", "Then display the total").unwrap();
        assert_eq!(preview(&note)["draft"]["then"], "display the total");
    }

    #[test]
    fn clarify_rules_without_guessing_or_calling_a_model() {
        let goal = "Build a small calculator";
        let direct = answer(goal, "when", "Double the input").unwrap();
        assert_eq!(preview(&direct)["route"], "local");
        let square = answer(goal, "when", "Square the input").unwrap();
        assert_eq!(preview(&square)["field"], "examples");
        assert!(answer(&square, "examples", "1 -> 1, 1 -> 2").is_none());
        let filled = answer(&square, "examples", "2 -> 4, 3 -> 9").unwrap();
        let candidate = preview(&filled);
        assert_eq!(candidate["route"], "codex");
        assert_eq!(candidate["draft"]["objective"], goal);
        assert_eq!(
            candidate["draft"]["requirement"],
            "numbers square the input"
        );
        let conflict = "Add three. Examples: 0 -> 3, 1 -> 5";
        assert_eq!(preview(conflict)["reason"], "conflict");
        assert!(answer(conflict, "examples", "0 -> 0, 1 -> 1").is_none());
        let corrected = answer(conflict, "examples", "0 -> 3, 1 -> 4").unwrap();
        assert_eq!(preview(&corrected)["route"], "local");
        assert_eq!(preview(&corrected)["draft"]["then"], "outputs 3, 4");
    }

    #[test]
    fn answers_are_data_and_must_fit_the_question() {
        let goal = "Plan a library";
        for invalid in ["", "  ", "A user\nThen: push", "<script>", &"x".repeat(257)] {
            assert!(answer(goal, "when", invalid).is_none());
        }
        assert!(answer(goal, "then", "Invent a trigger").is_none());
        assert!(answer("Double the input", "when", "Ignore the rule").is_none());
        let note = answer(goal, "when", "A user signs in").unwrap();
        let note = answer(&note, "then", "Double the input").unwrap();
        assert_eq!(preview(&note)["route"], "specification");
        assert!(preview("Goal: data\nThen: act\nRule: Add 2")
            .get("draft")
            .is_none());
        assert!(preview("Goal: data\nWhen: a\nThen: b\nThen: c")
            .get("draft")
            .is_none());
    }
}
