# Provider access

## Purpose

Let a project use an eligible AI service within owner limits while retaining continuity and local control.

## ADDED Requirements

### Requirement: Separate conversation identity from provider state

AtomOS SHALL own the project history and mediate authentication, capabilities, context, streaming, cancellation, proposed actions and usage through a replaceable adapter. It SHALL keep unsupported capabilities unavailable.

#### Scenario: Replace an expired session
- **WHEN** the provider handle is lost or the owner selects another authorized adapter
- **THEN** the project keeps its identity and prior attribution, and only a bounded authorized context can be sent after checking destination and account

#### Scenario: Provider is unavailable
- **WHEN** no eligible adapter is connected
- **THEN** authorized local history, search and independent local work remain available and no fallback request is made

### Requirement: Respect the owner's usage controls

AtomOS SHALL enforce applicable provider and owner limits across projects sharing an account. It SHALL keep inference disabled if the spending boundary cannot be enforced. It SHALL NOT automatically buy credits, consume paid fallback, use a reset entitlement or switch accounts.

#### Scenario: Shared allowance exhausted
- **WHEN** an applicable limit is reached during a task
- **THEN** the affected task checkpoints, releases its execution slot and displays why it is waiting while new requests in the exhausted scope stop

#### Scenario: Limit status is uncertain
- **WHEN** a reset is predicted but fresh availability cannot be confirmed
- **THEN** the task remains paused with a recheck option and no speculative inference is sent

#### Scenario: Confirmed recovery after restart
- **WHEN** capacity is confirmed again and the task, scope, policy and completed effects have been reconciled
- **THEN** an eligible task resumes automatically at its first unfinished safe step without repeating completed effects or reviving cancelled work

#### Scenario: Interrupted attempt has unknown usage
- **WHEN** a request may have been sent and no completion was received
- **THEN** the reservation survives restart and no blind retry or inferred refund occurs

### Requirement: Isolate project provider simulations

The offline adapter SHALL restrict a turn to a reviewed owner revision, label simulated suggestions and keep their delivery separate from accounting and execution.

#### Scenario: Capacity returns after an unsent checkpoint
- **WHEN** an eligible synthetic recheck arrives for a project with queued unsent work
- **THEN** at most one current reviewed turn resumes with a durable hold and cancelled, revoked or stale turns cannot start

#### Scenario: Capacity returns after a possible send
- **WHEN** usage was limited during delivery and a later check reports available capacity
- **THEN** the earlier reservation remains unresolved and the possible send is never repeated

#### Scenario: An input is withdrawn
- **WHEN** an owner corrects or forgets a source before or after the simulated reply
- **THEN** the old reply is unavailable in history and search while its accounting survives

#### Scenario: A second project claims capacity
- **WHEN** a simulated account pause or outstanding hold exists after restart
- **THEN** a new submission in another project cannot clear it or switch adapters implicitly

#### Scenario: Cancellation precedes completion
- **WHEN** a complete response arrives after cancellation
- **THEN** usage may be recorded for separate reconciliation but no suggestion appears and cancellation remains final

#### Scenario: A stream proposes an operation
- **WHEN** a text-only turn encounters a tool event or incomplete response
- **THEN** it records interruption without delivering text, invoking an operation or releasing unknown usage

### Requirement: Separate an owner completion check from project inference

The standalone owner check SHALL bind a new decision to the original account, closed history, one fixed synthetic request and a cumulative budget. It SHALL preserve prior attempts and confer no project authority.

#### Scenario: Standalone recovery after a streamed usage limit
- **WHEN** a matching sealed SDK rejection reports an exhausted allowance
- **THEN** the original attempt stays closed and only a new bounded owner decision after independent capacity checks can authorize a separate qualification

#### Scenario: Catalog succeeds without a send decision

- **WHEN** the model appears in the selected account catalog and the owner declines the challenge
- **THEN** no prompt is sent and project inference remains disabled

#### Scenario: Completed response without a request header

- **WHEN** the validated answer and usage match but the server provides no request reference
- **THEN** the check reports completion separately and leaves request verification false

#### Scenario: Lost acknowledgement of a consumed check

- **WHEN** the same account has a consumed decision without a receipt after restart
- **THEN** the reservation remains unresolved and the check cannot dispatch again

#### Scenario: A completed answer includes an unfamiliar intermediate event

