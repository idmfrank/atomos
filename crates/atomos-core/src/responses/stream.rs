//! Incremental, model-bound variant of the extended replay profile.
//! A terminal event alone is insufficient. Require a complete HTTP body.
use super::{
    DecodeDiagnostics, DecodeError, ExtendedDecoded, ExtendedTerminal, Frame, State, Terminal,
    MAX_WIRE,
};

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

    /// One fixed observation. No model text or reusable decoder escapes.
    pub fn observe_answer(
        data: &[u8],
        digest: impl FnOnce(&str) -> [u8; 32],
    ) -> Result<(crate::broker::Usage, [u8; 32], u8), (DecodeError, DecodeDiagnostics)> {
        let mut stream = Self::new("gpt-6.3-astra");
        stream.state.observation = Some(0);
        stream.push(data).map_err(|e| (e, stream.diagnostics()))?;
        let d = stream.diagnostics();
        let count = stream.state.observation.unwrap_or_default();
        let response = stream.state.response.clone();
        let result = stream.finish().map_err(|e| (e, d))?;
        match result.terminal {
            ExtendedTerminal::Completed(u) if result.text == "5" => {
                Ok((u, digest(&response), count))
            }
            _ => Err((DecodeError::Protocol, d)),
        }
    }

    /// Only the caller's digest and count may leave the decoder on completion.
    pub fn finish_probe(
        self,
        digest: impl FnOnce(&str) -> [u8; 32],
    ) -> Result<(ExtendedDecoded, [u8; 32], u8), DecodeError> {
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

impl State {
    // A sequenced extension cannot contribute a transition, text, usage or
    // completion. Reject conflicts with known fields even in this observation.
    pub(super) fn observe_extension(
        &mut self,
        kind: &str,
        v: &serde_json::Value,
    ) -> super::Result<()> {
        use super::{number, require, string, Stage};
        let count = self.observation.ok_or(DecodeError::Unsupported)?;
        let reserved = |s: &str| {
            s.split(['.', '_', '-']).any(|word| {
                matches!(
                    word,
                    "error"
                        | "failed"
                        | "failure"
                        | "cancelled"
                        | "canceled"
                        | "incomplete"
                        | "refusal"
                        | "tool"
                        | "call"
                        | "function"
                        | "mcp"
                        | "shell"
                        | "search"
                        | "computer"
                        | "interpreter"
                        | "arguments"
                        | "completed"
                        | "usage"
                        | "delta"
                        | "done"
                )
            })
        };
        self.event_class = "extension_name";
        if self.stage == Stage::Initial
            || count >= 32
            || kind.is_empty()
            || kind.len() > 128
            || !kind.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.' | b'-')
            })
            || reserved(kind)
        {
            return Err(DecodeError::Unsupported);
        }
        self.event_class = "extension_payload";
        for key in v.as_object().ok_or(DecodeError::Protocol)?.keys() {
            if reserved(key)
                || matches!(
                    key.as_str(),
                    "response"
                        | "item"
                        | "part"
                        | "text"
                        | "output"
                        | "content"
                        | "status"
                        | "model"
                        | "tools"
                        | "action"
                )
            {
                return Err(DecodeError::Unsupported);
            }
        }
        self.event_class = "extension_identity";
        if v.get("response_id").is_some() {
            require(string(v, "response_id")? == self.response)?;
        }
        if v.get("item_id").is_some() {
            let name = string(v, "item_id")?;
            require(
                !name.is_empty()
                    && (name == self.item || self.reasoning_id.as_deref() == Some(name)),
            )?;
        }
        if v.get("output_index").is_some() {
            require(
                number(v, "output_index")?
                    == if self.stage == Stage::Reasoning {
                        0
                    } else {
                        self.output_index()
                    },
            )?;
        }
        if v.get("content_index").is_some() {
            require(number(v, "content_index")? == 0)?;
        }
        self.event_class = "other";
        self.observation = Some(count + 1);
        Ok(())
    }
}
