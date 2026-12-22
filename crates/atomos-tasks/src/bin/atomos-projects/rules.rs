//! Compile a small rule language. No prose or example is evaluated as code.
use super::super::{check, Result};
use atomos_spec::Draft;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::io::Write;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

pub(super) struct Program {
    pub files: BTreeMap<String, String>,
    pub examples: usize,
    pub pairs: Vec<(Value, Value)>,
    pub boundary: usize,
}

fn integer(s: &str) -> Result<i32> {
    let n = s.parse::<i32>()?;
    check((-1000000..=1000000).contains(&n) && n.to_string() == s)?;
    Ok(n)
}

fn examples(s: &str, prefix: &str, numeric: bool) -> Result<Vec<Value>> {
    let values = s.strip_prefix(prefix).ok_or("examples")?;
    let mut list = Vec::new();
    for v in values.split(',').map(str::trim) {
        check(!v.is_empty() && v.len() <= 64 && list.len() < 8)?;
        list.push(if numeric {
            json!(integer(v)?)
        } else {
            json!(v)
        });
    }
    Ok(list)
}

// Use a separate Rust oracle for additional boundary tests. Owner-supplied
// expectations stay independent, including when they contradict the rule.
pub(super) fn numbers(rule: &str, cases: &mut [i64]) -> Result<String> {
    if rule == "absolute value" {
        for v in cases {
            *v = v.abs();
        }
        return Ok("abs(value)".into());
    }
    let (op, arg) = rule.rsplit_once(' ').ok_or("operation")?;
    let n = i64::from(integer(arg)?);
    check((-1000..=1000).contains(&n))?;
    let source = match op {
        "add" => format!("value + {n}"),
        "subtract" => format!("value - {n}"),
        "multiply by" => format!("value * {n}"),
        "at least" => format!("max(value, {n})"),
        "at most" => format!("min(value, {n})"),
        _ => return Err("number rule".into()),
    };
    for v in cases {
        *v = match op {
            "add" => *v + n,
            "subtract" => *v - n,
            "multiply by" => *v * n,
            "at least" => (*v).max(n),
            "at most" => (*v).min(n),
            _ => unreachable!(),
        };
    }
    Ok(source)
}

pub(super) fn strings(rule: &str, cases: &mut [String]) -> Result<String> {
    let (code, transform): (&str, fn(&str) -> String) = match rule {
        "lowercase" => ("value.lower()", str::to_ascii_lowercase),
        "uppercase" => ("value.upper()", str::to_ascii_uppercase),
        "trim" => ("value.strip()", |s| s.trim().to_owned()),
        "collapse spaces" => ("' '.join(value.split())", |s| {
            s.split_whitespace().collect::<Vec<_>>().join(" ")
        }),
        "hyphenate" => ("'-'.join(value.split())", |s| {
            s.split_whitespace().collect::<Vec<_>>().join("-")
        }),
        "reverse" => ("value[::-1]", |s| s.chars().rev().collect()),
        _ => return Err("text rule".into()),
    };
    for s in cases {
        *s = transform(s);
    }
    Ok(code.into())
}

pub(super) fn compile(d: &Draft) -> Result<Program> {
    let (kind, steps) = d.requirement().split_once(' ').ok_or("rule")?;
    check(matches!(kind, "numbers" | "text"))?;
    let numeric = kind == "numbers";
    let mut pairs = approved(d, numeric)?;
    let count = pairs.len();
    let ints = [-1000000_i64, -1, 0, 1, 1000000];
    let words = ["", "  A  b ", "MiX-12", "a'b", "a    z"];
    let mut nums = ints;
    let mut texts = words.map(str::to_owned);
    let mut body = String::from("def apply(value):\n");
    for (i, rule) in steps.split(" then ").enumerate() {
        check(i < 4)?;
        let code = if numeric {
            numbers(rule, &mut nums)?
        } else {
            strings(rule, &mut texts)?
        };
        body.push_str(&format!("    value = {code}\n"));
    }
    body.push_str("    return value\n");
    if numeric {
        pairs.extend(
            ints.into_iter()
                .zip(nums)
                .map(|(x, y)| (json!(x), json!(y))),
        );
    } else {
        pairs.extend(
            words
                .into_iter()
                .zip(texts)
                .map(|(x, y)| (json!(x), json!(y))),
        );
    }
    suite(body, pairs, count)
}

