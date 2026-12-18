//! Cold-path decoder. Accept a bounded response on stdin. Never print provider text.
#![forbid(unsafe_code)]

use atomos_core::responses::{stream::Stream, DecodeDiagnostics, DecodeError, ExtendedTerminal};
use sha2::{Digest, Sha256};
use std::io::{self, Read};

// Only fixed error classes and parser state cross the process boundary.
fn rejection(error: DecodeError, d: DecodeDiagnostics) -> String {
    let reason = match error {
        DecodeError::Io => "io",
        DecodeError::Limit => "limit",
        DecodeError::Framing => "framing",
        DecodeError::Json => "json",
        DecodeError::Protocol => "protocol",
        DecodeError::Unsupported => "unsupported",
        DecodeError::MissingTerminal => "missing_terminal",
        DecodeError::Usage => "usage",
        DecodeError::Cancelled => "cancelled",
    };
    format!(
        "invalid {reason} {} {} {} {}",
        d.stage, d.event_class, d.item_class, d.validated_events
    )
}

#[cfg(test)]
fn decode(reader: impl Read) -> Result<String, String> {
    decode_mode(reader, false)
}

fn decode_mode(reader: impl Read, probe: bool) -> Result<String, String> {
    let mut stream = if probe {
        Stream::plan_probe()
    } else {
        Stream::new("gpt-6.3-astra")
    };
    let mut bytes = Vec::new();
    reader
        .take(262145)
        .read_to_end(&mut bytes)
        .map_err(|_| rejection(DecodeError::Io, stream.diagnostics()))?;
    stream
        .push(&bytes)
        .map_err(|e| rejection(e, stream.diagnostics()))?;
    let state = stream.diagnostics();
    let mut proof = String::new();
    let result = if probe {
        let (result, id, notes) = stream
            .finish_probe(|s| Sha256::digest(s.as_bytes()).into())
            .map_err(|e| rejection(e, state))?;
        if matches!(result.terminal, ExtendedTerminal::Completed(_)) {
            use std::fmt::Write;
            write!(proof, " {notes} ").unwrap();
            for b in id {
                write!(proof, "{b:02x}").unwrap();
            }
        }
        result
    } else {
        stream.finish().map_err(|e| rejection(e, state))?
    };
    let (outcome, u) = match result.terminal {
        ExtendedTerminal::Failed(_, None) => return Ok("failed".into()),
        ExtendedTerminal::Failed(_, Some(u)) => ("failed", u),
        ExtendedTerminal::Refused(u) => ("refused", u),
        ExtendedTerminal::Completed(u) if result.text == "5" => ("matched", u),
        ExtendedTerminal::Completed(u) => ("mismatch", u),
    };
    Ok(format!(
        "{outcome} {} {} {} {}{proof}",
        u.input, u.output, u.cached_input, u.reasoning_output
    ))
}

fn observe(reader: impl Read) -> Result<String, String> {
    let mut bytes = Vec::new();
    reader
        .take(262145)
        .read_to_end(&mut bytes)
        .map_err(|_| rejection(DecodeError::Io, Stream::plan_probe().diagnostics()))?;
    let (u, id, count) = Stream::observe_answer(&bytes, |s| Sha256::digest(s.as_bytes()).into())
        .map_err(|(e, d)| rejection(e, d))?;
    let mut proof = String::new();
    for b in id {
        use std::fmt::Write;
        write!(proof, "{b:02x}").unwrap();
    }
    Ok(format!(
        "observed {} {} {} {} {count} {proof}",
        u.input, u.output, u.cached_input, u.reasoning_output
    ))
}

fn sdk_answer(reader: impl Read) -> Result<String, String> {
    let mut record = Vec::new();
    reader
        .take(32769)
        .read_to_end(&mut record)
        .map_err(|_| "invalid sdk")?;
    let (matched, u, id, notes) =
        atomos_core::responses::answer::verify(&record).map_err(|_| "invalid sdk")?;
    let outcome = if matched { "matched" } else { "mismatch" };
    Ok(format!(
        "{outcome} {} {} {} {} {notes} {:x}",
        u.input,
        u.output,
        u.cached_input,
        u.reasoning_output,
        Sha256::digest(id.as_bytes())
    ))
}

