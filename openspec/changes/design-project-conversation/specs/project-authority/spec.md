# Project authority

## Purpose

Enable autonomous work on an assigned repository and host while keeping effects within explicit authority.

## ADDED Requirements

### Requirement: Enforce standing authority at the point of action

AtomOS SHALL execute assigned operations within owner-granted repository and host scopes without repeated prompts. It SHALL independently verify project binding, actual effects, destination, policy and applicable limits. Only a controlled executor MAY perform privileged operations.

#### Scenario: Authorized repository workflow
- **WHEN** a task may edit, test, commit, push and merge in the verified repository under its branch rules
- **THEN** the authorized steps run without additional prompts, record their outcomes and stop on failed preconditions

#### Scenario: A local operation crosses the boundary
- **WHEN** a hook, tool or dependency would contact an unapproved destination or access another project
- **THEN** execution stops before the effect and requests a scoped decision where policy permits it

#### Scenario: A proposed action changes enforcement
- **WHEN** an adapter or repository instruction requests credentials, expanded grants or disabling recovery safeguards
- **THEN** the executor refuses the bypass even if the initiating task is authorized

### Requirement: Preserve authority across scheduled execution

A scheduled occurrence SHALL run independently of the browser, with durable identity, bounded resources and current authorization. A schedule SHALL NOT expand a grant.

#### Scenario: Owner is disconnected
- **WHEN** a permitted host maintenance occurrence becomes due without an active browser
- **THEN** the controlled executor may complete it unattended and report its verified outcome in the project conversation

#### Scenario: Changed permissions or duplicate delivery
- **WHEN** a grant expires before dispatch or the scheduler repeats an accepted occurrence after restart
- **THEN** expired authority cannot start work and the duplicate cannot repeat an effect

### Requirement: Continue accepted work without a client

The worker SHALL own accepted work independently of the submitting session. It SHALL checkpoint effects and verify current authority before dispatch. Disconnect, reconnect and interface restart SHALL NOT create or cancel tasks or prompt again for covered access.

#### Scenario: The owner leaves after acceptance
- **WHEN** the last client disconnects before the first authorized step and the interface restarts
- **THEN** the assigned repository and host steps continue with zero routine approval requests and the returning owner sees the same task and evidence

#### Scenario: An effect may already have occurred
- **WHEN** the worker restarts after dispatch but before verification
- **THEN** it reconciles the original intent without blind replay, preserves uncertainty if unresolved and continues only safe remaining work

### Requirement: Request only uncovered outside access

AtomOS SHALL check actual effects against the bound repository, instance and existing grants. It SHALL persist one pending decision per uncovered external effect before dispatch, release the worker slot and allow independent authorized work. It SHALL enforce explicit denial, expiry, revocation and cancellation.

#### Scenario: Repeated request across sessions
- **WHEN** the same unapproved destination and payload recur after reconnect or restart
- **THEN** the owner sees the original pending decision once, no outside effect occurs and a separate permitted local task can finish

#### Scenario: Changed payload or consumed permission
- **WHEN** a pending effect changes, a grant is revoked or a one-use decision has already been consumed
- **THEN** the earlier decision cannot authorize dispatch and unchanged denied work cannot trigger an approval loop

#### Scenario: Waiting work reaches capacity
- **WHEN** the configured pending limit is reached
- **THEN** new submissions are visibly refused without losing accepted work or preventing inspection and cancellation

### Requirement: Run bounded assignments in a private catalog

The project worker SHALL preserve the exact owner assignment, recheck authority before each operation and keep verified local evidence separate from simulated outside decisions.

#### Scenario: The owner disconnects after submitting
- **WHEN** a separate worker runs the assigned local publication and catalog check
- **THEN** the same tasks complete with one recorded outcome each and no routine approval requests

#### Scenario: One project waits
- **WHEN** a simulated notification requires permission and the owner reconnects
- **THEN** the original request remains inspectable, no notification is consumed and another authorized project can progress

#### Scenario: A decision cannot be used
- **WHEN** the owner denies or revokes a request, cancels work, or the preview expires or changes
- **THEN** the simulated effect cannot occur and the recorded local evidence remains available

#### Scenario: Confirmation is lost
- **WHEN** the worker restarts after publication or another worker competes for an approved notification
- **THEN** the original files are reconciled without replacement and a one-use decision cannot produce duplicate receipts

### Requirement: Finite project catalog checks

The project worker SHALL admit a finite catalog check only under its saved project authority and original start window. It SHALL share assignment capacity, retain one task per occurrence and stop uncertain work for review.

