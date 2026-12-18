//! Incremental, model-bound variant of the extended replay profile.
//! A terminal event alone is insufficient. Require a complete HTTP body.
use super::{DecodeDiagnostics, DecodeError, ExtendedDecoded, ExtendedTerminal, Frame, State, Terminal, MAX_WIRE};

pub struct Stream {
    frame: Frame,
    state: State,
    bytes: usize,
    failed: bool,
}

impl Stream {
    pub fn new(model: &'static str) -> Self {
        let mut state = State::new(true, true);
        state.expected_model = Some(model);
        Self {
            frame: Frame::default(),
            state,
            bytes: 0,
            failed: model.is_empty(),
        }
    }

    /// Fixed synthetic probe only. Existing replay and transport profiles stay strict.
    pub fn plan_probe() -> Self {
        let mut stream = Self::new("gpt-6.3-astra");
        stream.state.probe_notes = Some(0);
        stream
    }

    /// Only the caller's digest and count may leave the decoder on completion.
    pub fn finish_probe(self, digest: impl FnOnce(&str) -> [u8; 32])
        -> Result<(ExtendedDecoded, [u8; 32], u8), DecodeError>
    {
        let count = self.state.probe_notes.ok_or(DecodeError::Protocol)?;
        let response = self.state.response.clone();
        let result = self.finish()?;
        Ok((result, digest(&response), count))
    }

    /// Last validated stage and bounded labels for the most recent event.
    /// Includes no response content, identifiers or usage.
    pub fn diagnostics(&self) -> DecodeDiagnostics {
        self.state.diagnostics()
    }

    /// Feed arbitrary HTTP data fragments. A rejected stream stays rejected.
    pub fn push(&mut self, data: &[u8]) -> Result<(), DecodeError> {
        if self.failed {
            return Err(DecodeError::Protocol);
        }
        self.failed = true;
        if data.len() > MAX_WIRE - self.bytes {
            return Err(DecodeError::Limit);
        }
        self.bytes += data.len();
        for byte in data {
            self.frame.byte(*byte, &mut self.state)?;
        }
        self.failed = false;
        Ok(())
    }

    pub fn finish(self) -> Result<ExtendedDecoded, DecodeError> {
        if self.failed
            || !self.frame.line.is_empty()
            || self.frame.has_data
            || self.frame.name.is_some()
        {
            return Err(DecodeError::Framing);
        }
        let state = self.state;
        let terminal = match state.terminal.ok_or(DecodeError::MissingTerminal)? {
            Terminal::Completed(u) if state.refusal => ExtendedTerminal::Refused(u),
            Terminal::Completed(u) => ExtendedTerminal::Completed(u),
            Terminal::Failed(f, usage) => ExtendedTerminal::Failed(f, usage),
        };
        let text = if matches!(terminal, ExtendedTerminal::Completed(_)) {
            state.text
        } else {
            String::new()
        };
        Ok(ExtendedDecoded { text, terminal })
    }
}
