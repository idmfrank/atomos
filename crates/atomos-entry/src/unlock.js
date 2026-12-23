// Independent of the message composer. No secret in a message, URL or web storage.
// Capability query only. No credential or grant is returned.
function serverUnlock(prefix,secret) {
    const option=field(prefix+"-saved"), line=field(prefix+"-saved-option");
    const manual=field(prefix+"-manual");
    let sequence=0;
    const reset=()=>{
        sequence++;
        secret.disabled=manual.hidden=option.checked=false;
        line.hidden=true;
        secret.required=true;
        option.onchange=null;
    };
    async function show(project,current) {
        reset();
        if(!project || !csrf) return;
        const version=sequence,token=csrf;
        const valid=()=>sequence===version && token===csrf && current();
        // A cold account service may outlast one HTTPS request. Only this
        // read-only capability query can repeat. Never replay a review or send.
        for(let attempt=0;attempt<2 && valid();attempt++) {
            try {
                const body=new TextEncoder().encode(project+crypto.randomUUID().replaceAll("-","")+"vault");
                const response=await fetch("/chat-session",{method:"POST",credentials:"same-origin",
                    redirect:"error",cache:"no-store",body,headers:{"Content-Type":"application/octet-stream",
                        "X-AtomOS-Project":scope,"X-AtomOS-CSRF":token}});
                if(response.status===409 || response.status===503) continue;
                if(!response.ok) return false;
                const answer=await response.text();
                if(!valid()) return false;
                if(answer!=="saved") return answer==="unavailable";
                option.onchange=()=>{
                    secret.value="";
                    manual.hidden=secret.disabled=option.checked;
                    secret.required=!option.checked;
                };
                option.checked=true;
                option.onchange();
                line.hidden=false;
                return true;
            } catch { /* The connection may close while the service starts. */ }
        }
        return false;
    }
    return {reset,show,selected:()=>!line.hidden && option.checked};
}