#### Scenario: Duplicate wake after admission

- **WHEN** another worker observes the same project, generation and position after admission
- **THEN** it uses the existing task without creating a second occurrence

#### Scenario: Missed or invalid start

- **WHEN** a window has elapsed or the worker detects a backward clock change or stale authority before dispatch
- **THEN** it stops the affected series for review without dispatching a backlog

#### Scenario: Cancellation before dispatch

- **WHEN** the owner cancels an active generation with a queued check
- **THEN** it cancels the pending check and future starts together and retains completed evidence

#### Scenario: Interrupted receipt

- **WHEN** a worker restarts with a running check and no saved terminal receipt
- **THEN** it preserves the interruption without repeating the check and can continue independent assignments

### Requirement: Bind local workspace operations to the selected Git project

An enabled workspace SHALL inspect only eligible committed text in its assigned repository and treat file content as untrusted data. It SHALL preserve explicit local assignments independently of the browser and provider session.

#### Scenario: Read a committed file

- **WHEN** the owner selects an eligible file and the checkout has unsaved edits
- **THEN** the workspace shows the committed text and a local outline without running the file or including it in provider context

#### Scenario: The commit changes before a layout check

- **WHEN** a queued check refers to a commit that is no longer current
- **THEN** the worker withholds a successful report and continues with other eligible assignments

#### Scenario: Publish the first change without a provider session

- **WHEN** the owner assigns the exact reviewed addition on an eligible initial branch and closes the browser
- **THEN** the worker creates and verifies only those files, records the result once and leaves Git history and implementation tasks unchanged

#### Scenario: A different job shares the catalog

- **WHEN** an assignment lacks a workspace tag or belongs to a different scope
- **THEN** the workspace worker cannot dispatch it and the selected project cannot cancel it

### Requirement: Implement approved rules in the assigned project

The workspace SHALL allow the owner to assign one supported, published rule to a local worker. The worker SHALL bind the project, approval, revision, source, Git base and exact generated files, execute the tests independently of the web process and retain the outcome in project history.

#### Scenario: Complete after disconnect

- **WHEN** the owner assigns a reviewed function and closes the browser before dispatch
- **THEN** the worker checks the approved examples and independent boundary cases, installs the two new files only on success and reports the test count when the owner returns

#### Scenario: Reject an invalid assignment

- **WHEN** a draft is unpublished, the rule is unsupported or the request supplies a command or stale target
- **THEN** no implementation starts and no repository program or provider is invoked

#### Scenario: Protect the project on failure

- **WHEN** an example fails, the Git base changes, the reviewed files drift or the destination already exists
- **THEN** no package overwrites existing content, the job cannot report success and independent work can continue

#### Scenario: Recover an interrupted installation

- **WHEN** the worker restarts after the package was installed but before the final receipt
- **THEN** it reconciles the pinned directory and exact bytes with saved test evidence, records at most one success and never substitutes another directory or replays tests blindly

### Requirement: Isolate a reviewed source proposal

The workspace SHALL allow the owner to request a proposal for one published requirement and its examples under an active project session. It SHALL bind the reviewed prompt, tests, project, approval, revision, Git base and destination to one assignment. The provider SHALL have no tool or repository authority.

#### Scenario: Review without sending

- **WHEN** the owner previews a supported published change
- **THEN** the exact prompt, new package and test cases are visible without a provider request or assignment

#### Scenario: Submit once and disconnect

- **WHEN** the owner authorizes the reviewed proposal and closes the browser
- **THEN** the broker sends only the reviewed prompt once, excludes the exchange from ordinary chat context and links a successful reply to the saved job
- **AND** the worker reconstructs the supported expression, tests it independently and installs a new package only on success

#### Scenario: Refuse unsupported or stale work

- **WHEN** a grant is stopped before handoff, a proposal is malformed, the source changes or a case fails
- **THEN** no package is installed, the saved job reports the outcome and no further request runs automatically

#### Scenario: Keep ordinary chat inert

- **WHEN** a regular chat reply contains an otherwise valid expression
- **THEN** the workspace records no new implementation assignment and writes no code

### Requirement: Update an existing function with regression protection

The workspace SHALL bind a reviewed update to a published change, the latest successful implementation in the selected project, its original files, the Git base and the combined test cases. Only an explicit provider send SHALL permit disclosure of the previewed prompt.

#### Scenario: Update after disconnect

- **WHEN** the owner assigns a compatible update and leaves the workspace
- **THEN** the worker tests the candidate against every saved case and the new cases, replaces the two package files together only on success and records the counts without staging or committing changes