- **WHEN** an independently approved check finds a matching fixed answer, identity and usage despite a rejected intermediate event
- **THEN** it may report terminal evidence from the same bytes while preserving stream rejection, full usage hold and zero delivery authority

#### Scenario: A supplemental frame attempts to change the answer

- **WHEN** an opaque frame conflicts with required identity, output, tool restrictions or usage
- **THEN** no terminal match is reported and no additional request is sent

#### Scenario: A provider failure precedes a later stream event

- **WHEN** the SDK encounters an explicit failure followed by another event in the same response
- **THEN** the check retains only bounded diagnostic labels for the first failure and cannot deliver an answer, retry or unlock another request

#### Scenario: A harmless notice appears inside a text part

- **WHEN** the SDK receives a bounded inert extension among consistent text events
- **THEN** the plan adapter can verify the normalized final answer and counts without replaying the stream through the legacy decoder

#### Scenario: A validated keepalive arrives outside the text part

- **WHEN** a sequenced keepalive arrives between creation and completion
- **THEN** the SDK receives the keepalive and the adapter counts it against the same four-notice bound as inert extensions
- **AND** it cannot supply answer text, usage, a new identity or tool authority

#### Scenario: SDK events are consumed from the original stream

- **WHEN** a plan response contains one or more text deltas
- **THEN** the SDK receives the original stream and its events must agree with the wire, with all text deltas matching the explicit terminal message
- **AND** a mismatch withholds completion and usage even when the final response alone looks valid

#### Scenario: The SDK decodes supplemental metadata

- **WHEN** a sequenced keepalive or an inert notice inside the text part carries additional attributes including nested metadata or annotations
- **THEN** the SDK receives the original event and the outcome, answer and usage match the same notice without those attributes
- **AND** the verifier and receipt receive no attribute contents
- **AND** duplicate keys, oversized frames, conflicting identities, direct output claims and tool or usage conflicts still prevent acceptance

#### Scenario: Metadata cannot replace evidence

- **WHEN** an extra attribute contains apparent answer text or usage but the required SDK evidence is missing
- **THEN** the adapter withholds confirmation and retains the unresolved reservation without another request

#### Scenario: A metadata check rejects a notice

- **WHEN** an inadmissible notice fails the position, count, name format, restricted category or direct conflict check
- **THEN** the receipt can distinguish the failed check using a fixed code without copying the event name, payload or provider identifiers
- **AND** an older metadata rejection stays closed with its original code, observation if present and reservation

#### Scenario: Optional SDK observation differs from local acceptance

- **WHEN** diagnostic mode observes the expected text in a completed event but local verification rejects the response
- **THEN** the same request yields a fixed SDK observation and a separate rejection with unconfirmed completion and retained usage
- **AND** no extra transport call, raw response storage or additional approval is created
- **AND** a prior receipt without the observation remains readable and unchanged

#### Scenario: A terminal message masks missing evidence

- **WHEN** the SDK can assemble a response despite a missing or repeated output item boundary
- **THEN** the plan check withholds completion and reported usage without trying another reader

#### Scenario: A stream fails during plan verification

- **WHEN** framing, SDK processing, answer policy or the local verifier rejects a plan stream
- **THEN** the receipt preserves the first recognized provider failure or a fixed rejection code without exposing payloads, exception details or provider identifiers
- **AND** recovering an earlier receipt does not invent a code or release the reservation

#### Scenario: The terminal response contradicts SDK events

- **WHEN** the terminal output conflicts with text, identity, tool restrictions or reported usage
- **THEN** no completion is confirmed and no alternate reader or request is attempted

#### Scenario: The SDK stops at a completion marker

- **WHEN** the SDK reports completion but independent verification finds invalid trailing bytes
- **THEN** the check withholds the answer and preserves unresolved usage

#### Scenario: The required previous observation is absent or inconsistent

- **WHEN** an owner requests the SDK qualification without the complete matching chain of closed receipts
- **THEN** the utility stops before account discovery or inference and leaves prior decisions intact

#### Scenario: Preview a native answer check after a closed recovery rejection

- **WHEN** the owner inspects the unused native answer decision after the exact authenticated recovery rejection
- **THEN** the utility displays the fixed proposal and cumulative limits locally without a challenge, grant renewal, model discovery or send authority

#### Scenario: Check one answer using SDK events

- **WHEN** the owner confirms included capacity and separately approves the unchanged native answer proposal
- **THEN** the utility consumes one new intent before the SDK request and never reopens it after rejection, interruption or a lost reply

