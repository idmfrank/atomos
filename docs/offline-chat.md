# Project chat and offline tests

Test one continuous conversation over authenticated HTTPS using disposable Git history and the [project replay adapter](project-provider.md). The default routes have no provider credentials, external inference, project worker dispatch or task execution. The [optional review](#one-reviewed-message) adds local preparation only to the web service. An optional [live session](#live-chat-session) can share messages after owner approval. Use synthetic messages only. Keep the owner-only entry and any working installation unchanged.

## Try the conversation

Start with the [isolated checks](resource-budget.md#offline-chat-checks). They use a temporary TLS identity, synthetic login and a new Git project. The test peer is loopback only and exits independently of the installed services.

In the separate evaluation build, sign in and check the project name. **Fill math example** prepares a draft. **Send locally** saves it in the project and runs the simulation. The exact prompt “Reply with only the digit for 2 + 3.” selects the compiled Responses fixture. The expected simulated reply is “5”. All other messages use the fixed substitute. No general reasoning is available. Only the new message enters the fixture preview. History, project details and account data stay out of it.

**Earlier** reads older events. **Latest** returns to the current page. Reopening a tab reads the saved conversation. Restarting the entry requires a new login. Neither starts another turn. Unsaved drafts disappear on navigation or logout. If delivery is uncertain, check Latest and inspect the catalog before submitting again. A new submission uses a new key.

## Boundary

- Build both binaries with the optional `offline-chat` feature. The standard `--owner-page` mode has no chat access even in that build. The evaluation mode requires `--offline-chat ORIGIN ADDRESS PREFIX OWNER CATALOG PROJECT` and the same protected TLS and PAM setup as [owner access](linux-cli-deployment.md#owner-page-trial). The last two arguments are a trusted absolute catalog directory and a verified project ID. Keep arguments private. The operator chooses the project. There is no browser project selector.
- Use only a private disposable [schema 2 catalog](project-provider.md#try-the-fixture) and a trusted, write-protected pair of sibling executables. Never use an owner vault, active task directory or imported repository. Do not deploy this build to an existing service. Review process isolation, file permissions, inherited capabilities and network restrictions before a separate activation decision.
- Each `POST /chat` requires the configured Host, exact Origin, `offline` session scope, active session cookie, CSRF token and JSON body. The entry pipes a single action to the sibling command. No general catalog envelope, path, account, model, command, approval or provider response is accepted. The catalog rechecks its witness, schema and repository binding under the same lock on each call.
- `page` accepts an optional project-bound `before` cursor. `send` requires a random 32-character lowercase hex key and text. For local replay the project command commits the owner post, admission and result separately. For an eligible SDK test, the post and queue entry commit together. Duplicate delivery validates the original post and stops. Conflicting content fails. A committed message can remain without a reply if admission is blocked or a later step fails.
- Existing simulated limits and holds apply across the catalog. One unresolved OpenAI fixture hold blocks another math replay. The substitute remains independent. The browser cannot settle a hold, authorize access, select a route or recover an interrupted send. Follow [project recovery](project-history.md#recovery) and inspect the saved events. Keep simulations distinct from live SDK evidence.

## SDK worker

Build the catalog with `sdk-chat` to offer **Test SDK offline** alongside **Send locally**. Start with a disposable catalog and synthetic input. Test the SDK before running the local math fixture because they share the same admission policy. A hold or paused simulation disables the SDK button. Reads, reconnects and ordinary local messages work independently. Existing holds are never reset automatically.

Start the [queue worker](#durable-queue) independently before testing the SDK.

1. Select **Fill math example**, then **Test SDK offline**. Expect a simulated SDK reply of “5” and synthetic counts of 35 input and 12 output tokens. Other prompts receive a fixed demonstration sentence through the same SDK. These counts describe a fixture only.
2. Refresh. The same saved reply and attribution should appear once. The SDK option stays paused until independent simulated settlement and remaining capacity permit another turn.
3. If delivery is interrupted, inspect saved history. No receipt permits an automatic retry. If the worker exits after the claim, the next worker records an interruption and retains the hold. A legacy replay completion cannot fill that gap.

The [worker](../scripts/auth/offline-chat.mjs) uses the pinned official Node client with an in-memory response and a synthetic key. There is no live mode. The catalog sends one reviewed body after durable admission. The SDK reads the event stream, the existing validators check the response and the catalog commits the reply and usage together. No transcript, browser credentials, project path or tool definitions enter the SDK request.

The supervisor owns a private Unix stream listener named `sdk.sock` beside the trusted catalog executable. Use an operator-controlled path to a private runtime socket for a read-only release. Pass the listening socket as descriptor 3 to one worker, with socket activation and no per-connection process. Allow only the catalog identity to connect. Deny IP networking, home and catalog access. Supply a clean environment and a read-only directory containing the locked modules, `offline-chat.mjs`, `proposal.mjs`, `sdk-answer.mjs`, `strict-json.mjs`, `provider-failure.mjs` and the reviewed `qualification.sse` fixture. No external endpoint, credential loader or automatic startup is installed by a build.

The worker handles one request at a time and exits after two idle minutes. It accepts at most 4 KiB and returns at most 4 KiB. The SDK peer has a two-second deadline and the Rust worker allows three seconds for local socket I/O. Browser requests never wait for this exchange.

## Durable queue

Run the SDK-enabled catalog command as the non-root catalog owner from the same disposable catalog directory. Use one trusted project ID, the same private SDK socket and a supervisor independent of the web service. Keep all external networking disabled.

```sh
/path/to/atomos-projects --sdk-worker "$PROJECT_ID"
```

For a single offline check, use `--sdk-once` with the same ID instead. Never run two workers against one catalog. A competing worker fails without making a claim. No schedule or service is installed by these commands.

- **Queued.** AtomOS saves the owner message, its submission key, the selected revision, the request digest and a queue event in one transaction. One unsent SDK turn can reserve the shared simulation slot. Blocked submissions save only the message. Other local replies remain available.
- **Waiting.** The Rust worker watches the database for changes and scans on startup. A simulated usage pause leaves the turn unsent. A separate eligible recheck can release it. A correction, removal, cancellation or revoked grant prevents dispatch. A duplicate submission or page read never resubmits work.
- **Running.** The worker checks the project binding, witness, source, request digest and capacity. It saves a claim and usage hold before socket I/O and releases the catalog lock. Closing the tab or stopping the web service leaves the independent worker running.
- **Finished.** The worker checks the binding again and commits the simulated result and usage under the original key. A lost worker after claim, bad response or failed completion cannot trigger another attempt. Inspect the saved state and hold before taking any further action.

The page reads saved activity up to five more times while a test is queued or running. Starting a draft, navigating or leaving the page stops automatic refresh. Choose **Latest** to check again. The queue uses a local Linux filesystem with SQLite, file locks and change notifications. Keep older binaries away from a catalog once the queue has written new event kinds.

## One reviewed message

Build the catalog with `browser-plan` and use the chat entry with the same protected login, one disposable Git project and offline queue. The owner uses a separate trusted release outside the service. Keep the installed web process, queue and simulation peer isolated from the vault and provider network.

1. Sign in, confirm the test project and enter a short synthetic message such as “Name one color in a single word.” Use one line of 1 to 512 printable ASCII characters without surrounding spaces.
2. Choose **Prepare for ChatGPT**. This saves the message locally. There is one slot per test catalog. Check **Latest** if delivery is uncertain. The local and SDK test buttons always simulate.
3. Follow the separate [owner procedure](owner-auth.md#one-browser-message). Closing the page does not cancel an approved terminal operation. Keep that terminal open. No previous messages, repository data or tools are included automatically.
4. Choose **Latest** to read the saved response. A live label identifies its source. Treat the text as an unverified suggestion. A claimed or interrupted turn requires checking private status. Never resubmit it.

Keep the feature enabled for reading a catalog with live answer events. Before rollout, stop writers and preserve a matching backup of the disposable catalog and its witness. For rollback, isolate the new catalog, retain all account journals and reconcile any newer activity before using the previous build. Never restore an earlier account store to repeat the decision.

## Live chat session

Use the `chat-session` catalog build with the matching HTTPS entry and the original project. Require a confirmed [first reply](#one-reviewed-message) and check the [private status](owner-auth.md#project-chat-session) before enabling access.

1. In a private terminal, approve one session and leave the process running. In the signed-in project, choose **Latest**. Check the remaining sends and expiry.
2. Enter a synthetic message such as “Remember the color violet.” Click **Send to ChatGPT**. After the saved reply, ask “Which color did I name?” using the same button. Each request includes your new message and up to two earlier complete live exchanges in this session. The local timeline persists across sessions. The context sent to the model starts empty each time.
3. Reopen the page or use **Latest** to read saved replies. Signing out or closing the page leaves the owner process running. Only one live turn can be pending. Answers are unverified text and cannot perform actions.
4. Choose **Stop live chat** or press Ctrl+C in the owner terminal. A queued message stays local if stopped before claim. A claimed request can still finish. A usage pause requires checking capacity and a fresh session. Never repeat an uncertain send.

The project grant applies to all authenticated owner tabs for that project. End it before leaving the device. If the process exits abruptly, a stale ready or queued indicator cannot send anything by itself. Stop that session in the browser. Preserve both stores and check private status if delivery is uncertain.

## Browser session controls

This option replaces the terminal step for a project that already has a confirmed first browser reply. It requires an explicitly configured [owner process](owner-auth.md#browser-session-service). Use only a private, trusted browser and the verified HTTPS origin.

1. Sign in with your Linux account. Choose **Start live chat**. Keep the [saved vault](server-vault.md) selected if configured. For manual access enter your AtomOS vault passphrase in the dedicated password field. Never type it into the message box or save it in the browser.
2. The workspace uses a four-hour session without a message selector. Only the standalone, single-project form asks for 1–32 messages. **Review session** checks local history without sending a prompt. Cancel to discard the review.
3. Check the model, retained usage and limits. Only if every condition applies, check the confirmation box and choose **Start session** within two minutes. Starting does not send a message.
4. Use **Send to ChatGPT** for each live message. Up to two earlier exchanges can accompany it. Workspace context can span sessions for the same project. Local messages and SDK tests remain separate.
5. Choose **Stop live chat** before leaving. Closing the tab or signing out leaves an approved session available to the signed-in owner until it stops or expires. Check **Latest** after reconnecting. Never repeat a send with an uncertain result.

An abandoned review expires locally. If activation is uncertain, check **Latest** before starting another session. If the sender exits unexpectedly, stop a stale ready or queued session. Preserve ambiguous deliveries for reconciliation.