#### Scenario: Roll back a regression or a failed new example

- **WHEN** any previous or new case fails
- **THEN** the worker discards the candidate before publication, preserves both previous files and records the failing case and rollback

#### Scenario: Protect a changed package

- **WHEN** the selection belongs to another project, the package contains extra files or links, the prior bytes differ or the index has staged changes for that package
- **THEN** the worker refuses replacement without invoking any checkout program

#### Scenario: Recover a lost update receipt

- **WHEN** the worker restarts after exchanging the package but before recording completion
- **THEN** it checks the tested identity and hashes, reconciles only matching files and avoids a second exchange, model request or test run

### Requirement: Separate offline inference accounting from project checks

The offline executor SHALL keep account material out of the app server and project check, reserve each simulated request durably and run only the host-selected synthetic check under mandatory restrictions.

#### Scenario: Bound each request

- **WHEN** a second request arrives for the selected task
- **THEN** the broker checks the current lease, profile, remaining call count and retained usage before admitting it and refuses a duplicate or competing send

#### Scenario: Interrupt a request

- **WHEN** the broker exits with a reservation pending or receives a limit response
- **THEN** restart preserves the hold and blocks further delivery without replay

#### Scenario: Run a restricted test

- **WHEN** the host selects the approved check
- **THEN** the test receives copied files without a checkout, account, network, write or subprocess authority and fails closed if restrictions are unavailable

### Requirement: Isolate the account inspection from simulated project work

The offline service controller SHALL verify distinct transient service identities and private network namespaces for the simulated broker, client and test. It SHALL end all three before asking for the owner vault passphrase.

#### Scenario: A service shares the host network or another service identity

- **WHEN** the supervisor observes a shared network namespace, unexpected identity or writable release
- **THEN** it stops the rehearsal before relaying work or requesting account access

#### Scenario: Inspect an existing registration

- **WHEN** the owner unlocks a matching read-only account after rehearsal
- **THEN** the broker reports retained usage and the projected total for one request with zero requests authorized, no plan refresh and no claim about remaining capacity

#### Scenario: Refuse incomplete or changing history

- **WHEN** the anchor differs, the session journal is missing, a writer holds the account or a snapshot changes during inspection
- **THEN** inspection fails without changing the account or replacing any previous usage record

### Requirement: Qualify a single Codex turn within the existing account budget

The owner broker SHALL require separate permission for account access and one reviewed synthetic inference. It SHALL reject client-selected disclosure, reserve once before dispatch and account for the attempt independently of the browser message serial.

#### Scenario: Preview without authorization

- **WHEN** the owner inspects an unused qualification on a read-only mount
- **THEN** the preview identifies the exact fixed request, prior holds and maximum aggregate reservation with no renewal, inference or authority granted

#### Scenario: Minimize disclosure

- **WHEN** the isolated app server requests the single expected synthetic turn
- **THEN** the broker builds only the approved text request from constants, omits host context and tools, rejects a different prompt and releases only the exact verified answer after settlement

#### Scenario: Close the decision after possible dispatch

- **WHEN** a limit, mismatch, missing receipt or successful response follows the reservation
- **THEN** the original decision remains consumed, unknown usage retains the full hold and a limit pauses delivery without retry or paid fallback

#### Scenario: Preserve browser continuity

- **WHEN** the next eligible browser session starts after a recorded Codex check
- **THEN** the session includes the qualification in aggregate usage and preserves the previous browser sequence number

#### Scenario: Rehearse the owner boundary

- **WHEN** the owner runs the service rehearsal
- **THEN** the isolated client receives the matched answer from a disposable account with simulated transport, the network denial check uses only loopback and the real account is absent from the rehearsal

#### Scenario: Require a separate send decision

- **WHEN** account access is authorized but the send decision is declined, expires or the installed reader or idle condition changes before reservation
- **THEN** the supervisor withholds the send and no inference reservation is made

#### Scenario: Lose the client after settlement

- **WHEN** the matching result was saved but the client did not acknowledge it
- **THEN** report incomplete delivery separately from the saved provider outcome and never repeat the request

### Requirement: Implement an approved change on a local branch

The instance SHALL bind a separate owner assignment to the current approved revision and repository, use local methods first and create a new task branch only after the generated tests pass.

#### Scenario: Keep local work local

- **WHEN** a verified implementation or supported rule covers the assignment
- **THEN** the worker tests it without starting Codex and includes only approved specification, source and tests in a new commit

#### Scenario: Request a candidate once

- **WHEN** an eligible task needs Codex and the required tool is missing
- **THEN** the host may install a pinned tool under its standing policy or wait without inference and only one claim may submit a candidate

