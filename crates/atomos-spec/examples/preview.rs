//! Development fixture only. Use a finite input file and an external timeout.
#![forbid(unsafe_code)]
use atomos_spec::{Draft, MAX_INPUT};
use std::io::{self, Read, Write};

fn main() {
    let mut bytes = Vec::new();
    let mut input = io::stdin().take((MAX_INPUT + 1) as u64);
    let draft = input
        .read_to_end(&mut bytes)
        .ok()
        .and_then(|_| Draft::parse(&bytes).ok());
    let Some(draft) = draft else {
        eprintln!("draft refused");
        std::process::exit(2);
    };
    if io::stdout().write_all(draft.preview().as_bytes()).is_err() {
        std::process::exit(1);
    }
}
