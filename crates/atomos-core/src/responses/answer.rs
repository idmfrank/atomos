//! Final policy for a single SDK answer. No stream grammar or provider session.
use super::{id, json, number, require, string, text_ok, usage, DecodeError};
use crate::broker::Usage;

/// Verify the reduced SDK record. The caller may expose only a hash of the
/// response identity, a match flag and bounded counts.
pub fn verify(data: &[u8]) -> Result<(bool, Usage, String, u64), DecodeError> {
    if data.len() > 32768 {
        return Err(DecodeError::Limit);
    }
    let record = json(data)?;
    require(record.as_object().is_some_and(|m| m.len() == 12))?;
    let response = id(string(&record, "response_id")?)?;
    let message = id(string(&record, "message_id")?)?;
    require(response == string(&record, "created_id")?)?;
    require(message == string(&record, "item_id")?)?;
    require(string(&record, "model")? == "gpt-6.3-astra")?;
    require(string(&record, "status")? == "completed")?;
    require(string(&record, "role")? == "assistant")?;
    require(string(&record, "kind")? == "output_text")?;
    let text = string(&record, "text")?;
    require(text_ok(text) && !text.is_empty() && text == string(&record, "streamed_text")?)?;
    let notes = number(&record, "supplemental_events")?;
    require(notes <= 4)?;
    let counts = record.get("usage").ok_or(DecodeError::Usage)?;
    let u = usage(counts)?;
    if u.input == 0
        || u.output == 0
        || counts
            .pointer("/input_tokens_details/cache_write_tokens")
            .is_some_and(|v| v.as_u64() != Some(0))
    {
        return Err(DecodeError::Usage);
    }
    Ok((text == "5", u, response.to_owned(), notes))
}

#[cfg(test)]
mod tests {
    use super::*;
    const RECORD: &str = r#"{"response_id":"r","created_id":"r","message_id":"m","item_id":"m","model":"gpt-6.3-astra","status":"completed","role":"assistant","kind":"output_text","text":"5","streamed_text":"5","supplemental_events":1,"usage":{"input_tokens":4,"output_tokens":2,"total_tokens":6,"input_tokens_details":{"cached_tokens":1},"output_tokens_details":{"reasoning_tokens":0}}}"#;

    #[test]
    fn only_the_fixed_complete_record_releases_usage() {
        let (matched, u, _, notes) = verify(RECORD.as_bytes()).unwrap();
        assert!(matched);
        assert_eq!((u.input, u.output, notes), (4, 2, 1));
        assert!(
            !verify(RECORD.replace("\"5\"", "\"4\"").as_bytes())
                .unwrap()
                .0
        );
        for (old, new) in [
            ("gpt-6.3-astra", "other"),
            ("completed", "failed"),
            ("assistant", "user"),
            ("output_text", "tool"),
            ("total_tokens\":6", "total_tokens\":5"),
            ("cached_tokens\":1", "cached_tokens\":5"),
            ("reasoning_tokens\":0", "reasoning_tokens\":3"),
            ("supplemental_events\":1", "supplemental_events\":5"),
            ("{\"response_id\"", "{\"extra\":0,\"response_id\""),
            ("{\"response_id\"", "{\"response_id\":\"r\",\"response_id\""),
            ("\"r\"", "\"other\""),
            ("\"m\"", "\"other\""),
            ("\"5\"", "\"4\""),
        ] {
            assert!(
                verify(RECORD.replacen(old, new, 1).as_bytes()).is_err(),
                "{old}"
            );
        }
        assert!(verify(&vec![b' '; 32769]).is_err());
    }
}
