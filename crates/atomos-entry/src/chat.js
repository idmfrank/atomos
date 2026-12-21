// Served only with the offline project scope. Never store a session, draft or
// pending submission in the browser. Every reconnect starts with a read.
conversation = (() => {
    const list = field("timeline"), draft = field("draft"), notice = field("notice");
    const older = field("older"), latest = field("latest"), example = field("example");
    const sdk = field("sdk"), sdkNote = field("sdk-note");
    const prepare = field("prepare"), planNote = field("plan-note");
    const ask = field("ask"), stop = field("stop-session"), panel = field("session-panel");
    const sessionNote = field("session-note");
    const controls = sessionControls();
    let grant;
    const offline = field("simulation").textContent;
    let generation = 0, pending = false, before, timer, refresh;

    function clear() {
        generation++;
        controls?.reset();
        grant = undefined;
        panel.hidden = ask.disabled = stop.hidden = stop.disabled = true;
        sessionNote.textContent = "";
        clearTimeout(refresh);
        clearTimeout(timer);
        pending = false;
        before = undefined;
        list.replaceChildren();
        field("project").textContent = "Opening…";
        draft.value = notice.textContent = "";
        draft.disabled = example.disabled = field("send").disabled = true;
        sdk.hidden = sdk.disabled = sdkNote.hidden = true;
        sdkNote.textContent = "";
        prepare.hidden = prepare.disabled = planNote.hidden = true;
        planNote.textContent = "";
        field("simulation").textContent = offline;
        older.hidden = true;
        latest.disabled = false;
    }

    function render(event) {
        const row = document.createElement("li");
        const by = document.createElement("strong");
        const text = document.createElement("div");
        row.className = event.actor;
        by.textContent = event.actor === "owner" ? "You" : event.actor === "provider"
            ? (event.provider === "openai" ? "OpenAI · simulated" : "Demo provider · simulated")
            : "AtomOS";
        if (event.actor === "provider" && event.sdk === true) {
            const usage = event.simulated_usage;
            by.textContent = "OpenAI SDK · simulated · " + usage.input + " in / " + usage.output + " out";
        }
        if (event.kind === "browser_answer") by.textContent = "ChatGPT · live · unverified";
        const labels = {project_created: "Project created", corrected: "Message corrected",
            forgotten: "Message removed", replay_started: "Offline simulation started",
            replay_queued: "Offline SDK test queued",
            replay_interrupted: "Simulation interrupted", replay_settled: "Simulation settled",
            replay_cancelled: "Simulation cancelled", replay_waiting_usage: "Simulation paused"};
        text.dir = "auto";
        text.textContent = event.forgotten ? "Message removed" :
            event.text ?? labels[event.kind] ?? "Project activity";
        row.append(by, text);
        list.append(row);
    }

    function session(page, earlier) {
        const chat = page.chat_session;
        controls?.show(!earlier && ["closed","expired","paused"].includes(chat?.phase));
        grant = chat?.grant;
        panel.hidden = !chat;
        ask.disabled = !grant || earlier || chat.phase !== "ready";
        stop.hidden = stop.disabled = !grant || chat.stopped ||
            !["ready", "queued", "sending"].includes(chat.phase);
        if (!chat) return false;
        prepare.hidden = planNote.hidden = true;
        const waiting = ["queued", "sending"].includes(chat.phase);
        const labels = {
            closed: controls ? "Live chat is off." : "Live chat is off. Start a session in the owner terminal, then choose Latest.",
            expired: "Session expired. Unsent messages stay local. Start a new session to continue.",
            ready: "Live chat · " + chat.remaining + (chat.remaining === 1 ? " send left · ends " : " sends left · ends ") +
                new Date(chat.expires * 1000).toLocaleTimeString() + ".",
            queued: "Message saved. Waiting for the owner session. Stop live chat to cancel before dispatch.",
            sending: chat.stopped ? "Stopping after this reply." : "Waiting for ChatGPT. You can close this page.",
            paused: "Usage paused. Check included capacity before starting another session. No automatic retry.",
            interrupted: "Delivery uncertain. Check the private receipt. Do not resend."
        };
        sessionNote.textContent = labels[chat.phase] ?? "Live chat unavailable.";
        if (chat.phase === "ready") {
            sessionNote.textContent += " Send to ChatGPT shares this message and up to two previous live exchanges from this session. Stop live chat to end access.";
        }
        if (waiting) sessionNote.textContent += " Latest checks progress without sending again.";
        return waiting;
    }

    async function request(action, token) {
        const reply = await fetch("/chat", {method:"POST", cache:"no-store", redirect:"error",
            credentials:"same-origin", headers:{"Content-Type":"application/json",
                "X-AtomOS-Project":scope, "X-AtomOS-CSRF":token}, body:JSON.stringify(action)});
        if (reply.status === 403 && token === csrf) {
            clear();
            csrf = "";
            display("Sign in again to read saved activity.", "login");
        }
        if (!reply.ok) throw new Error();
        const result = await reply.json();
        if (result.live !== false) throw new Error();
        return result;
    }

    async function show(action, reads = 5, liveReads = 35) {
        if (!csrf || pending || busy) return;
        clearTimeout(refresh);
        const epoch = generation, token = csrf;
        const sending = ["send", "prepare", "ask"].includes(action.kind);
        const stopping = action.kind === "stop_session";
        ask.disabled = stop.disabled = true;
        pending = true;
        prepare.disabled = sdk.disabled = true;
        draft.disabled = example.disabled = older.disabled = latest.disabled = field("send").disabled = true;
        notice.textContent = sending ? "Saving locally…" : "Reading saved activity…";
        let ready = false;
        try {
            let message = "";
            if (sending || stopping) {
                const receipt = await request(action, token);
                if (epoch !== generation) return;
                if (sending) draft.value = "";
                message = stopping ? "Stop requested. A request already sent may finish." :
                    action.kind === "ask" ? "Live message saved." : action.kind === "prepare" ? "Saved locally. Check the ChatGPT status below." :
                    receipt.state === "completed" || receipt.state === "queued" ? "Saved locally." :
                    receipt.state === "duplicate" ? "Already saved. No repeat simulation." :
                    receipt.state === "interrupted" ? "Message saved. SDK reply interrupted. No retry." :
                    "Message saved. Simulation unavailable. Check the project limits.";
            }
            const page = await request(sending || stopping ? {kind:"page"} : action, token);
            if (epoch !== generation) return;
            list.replaceChildren();
            field("project").textContent = page.name;
            page.events.forEach(render);
            const steps = {
                empty: "Prepare saves one sample for terminal review. Only that message can go to OpenAI after approval. Use one line of up to 512 printable English keyboard characters.",
                prepared: "Saved locally. Review the message in the owner terminal. Choose Latest after approval.",
                claimed: "ChatGPT request claimed. Choose Latest to check for a reply. Do not resend.",
                interrupted: "No reply saved. Check the private receipt. Do not resend.",
                answered: "One ChatGPT reply saved. Further live requests are disabled.",
                unavailable: "ChatGPT preparation unavailable."
            };
            const plan = Object.hasOwn(steps, page.browser_state);
            prepare.hidden = planNote.hidden = !plan;
            prepare.disabled = !plan || !!action.before || page.browser_state !== "empty";
            planNote.textContent = plan ? steps[page.browser_state] : "";
            field("simulation").textContent = plan
                ? "Sample data only. Send locally and Test SDK offline use simulated replies."
                : offline;
            const enabled = typeof page.sdk_ready === "boolean";
            sdk.hidden = sdkNote.hidden = !enabled;
            sdk.disabled = !!action.before || page.sdk_ready !== true;
            sdkNote.textContent = !enabled ? "" : page.sdk_ready
                ? "Test SDK offline runs this message through the OpenAI SDK using a simulated reply. The SDK test and local math example share one hold."
                : "SDK test and math example paused by the simulation limit. Other local messages still work.";
            if (!action.before && (page.sdk_state === "queued" || page.sdk_state === "running")) {
                sdkNote.textContent = page.sdk_state === "queued" ? "Offline SDK test queued." : "Offline SDK test running.";
                sdkNote.textContent += " You can close this tab. Latest reads the saved result.";
                if (reads > 0) refresh = setTimeout(() => {
                    if (epoch === generation && !draft.value) show({kind:"page"}, reads - 1);
                }, 1200);
            }
            if (session(page, !!action.before) && !action.before) {
                clearTimeout(refresh);
                const remaining = liveReads;
                if (remaining > 0) refresh = setTimeout(() => {
                    if (epoch === generation) show({kind:"page"}, 0, remaining - 1);
                }, 1500);
            }
            before = page.events[0]?.cursor;
            older.hidden = !page.more;
            list.scrollTop = list.scrollHeight;
            notice.textContent = action.before ? "Earlier messages. Return to Latest to send." : message;
            ready = !action.before;
            clearTimeout(timer);
            timer = setTimeout(() => {
                clear();
                csrf = "";
                display("Check your session to continue.", "unknown");
            }, 30 * 60 * 1000);
        } catch {
            if (epoch !== generation) return;
            if (sending) draft.value = "";
            list.replaceChildren();
            older.hidden = true;
            notice.textContent = stopping ? "Stop uncertain. Check Latest and the saved session state." :
                sending ? "Delivery uncertain. Check Latest before sending again."
                : "Conversation unavailable. Check Latest to reconnect.";
        } finally {
            if (epoch === generation) {
                pending = latest.disabled = older.disabled = false;
                draft.disabled = field("send").disabled = !ready;
                example.disabled = !ready || !!draft.value;
                if (ready && sending) draft.focus();
            }
        }
    }

    draft.oninput = () => { example.disabled = !!draft.value; };
    example.onclick = () => {
        draft.value = "Reply with only the digit for 2 + 3.";
        example.disabled = true;
        draft.focus();
    };
    function submitMessage(submitter) {
        if (draft.disabled) return;
        if (!draft.value.trim() || new TextEncoder().encode(draft.value).length > 2048) {
            notice.textContent = "Enter a message of up to 2,048 UTF-8 bytes.";
            return;
        }
        const action = {kind:"send", key:crypto.randomUUID().replaceAll("-", ""), text:draft.value};
        if (submitter === ask) {
            if (!grant || panel.hidden || ask.disabled) return;
            if (new TextEncoder().encode(JSON.stringify({...action, grant})).length > 4096) {
                notice.textContent = "This message has too many special characters. Shorten it before sending.";
                return;
            }
            action.kind = "ask";
            action.grant = grant;
        }
        if (submitter === prepare) {
            if (prepare.hidden || prepare.disabled) return;
            if (!/^[ -~]{1,512}$/.test(draft.value) || draft.value.trim() !== draft.value) {
                notice.textContent = "Use 1–512 printable ASCII characters on one line without spaces at either end.";
                return;
            }
            action.kind = "prepare";
        }
        if (submitter === sdk) {
            if (sdk.hidden || sdk.disabled) return;
            action.sdk = true;
        }
        show(action);
    }
    field("compose").onsubmit = event => {
        event.preventDefault();
        submitMessage(event.submitter);
    };
    ask.onclick = () => submitMessage(ask);
    stop.onclick = () => {
        if (grant && !stop.hidden && !stop.disabled) show({kind:"stop_session", grant});
    };
    older.onclick = () => show({kind:"page", before});
    latest.onclick = () => show({kind:"page"});
    window.addEventListener("pagehide", () => { clear(); csrf = ""; });
    return {clear, latest: latest.onclick};
})();