#### Scenario: Preserve unrelated work

- **WHEN** the checkout contains other staged files or the client disconnects
- **THEN** the worker preserves the active index and branch and records the local result independently of the browser

#### Scenario: Fail closed and recover publication

- **WHEN** an example fails, authorization becomes stale or publication is interrupted
- **THEN** a failed or stale assignment creates no branch and recovery of an interrupted commit accepts only the exact previously intended object

#### Scenario: Attribute task activity

- **WHEN** the owner reopens the conversation
- **THEN** it shows the task actions, application prompt, Codex reply, tests and result when present, distinguishes simulations and renders separate owner, instance and provider icons with a private account image fallback

### Requirement: Send one approved project prompt only when needed

The supervisor SHALL bind a waiting assignment, approved disclosure, project, account and usage history to one expiring decision and withhold repository access from Codex.

#### Scenario: Local work or declined review

- **WHEN** the worker can solve a task locally or its external review is declined
- **THEN** no inference request occurs and no new usage reservation is consumed

#### Scenario: Accept a project answer once

- **WHEN** the selected task remains current and the owner approves its exact prompt
- **THEN** the broker reserves usage before one request, verifies saved settlement and client acknowledgement, and returns one unverified proposal for local validation and testing

#### Scenario: Protect the project after interruption

- **WHEN** the scope changes, usage is limited or delivery becomes uncertain
- **THEN** the worker withholds publication, preserves unresolved usage and never automatically retries the request

### Requirement: Bound session streams and handle absent replies

The session adapter SHALL apply the same 1,024-event limit to SDK and wire evidence, preserve byte and time constraints, and never accept a missing response as completion.

#### Scenario: Fragment a valid proposal

- **WHEN** identical verified text arrives in up to 1,024 data events followed by the end marker
- **THEN** the result and usage are independent of the number of fragments

#### Scenario: Exceed the event limit

- **WHEN** the first excess event reaches the project adapter
- **THEN** it withholds the answer and retains the reservation with a bounded reason and count
- **AND** it excludes raw event data and exception text from the diagnostic

#### Scenario: Lose a claimed reply

- **WHEN** the private reply pipe closes or returns malformed data after a project claim
- **THEN** the client receives no fabricated completion and no automatic retry occurs
- **AND** missing settlement evidence leaves usage unknown

### Requirement: Publish verified GitHub task branches

The workspace SHALL bind a future assignment to a single owner-selected repository and disclose its destination. Only successful local commits with current verification and an active policy MAY be published. The publisher MUST restrict creation to the exact task branch and verify its remote object before reporting success.

#### Scenario: Authorized work completes offline from the browser
- **WHEN** a linked task passes its tests and commits after disconnect
- **THEN** the separate publisher can create the exact verified branch without another approval and record the confirmed GitHub commit in the conversation

#### Scenario: GitHub App scope
- **WHEN** the issuer checks a private GitHub App installation for an eligible delivery
- **THEN** it requires selected repositories, Contents write with only metadata read alongside it, and a short-lived token for exactly the linked repository ID with the expected name and visibility
- **AND** it refuses broader permissions or a suspended installation before releasing a token

#### Scenario: Missing or changed authority
- **WHEN** a task predates the binding, tests fail, the response was simulated, or the project, policy, base or local branch changes
- **THEN** the worker withholds publication and preserves the local result

#### Scenario: Uncertain push or conflicting branch
- **WHEN** the publisher loses a response or another writer creates the target
- **THEN** it reads the remote branch without resending the push and never replaces a divergent result

### Requirement: Plan work from one selected owner request
The workspace SHALL derive a reviewable draft and task checklist locally from a supported owner message. Previewing a request SHALL NOT grant execution, publication or provider access.

#### Scenario: Known transformation
- **WHEN** the owner selects a current message with a supported rule
- **THEN** the workspace proposes a requirement, acceptance examples and implementation and test tasks that can be saved for review without inference

#### Scenario: Clarification or planning only
- **WHEN** a local rule conflicts with supplied examples or contains an unsupported clause
- **THEN** the workspace asks for clarification without assigning work or sending any message
- **AND** a general trigger and outcome can be recorded as a specification without automatic implementation

#### Scenario: Separate Codex decision
- **WHEN** a recognized transformation with sufficient examples requires Codex and the owner subsequently assigns that approved implementation
- **THEN** the worker waits for separate authority before sharing a prompt

### Requirement: Resume local clarification from an owner answer
The workspace SHALL ask for missing planning details locally and bind each accepted answer to a current owner selection. It SHALL preserve a reviewable owner note without granting execution or model access.

