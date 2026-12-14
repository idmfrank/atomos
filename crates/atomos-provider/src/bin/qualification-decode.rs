//! Cold-path decoder. Accept a bounded response on stdin. Never print provider text.
#![forbid(unsafe_code)]

use atomos_core::responses::{stream::Stream, ExtendedTerminal};
use std::io::{self, Read};

fn decode(reader: impl Read) -> Option<String> {
    let mut stream = Stream::new("gpt-6.3-astra");
    let mut bytes = Vec::new();
    reader.take(262145).read_to_end(&mut bytes).ok()?;
    stream.push(&bytes).ok()?;
    let result = stream.finish().ok()?;
    let (outcome, u) = match result.terminal {
        ExtendedTerminal::Failed(_, None) => return Some("failed".into()),
        ExtendedTerminal::Failed(_, Some(u)) => ("failed", u),
        ExtendedTerminal::Refused(u) => ("refused", u),
        ExtendedTerminal::Completed(u) if result.text == "5" => ("matched", u),
        ExtendedTerminal::Completed(u) => ("mismatch", u),
    };
    Some(format!(
        "{outcome} {} {} {} {}",
        u.input, u.output, u.cached_input, u.reasoning_output
    ))
}

fn main() {
    match decode(io::stdin().lock()) {
        Some(record) => println!("{record}"),
        None => std::process::exit(1),
    }
}

#[test]
fn only_a_complete_response_can_release_counts() {
    let s = concat!(include_str!("../../fixtures/qualification.sse"), "\n");
    assert_eq!(decode(s.as_bytes()).unwrap(), "matched 35 12 10 4");
    let other = s.replace("\"5\"", "\"private\"");
    assert_eq!(decode(other.as_bytes()).unwrap(), "mismatch 35 12 10 4");
    assert!(decode(&s.as_bytes()[..s.len() / 2]).is_none());
    assert!(decode(s.replace("6.3-astra", "other").as_bytes()).is_none());
    assert!(decode(&vec![b' '; 262145][..]).is_none());
}
