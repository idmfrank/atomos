//! Recover a bounded suffix of unchanged planning turns. Only the catalog can
//! construct a selection. A selection is not consent to contact a provider.
use super::*;

fn detour(text: &str) -> bool {
    if text.len() > 160 {
        return false;
    }
    let q = text
        .trim()
        .trim_end_matches(['?', '!', '.'])
        .to_ascii_lowercase();
    // Permit a single address before a comma. Never remove a sentence or
    // match a substring of a request that happens to mention status.
    let q = match q.split_once(',') {
        Some((name, tail))
            if !name.is_empty() && name.len() <= 32 && name.chars().all(char::is_alphanumeric) =>
        {
            tail.trim_start()
        }
        _ => &q,
    };
    let words = q.split_whitespace().collect::<Vec<_>>();
    if let ["what", "state" | "stage" | "phase", "is", "this" | "the" | "my", "project", "on" | "in", rest @ ..] =
        words.as_slice()
    {
        return matches!(
            rest,
            [] | ["and", "what" | "which", "are", "the", "tasks", "running"]
                | ["and", "what" | "which", "tasks", "are", "running"]
        );
    }
    matches!(
        q,
        "status"
            | "project status"
            | "task status"
            | "tasks"
            | "what is the project status"
            | "what is the status"
            | "what's the status"
            | "what is running"
            | "what's running"
            | "what's next"
            | "what is next"
            | "what should i do next"
            | "what's the project status"
            | "what are your tasks"
            | "what are the tasks"
            | "what tasks are running"
            | "what are you doing"
            | "what are you doing now"
            | "what are you actually doing"
            | "what are you actually doing now"
            | "what do you need from me"
            | "where did we leave off"
            | "i already told you"
            | "i already answered"
            | "i told you already"
    )
}

fn intact(event: &Value) -> bool {
    event["revision"] == 1 && event["text"].is_string() && event["forgotten"] == false
}

// Skip a prior browser exchange only as an intact pair. Neither the question
// nor the answer can become a source. Stop at any other kind of work.
fn previous(events: &[Value], mut end: usize) -> Option<usize> {
    while end > 0 {
        end -= 1;
        let e = &events[end];
        match e["kind"].as_str()? {
            "assignment" if e["operation"] == "check_catalog" => continue,
            "browser_answer" if intact(e) && end > 0 => {
                end -= 1;
                let owner = &events[end];
                if owner["kind"] != "message"
                    || !intact(owner)
                    || !owner["planning"].is_null()
                    || !detour(owner["text"].as_str()?)
                {
                    return None;
                }
            }
            "message" if intact(e) && e["actor"] == "owner" && e["planning"].is_object() => {
                if e["planning"]["route"] == "discussion" || !detour(e["text"].as_str()?) {
                    return Some(end);
                }
            }
            _ => return None,
        }
    }
    None
}

pub(in crate::work) struct Selection {
    pub pos: i64,
    pub earlier: Option<i64>,
    pub key: String,
    pub text: String,
    pub prompt: String,
}

