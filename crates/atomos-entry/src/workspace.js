"use strict";
// Reconnect reads the authenticated index before consulting the browser preference.
conversation = (() => {
    const projects = field("projects"), list = field("timeline"), draft = field("draft");
    const notice = field("notice"), create = field("create"), name = field("name");
    const stop = field("stop-session"), ask = field("ask"), compose = field("compose");
    const earlier = field("older"), latest = field("latest"), note = field("session-note");
    const controls = sessionControls(() => selected);
    const key = () => crypto.randomUUID().replaceAll("-", "");
    let selected, grant, before, poll, expiry, createKey, generation = 0, pending = false;

    // Fetch each fixed same-origin image once per sign-in, even during polling.
    const portraits = new Map();
    function instanceName() {
        const host = window.location?.hostname?.split(".")[0] ?? "";
        return /^[a-z][a-z0-9-]{0,31}$/i.test(host) && host !== "localhost"
            ? host[0].toUpperCase() + host.slice(1) : "AtomOS";
    }
    function speaker(role, label) {
        const author = document.createElement("strong"), icon = document.createElement("span");
        icon.className = "speaker";
        icon.setAttribute("aria-hidden","true");
        icon.textContent = role === "owner" ? "●" : role === "codex" ? ">_" :
            role === "instance" ? instanceName()[0] : "✳";
        author.append(icon,label);
        const path = {owner:"/owner-icon",instance:"/instance-icon",codex:"/codex-icon"}[role];
        if (!path) return author;
        if (!portraits.has(path)) {
            const image = document.createElement("img");
            image.src = path;
            portraits.set(path,image.decode().then(() => image).catch(() => null));
        }
        const pendingImage = portraits.get(path);
        pendingImage.then(image => {
            if (!image || portraits.get(path) !== pendingImage) return;
            const canvas = document.createElement("canvas");
            canvas.width = canvas.height = 96;
            const ctx = canvas.getContext("2d");
            if (!ctx) return;
            const size = Math.min(image.naturalWidth, image.naturalHeight);
            ctx.drawImage(image, (image.naturalWidth-size)/2, (image.naturalHeight-size)/2, size, size, 0, 0, 96, 96);
            icon.textContent = "";
            icon.append(canvas);
        });
        return author;
    }
    const planner = () => speaker("instance",instanceName());
    const work = projectWork(request, key, () => selected, () => show(selected), () => {
        if (pending || busy || !create.hidden || !field("unlock-form").hidden || draft.value) {
            notice.textContent = "Finish your review, project form or message before opening project work.";
            return false;
        }
        return true;
    }, planner);

    const manage = field("project-dialog"), confirm = field("confirm-name"), remove = field("confirm-delete");
    const del = field("delete-project"), trash = field("trash"), bin = field("trash-list");
    function dismiss() {
        if (manage.open) manage.close();
        bin.replaceChildren();
        field("project-dialog-title").textContent = confirm.value = "";
        remove.disabled = true;
        remove.onclick = confirm.oninput = null;
    }
    field("cancel-project").onclick = dismiss;
    manage.oncancel = event => {event.preventDefault(); dismiss();};
    function management(index) {
        const current = index.projects.find(p => p.id === selected);
        del.hidden = !Number.isInteger(current?.revision);
        trash.hidden = !index.trash?.length;
        field("project-actions").hidden = del.hidden && trash.hidden;
        function ready() {
            if (busy || pending || !create.hidden || !field("unlock-form").hidden || draft.value) {
                notice.textContent = "Finish your current draft or review first.";
                return false;
            }
            return true;
        }
        function change(p, kind) {
            if (!manage.open || pending) return;
            dismiss();
            return show(undefined,{kind,project:p.id,name:p.name,expected:p.revision});
        }
        function open(title, deleting) {
            field("project-dialog-title").textContent = title;
            field("confirm-label").hidden = confirm.hidden = remove.hidden = !deleting;
            manage.showModal();
        }
        del.onclick = () => {
            if (del.hidden || !ready()) return;
            if (current.phase !== "closed") {
                notice.textContent = "Close live chat before deleting this project.";
                return;
            }
            open("Delete “" + current.name + "”?", true);
            confirm.oninput = () => {remove.disabled = confirm.value !== current.name;};
            remove.onclick = () => {
                if (confirm.value === current.name) return change(current,"delete_project");
            };
            confirm.focus();
        };
        trash.onclick = () => {
            if (trash.hidden || !ready()) return;
            for (const p of index.trash) {
                const restore = document.createElement("button");
                restore.type = "button";
                restore.textContent = "Restore " + p.name;
                restore.onclick = () => change(p,"restore_project");
                bin.append(restore);
            }
            open("Trash",false);
        };
    }

    function resetThread() {
        dismiss();
        field("project-actions").hidden = del.hidden = trash.hidden = true;
        del.onclick = trash.onclick = null;
        work.reset();
        clearTimeout(poll);
        controls.reset();
        grant = before = undefined;
        earlier.hidden = compose.hidden = stop.hidden = ask.disabled = true;
        list.replaceChildren();
        note.textContent = notice.textContent = "";
        field("project").textContent = "Opening…";
    }
    function clear() {
        portraits.clear();
        generation++;
        resetThread();
        clearTimeout(expiry);
        projects.replaceChildren();
        selected = createKey = undefined;
        draft.value = name.value = "";
        create.hidden = true;
        pending = false;
        field("chat").inert = false;
    }

    async function request(body, token) {
        const response = await fetch("/chat", {method:"POST", cache:"no-store", redirect:"error",
            credentials:"same-origin", headers:{"Content-Type":"application/json",
                "X-AtomOS-Project":scope,"X-AtomOS-CSRF":token},body:JSON.stringify(body)});
        if (response.status === 403 && token === csrf) {
            clear();
            csrf = "";
            display("Sign in again to read saved activity.", "login");
        }
        if (!response.ok) throw Error();
        const result = await response.json();
        if (token !== csrf || result.live !== false) throw Error();
        return result;
    }

    function render(event) {
        const row = document.createElement("li");
        const text = document.createElement("div");
        const live = event.kind === "browser_answer";
        const owner = event.actor === "owner", codex = event.actor === "codex" || event.actor === "codex_live";
        row.className = owner ? "mine" : codex ? "codex" : live ? "answer" : "activity";
        const role = owner ? "owner" : codex ? "codex" : live || event.actor === "provider" ? "provider" : "instance";
        const author = speaker(role, owner ? "You" : event.actor === "codex_live" ? "Codex · unverified" : codex ? "Codex · offline simulation" :
            live ? "ChatGPT · unverified" : event.actor === "provider" ? "Simulation" : instanceName());
        if (event.kind === "commit_activity") {
            const job = document.createElement("small");
            job.textContent = "Task " + event.task.slice(0,8);
            author.append(job);
        }
        text.dir = "auto";
        text.textContent = event.forgotten ? "Message removed" : event.text ??
            ({corrected:"Message corrected",forgotten:"Message removed",
                replay_started:"Simulation started",replay_queued:"Simulation queued"}[event.kind] ?? "Project activity");
        if (event.kind === "commit_activity" && event.actor === "instance" && !event.forgotten) {
            const match = /^Verified GitHub branch atomos-([a-f0-9]{64})\. (https:\/\/github\.com\/[a-zA-Z0-9-]+\/[a-zA-Z0-9_.-]+\/commit\/[a-f0-9]{40})$/.exec(event.text);
            if (match && match[1] === event.task) {
                const link = document.createElement("a");
                link.href = match[2];
                link.target = "_blank";
                link.rel = "noopener noreferrer";
                link.textContent = "View verified commit on GitHub";
                text.textContent = "";
                text.append(link);
            }
        }
        row.append(author,text);
        work.decorate(event, row, text);
        list.append(row);
    }

    const preference = "atomos.workspace.lastProject";
    function remembered(items) {
        try {
            const id = window.localStorage.getItem(preference);
            return items.find(p => p.id === id)?.id;
        } catch {
            return undefined; // Storage may be disabled on this device.
        }
    }

    function sidebar(items, chosen) {
        const active = items.find(p => ["ready","sending","queued"].includes(p.phase));
        selected = chosen ?? remembered(items) ?? active?.id ?? items[0].id;
        if (!items.some(p => p.id === selected)) throw Error();
        projects.replaceChildren();
        for (const p of items) {
            const button = document.createElement("button");
            button.type = "button";
            button.title = p.name;
            button.textContent = p.name + (p === active ? " · Live" : "");
            button.setAttribute("aria-current", String(p.id === selected));
            button.onclick = () => {
                if (p.id === selected || pending) return;
                if (!field("unlock-form").hidden || draft.value || !create.hidden) {
                    notice.textContent = "Finish or cancel the review, project form or draft before switching.";
                    return;
                }
                show(p.id);
            };
            projects.append(button);
        }
        return active;
    }

    function present(page, active, older, reads) {
        const s = page.chat_session;
        field("project").textContent = page.name;
        before = page.events[0]?.cursor;
        earlier.hidden = !page.more;
        const events = page.events.filter(e => e.kind !== "project_created");
        work.enable(page.work_enabled && !["queued","sending"].includes(s.phase), page.commit_enabled);
        events.forEach(render);
        if (!events.length) notice.textContent = page.work_enabled ? "Choose Project work to inspect files or draft a specification, or start live chat." : "Your Git project is ready. Start live chat to begin.";
        list.scrollTop = list.scrollHeight;
        grant = s.grant;
        const waiting = ["queued","sending"].includes(s.phase);
        const ready = s.phase === "ready" && !!grant && !s.stopped;
        stop.hidden = !grant || s.stopped || !(ready || waiting);
        compose.hidden = ask.disabled = !ready || older;
        const other = active && active.id !== selected;
        controls.show(!older && !other && ["closed","expired","paused"].includes(s.phase));
        const labels = {closed:"Live chat is off.",expired:"Session expired.",
            queued:"Saved. Waiting to send…",sending:s.stopped?"Stopping after this reply…":"Waiting for ChatGPT…",
            interrupted:"Delivery uncertain. Check the receipt before continuing.",
            paused:"Usage paused. Check your available allowance before starting again."};
        note.textContent = other ? "Stop live chat in " + active.name + " to start here." :
            ready ? s.remaining + (s.remaining === 1 ? " send left · until " : " sends left · until ") + new Date(s.expires*1000).toLocaleTimeString() +
                " · Includes up to two recent chats. Code proposals stay separate." :
                labels[s.phase] ?? "Live chat unavailable.";
        if (older) notice.textContent = "Earlier messages. Choose Latest to return.";
        if ((waiting || page.commit_pending) && !older && reads > 0 && !draft.value && !field("work-panel").open)
            poll = setTimeout(() => {
                if (!draft.value && !field("work-panel").open && field("unlock-form").hidden &&
                    !manage.open && create.hidden) return show(selected, null, reads-1);
            }, 1500);
        if (waiting && !reads) notice.textContent = "Choose Latest to check progress. Do not resend.";
    }

    async function show(chosen, action, reads = 35) {
        if (pending || busy || !csrf) return;
        const token = csrf, epoch = ++generation;
        const switching = chosen !== selected;
        const send = action?.kind === "ask", adding = action?.kind === "create";
        const moving = ["delete_project","restore_project"].includes(action?.kind);
        const wrap = action => ({kind:"conversation",project:selected,action});
        pending = field("chat").inert = true;
        resetThread();
        try {
            if (moving) {
                const result = await request(action,token);
                if (epoch !== generation) return;
                if (result.project !== action.project || result.revision !== action.expected+1 ||
                    result.deleted !== (action.kind==="delete_project")) throw Error();
                if (!result.deleted) chosen = result.project;
            } else if (adding) {
                const created = await request(action, token);
                if (epoch !== generation) return;
                chosen = created.id;
                create.hidden = true;
                name.value = "";
                createKey = undefined;
            } else if (send || action?.kind === "stop_session") {
                await request(wrap(action),token);
                if (epoch !== generation) return;
                if (send) draft.value = "";
            }
            const index = await request({kind:"projects"},token);
            if (epoch !== generation) return;
            if (!action && chosen && !index.projects.some(p => p.id===chosen) &&
                index.trash?.some(p => p.id===chosen)) chosen = undefined;
            const active = sidebar(index.projects,chosen);
            const page = await request(wrap({kind:"page",before:action?.before}),token);
            if (epoch !== generation || page.project !== selected) throw Error();
            present(page,active,!!action?.before,reads);
            management(index);
            if (moving) notice.textContent = action.kind==="delete_project" ?
                "Moved to Trash. Your repository and history are preserved." : "Project restored.";
            // Other tabs can poll or finish sends without overwriting the owner's choice.
            if (adding || switching) {
                try { window.localStorage.setItem(preference,selected); }
                catch { /* A blocked preference must not turn a successful create into a retry. */ }
            }
            clearTimeout(expiry);
            expiry = setTimeout(() => {
                clear(); csrf = "";
                display("Check your session to continue.", "unknown");
            },30*60*1000);
            if (send && !compose.hidden) draft.focus();
        } catch {
            if (epoch !== generation) return;
            if (send) draft.value = "";
            field("project").textContent = "Unavailable";
            notice.textContent = moving ? "Check Latest before trying again. Close live chat and resolve unfinished jobs first." :
                adding ? "Creation uncertain. Check Latest before retrying the same name." :
                action ? "Check Latest before trying again. No automatic retry." : "Unable to open this project. Check Latest.";
        } finally {
            if (epoch === generation) pending = field("chat").inert = false;
        }
    }

    field("new-project").onclick = () => {
        if (pending || !field("unlock-form").hidden || draft.value) {
            notice.textContent = "Finish your review or draft first.";
            return;
        }
        create.hidden = false;
        name.focus();
    };
    field("dismiss").onclick = () => {create.hidden = true; name.value = "";};
    create.onsubmit = event => {
        event.preventDefault();
        const title = name.value.trim();
        if (!title || new TextEncoder().encode(title).length > 64) {
            notice.textContent = "Enter a project name of up to 64 UTF-8 bytes.";
            return;
        }
        if ([...projects.children].some(button => button.title.toLowerCase() === title.toLowerCase())) {
            notice.textContent = "This name is already in use. Select the project in the sidebar.";
            return;
        }
        if (draft.value || !field("unlock-form").hidden) {
            notice.textContent = "Finish your review or draft first.";
            return;
        }
        if (createKey?.name !== title) createKey = {kind:"create",name:title,key:key()};
        return show(selected,createKey);
    };
    compose.onsubmit = event => {
        event.preventDefault();
        if (compose.hidden || ask.disabled || !grant) return;
        const action = {kind:"ask",key:key(),grant,text:draft.value};
        const bytes = s => new TextEncoder().encode(s).length;
        if (!draft.value.trim() || bytes(draft.value)>2048 || bytes(JSON.stringify(action))>3950) {
            notice.textContent = "Enter a message of up to 2,048 UTF-8 bytes. Limit special characters.";
            return;
        }
        return show(selected,action);
    };
    draft.onkeydown = e => {
        if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
            e.preventDefault();
            compose.requestSubmit();
        }
    };
    stop.onclick = () => {
        if (grant && !stop.hidden) {
            draft.value = "";
            return show(selected,{kind:"stop_session",grant});
        }
    };
    earlier.onclick = () => {
        if (!field("unlock-form").hidden || draft.value) {
            notice.textContent = "Finish your review or draft before browsing earlier messages.";
            return;
        }
        return show(selected,{kind:"page",before});
    };
    latest.onclick = () => { if (field("unlock-form").hidden) return show(selected); };
    window.addEventListener("pagehide", () => {clear(); csrf = "";});
    return {clear,latest:() => show(selected)};
})();
