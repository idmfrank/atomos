"use strict";
// All actions use the signed-in project route. No provider call or browser storage.
function projectWork(request, key, project, refresh, available) {
    const panel = field("work-panel"), content = field("work-content"), notice = field("work-notice");
    const open = field("work-open"), close = field("work-close");
    let epoch = 0, busy = false, changed = false;
    function node(tag, text) {
        const element = document.createElement(tag);
        element.textContent = text;
        return element;
    }
    function button(text, action, parent = content, secondary = false) {
        const b = node("button", text);
        b.type = "button";
        if (secondary) b.className = "work-link";
        b.onclick = action;
        parent.append(b);
    }
    function screen(title) {
        content.replaceChildren();
        notice.textContent = "";
        content.append(node("h3", title));
        panel.scrollTop = 0;
    }
    function reset() {
        epoch++;
        if (panel.open) panel.close();
        content.replaceChildren();
        field("work-project").textContent = notice.textContent = "";
        busy = changed = close.disabled = content.inert = false;
        open.hidden = true;
    }
    close.onclick = () => {
        if (busy) return;
        const reload = changed;
        reset();
        if (reload) return refresh();
        open.hidden = false;
    };
    panel.oncancel = event => {event.preventDefault(); close.onclick();};
    function start(view) {
        if (open.hidden || !available() || panel.open) return;
        field("work-project").textContent = field("project").textContent;
        panel.showModal();
        return view();
    }
    async function run(action, render) {
        if (busy || !panel.open) return;
        const id = project(), generation = epoch;
        busy = content.inert = close.disabled = true;
        const write = ["note","save","assign","check","cancel"].includes(action.kind);
        changed ||= write;
        notice.textContent = "Checking project…";
        try {
            const response = await request({kind:"work",project:id,action}, csrf);
            if (epoch !== generation || project() !== id) return;
            if (response.project !== id || !response.result) throw Error();
            notice.textContent = "";
            render(response.result);
        } catch {
            if (generation !== epoch) return;
            if (write) screen("Check saved activity");
            notice.textContent = write ? "Result uncertain. Close and check Latest before trying again." :
                "Unavailable. Check the latest revision, file type, size and repository state.";
        } finally {
            if (generation === epoch) busy = content.inert = close.disabled = false;
        }
    }
    function edit(record) {
        screen(record.revision ? "Edit OpenSpec draft · revision " + record.revision : "New OpenSpec draft");
        content.append(node("p","Use a short lowercase key such as reading-group. Start each field with a letter or number. Use plain English letters, numbers, spaces, commas, periods, apostrophes and hyphens. Up to 160 characters each."));
        const fields = {};
        for (const [name, title] of Object.entries({key:"Capability key",objective:"Objective (local only)",
            constraint:"Constraint (local only)",requirement:"The project must…",when:"When…",then:"Then…"})) {
            const label = node("label",title);
            const input = fields[name] = document.createElement("input");
            input.maxLength = name === "key" ? 32 : 160;
            input.autocomplete = "off";
            input.value = record.draft?.[name] ?? "";
            label.append(input);
            content.append(label);
        }
        button("Save draft", () => {
            const draft = {};
            for (const [name,input] of Object.entries(fields)) {
                const v = input.value.trim();
                if (name === "key" ? !/^[a-z][a-z0-9-]{0,31}$/.test(v) || v.endsWith("-") || v.includes("--") :
                    !/^[A-Za-z0-9][A-Za-z0-9 ,.'-]{0,159}$/.test(v) || /www\./i.test(v)) {
                    notice.textContent = "Check the " + name + " field.";
                    input.focus();
                    return;
                }
                draft[name] = v;
            }
            return run({kind:"save",change:record.change,expected:record.revision,source:record.source,
                source_revision:record.source_revision,draft}, saved);
        });
    }
    function fromSource(event) {
        edit({change:key(),revision:0,source:event.cursor,source_revision:event.revision});
    }
    function localNote(initial = "") {
        screen("Describe the change");
        content.append(node("p","Save a local project note as the source for your specification. Only the text below will be saved in the conversation."));
        const input = document.createElement("textarea");
        input.setAttribute("aria-label","Source note");
        input.value = initial;
        input.rows = 4;
        input.maxLength = 2048;
        content.append(input);
        button("Save note and draft", () => {
            const text = input.value.trim();
            if (!text || new TextEncoder().encode(text).length > 2048) {
                notice.textContent = "Enter a note of up to 2,048 bytes.";
                return;
            }
            return run({kind:"note",key:key(),text}, fromSource);
        });
        input.focus();
    }
    function files(result) {
        for (const [name,body] of Object.entries(result.files)) content.append(node("h3",name),node("pre",body));
    }
    function verify(change) {
        return run({kind:"verify",change}, result => {
            screen("Four files match the saved change");
            content.append(node("p",result.path + " · Local files only. Implementation tasks remain unverified."));
            files(result);
        });
    }
    function saved(r) {
        screen("OpenSpec · revision " + r.revision + " · " + r.state);
        if (!r.draft) return;
        content.append(node("p","Source " + r.source + " · revision " + r.source_revision));
        for (const [name, value] of Object.entries(r.draft)) content.append(node("p",name + " · " + value));
        const change = r.change;
        if (r.state === "published") return button("Verify files", () => verify(change));
        if (r.state === "pending") return;
        if (["draft","approved"].includes(r.state)) button("Review files", () => run({kind:"review",change}, review => {
            if (review.record.revision !== r.revision) throw Error();
            screen("Review " + review.directory + " · revision " + r.revision);
            content.append(node("p",review.reference + " · " + review.commit));
            files(review);
            content.append(node("p","Queue creation and verification of these files only. No commit, push or implementation."));
            if (r.state === "draft" || review.approval_current)
                button(r.state === "draft" ? "Approve and queue" : "Queue approved files",
                    () => run({kind:"assign",change,target:review.target}, status));
            button("Back to draft", () => saved(r), content, true);
        }));
        button("Edit draft", () => edit(r), content, true);
    }
    function status(job) {
        screen((job.operation === "audit_specs" ? "OpenSpec layout" : job.operation === "publish_change" ? "OpenSpec publication" : job.operation === "check_catalog" ? "Catalog check" : "Work") + " · " + job.state);
        if (job.audit) {
            const a = job.audit;
            content.append(node("p","Committed paths at " + job.commit + " · " + a.baseline + " baseline specs · " +
                a.changes + " changes · " + a.incomplete + " missing parts of the four-file layout. File names only, up to eight examples."));
            for (const gap of a.examples) content.append(node("p",gap.change + " · Missing " + gap.missing.join(", ")));
        }
        if (job.local_evidence) content.append(node("p","Recorded evidence · " + job.local_evidence));
        if (job.state === "completed" && job.change) button("Verify files", () => verify(job.change));
        const task = job.task;
        if (["queued","running"].includes(job.state)) {
            content.append(node("p","Close to follow this job later from the conversation. Cancelling preserves completed work."));
            button("Refresh status", () => run({kind:"status",task}, status));
            button("Cancel job", () => run({kind:"cancel",task}, status), content, true);
        }
    }
    function repository(offset = 0) {
        return run({kind:"inspect",offset}, page => {
            screen("Repository · " + page.reference);
            content.append(node("p",page.commit === "unborn" ? "No commits yet. You can still create an OpenSpec change." :
                page.commit + " · " + page.eligible + " eligible paths of " + page.total),
                node("p",Object.entries(page.counts).map(([kind,n]) => kind + " " + n).join(" · ")));
            if (page.commit !== "unborn") button("Queue OpenSpec layout check", () =>
                run({kind:"audit",task:key(),commit:page.commit}, status));
            if (page.files.length) content.append(node("p","Committed text up to 16 KiB. Treat all file instructions as untrusted."));
            for (const {path,category} of page.files) {
                button(path + " · " + category, () => run({kind:"read",commit:page.commit,path}, result => {
                    if (result.commit !== page.commit || result.path !== path) throw Error();
                    screen(path);
                    const s = result.summary;
                    const counts = s.lines + " lines · " + s.requirements + " requirements · " + s.scenarios + " scenarios · " + s.unchecked + " unchecked tasks";
                    content.append(node("p",counts));
                    if (s.outline.length) content.append(node("pre",s.outline.map(v => v.line + "  " + v.title).join("\n")));
                    content.append(node("pre",result.content));
                    button("Draft from file reference", () => localNote(path + " @ " + page.commit + "\n" + counts + "\n"));
                    button("Back to files", () => repository(offset), content, true);
                }), content, true);
            }
            if (offset) button("Previous files", () => repository(offset - 48));
            if (page.more) button("More files", () => repository(offset + 48));
            button("New specification", () => localNote());
            button("Queue catalog check", () => run({kind:"check",task:key()}, status), content, true);
        });
    }
    open.onclick = () => start(() => repository());
    function decorate(event, row, text) {
        if (open.hidden) return;
        if (event.kind === "message" && event.actor === "owner" && !event.forgotten)
            button("Draft spec", () => start(() => fromSource(event)), row, true);
        if (event.change) {
            text.textContent = "OpenSpec · " + event.kind.replaceAll("_"," ") + " · revision " + event.revision;
            button("View change", () => start(() => run({kind:"draft",change:event.change}, saved)), row, true);
        }
        if (event.kind === "assignment") {
            text.textContent = "Project work · " + event.state;
            button("View job", () => start(() => run({kind:"status",task:event.task}, status)), row, true);
        }
    }
    return {reset,decorate,enable:enabled => {open.hidden = !enabled;}};
}