function sessionControls(project = () => "") {
    const panel = field("live-controls");
    if (!panel) return null;
    const form = field("unlock-form"), begin = field("begin-live");
    const secret = field("session-pass"), limit = field("session-limit");
    const review = field("approval"), consent = field("included"), approve = field("approve-live");
    const note = field("unlock-note"), inputs = field("unlock-fields"), cancel = field("cancel-live");
    const vault=serverUnlock("session",secret);
    const checking=field("access-check");
    const workspace=!!field("queue");
    field("session-count").hidden=limit.disabled=workspace;
    let id, challenge, timer, count, sending, epoch = 0;
    function reset() {
        epoch++;
        vault.reset();
        checking.hidden=true;
        clearTimeout(timer);
        form.hidden = review.hidden = panel.hidden = true;
        begin.hidden = inputs.hidden = cancel.disabled = consent.checked = sending = false;
        approve.disabled = true;
        secret.value = note.textContent = "";
        challenge = id = undefined;
    }
    function error(message) {
        challenge = undefined;
        review.hidden = true;
        cancel.disabled = false;
        note.textContent = message;
    }
    async function exchange(action, password) {
        const version = epoch, token = csrf;
        if (!token || !id || sending) return;
        sending = true;
        const prefix = new TextEncoder().encode(project() + id + action);
        const data = new Uint8Array(prefix.length + (password?.length ?? 0));
        data.set(prefix);
        if (password) { data.set(password, prefix.length); password.fill(0); }
        try {
            const result = await fetch("/chat-session", {method:"POST", credentials:"same-origin",
                redirect:"error", cache:"no-store", body:data,
                headers:{"Content-Type":"application/octet-stream","X-AtomOS-Project":scope,"X-AtomOS-CSRF":token}});
            const reply = await result.text();
            if (version !== epoch || csrf !== token) return;
            if (action === "cancel") {
                reset();
                conversation.latest();
                return;
            }
            if (!result.ok) throw new Error();
            if (reply === "unavailable" && !cancel.disabled) {
                id = undefined;
                error(vault.selected() ?
                    "Saved access couldn’t open a session. Check for a pending review or a usage pause." :
                    "Couldn’t unlock this session. Check the passphrase and close any pending review.");
                return;
            }
            if (reply === "active" || reply === "cancelled") {
                reset();
                conversation.latest();
                return;
            }
            if (reply === "checking" || reply === "opening") {
                cancel.disabled = reply === "opening";
                note.textContent = cancel.disabled ? "Starting session…" : "Checking account history locally…";
                if (++count > 125) throw new Error();
                timer = setTimeout(() => exchange("status"), 1000);
                return;
            }
            const match = /^review ([a-f0-9]{64}) (\d+) (\d+) (\d+) (\d+) (\d+)$/.exec(reply);
            if (!match || action.startsWith("approve")) throw new Error();
            const [,digest,turns,prior,held,total,deadline] = match;
            challenge = digest;
            note.textContent = workspace ?
                "gpt-6.3-astra · Chat until you stop, usage pauses or 4 hours pass. " +
                "Chat and approved proposals use the plan. " + prior + " prior calls, " + held +
                " retained planning units including unresolved usage. Space for " + turns + " more usage records. " +
                "At most " + total + " aggregate planning units. No output cap. This can exhaust included usage." :
                "gpt-6.3-astra · " + turns + " messages · up to 4 hours. " +
                prior + " prior calls, " + held + " retained planning units including unresolved usage. " +
                total + " maximum aggregate planning units. No provider output cap. This can exhaust included usage.";
            consent.checked = false;
            approve.disabled = true;
            review.hidden = false;
            timer = setTimeout(() => error("Review expired. Cancel and start again."),
                Math.max(0, Math.min(120000, Number(deadline)*1000-Date.now())));
        } catch {
            if (version === epoch) {
                id = undefined;
                error("Session status uncertain. Cancel and check Latest. This control sends no messages.");
            }
        } finally {
            data.fill(0);
            if (version === epoch) sending = false;
        }
    }
    begin.onclick = () => {
        if (!csrf || panel.hidden || begin.hidden) return;
        reset();
        panel.hidden = form.hidden = false;
        begin.hidden = true;
        if (project()) {
            field("share-note").textContent="Send to ChatGPT shares your message and up to two earlier chat exchanges. A reviewed code proposal shares just the displayed prompt and can add or update tested functions locally. No files, tools, automatic retry or paid fallback. Any signed-in owner tab can send. Use Stop live chat to end access.";
        }
        const selected=project();
        const version=epoch;
        const current=()=>version===epoch && !form.hidden && selected===project();
        inputs.hidden=workspace;
        checking.hidden=!workspace;
        return vault.show(selected,current).then(ok=>{
            if(!current()) return;
            checking.hidden=true;
            if(workspace && !ok) {
                error("Couldn’t check saved access. Cancel and reopen the review. No message sent.");
                return;
            }
            inputs.hidden=false;
            if(!secret.disabled) secret.focus();
        });
    };
    form.onsubmit = event => {
        event.preventDefault();
        if (!csrf || sending || form.hidden || inputs.hidden) return;
        const saved=vault.selected();
        const bytes = saved ? new Uint8Array(0) : new TextEncoder().encode(secret.value);
        secret.value = "";
        if ((!saved && (bytes.length < 20 || bytes.length > 1024)) || (!workspace && !/^(?:[1-9]|[12][0-9]|3[0-2])$/.test(limit.value))) {
            bytes.fill(0);
            error("Use a 20–1,024 byte passphrase.");
            return;
        }
        id = crypto.randomUUID().replaceAll("-", "");
        count = 0;
        inputs.hidden = true;
        return exchange((saved ? "saved unlock" : "unlock") + (workspace ? "*" : limit.value) + "\n", bytes);
    };
    consent.onchange = () => { approve.disabled = !consent.checked || !challenge; };
    approve.onclick = () => {
        if (!challenge || sending || !consent.checked || review.hidden) return;
        clearTimeout(timer);
        const decision = challenge;
        challenge = undefined;
        approve.disabled = cancel.disabled = review.hidden = true;
        return exchange("approve" + decision);
    };
    cancel.onclick = () => {
        if (cancel.disabled) return;
        if (id && !sending) {
            clearTimeout(timer);
            challenge = undefined;
            review.hidden = cancel.disabled = true;
            return exchange("cancel");
        }
        reset();
        conversation.latest();
    };
    return {reset, show(allowed) {
        if (!allowed) reset();
        else panel.hidden = false;
    }};
}
