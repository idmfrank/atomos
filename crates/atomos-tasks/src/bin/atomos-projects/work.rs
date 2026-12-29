//! Typed project work. The web client cannot supply commands, filesystem
//! locations, Git options, provider instructions or outside destinations.
use super::{
    acquire, browser, changes, check,
    execution::{self, Job},
    history, key, open, repository, space, workspace, Result,
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[path = "assisted.rs"]
pub(crate) mod assisted;
#[path = "implementation.rs"]
pub(super) mod implementation;
#[path = "inspect.rs"]
mod inspect;
#[path = "queue.rs"]
mod queue;

// Use the panel's read model under the caller's existing catalog lock.
// Exclude evidence, acceptance text, job labels and inbox content.
#[cfg(feature = "private-discovery")]
pub(super) fn project_progress(db: &Connection, id: &str) -> Result<crate::progress::Progress> {
    use crate::progress::{Activity, Progress, Task, MAX_ROWS};
    let mut view = Progress {
        project_id: id.to_owned(),
        tasks: vec![],
        activity: vec![],
        requests: vec![],
    };
    for offset in (0..MAX_ROWS).step_by(16) {
        let page = queue::read(db, id, offset as u32)?;
        for item in page["items"].as_array().ok_or("items")? {
            let state = item["state"].as_str().ok_or("state")?.to_owned();
            let kind = item["kind"].as_str().ok_or("kind")?;
            if kind == "request" {
                check(state == "requested")?;
                view.requests.push(crate::progress::Pending {
                    title: item["label"].as_str().ok_or("title")?.to_owned(),
                    position: item["position"].as_u64().ok_or("position")?,
                });
            } else if kind == "step" {
                view.tasks.push(Task {
                    plan: item["plan"].as_str().ok_or("plan")?.parse()?,
                    number: item["number"].as_u64().ok_or("number")?.try_into()?,
                    title: item["label"].as_str().ok_or("title")?.to_owned(),
                    state,
                });
            } else {
                view.activity.push(Activity {
                    kind: kind.to_owned(),
                    state,
                });
            }
        }
        if page["more"] == false {
            check(view.valid())?;
            return Ok(view);
        }
    }
    Err("queue limit".into())
}

fn version(db: &Connection) -> Result<i64> {
    Ok(db.query_row("PRAGMA user_version", [], |r| r.get(0))?)
}

pub(super) fn enabled(db: &Connection, anchor: &str) -> Result<bool> {
    if version(db)?!=6 || !db.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='workspace_scope')",[],|r|r.get::<_,bool>(0))? {return Ok(false);}
    Ok(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM workspace_scope WHERE anchor=?)",
        [anchor],
        |r| r.get(0),
    )?)
}

// Local maintenance command only. Existing chat catalogs do not opt in by updating the binary.
pub(super) fn enable(db: &mut Connection, root: &Path, anchor: &str) -> Result<Value> {
    open(db, anchor)?;
    check(version(db)? == 6 && browser::state(db, anchor)? == "answered")?;
    space(root)?;
    let tx = db.transaction()?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS workspace_scope(
        slot INTEGER PRIMARY KEY CHECK(slot=1),anchor TEXT NOT NULL REFERENCES project(id)) STRICT;
        CREATE TABLE IF NOT EXISTS workspace_job(
        project TEXT NOT NULL,token TEXT PRIMARY KEY,
        FOREIGN KEY(project,token) REFERENCES assignment(project,token)) STRICT;",
    )?;
    tx.execute(
        "INSERT INTO workspace_scope VALUES(1,?) ON CONFLICT(slot) DO NOTHING",
        [anchor],
    )?;
    check(enabled(&tx, anchor)?)?;
    history::commit(tx)?;
    Ok(json!({"state":"workspace_work_enabled"}))
}