fn main() {
    let result = match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [arg] if arg == "--sdk-answer" => sdk_answer(io::stdin().lock()),
        [] => decode_mode(io::stdin().lock(), false),
        [arg] if arg == "--plan-probe" => decode_mode(io::stdin().lock(), true),
        [arg] if arg == "--observe-answer" => observe(io::stdin().lock()),
        _ => std::process::exit(2),
    };
    match result {
        Ok(record) => println!("{record}"),
        Err(record) => {
            println!("{record}");
            std::process::exit(1);
        }
    }
}

#[test]
fn only_a_complete_response_can_release_counts() {
    let s = concat!(include_str!("../../fixtures/qualification.sse"), "\n");
    assert_eq!(decode(s.as_bytes()).unwrap(), "matched 35 12 10 4");
    let other = s.replace("\"5\"", "\"private\"");
    assert_eq!(decode(other.as_bytes()).unwrap(), "mismatch 35 12 10 4");
    assert!(decode(&s.as_bytes()[..s.len() / 2]).is_err());
    assert!(decode(s.replace("6.3-astra", "other").as_bytes()).is_err());
    assert!(decode(&vec![b' '; 262145][..]).is_err());
}

#[test]
fn failures_only_report_categories_and_progress() {
    let s = concat!(include_str!("../../fixtures/qualification.sse"), "\n");
    assert_eq!(
        decode(s.replace("6.3-astra", "private").as_bytes()).unwrap_err(),
        "invalid protocol initial response.created none 0"
    );
    assert_eq!(
        decode(
            s.replace("\"total_tokens\":47", "\"total_tokens\":0")
                .as_bytes()
        )
        .unwrap_err(),
        "invalid usage item_done response.completed none 8"
    );
    let prefix = s
        .split("data: {\"type\":\"response.completed\"")
        .next()
        .unwrap();
    assert_eq!(
        decode(prefix.as_bytes()).unwrap_err(),
        "invalid missing_terminal item_done response.output_item.done message 8"
    );
    assert_eq!(
        decode(b"data: private\n\n".as_slice()).unwrap_err(),
        "invalid json initial unparsed none 0"
    );
}

#[test]
fn supplemental_metadata_is_scoped_and_cannot_supply_any_evidence() {
    let ordinary = concat!(include_str!("../../fixtures/qualification.sse"), "\n");
    let mut frames: Vec<_> = ordinary
        .trim_end()
        .split("\n\n")
        .map(str::to_owned)
        .collect();
    for n in (5..frames.len()).rev() {
        frames[n] = frames[n].replace(
            &format!("\"sequence_number\":{n}"),
            &format!("\"sequence_number\":{}", n + 1),
        );
    }
    let extra = r#"data: {"type":"response.output_text.metadata","sequence_number":5,"item_id":"msg_test","output_index":0,"content_index":0,"metadata":null}"#;
    frames.insert(5, extra.to_string());
    let wire = frames.join("\n\n") + "\n\n";
    assert_eq!(
        decode(wire.as_bytes()).unwrap_err(),
        "invalid unsupported part other none 5"
    );
    let evidence = decode_mode(wire.as_bytes(), true).unwrap();
    assert_eq!(
        evidence,
        format!("matched 35 12 10 4 1 {:x}", Sha256::digest(b"resp_test"))
    );
    for altered in [
        wire.replace(extra, &extra.replace("msg_test", "wrong")),
        wire.replace(
            extra,
            &extra.replace(
                "response.output_text.metadata",
                "response.function_call_arguments.delta",
            ),
        ),
        wire.replace(extra, &extra.replace("metadata\":null", "delta\":\"5\"")),
        wire.replace(extra, &extra.replace("metadata\":null", "error\":{}")),
        wire.replace(extra, &extra.replace("metadata\":null", "usage\":null")),
        wire.replace("\"sequence_number\":5", "\"sequence_number\":2"),
        wire.replace("\"total_tokens\":47", "\"total_tokens\":46"),
        wire.replace("\"store\":false", "\"store\":true"),
        wire.replace("\"delta\":\"5\"", "\"delta\":\"4\""),
        wire.replace("response.completed", "response.missing"),
        wire.replacen("resp_test", "wrong", 1),
        wire.clone() + extra + "\n\n",
    ] {
        assert!(decode_mode(altered.as_bytes(), true).is_err());
    }
}