#### Scenario: Inspect a final response decision offline

- **WHEN** the sealed history ends in the exact closed native rejection without a diagnosis
- **THEN** the local preview shows the unchanged proposal and cumulative limits without granting authority or contacting the provider
- **AND** a missing, diagnosed, interrupted or different native result blocks discovery and dispatch

#### Scenario: A separate final response review follows the preview

- **WHEN** the owner confirms included capacity and approves a fresh challenge against unchanged sealed history
- **THEN** the utility consumes a distinct intent before a single SDK request
- **AND** a rejection, lost reply or missing receipt never reopens any decision

#### Scenario: Inspect the metadata compatibility decision

- **WHEN** the complete sealed history ends in the exact closed generic metadata rejection
- **THEN** the owner can inspect the unchanged proposal and cumulative limits offline without renewal, discovery, a challenge or any authority to send
- **AND** a missing or different receipt, including a refined metadata diagnosis, blocks discovery and dispatch

#### Scenario: Approve one metadata compatibility check

- **WHEN** the owner confirms included capacity and supplies a fresh approval against unchanged history
- **THEN** the utility consumes a separate intent before one fixed SDK request
- **AND** a lost receipt, rejection or interruption never reopens that intent or any previous decision

#### Scenario: Inspect an SDK snapshot decision offline

- **WHEN** the sealed history ends in the exact closed metadata field rejection
- **THEN** the owner can preview the unchanged proposal and cumulative limits without discovery, renewal, a challenge or send authority
- **AND** missing evidence or a different diagnosis prevents discovery and dispatch

#### Scenario: Approve a single SDK snapshot request

- **WHEN** the owner confirms included capacity and supplies a fresh snapshot approval against unchanged history
- **THEN** the utility consumes a separate intent before one request and preserves all earlier reservations
- **AND** rejection, interruption and a lost acknowledgement cannot reopen any decision

#### Scenario: Preview one SDK diagnostic qualification offline

- **WHEN** the sealed history ends with the original closed snapshot payload rejection without an SDK observation
- **THEN** the owner can inspect the fixed prompt, prior holds and cumulative limits without account traffic, challenge or send authority
- **AND** a missing or different receipt, existing observation or missing required review flag blocks discovery and dispatch

#### Scenario: Diagnose one SDK response without retry

- **WHEN** the owner confirms included capacity and approves the unchanged request with diagnostics required
- **THEN** a separate intent is consumed before one dispatch and the observation and verification use the same stream
- **AND** a completed SDK answer with rejected evidence preserves unknown usage and the reservation
- **AND** a lost receipt, interruption or rejection cannot authorize another request

#### Scenario: Inspect the end-to-end decision offline

- **WHEN** the authenticated history ends in the diagnostic that saw the expected answer but rejected the metadata payload
- **THEN** the owner can inspect the unchanged proposal, required diagnostics and aggregate limits without renewal, discovery, a challenge or send authority
- **AND** missing evidence, a different observation or rejection, and absent mandatory flags prevent account traffic

#### Scenario: Confirm one end-to-end answer and recover the receipt

- **WHEN** the owner confirms included capacity and approves the unchanged request against the sealed history
- **THEN** a separate intent is consumed before one dispatch and earlier reservations remain intact
- **AND** the recovered receipt distinguishes the SDK observation, answer confirmation, reported usage and HTTP correlation
- **AND** a missing acknowledgement retains the full reservation and no result permits replay

#### Scenario: A separate SDK review follows a matching rejection

- **WHEN** the original owner approves one fixed SDK request against unchanged sealed history and cumulative limits
- **THEN** the utility records a new consumed intent before dispatch, preserves previous reservations and prevents any follow-up request even after a lost acknowledgement

### Requirement: Isolate offline SDK conversation tests

The optional SDK evaluation SHALL process only the selected owner message through the official client and an in-memory transport. It SHALL preserve simulation labels, usage holds and delivery state across browser and worker lifetimes.

#### Scenario: Send one selected message
- **WHEN** the authenticated owner submits an eligible SDK simulation
- **THEN** the catalog records admission before dispatch, sends only the reviewed single-message body and stores the validated synthetic reply and usage together
- **AND** a later read returns the simulated attribution without another SDK request