pub(super) fn check_empty_base(
    db: &Connection,
    root: &Path,
    id: &str,
    checkout: &Path,
) -> Result<()> {
    let anchor: String = db.query_row("SELECT anchor FROM workspace_scope", [], |r| r.get(0))?;
    check(enabled(db, &anchor)? && checkout == root.join(id).join("checkout"))?;
    workspace::member(db, &anchor, id)
}

pub(super) fn audit(db: &Connection, root: &Path, id: &str, commit: &str) -> Result<String> {
    let checkout = PathBuf::from(db.query_row(
        "SELECT checkout FROM project WHERE id=?",
        [id],
        |r| r.get::<_, String>(0),
    )?);
    check(checkout == root.join(id).join("checkout"))?;
    let current = inspect::read(db, id, &checkout, 0, None)?;
    check(current["commit"] == commit)?;
    Ok(current["coverage"].to_string())
}

// One independent worker. Never drain another installation's queue, schedules
// or legacy jobs, even when they use the same catalog.
pub(super) fn step(anchor: &str) -> Result<bool> {
    let (_lock, root, mut db, history) = acquire(false, false, true)?;
    check(history && enabled(&db, anchor)?)?;
    #[cfg(feature = "conversation-build")]
    {
        use implementation::commit::program::conversation::utility;
        if let Some((project, task)) = utility::next(&db, anchor)? {
            drop(db);
            drop(_lock);
            utility::step(anchor, project, task)?;
            return Ok(true);
        }
    }
    if assisted::clarification::delegated::step(&mut db, &root, anchor)? {
        return Ok(true);
    }
    if implementation::proposal::expire(&mut db)? {
        return Ok(true);
    }
    if implementation::commit::revision::step(&mut db, &root, anchor)? {
        return Ok(true);
    }
    if implementation::commit::collection::step(&mut db, &root, anchor, None)? {
        return Ok(true);
    }
    if implementation::commit::step(&mut db, &root, anchor)? {
        return Ok(true);
    }
    let ready = db
        .query_row(
            "SELECT a.project,a.token FROM assignment a
        JOIN workspace_job w USING(project,token)
        WHERE a.state IN ('queued','running') ORDER BY a.rowid LIMIT 1",
            [],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((id, task)) = ready else {
        return Ok(false);
    };
    workspace::member(&db, anchor, &id)?;
    execution::dispatch(&mut db, &root, id, task, false)
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Action {
    PlanRevision {
        commit: String,
        key: String,
    },
    ReviseApplication {
        target: String,
    },
    BuildCollection {
        source: String,
        target: String,
    },
    LinkGithub {
        ticket: String,
    },
    OpenPreview {
        commit: String,
        part: usize,
    },
    TestedFiles {
        commit: String,
        slot: Option<usize>,
        part: Option<usize>,
    },
    ReviewPreview {
        scope: Option<String>,
        publish: Option<String>,
        commit: String,
        decision: String,
        note: String,
    },
    TaskQueue {
        offset: u32,
    },
    #[cfg(feature = "conversation-build")]
    ReviseProgram {
        target: String,
    },
    #[cfg(feature = "conversation-build")]
    UtilityPreview {
        task: String,
    },
    DocumentPreview {
        task: String,
    },
    PlanPreview {
        task: String,
    },
    Inspect {
        offset: usize,
    },
    Read {
        commit: String,
        path: String,
    },
    Note {
        key: String,
        text: String,
    },
    PlanReply {
        review: assisted::clarification::Review,
        key: String,
        text: String,
    },
    PublishGuide {
        task: String,
        target: Option<String>,
    },
    TaskGuide {
        task: String,
    },
    DesignTasks {
        source: i64,
        saved: String,
        target: Option<String>,
    },
    BuildTasks {
        source: i64,
        saved: String,
        target: Option<String>,
    },
    SaveTasks {
        review: assisted::clarification::Review,
    },
    Answer {
        key: String,
        source: String,
        source_revision: i64,
        field: String,
        text: String,
    },
    Outline {
        source: String,
        source_revision: i64,
    },
    Save {
        change: String,
        expected: i64,
        source: String,
        source_revision: i64,
        draft: atomos_spec::Draft,
    },
    Draft {
        change: String,
    },
    Review {
        change: String,
    },
    Assign {
        change: String,
        target: String,
    },
    Verify {
        change: String,
    },
    CommitPlan {
        change: String,
    },
    CommitAssign {
        change: String,
        target: String,
    },
    Plan {
        change: String,
    },
    EditSources {},
    EditPreview {
        change: String,
        previous: String,
        ai: bool,
    },
    Edit {
        change: String,
        previous: String,
        target: String,
        epoch: i64,
        grant: Option<String>,
    },
    VerifyEdit {
        task: String,
    },
    ProposalPreview {
        change: String,
    },
    Propose {
        change: String,
        target: String,
        epoch: i64,
        grant: String,
    },
    VerifyProposal {
        change: String,
    },
    Implement {
        change: String,
        target: String,
        epoch: i64,
    },
    VerifyImplementation {
        change: String,
    },
    Audit {
        task: String,
        commit: String,
    },
    Check {
        task: String,
    },
    Status {
        task: String,
    },
    Cancel {
        task: String,
    },
}

pub(super) fn apply(
    db: &mut Connection,
    root: &Path,
    anchor: &str,
    id: &str,
    action: Action,
) -> Result<Value> {
    use changes::Action as Change;
    if let Action::Status { task } | Action::Cancel { task } = &action {
        key(task)?;
        check(db.query_row(
            "SELECT EXISTS(SELECT 1 FROM workspace_job WHERE project=? AND token=?)",
            params![id, task],
            |r| r.get(0),
        )?)?;
        let operation = if matches!(action, Action::Cancel { .. }) {
            execution::Action::Cancel {}
        } else {
            execution::Action::Status {}
        };
        return execution::apply(db, root, id, task, operation);
    }
    if open(db, id)?["hosted"] == true {
        return match action {
            Action::Note { key, text } => post_turn(db, root, id, key, text),
            Action::PlanReply { review, key, text } => {
                assisted::clarification::answer(db, root, id, &review, key, text)
            }
            Action::SaveTasks { review } => assisted::clarification::save(db, root, id, &review),
            Action::TaskQueue { offset } => queue::read(db, id, offset),
            _ => Err("requires reviewed hosted task".into()),
        };
    }
    let checkout = PathBuf::from(db.query_row(
        "SELECT checkout FROM project WHERE id=?",
        [id],
        |r| r.get::<_, String>(0),
    )?);
    check(checkout == root.join(id).join("checkout"))?;
    match action {
        Action::PlanRevision { commit, key } => {
            let rev = implementation::commit::revision::status(db, id)?.ok_or("revision")?;
            let (oid, _, _) =
                implementation::commit::collection::saved(db, id)?.ok_or("application")?;
            check(rev["state"] == "needs_planner" && oid == commit)?;
            implementation::commit::collection::checked(db, root, anchor, id, &oid)?;
            check(crate::dialog::describe(db, id)?["phase"] == "closed")?;
            let (decision, note) =
                implementation::commit::records::preview::verdict(db, id, &oid)?.ok_or("review")?;
            check(decision == "changes")?;
            let text = format!(
                "Review application feedback for build {}. {note}",
                oid.get(..12).ok_or("commit")?
            );
            check(!db.query_row(
                "SELECT EXISTS(SELECT 1 FROM message_event WHERE project=? AND body=?)",
                params![id, text],
                |r| r.get::<_, bool>(0),
            )?)?;
            post_turn(db, root, id, key, text)
        }
        Action::ReviseApplication { target } => {
            implementation::commit::revision::assign(db, root, anchor, id, &target)
        }
        Action::BuildCollection { source, target } => {
            implementation::commit::collection::assign(db, root, anchor, id, &source, &target)
        }
        Action::LinkGithub { ticket } => {
            implementation::commit::github::connect(db, root, &checkout, id, &ticket)
        }
        Action::OpenPreview { commit, part } => {
            implementation::commit::records::preview::load(db, root, anchor, id, &commit, part)
        }
        Action::TestedFiles { commit, slot, part } => {
            implementation::commit::records::preview::files(
                db, root, anchor, id, &commit, slot, part,
            )
        }
        Action::ReviewPreview {
            scope,
            publish,
            commit,
            decision,
            note,
        } => implementation::commit::records::preview::review(
            db,
            root,
            anchor,
            id,
            implementation::commit::records::preview::Decision {
                commit: &commit,
                decision: &decision,
                note: &note,
                publish: publish.as_deref(),
                scope: scope.as_deref(),
            },
        ),
        Action::TaskQueue { offset } => queue::read(db, id, offset),
        #[cfg(feature = "conversation-build")]
        Action::ReviseProgram { target } => {
            implementation::commit::program::conversation::update::assign(
                db, root, anchor, id, &target,
            )
        }
        #[cfg(feature = "conversation-build")]
        Action::UtilityPreview { task } => {
            let offer = implementation::commit::program::conversation::utility::offer(
                db, root, anchor, id,
            )?;
            check(offer["task"] == task)?;
            Ok(offer)
        }
        Action::DocumentPreview { task } => {
            implementation::commit::document_preview(db, root, anchor, id, &task)
        }
        Action::PlanPreview { task } => {
            let (_, selection) = planning_page(
                db,
                id,
                history::Action::Page {
                    before: None,
                    after: None,
                    query: None,
                },
            )?;
            let choice = selection.ok_or("no selection")?;
            check(choice.key == task && assisted::worker::record(db, id, choice.pos)?.is_none())?;
            Ok(json!({"task":task,"prompt":choice.prompt}))
        }
        Action::Inspect { offset } => inspect::read(db, id, &checkout, offset, None),
        Action::Read { commit, path } => inspect::read(db, id, &checkout, 0, Some((commit, path))),
        Action::PlanReply { review, key, text } => {
            assisted::clarification::answer(db, root, id, &review, key, text)
        }
        Action::PublishGuide { task, target } => {
            check(crate::dialog::describe(db, id)?["phase"] == "closed")?;
            implementation::commit::guide_delivery::review(db, root, anchor, id, &task, target)
        }
        Action::TaskGuide { task } => implementation::commit::task_execution::guide(db, id, &task),
        Action::DesignTasks {
            source,
            saved,
            target,
        } => implementation::commit::records::assign(db, root, anchor, id, source, &saved, target),
        Action::BuildTasks {
            source,
            saved,
            target,
        } => implementation::commit::application::assign(
            db, root, anchor, id, source, &saved, target,
        ),
        Action::SaveTasks { review } => assisted::clarification::save(db, root, id, &review),
        Action::Note { key, text } => post_turn(db, root, id, key, text),
        Action::Outline {
            source,
            source_revision,
        } => {
            let text = owner_note(db, root, id, source.clone(), source_revision)?;
            assisted::outline(db, id, &source, source_revision, &text)
        }
        Action::Answer {
            key,
            source,
            source_revision,
            field,
            text,
        } => {
            let original = owner_note(db, root, id, source, source_revision)?;
            let Some(note) = implementation::planning::answer(&original, &field, &text) else {
                return Ok(json!({"state":"revise"}));
            };
            let mut receipt = post_turn(db, root, id, key, note.clone())?;
            receipt["text"] = json!(note);
            Ok(receipt)
        }
        Action::Save {
            change,
            expected,
            source,
            source_revision,
            draft,
        } => changes::apply(
            db,
            root,
            id,
            &change,
            Change::Save {
                expected,
                source,
                source_revision,
                draft,
            },
        ),
        Action::Draft { change } => changes::apply(db, root, id, &change, Change::Get),
        Action::Review { change } => changes::apply(db, root, id, &change, Change::Review),
        Action::Verify { change } => changes::verified_files(db, id, &change, &checkout),
        Action::Assign { change, target } => {
            // One explicit owner instruction binds both decisions to the exact
            // review. An interrupted approval by itself never schedules work.
            let task = super::digest(
                format!("workspace-publish/{anchor}/{id}/{change}/{target}").as_bytes(),
            )[..32]
                .to_owned();
            if db.query_row(
                "SELECT EXISTS(SELECT 1 FROM workspace_job WHERE project=? AND token=?)",
                params![id, task],
                |r| r.get(0),
            )? {
                return execution::apply(db, root, id, &task, execution::Action::Status {});
            }
            let review = changes::apply(db, root, id, &change, Change::Review)?;
            check(review["target"] == target)?;
            if review["record"]["state"] == "draft" {
                changes::apply(
                    db,
                    root,
                    id,
                    &change,
                    Change::Decide {
                        target,
                        approve: true,
                    },
                )?;
            }
            let approved = changes::apply(db, root, id, &change, Change::Review)?;
            let publication = approved["publication"].as_str().ok_or("stale")?.to_owned();
            space(root)?;
            execution::submit(
                db,
                root,
                id,
                &task,
                Job::PublishChange {
                    change,
                    publication,
                    simulate_notice: false,
                },
                true,
            )
        }
        Action::EditSources {} => implementation::edit::sources(db, id),
        Action::EditPreview {
            change,
            previous,
            ai,
        } => implementation::edit::preview(db, id, &change, &checkout, &previous, ai),
        Action::Edit {
            change,
            previous,
            target,
            epoch,
            grant,
        } => implementation::edit::assign(db, root, id, change, previous, target, epoch, grant),
        Action::VerifyEdit { task } => implementation::edit::verify(db, id, &checkout, &task),
        Action::CommitPlan { change } => {
            implementation::commit::assign(db, root, anchor, id, &change, None)
        }
        Action::CommitAssign { change, target } => {
            implementation::commit::assign(db, root, anchor, id, &change, Some(&target))
        }
        Action::Plan { change } => implementation::preview(db, id, &change, &checkout),
        Action::ProposalPreview { change } => {
            implementation::proposal::preview(db, id, &change, &checkout)
        }
        Action::Propose {
            change,
            target,
            epoch,
            grant,
        } => implementation::proposal::send(db, root, id, change, target, epoch, grant),
        Action::VerifyProposal { change } => {
            implementation::verify(db, id, &change, &checkout, true)
        }
        Action::Implement {
            change,
            target,
            epoch,
        } => implementation::assign(db, root, id, change, target, epoch),
        Action::VerifyImplementation { change } => {
            implementation::verify(db, id, &change, &checkout, false)
        }
        Action::Audit { task, commit } => {
            key(&task)?;
            space(root)?;
            check(inspect::base(db, id, &checkout)?.1 == commit && commit != "unborn")?;
            execution::submit(db, root, id, &task, Job::AuditSpecs { commit }, true)
        }
        Action::Check { task } => {
            key(&task)?;
            space(root)?;
            execution::submit(db, root, id, &task, Job::CheckCatalog {}, true)
        }
        _ => Err("operation".into()),
    }
}

fn owner_note(
    db: &mut Connection,
    root: &Path,
    id: &str,
    source: String,
    source_revision: i64,
) -> Result<String> {
    let page = history::apply(
        db,
        root,
        id,
        history::Action::Entry {
            cursor: source.clone(),
        },
    )?;
    let event = &page["events"][0];
    check(
        event["cursor"] == source
            && event["kind"] == "message"
            && event["actor"] == "owner"
            && event["revision"] == source_revision,
    )?;
    Ok(event["text"].as_str().ok_or("withdrawn")?.to_owned())
}

// Keep only provenance. No copy of owner text, generated questions or provider
// traffic. Old catalogs remain readable until the first local planning turn.
fn post_turn(
    db: &mut Connection,
    root: &Path,
    id: &str,
    key: String,
    text: String,
) -> Result<Value> {
    post_checked(db, root, id, key, text, |_, _| Ok(()))
}

pub(super) fn post_checked(
    db: &mut Connection,
    root: &Path,
    id: &str,
    key: String,
    text: String,
    inserted: impl FnOnce(&Connection, i64) -> Result<()>,
) -> Result<Value> {
    let head = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    history::write(
        db,
        root,
        id,
        head,
        history::Action::Post { key, text },
        |tx, pos| {
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS planning_turn(
            project TEXT NOT NULL, position INTEGER NOT NULL,
            PRIMARY KEY(project,position),
            FOREIGN KEY(project,position) REFERENCES message_event(project,position)
        ) STRICT;",
            )?;
            tx.execute(
                "INSERT INTO planning_turn(project,position) VALUES(?,?)",
                params![id, pos],
            )?;
            inserted(tx, pos)
        },
    )
}

pub(super) fn thread(db: &Connection, id: &str, action: history::Action) -> Result<Value> {
    Ok(planning_page(db, id, action)?.0)
}

fn plans_for_source(db: &Connection, id: &str, pos: i64) -> Result<bool> {
    if workspace::exists(db, "commit_job")?
        && db.query_row(
            "SELECT EXISTS(SELECT 1 FROM commit_job WHERE project=?)",
            [id],
            |r| r.get::<_, bool>(0),
        )?
    {
        return Ok(true);
    }
    for (table, column) in [("planner_claim", "position"), ("project_plan", "source")] {
        if workspace::exists(db, table)?
            && db.query_row(
                &format!("SELECT EXISTS(SELECT 1 FROM {table} WHERE project=? AND {column}=?)"),
                params![id, pos],
                |r| r.get::<_, bool>(0),
            )?
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn planning_page(
    db: &Connection,
    id: &str,
    action: history::Action,
) -> Result<(Value, Option<assisted::resume::Selection>)> {
    let latest = matches!(
        action,
        history::Action::Page {
            after: None,
            before: None,
            query: None
        }
    );
    let head = db.query_row(
        "SELECT max(position) FROM history WHERE project=?",
        [id],
        |r| r.get(0),
    )?;
    let turns = workspace::exists(db, "planning_turn")?;
    let plans = workspace::exists(db, "project_plan")?;
    let mut page = history::page(db, id, head, action, |pos, event| {
        if plans
            && event["kind"] == "message"
            && event["revision"] == 1
            && event["text"].is_string()
        {
            if let Some(view) = assisted::clarification::at(db, id, pos, pos == head)? {
                event["planning"] = view;
                return Ok(());
            }
        }
        if turns
            && event["kind"] == "message"
            && event["revision"] == 1
            && db.query_row(
                "SELECT EXISTS(SELECT 1 FROM planning_turn WHERE project=? AND position=?)",
                params![id, pos],
                |r| r.get::<_, bool>(0),
            )?
        {
            if let Some(text) = event["text"].as_str() {
                if workspace::exists(db,"collection_step")? && db.query_row(
                 "SELECT EXISTS(SELECT 1 FROM collection_step s JOIN commit_job j USING(task) WHERE j.project=? AND s.source=?)",
                 params![id,pos],|r|r.get::<_,bool>(0))? {return Ok(())}
                // Reconstruct local prompts from the exact source. Never infer
                // an answer, approval or send from adjacent history.
                let mut plan = assisted::outline(db, id, &history::cursor(id, pos), 1, text)?;
                if latest && pos == head && !plans_for_source(db, id, pos)? {
                    if let Some(local) =
                        implementation::commit::collection::offer(db, id, pos, text)
                    {
                        plan = local;
                    }
                }
                if pos != head && plan["route"] != "clarify" {
                    plan = if plan["route"] == "assisted" {
                        json!({"route":"assisted","state":plan["state"]})
                    } else {
                        json!({"route":plan["route"]})
                    };
                }
                event["planning"] = plan;
            }
        }
        Ok(())
    })?;
    // Counts come from this project, independently of the visible history page.
    // Saved tasks are a plan, never proof that anything ran.
    let saved: i64 = if workspace::exists(db, "planned_task")? {
        db.query_row(
            "SELECT count(*) FROM planned_task WHERE project=?",
            [id],
            |r| r.get(0),
        )?
    } else {
        0
    };
    let waiting: i64 = if workspace::exists(db, "commit_job")? {
        db.query_row(
            "SELECT count(*) FROM commit_job WHERE project=? AND state='waiting'",
            [id],
            |r| r.get(0),
        )?
    } else {
        0
    };
    let github = implementation::commit::github::status(db, id)?;
    let mut progress = json!({"saved_tasks":saved,"waiting_builds":waiting,"github_linked":github["linked"],"github":github});
    if workspace::exists(db, "preview_check")? {
        let checked: i64 = db.query_row(
            "SELECT count(*) FROM preview_check WHERE project=?",
            [id],
            |r| r.get(0),
        )?;
        progress["checked_tasks"] = json!(checked);
    }
    if workspace::exists(db, "preview_check")? || workspace::exists(db, "collection_step")? {
        progress["preview"] = implementation::commit::records::preview::summary(db, id)?;
    }
    if workspace::exists(db, "commit_job")? {
        implementation::commit::task_execution::progress(db, id, &mut progress)?;
        let latest: Option<String> = db
            .query_row(
                "SELECT state FROM commit_job WHERE project=? ORDER BY rowid DESC LIMIT 1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(state) = latest {
            progress["last_build"] = json!(state);
        }
    }
    if latest && waiting == 1 {
        if let Some(task) = db.query_row(
            "SELECT task FROM commit_job WHERE project=? AND state='waiting' AND change_key GLOB 'records:*' AND instr(prompt,?)=1",
            params![id, implementation::commit::records::documents::HEADER], |row| row.get::<_,String>(0)).optional()? {
            progress["writing_task"] = json!(task);
        }
    }
    if workspace::exists(db, "collection_step")? {
        let (n,done):(i64,i64)=db.query_row("SELECT count(*),count(CASE WHEN j.state='committed' THEN 1 END) FROM collection_step s JOIN commit_job j USING(task) WHERE j.project=?",[id],|r|Ok((r.get(0)?,r.get(1)?)))?;
        if n > 0 {
            progress["saved_tasks"] = json!(saved + n);
            progress["checked_tasks"] =
                json!(done + progress["checked_tasks"].as_i64().unwrap_or(0));
        }
    }
    if let Some(rev) = implementation::commit::revision::status(db, id)? {
        if rev["state"] != "accepted" && rev["task"].is_number() {
            progress["checked_tasks"] = json!(progress["checked_tasks"]
                .as_i64()
                .unwrap_or(0)
                .saturating_sub(1)
                .max(0));
        }
        progress["revision"] = rev;
    }
    page["progress"] = progress;
    page["work_pending"] = json!(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM assignment JOIN workspace_job USING(project,token)
         WHERE project=? AND state IN ('queued','running'))",
        [id],
        |r| r.get::<_, bool>(0)
    )?);
    let selection = if latest
        && turns
        && page["events"]
            .as_array()
            .and_then(|e| e.last())
            .map_or(true, |e| e["planning"]["route"] != "collection")
    {
        assisted::resume::resolve(db, id, head, &mut page)?
    } else {
        None
    };
    if let Some(choice) = &selection {
        if assisted::worker::record(db, id, choice.pos)?.is_none() {
            page["planning_task"] = json!(choice.key);
        }
    }
    Ok((page, selection))
}