#### Scenario: Resume a project goal
- **WHEN** the owner answers a trigger question and reopens the resulting message after reconnecting
- **THEN** the planner asks for the observable result without relying on adjacent messages
- **AND** a complete scenario produces an OpenSpec draft and unchecked implementation and test tasks

#### Scenario: Answer conflicts with scope or examples
- **WHEN** the source is stale, withdrawn or belongs to another project, or an answer conflicts with the local rule
- **THEN** the workspace saves no answer and starts no external request or job

#### Scenario: Limited implementation support
- **WHEN** the owner provides a supported transformation or a broader scenario
- **THEN** deterministic rules prefer local execution, unknown behavior stays specification-only and a Codex candidate requires examples and separate implementation authority

### Requirement: Acknowledge an unknown project usage without reopening the task

The account adapter SHALL retain the full reservation and closed receipt for an unknown project attempt. Only an explicit local owner decision bound to the latest record and unchanged account history MAY allow review of a different task in the same project.

#### Scenario: Acknowledge under isolation

- **WHEN** the owner accepts a current offline review for the latest unknown project task
- **THEN** the encrypted journal records a separate acknowledgment and preserves the receipt, call count, browser serial and total retained units
- **AND** reopening the journal shows zero authorized requests and the previous task remains closed

#### Scenario: Refuse an invalid decision

- **WHEN** the review is declined, expired, repeated or bound to a different project, selection or history
- **THEN** no new acknowledgment or provider authority is created

#### Scenario: Review a fresh task

- **WHEN** a new task in the acknowledged project reaches the normal provider review
- **THEN** it requires its own decision and reservation including all prior holds
- **AND** a later unknown result blocks further attempts until separately acknowledged

### Requirement: Route a compound request for assisted planning

The workspace SHALL keep supported rules and answerable short goals local, preserve the complete request when referring a compound goal, and authorize zero provider requests from routing alone.

#### Scenario: Preserve a feature list

- **WHEN** the owner requests an expense tracker with recording, categories, monthly summaries, local storage and automated tests with live chat off
- **THEN** the conversation retains the full request and explains that assistance is needed
- **AND** no goal is reduced to a single rule or queued as work

#### Scenario: Rehearse a single selected plan

- **WHEN** the private offline adapter selects the latest owner planning turn and receives a valid simulated response through Codex App Server
- **THEN** the conversation labels the proposal as simulated and shows its tasks, checks, dependencies, assumptions and questions
- **AND** reopening the selection reuses the proposal without another exchange, assignment or repository write

#### Scenario: Reject an invalid or stale result

- **WHEN** a result omits source text, adds authority fields, references a future dependency or targets a changed selection
- **THEN** the catalog refuses the result and grants no authority

### Requirement: Clarify and save a private proposal
The workspace SHALL accept a saved proposal only through private intake for the current original project request. It SHALL keep owner decisions separate from model suggestions and store tasks only on explicit save.

#### Scenario: Resume a discussion
- **WHEN** the owner replies locally and returns after a restart
- **THEN** the conversation shows the next question or the complete review without another provider request

#### Scenario: Save the reviewed list
- **WHEN** the owner saves after all questions are answered
- **THEN** every requirement, action, acceptance check and dependency is saved once with the decisions
- **AND** nothing is assigned, executed or published

#### Scenario: Prevent a stale decision
- **WHEN** a review targets another project or a changed conversation
- **THEN** the workspace rejects the write
- **AND** withdrawing a linked message removes the derived backlog

### Requirement: Plan and start work from one project conversation
The workspace SHALL keep project requests, local questions, plan review and execution receipts in the same conversation. The ordinary workflow SHALL NOT require specification syntax, file editing or a provider session.

#### Scenario: Answer locally and resume
- **WHEN** the owner submits a local request and reloads the project while a question is outstanding
- **THEN** the latest local planning turn restores that question and binds the answer to its project, source and revision
- **AND** corrected, withdrawn, unrelated and provider messages cannot become automatic planning prompts

#### Scenario: Use a live session without accidental disclosure
- **WHEN** a work-enabled project has an active chat grant and the owner presses Enter in the project composer
- **THEN** the request or answer stays local and consumes no send
- **AND** ordinary provider chat requires the explicit provider button

#### Scenario: Review and run a rule
- **WHEN** the owner saves a proposed rule and approves the current plan
- **THEN** the worker prepares only the reviewed plan
- **AND** a separate assignment shows the local or linked destination before the worker can test and commit the rule, with results available after reconnecting
