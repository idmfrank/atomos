# Replay a provider turn in a project

This optional command tests a provider change in the [local conversation](project-history.md). It works with disposable data only. No socket, account connection, inference, model process, credential or tool call is involved. All returned suggestions are simulated. A fixed reply tests the delivery path and tells you nothing about model quality.

## Try the fixture

Use the [offline build](resource-budget.md#project-provider-checks) and a fresh [private catalog](git-projects.md). Initialize it, create a project and enable history with that build. Back up the stopped catalog before upgrading. Run `{"op":"enable_replay"}` once through stdin in the catalog directory. This moves schema 1 to 2 and rotates the recovery guard. Only the replay-enabled build can open this upgraded catalog. Repeating enable preserves turns, holds and pauses. Do not point this experiment at a working installation.

Post the synthetic owner message “Reply with only the digit for 2 + 3.” using [post](project-history.md#actions). Use the returned project ID, original cursor and revision below. Replace PROJECT and PROJECT:2 as appropriate. Generate a different random 32-character lowercase hex key for every new turn. Save the selection privately for reconnect.

```json
{
  "op": "replay",
  "id": "PROJECT",
  "action": {
    "kind": "review",
    "selection": {
      "key": "11111111111111111111111111111111",
      "source": "PROJECT:2",
      "revision": 1,
      "route": "openai"
    }
  }
}
```

Review the exact synthetic request locally. Only the selected current owner text enters the request body. Project identity, revision, route, synthetic account and key bind the preview. The review digest detects changes and grants no real authority. Keep previews out of logs.

Use the same envelope for the next actions. Send one request per process through EOF. The [integration tests](../scripts/test-project-replay.py) show the complete sequence.

| Action kind | Other fields in action | Expected behavior |
| --- | --- | --- |
| `begin` | Unchanged `selection`, returned `review`, fixture `access` of `eligible` | Record the possible send and any hold before returning pending. |
| `status` | Turn `key` | Read current state after a lost response. No new submission. |
| `finish` | Turn `key`, `outcome` of `complete` | Deliver at most one simulated suggestion. Report fixture usage separately. |
| `cancel` | Turn `key` | Stop delivery while pending. A late complete fixture can still report usage. |
| `settle` | Turn `key` | Simulate a separate accounting decision for a reported result. No allowance is replenished. |
| `recheck` | Fixture `access` | Update the shared synthetic account pause. This cannot clear a hold, undo revocation on a pending turn or resume work. |

Read the same conversation with `page` or `resume`. Instance events mark progress. Suggestions carry provider, original source and revision, `simulated: true` and `verified: false`. The OpenAI fixture always supplies the digit 5 for a complete stream, even if given other text. Choose `substitute` in a fresh selection to review the deterministic second adapter. Each process starts without a provider session. Neither adapter can select the other.

## What the checks establish

- The [adapter](../crates/atomos-tasks/src/bin/atomos-projects/replay.rs) builds a text-only request preview. The OpenAI path passes a [fixed stream](../crates/atomos-provider/fixtures/qualification.sse) through the existing Rust decoder in small chunks. See [Responses streaming](https://developers.openai.com/api/docs/guides/streaming-responses). The command accepts no external response text, tools, provider handles, account identifiers, endpoints or request overrides.
- Use `truncated`, `tool`, `changed_account` or `limit` instead of `complete` to exercise interruption. Invalid streams and unknown usage retain the hold. Reported counts are simulated and do not establish remaining capacity. A failed database commit leaves the prior state in place. Inspect status before proceeding.
- Access can also be `unknown`, `exhausted`, `unavailable`, `changed_account` or `revoked`. An OpenAI preflight failure pauses new OpenAI turns across this catalog. A new submission claiming eligibility cannot clear it. Only an explicit eligible recheck clears the preflight pause. A separately reviewed substitute remains local. No automatic fallback or retry exists.
- A change to the source before completion suppresses delivery. Correcting or forgetting a source clears derived reply text and digests, including search results. Owners can forget a suggestion directly. They cannot rewrite it or use it as the next owner input. Accounting remains independent.

Keep the catalog and guard together under the [recovery procedure](project-history.md#recovery). Reconcile all later holds, cancellations and deletions before any restore. This simulation never opens or modifies real qualification journals. Real authorization, independent settlement evidence, usage availability, multi-installation coordination, streaming compatibility and unattended recovery remain [release gates](provider-feasibility.md#before-a-live-integration).