pub(super) fn approved(d: &Draft, numeric: bool) -> Result<Vec<(Value, Value)>> {
    let (when, then) = d.criterion();
    let inputs = examples(when, "inputs ", numeric)?;
    let outputs = examples(then, "outputs ", numeric)?;
    let count = inputs.len();
    check(
        count == outputs.len()
            && count >= 2
            && (0..count).all(|i| !inputs[..i].contains(&inputs[i])),
    )?;
    Ok(inputs.into_iter().zip(outputs).collect())
}

pub(super) fn suite(body: String, pairs: Vec<(Value, Value)>, count: usize) -> Result<Program> {
    // Only integer and ASCII string literals, serialized by the encoder.
    let suite=format!("if __package__:\n    from . import apply\n\ncases = {}\nfailed = [i for i, (x, y) in enumerate(cases, 1) if apply(x) != y]\nif failed:\n    print('FAIL', failed[0])\n    raise SystemExit(failed[0])\nprint('PASS', len(cases))\n",serde_json::to_string(&pairs)?);
    Ok(Program {
        boundary: pairs.len() - count,
        files: BTreeMap::from([("__init__.py".into(), body), ("tests.py".into(), suite)]),
        examples: count,
        pairs,
    })
}

impl Program {
    // Execute only freshly generated bytes, never files from a checkout.
    // Keep examples out of process arguments, environment and diagnostics.
    pub fn test(&self) -> Result<Option<usize>> {
        let script = format!("{}\n{}", self.files["__init__.py"], self.files["tests.py"]);
        check(script.len() <= 4096)?;
        let mut child = Command::new("/usr/bin/python3")
            .args(["-I", "-S", "-B", "-"])
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let result = (|| -> Result<Option<usize>> {
            child
                .stdin
                .take()
                .ok_or("stdin")?
                .write_all(script.as_bytes())?;
            let until = Instant::now() + Duration::from_secs(2);
            while Instant::now() < until {
                if let Some(status) = child.try_wait()? {
                    use std::io::Read;
                    let mut output = String::new();
                    child
                        .stdout
                        .take()
                        .ok_or("stdout")?
                        .take(64)
                        .read_to_string(&mut output)?;
                    let count = self.pairs.len();
                    if status.success() {
                        check(output == format!("PASS {count}\n"))?;
                        return Ok(None);
                    }
                    let index = usize::try_from(status.code().ok_or("runner")?)?;
                    check(index > 0 && index <= count && output == format!("FAIL {index}\n"))?;
                    return Ok(Some(index));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            Err("runner timeout".into())
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program(rule: &str, inputs: &str, outputs: &str) -> Result<Program> {
        let d: Draft =
            serde_json::from_value(json!({"key":"transform","objective":"Convert values",
            "constraint":"Local only","requirement":rule,"when":format!("inputs {inputs}"),
            "then":format!("outputs {outputs}")}))?;
        compile(&d)
    }

    #[test]
    fn chained_rules() -> Result<()> {
        for (rule, x, y) in [
            (
                "numbers subtract 2 then absolute value then at most 7 then at least 1",
                "2, -12, 5",
                "1, 7, 3",
            ),
            ("numbers multiply by -2 then add 1", "0, 3", "1, -5"),
            (
                "text trim then collapse spaces then uppercase then reverse",
                "ab   cd, joe's",
                "DC BA, S'EOJ",
            ),
            (
                "text lowercase then hyphenate",
                "New  Branch, V2",
                "new-branch, v2",
            ),
        ] {
            assert_eq!(program(rule, x, y)?.test()?, None);
        }
        Ok(())
    }

    #[test]
    fn refuse_ambiguous_or_unsupported_rules() {
        for (rule, x, y) in [
            ("numbers add 1001", "0, 1", "1001, 1002"),
            ("numbers multiply by 01", "1, 2", "1, 2"),
            ("numbers add 1 then reverse", "1, 2", "2, 3"),
            ("numbers add 1", "1, 1", "2, 2"),
            ("numbers add 1", "2, 4", "3"),
            ("numbers add 1", "1, 1000001", "2, 0"),
            ("text reverse", "A, , B", "A, B"),
            ("text uppercase", "A", "A"),
            (
                "text reverse then trim then trim then trim then trim",
                "A, B",
                "A, B",
            ),
            ("text run command", "A, B", "A, B"),
        ] {
            assert!(program(rule, x, y).is_err());
        }
    }
}