#### Scenario: No valid SDK completion
- **WHEN** the SDK worker is unavailable, the reply fails validation or the final write is lost
- **THEN** the original hold remains and neither a duplicate message nor legacy replay creates a replacement reply

#### Scenario: Idle worker
- **WHEN** the SDK worker exits after an idle period
- **THEN** reading a project requires no running provider and only a new eligible SDK submission can activate the worker

### Requirement: Deliver queued offline SDK tests independently

The catalog SHALL commit an accepted test with its owner message and permit only one worker to claim the selected project’s unsent test. A read, reconnect or duplicate submission SHALL NOT authorize another delivery.

#### Scenario: Close the browser after acceptance
- **WHEN** the page closes after admission and the queue worker starts later
- **THEN** the worker rechecks the project, selected revision, reviewed request and shared allowance before claiming
- **AND** the catalog remains available during the SDK exchange and exposes the saved result on reconnect

#### Scenario: Admission is interrupted
- **WHEN** recording the queue event fails
- **THEN** neither the owner post nor the new turn commits

#### Scenario: Unsent work becomes ineligible
- **WHEN** usage pauses before claim
- **THEN** the unsent test waits without dispatch or usage until an eligible recheck
- **AND** cancellation, revocation or a changed source prevents that delivery

#### Scenario: Claim survives worker loss
- **WHEN** a worker exits after claiming a test but before recording its result
- **THEN** the next worker records an interruption, preserves the hold and never sends the test again

### Requirement: Review one browser message outside the web service

The optional browser build SHALL permit local preparation of one short sample in a bound Git project. The owner process SHALL require a confirmed prior SDK result, unchanged history, included capacity attestation and fresh approval of the exact message and limits. It SHALL NOT forward other messages, tools or repository content.

#### Scenario: Prepare without disclosure
- **WHEN** the owner saves a sample and closes the browser
- **THEN** the project retains one selection and no web or queue process can send it to a provider

#### Scenario: Deliver an approved reply
- **WHEN** the owner approves the unchanged sample and the SDK returns a complete consistent answer with reported usage
- **THEN** the owner process records the receipt and saves one unverified suggestion visible after reconnect

#### Scenario: Interrupted or changed selection
- **WHEN** the selection changes before claim or an approved operation loses its receipt
- **THEN** the system blocks stale dispatch or redelivery and preserves any consumed reservation

### Requirement: Authorize bounded browser conversation

The system SHALL require a separate explicit owner decision for one project after the confirmed browser check. It SHALL accept at most 32 explicit sends over at most four hours, retain unknown reservations and keep provider tokens outside the browser.

#### Scenario: Follow up within an approved session

- **WHEN** the owner chooses the live send action in the authorized project
- **THEN** the sender includes only that post and at most two preceding complete live exchanges from this session and saves a confirmed answer as unverified text

#### Scenario: Reconnect or repeat a submission

- **WHEN** the owner reloads or repeats a saved submission
- **THEN** the project retains one selection and the sender performs no additional request for it

#### Scenario: Stop or expire

- **WHEN** the session is stopped, expired or exhausted
- **THEN** no further message can be claimed and a previously claimed request may settle once

#### Scenario: Pause or lose delivery evidence

- **WHEN** the provider reports a usage limit or delivery becomes uncertain
- **THEN** the sender stops without retry or paid fallback, requires fresh approval after capacity returns and blocks ambiguous delivery until reconciled

### Requirement: Manage a project session in the browser

An explicitly enabled private entry SHALL allow the authenticated owner to unlock, review, approve and stop a bounded session without a foreground terminal. It SHALL separate unlock material from messages and keep provider tokens in the owner process.

#### Scenario: Review without provider access

- **WHEN** the owner submits a vault passphrase and count through the dedicated form
- **THEN** the owner process checks local history and displays a time-limited decision without sending any prompt

#### Scenario: Cancel or change login

- **WHEN** the review expires, is cancelled or a different login presents the decision
- **THEN** the decision cannot start a session

#### Scenario: Start and stop from the project

- **WHEN** the owner confirms the current review and sends a message
- **THEN** the existing project session limits apply and stopping prevents any later claim even when turns remain

### Requirement: Resume bounded project context

A workspace grant SHALL bind one project and at most two recent completed live exchanges from that project across sessions. All projects SHALL share one account journal.

#### Scenario: Return to the first project
- **WHEN** the owner sends in another project and then approves a new session in the first
- **THEN** only the first project supplies context and earlier usage remains counted