pub(in crate::work) fn resolve(
    db: &Connection,
    id: &str,
    head: i64,
    page: &mut Value,
) -> Result<Option<Selection>> {
    let events = page["events"].as_array().ok_or("history")?;
    let Some(i) = previous(events, events.len()) else {
        return Ok(None);
    };
    let e = &events[i];
    let cursor = e["cursor"].as_str().ok_or("cursor")?;
    let pos = history::position(id, cursor, head)?;
    let mut text = e["text"].as_str().ok_or("source")?.to_owned();
    let mut earlier = None;
    let mut sources = vec![cursor.to_owned()];
    let plan = &e["planning"];
    let assisted = plan["route"] == "assisted";
    let eligible = assisted && matches!(plan["state"].as_str(), Some("needs_planner" | "sending"));
    if eligible {
        // A fresh request remains independent. Recover two pending fragments
        // only across a check, never across another goal, job or decision.
        if let Some(j) = previous(events, i) {
            let prior = &events[j];
            if j + 1 < i && prior["planning"]["state"] == "needs_planner" {
                let other = prior["cursor"].as_str().ok_or("cursor")?;
                earlier = Some(history::position(id, other, head)?);
                sources.insert(0, other.to_owned());
                text = format!("{} {text}", prior["text"].as_str().ok_or("source")?);
            }
        }
    }
    let resumed = pos != head || earlier.is_some();
    let prompt = if eligible {
        format!("{INSTRUCTIONS}{}", json!({"request":text}))
    } else {
        String::new()
    };
    let can_plan =
        eligible && planning::preview(&text)["route"] == "assisted" && prompt.len() <= 2048;
    if eligible && !can_plan {
        page["events"][i]["planning"]["state"] = json!("unavailable");
        if resumed {
            page["resume"] = json!(sources);
        }
        return Ok(None);
    }
    if resumed {
        // Rehydrate only the actionable item, since historical cards omit
        // proposals and reply targets. Stay inside the existing page budget.
        let full = outline(db, id, cursor, 1, e["text"].as_str().ok_or("source")?)?;
        let mut current = page.clone();
        current["events"][i]["planning"] = full;
        current["resume"] = json!(&sources);
        if serde_json::to_vec(&current)?.len() > history::PAGE_BYTES - 512 {
            return Ok(None);
        }
        *page = current;
    }
    if !can_plan {
        return Ok(None);
    }
    let key = if resumed {
        digest(&serde_json::to_vec(&(
            "resume-v1",
            id,
            head,
            &sources,
            workspace::trash_revision(db, id)?,
            INSTRUCTIONS,
            &text,
        ))?)
    } else {
        binding(db, id, &history::cursor(id, pos), 1, &text)?
    };
    Ok(Some(Selection {
        prompt,
        pos,
        earlier,
        key,
        text,
    }))
}

pub(super) fn link(db: &Connection, id: &str, pos: i64, earlier: i64) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS planner_context(
        project TEXT NOT NULL, position INTEGER NOT NULL, earlier INTEGER NOT NULL CHECK(earlier<position),
        PRIMARY KEY(project,position), UNIQUE(project,earlier),
        FOREIGN KEY(project,position) REFERENCES planner_claim(project,position),
        FOREIGN KEY(project,earlier) REFERENCES planning_turn(project,position)) STRICT;")?;
    db.execute(
        "INSERT INTO planner_context VALUES(?,?,?)",
        params![id, pos, earlier],
    )?;
    Ok(())
}

// Persist positions only. Reconstruct the same text when validating a saved
// plan. Withdrawal of either fragment removes dependent proposals.
pub(super) fn source(db: &Connection, id: &str, pos: i64, text: &str) -> Result<String> {
    if workspace::exists(db, "planner_context")? {
        let first: Option<String> = db
            .query_row(
                "SELECT body FROM planner_context c JOIN message_event m
         ON m.project=c.project AND m.position=c.earlier WHERE c.project=? AND c.position=?",
                params![id, pos],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(first) = first {
            return Ok(format!("{first} {text}"));
        }
    }
    Ok(text.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn do_not_cross_a_decision_or_a_partial_exchange() {
        let request = json!({"kind":"message","actor":"owner","revision":1,
            "text":"Plan a library","forgotten":false,"planning":{"route":"assisted"}});
        let status = json!({"kind":"message","actor":"owner","revision":1,
            "text":"What is the project status?","forgotten":false});
        let answer =
            json!({"kind":"browser_answer","revision":1,"text":"Ask again","forgotten":false});
        let mut events = vec![request, status, answer];
        assert_eq!(previous(&events, 3), Some(0));
        assert_eq!(previous(&events, 2), None);
        for change in [
            json!({"revision":2}),
            json!({"forgotten":true}),
            json!({"text":null}),
        ] {
            for index in 0..3 {
                let mut copy = events.clone();
                copy[index]
                    .as_object_mut()
                    .unwrap()
                    .extend(change.as_object().unwrap().clone());
                assert_eq!(previous(&copy, 3), None);
            }
        }
        events[1]["text"] = json!("What is the project status? Change the scope.");
        assert_eq!(previous(&events, 3), None);
        for boundary in [
            "change_saved",
            "commit_activity",
            "assignment",
            "forgotten",
            "corrected",
        ] {
            events[1] = json!({"kind":boundary});
            assert_eq!(previous(&events, 2), None);
        }
    }
}
