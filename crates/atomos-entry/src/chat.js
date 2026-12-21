// Served only with the offline project scope. Never store a session, draft or
// pending submission in the browser. Every reconnect starts with a read.
conversation = (() => {
    const list = field("timeline"), draft = field("draft"), notice = field("notice");
    const older = field("older"), latest = field("latest"), example = field("example");
    const sdk = field("sdk"), sdkNote = field("sdk-note");
    const prepare = field("prepare"), planNote = field("plan-note");
    const offline = field("simulation").textContent;
    let generation = 0, pending = false, before, timer, refresh;

    function clear() {
        generation++;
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

    async function show(action, reads = 5) {
        if (!csrf || pending || busy) return;
        clearTimeout(refresh);
        const epoch = generation, token = csrf;
        const sending = action.kind === "send" || action.kind === "prepare";
        pending = true;
        prepare.disabled = sdk.disabled = true;
        draft.disabled = example.disabled = older.disabled = latest.disabled = field("send").disabled = true;
        notice.textContent = sending ? "Saving locally…" : "Reading saved activity…";
        let ready = false;
        try {
            let message = "";
            if (sending) {
                const receipt = await request(action, token);
                if (epoch !== generation) return;
                draft.value = "";
                message = action.kind === "prepare" ? "Saved locally. Check the ChatGPT status below." :
                    receipt.state === "completed" || receipt.state === "queued" ? "Saved locally." :
                    receipt.state === "duplicate" ? "Already saved. No repeat simulation." :
                    receipt.state === "interrupted" ? "Message saved. SDK reply interrupted. No retry." :
                    "Message saved. Simulation unavailable. Check the project limits.";
            }
            const page = await request(sending ? {kind:"page"} : action, token);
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
            notice.textContent = sending ? "Delivery uncertain. Check Latest before sending again."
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
    field("compose").onsubmit = event => {
        event.preventDefault();
        if (draft.disabled) return;
        if (!draft.value.trim() || new TextEncoder().encode(draft.value).length > 2048) {
            notice.textContent = "Enter a message of up to 2,048 UTF-8 bytes.";
            return;
        }
        const action = {kind:"send", key:crypto.randomUUID().replaceAll("-", ""), text:draft.value};
        if (event.submitter === prepare) {
            if (prepare.hidden || prepare.disabled) return;
            if (!/^[ -~]{1,512}$/.test(draft.value) || draft.value.trim() !== draft.value) {
                notice.textContent = "Use 1–512 printable ASCII characters on one line without spaces at either end.";
                return;
            }
            action.kind = "prepare";
        }
        if (event.submitter === sdk) {
            if (sdk.hidden || sdk.disabled) return;
            action.sdk = true;
        }
        show(action);
    };
    older.onclick = () => show({kind:"page", before});
    latest.onclick = () => show({kind:"page"});
    window.addEventListener("pagehide", () => { clear(); csrf = ""; });
    return {clear, latest: latest.onclick};
})();
