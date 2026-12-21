# Offline project chat

Test one continuous conversation over authenticated HTTPS using disposable Git history and the [project replay adapter](project-provider.md). No provider credentials, network inference, project worker dispatch or task execution are involved. Use synthetic messages only. Keep the owner-only entry and any working installation unchanged.

## Try the conversation

Start with the [isolated checks](resource-budget.md#offline-chat-checks). They use a temporary TLS identity, synthetic login and a new Git project. The test peer is loopback only and exits independently of the installed services.

In the separate evaluation build, sign in and check the project name. **Fill math example** prepares a draft. **Send locally** saves it in the project and runs the simulation. The exact prompt “Reply with only the digit for 2 + 3.” selects the compiled Responses fixture. The expected simulated reply is “5”. All other messages use the fixed substitute. No general reasoning is available. Only the new message enters the fixture preview. History, project details and account data stay out of it.

**Earlier** reads older events. **Latest** returns to the current page. Reopening a tab reads the saved conversation. Restarting the entry requires a new login. Neither starts another turn. Unsaved drafts disappear on navigation or logout. If delivery is uncertain, check Latest and inspect the catalog before submitting again. A new submission uses a new key.

## Boundary

- Build both binaries with the optional `offline-chat` feature. The standard `--owner-page` mode has no chat access even in that build. The evaluation mode requires `--offline-chat ORIGIN ADDRESS PREFIX OWNER CATALOG PROJECT` and the same protected TLS and PAM setup as [owner access](linux-cli-deployment.md#owner-page-trial). The last two arguments are a trusted absolute catalog directory and a verified project ID. Keep arguments private. The operator chooses the project. There is no browser project selector.
- Use only a private disposable [schema 2 catalog](project-provider.md#try-the-fixture) and a trusted, write-protected pair of sibling executables. Never use an owner vault, active task directory or imported repository. Do not deploy this build to an existing service. Review process isolation, file permissions, inherited capabilities and network restrictions before a separate activation decision.
- Each `POST /chat` requires the configured Host, exact Origin, `offline` session scope, active session cookie, CSRF token and JSON body. The entry pipes a single action to the sibling command. No general catalog envelope, path, account, model, command, approval or provider response is accepted. The catalog rechecks its witness, schema and repository binding under the same lock on each call.
- `page` accepts an optional project-bound `before` cursor. `send` requires a random 32-character lowercase hex key and text. The project command commits the owner post, records admission and commits the simulated result separately. Duplicate delivery validates the original post and stops. Conflicting content fails. A committed message can remain without a reply if admission is blocked or a later step fails.
- Existing simulated limits and holds apply across the catalog. One unresolved OpenAI fixture hold blocks another math replay. The substitute remains independent. The browser cannot settle a hold, authorize access, select a route or recover an interrupted send. Follow [project recovery](project-history.md#recovery) and inspect the saved events. Keep simulations distinct from live SDK evidence.

## SDK worker

Build the catalog with `sdk-chat` to offer **Test SDK offline** alongside **Send locally**. Start with a disposable catalog and synthetic input. Test the SDK before running the local math fixture because they share the same admission policy. A hold or paused simulation disables the SDK button. Reads, reconnects and ordinary local messages work independently. Existing holds are never reset automatically.

1. Select **Fill math example**, then **Test SDK offline**. Expect a simulated SDK reply of “5” and synthetic counts of 35 input and 12 output tokens. Other prompts receive a fixed demonstration sentence through the same SDK. These counts describe a fixture only.
2. Refresh. The same saved reply and attribution should appear once. The SDK option stays paused until independent simulated settlement and remaining capacity permit another turn.
3. If delivery is interrupted, inspect saved history. No receipt permits an automatic retry. A lost final write leaves `sdk_pending` with its hold. A legacy replay completion cannot fill that gap.

The [worker](../scripts/auth/offline-chat.mjs) uses the pinned official Node client with an in-memory response and a synthetic key. There is no live mode. The catalog sends one reviewed body after durable admission. The SDK reads the event stream, the existing validators check the response and the catalog commits the reply and usage together. No transcript, browser credentials, project path or tool definitions enter the SDK request.

The supervisor owns a private Unix stream listener named `sdk.sock` beside the trusted catalog executable. Use an operator-controlled path to a private runtime socket for a read-only release. Pass the listening socket as descriptor 3 to one worker, with socket activation and no per-connection process. Allow only the catalog identity to connect. Deny IP networking, home and catalog access. Supply a clean environment and a read-only directory containing the locked modules, `offline-chat.mjs`, `proposal.mjs`, `sdk-answer.mjs`, `strict-json.mjs`, `provider-failure.mjs` and the reviewed `qualification.sse` fixture. No external endpoint, credential loader or automatic startup is installed by a build.

The worker handles one request at a time and exits after two idle minutes. It accepts at most 4 KiB and returns at most 4 KiB. A two-second worker deadline and a three-second catalog I/O deadline fit inside the entry deadline. Keep this synchronous path for local simulations. See the [architecture](architecture.md) for the proposed queue before external inference.
