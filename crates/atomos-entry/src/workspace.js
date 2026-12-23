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
    }, resume, reviewPlan);

    const send = field("local-send"), topic = field("new-topic"), label = field("compose-label");
    let local = false, follow, card, commits = false;
    function composer(answer) {
        follow = answer;
        topic.hidden = !answer;
        send.hidden = !local;
        send.textContent = answer ? "Reply" : "Send";
        ask.hidden = ask.disabled || !!answer;
        label.textContent = local ? (answer ? "Reply to " : "Message ") + instanceName() + " · local" : "Message ChatGPT";
        draft.placeholder = answer ? "Your answer…" : local ? "What would you like to build or change?" : "Write a message…";
    }
    topic.onclick = () => {
        if (draft.value) {
            notice.textContent = "Clear your answer before starting another request.";
            return;
        }
        composer();
        notice.textContent = "Starting a new request. Your earlier answers are still here.";
        draft.focus();
    };
    function part(parent, tag, text) {
        const item = document.createElement(tag);
        item.textContent = text;
        parent.append(item);
        return item;
    }
    function reply(author = planner()) {
        if (card) {
            for (const item of card.children) if (item.tagName === "BUTTON") item.hidden = true;
        }
        card = document.createElement("li");
        card.className = "plan";
        card.setAttribute("aria-live","polite");
        card.append(author);
        list.append(card);
        return card;
    }
    function choice(box, title, act, secondary = false) {
        const btn = part(box,"button",title);
        btn.type = "button";
        btn.hidden = false;
        if (secondary) btn.className = "work-link";
        btn.onclick = () => {
            if (box === card && !btn.hidden) return act();
        };
    }
    function describe(box, d) {
        const scenario = d.requirement.startsWith("ensure that when ");
        part(box,"h3",scenario ? d.objective : d.requirement.replace(/^(numbers|text) /,""));
        if (!scenario && !d.objective.startsWith("Implement ")) part(box,"p",d.objective);
        if (scenario) {
            part(box,"p","When " + d.when + ", " + d.then);
        } else {
            part(box,"p",d.when + " → " + d.then);
        }
        part(box,"p",d.constraint);
        const tasks = part(box,"ol","");
        part(tasks,"li",scenario ? "Add the requested behavior." : "Implement the rule.");
        part(tasks,"li",scenario ? "Test the result when the event occurs." : "Test the examples above.");
    }
    function question(plan) {
        const tips = {
            conflict:"Your examples disagree with the rule. ",
            limits:"Try up to four steps, with numbers between −1000 and 1000.",
            format:"Try one short line in plain English. For example, “Build a reading tracker”.",
            scenario:"Describe one event and result. For example, “When a report is ready, show the total.”",
            examples:"Give two different inputs and expected results, such as 2 -> 4, 3 -> 9."
        };
        return (plan.reason === "conflict" ? tips.conflict : "") +
            (plan.question || tips[plan.reason] || "What is one thing the project should do?");
    }
    function assisted(plan) {
        if (plan.state !== "simulated") {
            const box = reply();
            const status = {
                sending: "Codex planning was claimed. Waiting for confirmation. I won’t send it again.",
                paused: "Planning paused at a usage limit. No automatic retry.",
                unknown: "I couldn’t confirm the planning result. I won’t send it again.",
                invalid: "The returned plan didn’t pass validation. No tasks were created."
            };
            part(box,"p",status[plan.state] || "I saved your full request. It needs Codex planning. Waiting for an authorized planner. No work has started.");
            return;
        }
        const box = reply(speaker("codex","Codex · simulated plan"));
        const p = plan.proposal;
        part(box,"h3",p.objective);
        part(box,"p","Offline preview using a sample response. No work has started.");
        for (const assumption of p.assumptions) part(box,"p","Assumption · " + assumption);
        const tasks = part(box,"ol","");
        for (const task of p.tasks) {
            const item = part(tasks,"li",task.action);
            part(item,"p","Check · " + task.check);
            if (task.after.length) part(item,"p","After task " + task.after.join(", "));
        }
        for (const q of p.questions) part(box,"p","Decision needed · " + q);
    }
    function discussion(plan, active) {
        const p = plan.proposal;
        if (p) {
            const box = reply(speaker("codex","Codex \u00b7 saved proposal"));
            part(box,"h3",p.objective);
            part(box,"small","Unverified suggestion. " + plan.usage.input + " input and " + plan.usage.output + " output tokens reported.");
            for (const item of p.assumptions) part(box,"p","Assumption \u00b7 " + item);
            if (!plan.question) {
                const tasks = part(box,"ol","");
                for (const task of p.tasks) {
                    const row = part(tasks,"li",task.action);
                    part(row,"p","Check \u00b7 " + task.check);
                    if (task.after.length) part(row,"small","After task " + task.after.join(", "));
                }
            }
        }
        const box = reply();
        if (plan.question) {
            part(box,"small","Question " + plan.number + " of " + plan.count);
            part(box,"p",plan.question);
            if (active && plan.review) composer({kind:"plan_reply",review:plan.review});
            return;
        }
        if (plan.answers.length) {
            part(box,"h3","Your decisions");
            plan.answers.forEach((answer,i) => {
                part(box,"small",p.questions[i]);
                part(box,"p",answer);
            });
        }
        const count = p.tasks.length + (p.tasks.length === 1 ? " task" : " tasks");
        if (plan.state === "saved") {
            if (plan.build_state) {
                part(box,"p","Saved " + count + ". Build status · " + (plan.build_state==="waiting"?"waiting for owner review":plan.build_state));
                return;
            }
            part(box,"p","Saved " + count + " in this project. Work has not started.");
            if (active && plan.build) {
                const action = {kind:"build_tasks",source:plan.build.source,saved:plan.build.saved};
                choice(box,"Review local build",() => localAction(action, result => {
                    const review = reply();
                    if (result.state === "unsupported") {
                        part(review,"p","No local recipe matches. Codex can propose an offline app with forms, lists, calculations and printing. Nothing has been shared.");
                        const design = {...action,kind:"design_tasks"};
                        choice(review,"Review assisted build",() => localAction(design, preview => {
                            const card=reply();
                            if (preview.state!=="preview") {
                                part(card,"p","Build status · "+preview.state);
                                return;
                            }
                            part(card,"h3","Codex-assisted app");
                            const list=part(card,"ol","");
                            for(const step of preview.steps) part(list,"li",step);
                            part(card,"p","Queue one design using the saved requirements and answers. Sending needs a separate owner review. Local checks can create a branch. No deployment or push.");
                            part(card,"small","Base "+preview.base+" · "+preview.branch);
                            choice(card,"Queue assisted build",()=>localAction({...design,target:preview.target}));
                        }));
                        return;
                    }
                    if (result.state !== "preview") {
                        part(review,"p","Build status · " + result.state);
                        return;
                    }
                    part(review,"h3","Expense tracker · local build");
                    const steps = part(review,"ol","");
                    for (const step of result.steps) part(steps,"li",step);
                    part(review,"p","One currency. Data stays in this browser profile, with no sharing across devices. The app will need its own private site.");
                    part(review,"small","Base " + result.base + " · " + result.branch);
                    part(review,"p","Assign this scope to build, test and commit in the background. No Codex request, deployment or push.");
                    choice(review,"Build and test",() => localAction({...action,target:result.target}));
                }));
            }
        } else if (active && plan.review) {
            part(box,"p","Save " + count + " with these decisions? This keeps the plan here without starting work.");
            choice(box,"Save tasks",() => localAction({kind:"save_tasks",review:plan.review}));
        } else {
            part(box,"p","Choose Continue here on the message above to review this plan.");
        }
    }
    function proposal(event, plan) {
        if (plan.route === "discussion") {
            composer();
            discussion(plan,true);
            return;
        }
        if (plan.route === "assisted") {
            composer();
            assisted(plan);
            return;
        }
        const box = reply();
        const source = {source:event.cursor,source_revision:event.revision};
        if (plan.route === "clarify") {
            part(box,"p",question(plan));
            composer(plan.field ? {...source,field:plan.field} : undefined);
            return;
        }
        composer();
        const routes = {
            local:"I can test and implement this rule locally.",
            specification:"I can prepare this plan. I can’t build this feature yet.",
            codex:"Implementation needs a separate Codex review. Nothing has been shared."
        };
        if (!plan.draft || !routes[plan.route]) throw Error();
        describe(box,plan.draft);
        part(box,"p",routes[plan.route] + (plan.generated ? " Check the suggested examples." : ""));
        const change = key();
        choice(box,"Save plan",() => localAction({kind:"save",change,expected:0,...source,draft:plan.draft}));
        choice(box,"Rephrase",() => {
            if (!draft.value) {
                draft.value = event.text;
                draft.focus();
            }
        },true);
    }

    // These actions never include the session grant. All work decisions use
    // a fresh, server-pinned target. A lost write is never replayed here.
    async function localAction(action, renderResult) {
        if (!local || pending || busy || !csrf || !create.hidden || manage.open ||
            !field("unlock-form").hidden || field("work-panel").open) return;
        const posting = ["answer","note","plan_reply"].includes(action.kind);
        if (!posting && draft.value) {
            notice.textContent = "Finish your message first.";
            return;
        }
        const id = selected, epoch = generation;
        pending = field("chat").inert = true;
        clearTimeout(poll);
        notice.textContent = "Checking the project…";
        let refresh = false;
        try {
            const call = async a => {
                const r = await request({kind:"work",project:id,action:a},csrf);
                if (epoch !== generation || selected !== id || r.project !== id || !r.result) throw Error();
                return r.result;
            };
            const result = await call(action);
            notice.textContent = "";
            if (result.state === "revise" || result.state === "capacity") {
                notice.textContent = result.state === "capacity" ? "No space for another message. Nothing was saved." :
                    action.field === "examples" ? "Check the examples against the rule. Use 2 to 8 different inputs." :
                    "Try one short answer in plain English. Nothing was saved.";
                return;
            }
            if (renderResult) {
                await renderResult(result,call);
                list.scrollTop = list.scrollHeight;
            } else {
                if (posting && !result.cursor) throw Error();
                if (posting) draft.value = "";
                refresh = true;
            }
        } catch {
            if (epoch !== generation) return;
            notice.textContent = renderResult ? "I couldn’t confirm this plan. Check Latest for changes." :
                "Result uncertain. Check Latest before trying again. Nothing was retried.";
            if (!renderResult) {
                card = undefined;
                if (posting) draft.value = "";
                local = false;
                compose.hidden = true;
            }
        } finally {
            if (epoch === generation) pending = field("chat").inert = false;
        }
        if (refresh) {
            await show(id);
            // Only open the review that this tab just saved. No approval here.
            if (action.kind === "save" && id === selected && local && !pending)
                return reviewPlan({change:action.change});
        }
    }
    function resume(event) {
        // Reopen the existing question or referral without appending a duplicate.
        if (card?.sourceCursor === event.cursor && !draft.value && !busy && !pending) {
            if (event.planning?.question && event.planning.review && !follow)
                composer({kind:"plan_reply",review:event.planning.review});
            if (event.planning?.field && !follow) {
                composer({source:event.cursor,source_revision:event.revision,field:event.planning.field});
                notice.textContent = "";
            }
            card.scrollIntoView({block:"nearest"});
            draft.focus();
            return;
        }
        return localAction({kind:"outline",source:event.cursor,source_revision:event.revision},
            plan => {
                compose.hidden = false;
                proposal(event,plan);
                card.sourceCursor = event.cursor;
                draft.focus();
            });
    }
    function reviewPlan(event) {
        const change = event.change;
        return localAction({kind:"draft",change},async (record,call) => {
            if (!record.draft || record.change !== change) throw Error();
            const version = record.revision;
            const ready = record.state === "published";
            const preparing = ["draft","approved"].includes(record.state);
            const build = ready && commits && !record.draft.requirement.startsWith("ensure that when ");
            const review = preparing ? await call({kind:"review",change}) : undefined;
            const job = build ? await call({kind:"commit_plan",change}) : undefined;
            if (review && (review.record.change !== change || review.record.revision !== version ||
                review.record.state !== record.state || !review.target)) throw Error();
            if (job && !job.task && (job.revision !== version || !job.target)) throw Error();
            composer();
            const box = reply();
            part(box,"p","Current plan · version " + version);
            describe(box,review?.record.draft ?? record.draft);
            if (review) {
                part(box,"p","Prepare this plan in the project. This step doesn’t build code or publish to GitHub.");
                const details = part(box,"details","");
                part(details,"summary","What will be saved");
                part(details,"p",review.reference + " · " + review.commit);
                part(details,"p","Requirement · " + review.record.draft.requirement);
                part(details,"p","Example · " + review.record.draft.when + " → " + review.record.draft.then);
                part(details,"p","The proposal, design, acceptance check and tasks will be saved locally. A later branch can share the requirement and examples.");
                if (record.state === "draft" || review.approval_current)
                    choice(box,"Approve plan",() => localAction({kind:"assign",change,target:review.target}));
                else part(box,"p","The earlier approval no longer matches. Review a new plan.");
            } else if (job?.task) {
                part(box,"p","Work already assigned · " + job.state);
            } else if (job) {
                part(box,"p",job.local ? "I’ll test this rule locally and commit it on a new branch if it passes." :
                    "I’ll queue this for a separate Codex review. A tested result can be committed on a new branch.");
                part(box,"p",job.github ? "Publish the verified branch to " + job.github + " on GitHub." : "The branch will stay local.");
                choice(box,"Start work",() => localAction({kind:"commit_assign",change,target:job.target}));
            } else {
                part(box,"p",ready ? "Plan prepared. Building it requires separate work." : "Plan status · " + record.state);
            }
        });
    }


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
        card = follow = undefined;
        local = commits = false;
        ask.hidden = send.hidden = topic.hidden = true;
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
        if (event.planning?.route === "discussion" && !event.forgotten)
            discussion(event.planning,false);
        if (event.planning?.route === "clarify" && !event.forgotten) {
            const prompt = reply();
            part(prompt,"p",question(event.planning));
        }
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
        grant = s.grant;
        const waiting = ["queued","sending"].includes(s.phase);
        const ready = s.phase === "ready" && !!grant && !s.stopped;
        stop.hidden = !grant || s.stopped || !(ready || waiting);
        local = !!page.work_enabled && !waiting;
        commits = page.commit_enabled === true;
        work.enable(local);
        // Render the current discussion once, with controls only on Latest.
        const current = local && !older && events.at(-1)?.planning?.route === "discussion";
        events.forEach((event,i) => render(current && i === events.length-1 ? {...event,planning:undefined} : event));
        if (!events.length) {
            if (local) part(reply(),"p","What would you like to build? Describe one change and I’ll help plan it here.");
            else notice.textContent = "Your Git project is ready. Start live chat to begin.";
        }
        ask.disabled = !ready || older;
        compose.hidden = older || (!local && ask.disabled);
        const last = events.at(-1);
        const plan = local && !older && last?.kind === "message" && last.actor === "owner" && !last.forgotten && last.planning;
        composer(plan?.field ? {source:last.cursor,source_revision:last.revision,field:plan.field} : undefined);
        if (plan?.route === "clarify" && card) card.sourceCursor = last.cursor;
        if (current || plan?.draft || plan?.route === "assisted") {
            proposal(last,plan);
            card.sourceCursor = last.cursor;
        }
        list.scrollTop = list.scrollHeight;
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
        // The controls can resize the timeline. Reveal the full decision after layout.
        if (current) list.scrollTop = list.scrollHeight;
        if ((waiting || page.work_pending || page.commit_pending) && !older && reads > 0 && !draft.value && !field("work-panel").open)
            poll = setTimeout(() => {
                if (!draft.value && !field("work-panel").open && field("unlock-form").hidden &&
                    !manage.open && create.hidden) return show(selected, null, reads-1);
            }, 1500);
        if ((waiting || page.work_pending || page.commit_pending) && !reads) notice.textContent = "Choose Latest to check progress. Do not resend.";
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
        if (compose.hidden) return;
        if (!local) return ask.onclick();
        const text = draft.value.trim();
        const action = follow ? {kind:"answer",key:key(),...follow,text} : {kind:"note",key:key(),text};
        const bytes = s => new TextEncoder().encode(s).length;
        if (!text || bytes(text) > (follow ? 256 : 2048) || bytes(JSON.stringify(action)) > 3950) {
            notice.textContent = follow ? "Write a short answer of up to 256 bytes." : "Write a message of up to 2,048 bytes.";
            return;
        }
        return localAction(action);
    };
    ask.onclick = () => {
        if (compose.hidden || ask.hidden || ask.disabled || !grant || follow || !field("unlock-form").hidden) return;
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
    latest.onclick = () => {
        if (draft.value) {
            notice.textContent = "Finish your message before refreshing.";
            return;
        }
        if (field("unlock-form").hidden) return show(selected);
    };
    window.addEventListener("pagehide", () => {clear(); csrf = "";});
    return {clear,latest:() => show(selected)};
})();
