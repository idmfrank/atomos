//! One owner message in, one optional draft out. No writes, repository reads or provider.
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

pub(crate) fn preview(message: &str) -> Value {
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
}
