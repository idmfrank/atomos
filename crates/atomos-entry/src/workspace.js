"use strict";
// Reconnect reads the authenticated index before consulting the browser preference.
conversation = (() => {
    const projects = field("projects"), list = field("timeline"), draft = field("draft");
    const notice = field("notice"), create = field("create"), name = field("name");
    const stop = field("stop-session"), ask = field("ask"), compose = field("compose");
    const earlier = field("older"), latest = field("latest"), note = field("session-note");
    const controls = sessionControls(() => selected);
    const key = () => crypto.randomUUID().replaceAll("-", "");
    let hosting;
    let selected, grant, before, poll, expiry, createKey, generation = 0, pending = false;

    // Fetch each fixed same-origin image once per sign-in, even during polling.
    const portraits = new Map();
    function instanceName() {
        const host = window.location?.hostname?.split(".")[0] ?? "";
        return /^[a-z][a-z0-9-]{0,31}$/i.test(host) && host !== "localhost"
            ? host[0].toUpperCase() + host.slice(1) : "AtomOS";
    }
    // Local portrait for the configured inbox sender. No remote images or user markup.
    function paintInbox(icon) {
        const canvas = document.createElement("canvas");
        canvas.width = canvas.height = 96;
        const c = canvas.getContext?.("2d");
        if (!c?.ellipse) { icon.textContent = "✿"; return; }
        const oval = (x,y,w,h,fill,tilt=0) => {
            c.beginPath();
            c.ellipse(x,y,w,h,tilt,0,2*Math.PI);
            c.fillStyle = fill;
            c.fill();
        };
        c.fillStyle = "#fff3df";
        c.fillRect(0,0,96,96);
        const fur = c.createRadialGradient(36,32,4,48,55,44);
        fur.addColorStop(0,"#ffdfeb");
        fur.addColorStop(.65,"#ff92bf");
        fur.addColorStop(1,"#da427c");
        for (let n=0;n<84;n++) {
            const a=n*Math.PI/42;
            oval(48+38*Math.cos(a),53+37*Math.sin(a),5+n%4,3,fur,a+.28);
        }
        oval(48,53,40,39,fur);
        for (const x of [31,65]) {
            oval(x,51,5.7,8,"#32162d");
            oval(x-1,48,2,2,"white");
            oval(x===31?21:75,62,8,4,"#f45482");
        }
        c.lineCap="round";
        c.strokeStyle="#441634";
        c.lineWidth=3.4;
        c.beginPath();
        c.arc(48,58,7,.22,Math.PI-.22);
        c.stroke();
        oval(60,15,9,13,"#66329b",-.15);
        oval(79,24,12,9,"#66329b",.68);
        oval(68,20,6,6,"#ffce51");
        oval(66,18,2,2,"#fff9d3");
        icon.append(canvas);
    }
    function speaker(role, label) {
        const author = document.createElement("strong"), icon = document.createElement("span");
        icon.className = "speaker";
        icon.setAttribute("aria-hidden","true");
        if (role === "inbox") {
            paintInbox(icon);
            author.append(icon,label);
            return author;
        }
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
        field("direct-chat").hidden = ask.hidden;
        field("direct-chat").open = !local;
        label.textContent = local ? (answer ? "Reply to " : "Message ") + instanceName() : "Message ChatGPT";
        draft.placeholder = answer ? "Your answer…" : local ? "Describe a change or ask what’s running…" : "Write a message…";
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
    const clock = new Intl.DateTimeFormat(undefined,{year:"numeric",month:"short",day:"numeric",hour:"numeric",minute:"2-digit"});
    function timestamp(parent,seconds,created=false) {
        const date = Number.isSafeInteger(seconds) ? new Date(seconds*1000) : null;
        if (!date || !Number.isFinite(date.getTime())) {
            part(parent,"small","Date unavailable").className="when";
            return;
        }
        const stamp=part(parent,"time",(created?"Created ":"")+clock.format(date));
        stamp.className="when";
        stamp.dateTime=date.toISOString();
        stamp.title=date.toLocaleString(undefined,{timeZoneName:"short"});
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
        if (plan.state !== "simulated" || !plan.proposal) {
            const box = reply();
            const status = {
                unavailable: "This request doesn’t fit one planning review. Nothing has been sent.",
                planned: "The saved proposal is no longer available. Nothing will be resent.",
                simulated: "The earlier preview is no longer available.",
                sending: "Codex planning was claimed. Waiting for confirmation. I won’t send it again.",
                paused: "Planning paused at a usage limit. No automatic retry.",
                unknown: "I couldn’t confirm the planning result. I won’t send it again.",
                invalid: "The returned plan didn’t pass validation. No tasks were created."
            };
            part(box,"p",status[plan.state] || "I saved your request. It needs Codex planning. No work has started.");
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
            const box = plan.local_plan ? reply() : reply(speaker("codex","Codex \u00b7 saved proposal"));
            part(box,"h3",p.objective);
            part(box,"small",plan.local_plan ? "Local plan. No model call." : "Unverified suggestion. " + plan.usage.input + " input and " + plan.usage.output + " output tokens reported.");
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
            if (plan.approved_by) {
                part(box,"p","Approved by " + plan.approved_by + " · " + plan.local_state);
                if (plan.local_state !== "planned") return;
            }
            if (plan.build_state) {
                part(box,"p","Saved " + count + ". Build status · " + (plan.build_state==="waiting"?"waiting for owner review":plan.build_state));
                return;
            }
            part(box,"p","Saved " + count + " in this project. Work has not started.");
            if (active && plan.build) {
                const action = {kind:"build_tasks",source:plan.build.source,saved:plan.build.saved};
                choice(box,"Review local build",() => localAction(action, result => {
                    const review = reply();
                    if (result.local_tasks || result.state==="needs_source") {
                        showTaskReview(review,action,result);
                        return;
                    }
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
                    if (result.documents) {
                        part(review,"h3","Written deliverables");
                        const steps = part(review,"ol","");
                        for (const step of result.steps) part(steps,"li",step);
                        part(review,"p","One Codex draft can cover all these tasks. Only the saved actions, checks, prerequisites and decisions go into the request. Sending needs separate approval.");
                        part(review,"p","I’ll check the format and commit documents on a local branch. Review the content there. No software build or push.");
                        part(review,"small","Base " + result.base + " · " + result.branch);
                        choice(review,"Queue documents",() => localAction({...action,kind:"design_tasks",target:result.target}));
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
    function showTaskReview(box,action,result) {
        if (!result.local_tasks) {
            part(box,"p",result.state==="needs_source"?"I need a verified project revision before I can inspect these files. Check the accepted app or repository.":"Check Latest for this assignment.");
            return;
        }
        part(box,"h3","Local tasks · "+result.base.slice(0,12));
        const steps=part(box,"ol","");
        for(const step of result.steps) part(steps,"li",step);
        if(result.replace) part(box,"p","This replaces the waiting app design. Your original conversation stays here.");
        part(box,"p","I will verify supported results automatically without running project code or calling Codex.");
        if(result.publish_target && result.github) {
            part(box,"p","Run and publish commits only a verified README.md to a new branch in "+result.github+". GitHub workflows may run. I will check the uploaded file."+(result.auto_merge?mergeNotice(result.auto_merge):" The default branch stays unchanged."));
            choice(box,"Run and publish README",()=>localAction({...action,target:result.publish_target}));
            choice(box,"Keep results local",()=>localAction({...action,target:result.target}),true);
        } else {
            part(box,"p","Files stay private. No commit or push.");
            choice(box,"Run local tasks",()=>localAction({...action,target:result.target}));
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
        if (plan.route === "collection") {
            composer();
            part(box,"p","I can build an offline card collection here. Fields · "+plan.fields.join(", ")+".");
            part(box,"p","Add, edit, remove and search cards. Filter by "+plan.fields[1]+(plan.document?". Save to a local JSON file.":". Save in this browser profile.")+" No model call, hosting or push.");
            choice(box,"Build locally",()=>localAction({kind:"build_collection",source:event.cursor,target:plan.target}));
            return;
        }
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
            field("phase").textContent = "Check status";
            field("next-step").textContent = "Choose Latest before trying again.";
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
                part(box,"p",job.github ? "Publish the verified branch and its README to " + job.github + " on GitHub."+mergeNotice(job.auto_merge) : "Work continues locally. You can connect GitHub later.");
                choice(box,"Start work",() => localAction({kind:"commit_assign",change,target:job.target}));
            } else {
                part(box,"p",ready ? "Plan prepared. Building it requires separate work." : "Plan status · " + record.state);
            }
        });
    }


    function mergeNotice(branch) {
        return branch ? " I will update the default branch ("+branch+") only if it still matches the tested base." : "";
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
    const inbox=field("inbox-review"), inboxButton=field("inbox-open"), inboxList=field("inbox-list");
    function closeInbox() {
        if (inbox.open) inbox.close();
        inboxList.replaceChildren();
    }
    field("inbox-close").onclick=closeInbox;
    inbox.oncancel=event=>{event.preventDefault();closeInbox();};
    function management(index) {
        inboxButton.hidden=!index.inbox;
        const drafts=index.inbox?.items ?? [];
        const count=drafts.length;
        inboxButton.textContent=count?"Inbox · Review requests":"Inbox";
        inboxButton.onclick=()=>{
            if(!index.inbox || !ready()) return;
            inboxList.replaceChildren();
            part(inboxList,"small",index.inbox.repository);
            if(!count) part(inboxList,"p","No requests waiting for review.");
            const current=index.projects.find(p=>p.id===selected);
            if(current) part(inboxList,"p","For a task in "+current.name+", use project ID "+current.id);
            for(const request of drafts) {
                const row=part(inboxList,"article","");
                const project=index.projects.find(p=>p.id===request.project);
                row.append(speaker("inbox",index.inbox.alias+" · #"+request.number+" · "+(request.name?"New project · "+request.name:project?.name??"Project unavailable")));
                part(row,"small","GitHub user "+request.actor+" · Revision "+request.receipt.slice(0,10));
                timestamp(row,request.created_s);
                part(row,"p",request.body);
                const options=part(row,"div","");
                options.className="actions";
                function choose(label,decision) {
                    const button=part(options,"button",label);
                    button.type="button";
                    button.onclick=()=>{
                        if(!inbox.open || !ready()) return;
                        closeInbox();
                        let repository;
                        if(hosting && request.name && decision==="accept"){
                            repository=approveRepository(request.name);
                            if(!repository) return;
                        }
                        return show(undefined,{kind:"review_issue",receipt:request.receipt,decision,repository});
                    };
                }
                if(request.state==="question") part(row,"p","Waiting for a clarification on GitHub.");
                else if(project || request.name)
                    choose(request.state==="accepting"?"Resume":request.name?"Create project and add request":"Add to conversation","accept");
                if(request.state==="pending") choose("Ask for more detail","ask");
                if(request.state!=="accepting") choose("Dismiss","dismiss");
            }
            inbox.showModal();
        };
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
            if (current.last_project) {
                notice.textContent = "Create or restore another project before moving the last one to Trash.";
                return;
            }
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
                timestamp(restore,p.created_s,true);
                restore.onclick = () => change(p,"restore_project");
                bin.append(restore);
            }
            open("Trash",false);
        };
    }

    // Page through the project independently of the conversation cursor.
    let queueEpoch=0, queueProject;
    async function tasks(offset, epoch) {
        const box=field("queue"), body=field("queue-list");
        const prev=field("queue-prev"), next=field("queue-next");
        const view=++queueEpoch, project=selected;
        const summary=field("queue-status");
        summary.textContent="";
        if(queueProject!==project) box.open=!!window.matchMedia?.("(min-width:70rem)").matches;
        queueProject=project;
        box.hidden=false;
        prev.hidden=next.hidden=true;
        body.replaceChildren();
        const current=()=>epoch===generation && view===queueEpoch && project===selected;
        try {
            const page=await request({kind:"work",project,action:{kind:"task_queue",offset}},csrf);
            if(!current() || page.project!==project) return;
            const {items,more}=page.result;
            const busyStates=["merge_queued","merging","checking_default","running","claimed","sending","publishing","rehearsing","candidate","queued","checking"];
            summary.textContent=offset?"Tasks "+(offset+1)+"–"+(offset+items.length):
                items.some(item=>busyStates.includes(item.state))?"Work in progress or queued":
                items.length?"No jobs queued or running.":"";
            if(!items.length) part(body,"p",offset?"No more tasks.":"No saved tasks or jobs yet.");
            const labels={check_catalog:"Check project",audit_specs:"Check requirements",publish_change:"Save requirements",
                build:"Local build",revision:"Application revision",github:"GitHub delivery",planning:"Codex planning",implement:"Implementation",
                edit:"Source update",proposal:"Code proposal"};
            const states={merge_queued:"Merge queued",merging:"Merging",checking_default:"Checking default branch",merge_held:"Merge needs attention",merged:"Default branch verified",requested:"Ready to plan",review:"Ready for review",superseded:"Replaced",unchanged:"Already passed",examples_passed:"Saved examples passed",review_needed:"Needs independent review",reported:"Unsupported · documented",verified:"Verified",committed:"Committed locally",waiting:"Waiting for review",sending:"Awaiting confirmation",
                changes:"Changes requested",retest:"Browser retest needed",checked:"Offline checks passed",planned:"Planned",unknown:"Unconfirmed",tool_missing:"Missing tool",candidate:"Ready to test"};
            for(const item of items) {
                const row=part(body,"article","");
                const step=item.kind==="step";
                if(item.plan) part(row,"small","Plan "+item.plan+(step?" · Task "+item.number:" · Whole build"));
                const label=step||item.kind==="inbox"||item.kind==="request"?item.label:(labels[item.label]??item.kind.replaceAll("_"," "));
                if(step) {
                    const detail=part(row,"details","");
                    part(detail,"summary",label);
                    if(item.after.length) part(detail,"p","After task "+item.after.join(", "));
                    part(detail,"p","Check · "+item.check);
                    if(item.evidence) part(detail,"p","Evidence · "+item.evidence);
                } else part(row,"p",label);
                if(["merge_held","changes","retest","failed","paused","held","unsupported","blocked","review_needed","invalid","interrupted","unknown","waiting","tool_missing","conflict"].includes(item.state))
                    row.className="attention";
                part(row,"strong",states[item.state]??item.state[0].toUpperCase()+item.state.slice(1).replaceAll("_"," "));
                timestamp(row,item.created_s,true);
            }
            prev.hidden=!offset;
            next.hidden=!more;
            prev.onclick=()=>current() && tasks(offset-16,epoch);
            next.onclick=()=>current() && tasks(offset+16,epoch);
            body.parentElement?.scrollTo(0,0);
        } catch {
            if(current()) part(body,"p","Task list unavailable. Choose Latest to refresh.");
        }
    }

    const review=field("plan-dialog");
    const planVault=serverUnlock("plan",field("plan-secret"));
    let reviewId, reviewTimer;
    function closePlan() {
        clearTimeout(reviewTimer);
        planVault.reset();
        reviewId=undefined;
        field("plan-secret").value=field("plan-text").textContent=field("plan-note").textContent="";
        field("plan-capacity").checked=false;
        field("plan-form").hidden=field("plan-send").hidden=true;
        field("plan-form").onsubmit=field("plan-send").onclick=null;
        if(review.open) review.close();
    }
    async function reviewPlanning(task,epoch,kind="plan",repair=false,update=false) {
        const utility=kind==="code", writing=kind==="text";
        if(epoch!==generation || review.open || !field("unlock-form").hidden) return;
        const project=selected, token=csrf, id=reviewId=key();
        const current=()=>id===reviewId && epoch===generation && project===selected && token===csrf;
        const cancel=field("plan-close"), auth=field("plan-form"), approve=field("plan-send");
        const status=field("plan-note"), pass=field("plan-secret");
        let started=false, accepted=false, polls=0;
        cancel.textContent="Cancel";
        field("plan-title").textContent=(update?"Revise program \u00b7 ":repair?"Repair · ":utility?"Program · ":writing?"Documents · ":"Plan · ")+field("project").textContent;
        field("plan-scope").textContent=update
            ? "One Codex revision via OpenAI. Only the change and generated source shown below are shared with the standard instructions. I will check the proposal against the saved examples and keep the previous version. No retry, paid fallback or push."
            :repair
            ? "One Codex correction via OpenAI. Only the text below is shared, including previously generated source. Saved checks stay private. I will rerun all original checks and any new examples. No retry, paid fallback or push."
            : utility
            ? "One Codex request via OpenAI for a Linux command-line tool. Only the text below is shared. I will test the proposed Python code in isolation and save a private branch if it passes. No retries, paid fallback, deployment or push."
            : writing
            ? "One Codex draft via OpenAI using only the text below. I’ll check the format and commit the documents locally. No tools, retries, paid fallback, software build or push."
            : "One Codex proposal via OpenAI. Only the text below will be sent. No files, extra history, tools, retries, paid fallback or build.";
        approve.textContent=update?"Accept limits and request revision":repair?"Accept limits and request correction":utility?"Accept limits and request program":writing?"Accept limits and request documents":"Accept limits and request plan";
        status.textContent="Checking the saved request…";
        review.showModal();
        async function exchange(action,password) {
            if(!current()) return;
            const header=new TextEncoder().encode(project+id+action);
            const bytes=new Uint8Array(header.length+(password?.length??0));
            bytes.set(header);
            if(password) { bytes.set(password,header.length); password.fill(0); }
            try {
                const r=await fetch("/chat-session",{method:"POST",credentials:"same-origin",redirect:"error",
                    cache:"no-store",body:bytes,headers:{"Content-Type":"application/octet-stream",
                        "X-AtomOS-Project":scope,"X-AtomOS-CSRF":token}});
                const answer=await r.text();
                if(!current() || action==="cancel") return;
                if(!r.ok) throw Error();
                if(["checking","opening"].includes(answer)) {
                    if(++polls>280) throw Error();
                    reviewTimer=setTimeout(()=>exchange("status"),1000);
                    return;
                }
                if(accepted && ["candidate","imported","unknown","invalid","paused"].includes(answer)) {
                    closePlan();
                    return show(project);
                }
                const match=/^review ([a-f0-9]{64}) 1 (\d+) (\d+) (\d+) (\d+)$/.exec(answer);
                if(!match || accepted) throw Error();
                const [,digest,prior,held,total,deadline]=match;
                status.textContent="gpt-6.3-astra · 1 request. "+prior+" prior calls, "+held+
                    " retained planning units including unresolved usage, "+total+
                    " maximum total. No output cap. This can exhaust included usage.";
                approve.hidden=false;
                const expires=Number(deadline)*1000;
                reviewTimer=setTimeout(()=>{
                    approve.hidden=true;
                    status.textContent="Review expired. Nothing sent.";
                },Math.max(0,Math.min(120000,expires-Date.now())));
                approve.onclick=()=>{
                    if(!current() || accepted || approve.hidden || Date.now()>=expires) return;
                    clearTimeout(reviewTimer);
                    accepted=approve.hidden=true;
                    cancel.textContent="Close";
                    status.textContent=utility?"Requesting code. Local checks continue after you leave.":writing?"Requesting documents. Check Latest for progress.":"Requesting a plan. You can close this review and check Latest.";
                    return exchange("approve"+digest);
                };
            } catch {
                if(current()) status.textContent=accepted ?
                    "Result uncertain. Check Latest. Don’t resend." :
                    "Review unavailable. Check your account and Latest. Nothing sent.";
            } finally { bytes.fill(0); }
        }
        cancel.onclick=()=>{
            if(started && !accepted) void exchange("cancel");
            closePlan();
            if(accepted) return show(project);
        };
        review.oncancel=event=>{event.preventDefault();cancel.onclick();};
        try {
            const page=await request({kind:"work",project,action:{kind:utility?"utility_preview":writing?"document_preview":"plan_preview",task}},token);
            if(!current()) return;
            if(page.project!==project || page.result.task!==task) throw Error();
            field("plan-text").textContent=page.result.prompt;
            status.textContent="Checking saved access on this server…";
            const available=await planVault.show(project,current);
            if(!current()) return;
            if(!available) {
                status.textContent="Couldn’t check saved access. Cancel and reopen the review. Nothing sent.";
                return;
            }
            status.textContent="";
            auth.hidden=false;
            auth.onsubmit=event=>{
                event.preventDefault();
                if(!current() || started || !field("plan-capacity").checked) return;
                const saved=planVault.selected();
                const bytes=saved ? new Uint8Array(0) : new TextEncoder().encode(pass.value);
                pass.value="";
                if(!saved && (bytes.length<20 || bytes.length>1024)) {
                    bytes.fill(0);
                    status.textContent="Use your 20–1,024 byte passphrase.";
                    return;
                }
                started=auth.hidden=true;
                status.textContent="Checking account and model access…";
                return exchange((saved ? "saved " : "")+kind+" "+task+"\n",bytes);
            };
        } catch {
            if(current()) status.textContent="The saved request is unavailable. Check Latest.";
        }
    }

    // The parent owns all review controls. Only verified HTML crosses the
    // one-use port. The app has no message protocol for project actions.
    let disposePreview;
    const app=field("app-review"), repo=field("repo-dialog");
    function closePreview() {
        disposePreview?.();
        disposePreview=undefined;
        field("app-local").hidden=true;
        field("app-download").onclick=null;
        field("app-stage").replaceChildren();
        field("app-tests").replaceChildren();
        field("app-feedback").value="";
        field("app-disclosure").textContent="";
        field("app-actions").hidden=true;
        field("app-pass").onclick=field("app-change").onclick=null;
        if(app.open) app.close();
    }
    field("app-close").onclick=closePreview;
    app.oncancel=closePreview;
    field("repo-close").onclick=()=>repo.close();

    async function openPreview(commit,epoch) {
        if(epoch!==generation || app.open || pending) return;
        const project=selected, token=csrf;
        const stage=field("app-stage"), note=field("app-status");
        const pass=field("app-pass"), change=field("app-change"), feedback=field("app-feedback");
        const current=()=>app.open && generation===epoch && selected===project && token===csrf && disposePreview===dispose;
        let timer, port, delivered=false;
        const dispose=()=>{
            clearTimeout(timer);
            window.removeEventListener("message",receive);
            port?.close();
        };
        disposePreview=dispose;
        field("app-title").textContent=field("project").textContent+" · "+commit.slice(0,12);
        field("app-criteria").open=false;
        note.textContent="Checking the saved build…";
        app.showModal();
        const call=async action=>{
            const reply=await request({kind:"work",project,action},token);
            if(!current() || reply.project!==project || reply.result.commit!==commit) throw Error();
            return reply.result;
        };
        async function record(decision) {
            if(!current() || pass.disabled || !delivered) return;
            const text=feedback.value.trim();
            if(decision==="changes" && !text) {
                note.textContent="Describe what should change first.";
                feedback.focus();
                return;
            }
            if(new TextEncoder().encode(text).length>512) {
                note.textContent="Shorten the feedback to 512 bytes.";
                return;
            }
            pass.disabled=change.disabled=true;
            note.textContent="Saving your decision…";
            try {
                const action={kind:"review_preview",commit,decision,note:text};
                if(scope) action.scope=scope;
                if(publish && decision==="accepted") action.publish=publish.target;
                const saved=await call(action);
                if(!current() || saved.decision!==decision) throw Error();
                closePreview();
                await show(project);
            } catch {
                if(current()) note.textContent="Decision unconfirmed. Close and choose Latest before doing anything else.";
            }
        }
        const frame=document.createElement("iframe");
        let html, review, publish, scope;
        function unavailable(){
            if(!current()) return;
            dispose();
            stage.replaceChildren();
            note.textContent="Couldn’t verify or open this build. Close and choose Latest.";
        }
        function receive(event) {
            if(!current() || !frame.contentWindow || event.source!==frame.contentWindow ||
                event.origin!=="null" || event.data!=="atomos-preview" || event.ports.length!==1) return;
            window.removeEventListener("message",receive);
            port=event.ports[0];
            port.onmessage=({data})=>{
                if(!current() || data!=="loaded") return;
                dispose();
                delivered=true;
                field("app-local").hidden=!scope;
                if(review) {
                    note.textContent=(review[0]==="accepted"?"Accepted":"Changes requested")+" · "+(review[1]||"Decision saved.");
                } else {
                    note.textContent="Try the app, then record your decision below.";
                    pass.textContent=publish?"Accept and publish":"Accept this build";
                    field("app-disclosure").textContent=publish?
                        "Accept to queue the checked source, tests, task briefs and specifications"+
                        (publish.screenshot?", README and screenshot":" and any generated README")+" on a new branch in "+
                        publish.repository+". This branch may become the default in an empty repository. GitHub workflows may run. Feedback stays here. Requesting changes sends nothing."+mergeNotice(publish.auto_merge):
                        "This decision stays local. Connecting GitHub later won’t publish this decision.";
                    field("app-actions").hidden=false;
                    pass.disabled=change.disabled=false;
                    pass.onclick=()=>record("accepted");
                    change.onclick=()=>record("changes");
                }
                frame.focus();
            };
            port.postMessage(scope?{kind:"collection",html}:html);
            html=undefined;
        }
        try {
            const first=await call({kind:"open_preview",commit,part:0});
            const {tests}=first;
            if(!tests.length) throw Error();
            scope=first.collection_scope;
            if(scope!==undefined && (!/^[0-9a-f]{64}$/.test(scope) || first.publish)) throw Error();
            html=await checkedText(first,i=>call({kind:"open_preview",commit,part:i}),current);
            if(!current()) return;
            if(scope) {
                const copy=html;
                field("app-download").onclick=()=>{if(current() && delivered) saveTested("index.html",copy);};
            }
            review=first.review;
            publish=first.publish;
            if(publish && (!/^[a-zA-Z0-9_.-]+\/[a-zA-Z0-9_.-]+$/.test(publish.repository) ||
                !/^atomos-[0-9a-f]{64}$/.test(publish.branch) || !/^[0-9a-f]{64}$/.test(publish.target))) throw Error();
            tests.forEach((t,i)=>{
                let result=t.passed+" passed";
                if(scope && i===3 && review?.[0]==="changes") result="Changes requested";
                if(scope && i===3 && !review) result="Local checks passed · verify reopening in your browser";
                part(field("app-tests"),"li",t.check+" · "+result);
            });
            note.textContent="Opening the private preview…";
            frame.title="Application preview";
            frame.setAttribute("sandbox","allow-scripts");
            frame.setAttribute("referrerpolicy","no-referrer");
            window.addEventListener("message",receive);
            timer=setTimeout(unavailable,10000);
            frame.src="/preview-frame";
            stage.append(frame);
        } catch { unavailable(); }
    }

    function projectTools(progress) {
        const epoch=generation, project=selected;
        const open=field("preview-open"), github=field("repo-open");
        const build=progress?.preview, link=progress?.github;
        if(build) {
            open.hidden=!!build.collection;
            open.textContent=build.decision?"Reopen preview":"Preview app";
            open.onclick=()=>openPreview(build.commit,epoch);
        }
        if(!link) return;
        github.hidden=false;
        github.textContent=link.linked?"GitHub · "+link.repository:link.ticket?"Link GitHub repository":"GitHub · Local only";
        github.onclick=()=>{
            if(epoch!==generation || pending) return;
            const connect=field("repo-connect"), note=field("repo-note");
            field("repo-project").textContent=field("project").textContent;
            field("repo-info").textContent=link.linked?"Linked to "+link.repository:link.ticket?
                "Available private repository · "+link.repository:"Work continues in a private Git repository on this server. You can connect GitHub later.";
            field("repo-advice").textContent=link.linked?
                "Eligible assignments and applications you accept for publication can create new branches. Check the conversation for confirmed pushes."+mergeNotice(link.auto_merge)+
                (link.synced_tip?" New work starts from verified commit "+link.synced_tip.slice(0,12)+".":""):
                link.ticket?"Work can continue locally. Linking alone sends nothing. Future publications can include source, tests, briefs, specifications, documentation, screenshots and Git history. GitHub workflows may run.":
                "To connect, give the private GitHub App access to the selected repository in GitHub. Your administrator must then prepare the matching repository for this project. Choose Latest to see it here. Never paste a key in chat.";
            note.textContent="";
            connect.hidden=!link.ticket;
            connect.disabled=false;
            connect.onclick=async()=>{
                if(!link.ticket || !repo.open || epoch!==generation || connect.disabled) return;
                connect.disabled=true;
                try {
                    const r=await request({kind:"work",project,action:{kind:"link_github",ticket:link.ticket}},csrf);
                    if(epoch!==generation || r.project!==project || !r.result.linked || r.result.repository!==link.repository) throw Error();
                    repo.close();
                    await show(project);
                } catch {
                    if(epoch===generation) note.textContent="Link unconfirmed. Close and choose Latest to check.";
                }
            };
            repo.showModal();
        };
    }

    function resetThread() {
        closePreview();
        if(repo.open) repo.close();
        field("preview-open").hidden=field("repo-open").hidden=true;
        field("preview-open").onclick=field("repo-open").onclick=field("repo-connect").onclick=null;
        field("repo-info").textContent=field("repo-project").textContent=field("app-title").textContent=field("app-status").textContent="";
        closePlan();
        field("review-planning").hidden=field("queue").hidden=true;
        field("review-planning").onclick=null;
        field("queue-status").textContent="";
        field("queue-list").replaceChildren();
        dismiss();
        field("project-actions").hidden = del.hidden = trash.hidden = true;
        del.onclick = trash.onclick = null;
        work.reset();
        card = follow = undefined;
        local = commits = false;
        ask.hidden = send.hidden = topic.hidden = true;
        clearTimeout(poll);
        controls.reset();
        field("project-actions").open = false;
        field("sharing").open = false;
        field("sharing").hidden = field("project-status").hidden = true;
        field("phase").textContent = field("next-step").textContent = "";
        grant = before = undefined;
        earlier.hidden = compose.hidden = stop.hidden = ask.disabled = true;
        list.replaceChildren();
        note.textContent = notice.textContent = "";
        field("project").textContent = "Opening…";
    }
    function clear() {
        queueProject=undefined;
        closeInbox();
        inboxButton.hidden=true;
        inboxButton.onclick=null;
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
        const owner = !event.inbox_sender && event.actor === "owner", codex = event.actor === "codex" || event.actor === "codex_live";
        row.className = owner ? "mine" : codex ? "codex" : live ? "answer" : "activity";
        const role = event.inbox_sender ? "inbox" : owner ? "owner" : codex ? "codex" : live || event.actor === "provider" ? "provider" : "instance";
        const author = speaker(role, event.inbox_sender || (owner ? "You" : event.actor === "codex_live" ? "Codex · unverified" : codex ? "Codex · offline simulation" :
            live ? "ChatGPT · unverified" : event.actor === "provider" ? "Simulation" : instanceName()));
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
            const merged = /^Verified GitHub default branch at (https:\/\/github\.com\/[a-zA-Z0-9-]+\/[a-zA-Z0-9_.-]+\/commit\/[a-f0-9]{40})$/.exec(event.text);
            if (merged || (match && match[1] === event.task)) {
                const link = document.createElement("a");
                link.href = merged ? merged[1] : match[2];
                link.target = "_blank";
                link.rel = "noopener noreferrer";
                link.textContent = merged ? "View verified default branch commit" : "View verified commit on GitHub";
                text.textContent = "";
                text.append(link);
            }
        }
        timestamp(author,event.recorded_s);
        row.append(author,text);
        work.decorate(event, row, text);
        list.append(row);
        if (event.planning?.route === "discussion" && !event.forgotten)
            discussion(event.planning,false);
        if (event.planning?.route === "clarify" && !event.forgotten && !localQuestion(event)) {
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
            if (p.repository) part(button,"small",p.repository+" · private main");
            timestamp(button,p.created_s,true);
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

    // Only whole, local questions. Never reinterpret a message as permission
    // to share, assign, resume or send. The status view does not move history.
    function inquiry(text) {
        let q = text.toLowerCase().trim().replace(/[’]/g,"'").replace(/[?!.]+$/,"").replace(/\s+/g," ");
        const name = instanceName().toLowerCase();
        if (q.startsWith(name + ",") || q.startsWith(name + " ")) q = q.slice(name.length).replace(/^,\s*|^\s+/,"");
        if (/^i (already told you|told you already|already answered)( that)?$/.test(q)) return "recall";
        if (q.length > 128) return "";
        const patterns = [
            /^(?:how is|how's) (?:this|the|my) project (?:doing|going)$/,
            /^(?:what's|what is) (?:the )?(?:current )?(?:project )?status(?: of (?:this|the) project)?$/,
            /^(?:what|which) (?:tasks|jobs) are (?:running|active|pending)(?: now)?$/,
            /^(?:(?:project |task )?status|(?:show |list )?(?:my |the |your |project )?tasks)$/,
            /^(?:what(?: is|'s) (?:running|next|happening|left|blocking (?:us|you)))$/,
            /^(?:what (?:are )?(?:your |the )?tasks(?: are running| running)?)$/,
            /^(?:what are you (?:actually )?(?:doing|working on)(?: now| right now)?)$/,
            /^(?:what (?:state|stage|phase) is (?:this|the|my) project (?:on|in)(?: and (?:what|which) (?:are the )?tasks (?:are )?running)?)$/,
            /^(?:what do you need from me|what (?:do i need to|should i) do(?: next)?)$/,
            /^(?:where (?:are we|did we leave off))$/
        ];
        return patterns.some(pattern => pattern.test(q)) ? "status" : "";
    }
    function localQuestion(e) {
        return e.kind === "message" && e.actor === "owner" && e.planning?.route === "clarify" &&
            !e.forgotten && inquiry(e.text ?? "");
    }
    function guidance(page, events, plan, older) {
        const s = page.chat_session, progress = page.progress;
        if (older) return ["Earlier messages","Choose Latest for current status."];
        if (page.work_pending || page.commit_pending)
            return ["Work in progress","A job is queued or underway. You can leave this page."];
        if (s.phase === "sending" || s.phase === "queued")
            return ["Waiting for ChatGPT","You can leave the conversation. No need to resend."];
        if (s.phase === "interrupted" || progress?.last_build === "interrupted")
            return ["Needs attention","Check the saved receipt before continuing. Don’t send again."];
        if (progress?.last_build === "paused" || plan?.state === "paused")
            return ["Usage paused","Check available usage before a new review. Nothing will be resent."];
        if (progress?.last_build === "tool_missing")
            return ["Build blocked","A required tool is unavailable. Review the worker activity."];
        if(progress?.update_target) return ["Change ready",s.phase==="closed"?"Choose Revise program to try your latest message locally. Your current files stay available.":"Stop live chat before revising the program."];
        if(progress?.update_task) return ["Revision needs Codex","Choose Review revision to see the request and source. Nothing has been sent."];
        if(progress?.update_state==="unchanged") return ["Already works","The current program passed the new example. No files changed."];
        if(["blocked","failed","invalid","paused","unknown"].includes(progress?.update_state))
            return ["Previous version kept","Check the revision result in the conversation. Nothing will be retried."];
        if(progress?.repair_task) return ["Correction available","Choose Review correction to see what Codex would receive. Nothing new has been sent."];
        if(progress?.utility_task) return ["Ready to build",s.phase==="closed"?"Choose Review program to check one Codex request for a local command-line tool.":"Stop live chat to review this program."];
        if(progress?.utility_state==="checking") return ["Testing program","Local checks continue even if you close this tab."];
        if(progress?.utility_state==="sending") return ["Waiting for Codex","A program request is in progress. Do not resend."];
        if(progress?.utility_files) return ["Program ready for review","Open Tested files or describe a change here. For a specific example, try: For 0, return false."];
        if((!plan || plan.state==="saved") && ["failed","blocked","invalid","unknown","paused"].includes(progress?.utility_state))
            return ["Program stopped","Check the last result. No automatic retry or publication."];
        if (progress?.local_offer) return ["Local tasks available",s.phase==="closed"?"Choose Review local tasks to replace the waiting app design.":"Stop live chat to review these tasks."];
        if (progress?.local_result?.state==="verified" && events.at(-1)?.task===progress.local_result.task) {
            const {delivery,tree,reported}=progress.local_result;
            const finding=reported?"No restart test ran. ":"";
            if(delivery?.state==="merged") return ["Default branch verified",finding+"The README is on the default branch. Open the verified file below."];
            if(delivery?.state==="published") return ["GitHub delivery verified",finding+"Open the README on the verified task branch below. The default branch is unchanged."];
            if(delivery && ["merge_queued","merging","checking_default"].includes(delivery.state))
                return ["Checking default branch",finding+"I will confirm the README on GitHub. No action needed."];
            if(delivery && ["assigned","queued","sending"].includes(delivery.state))
                return ["Delivering README",finding+"I will check the file on GitHub. No action needed."];
            if(delivery) return ["Delivery needs attention",finding+"Check the delivery record. The local README is still available."];
            if(tree) return ["README verified locally",finding+(progress.github?.linked?"Choose Review delivery to publish the README.":"Link a GitHub repository for delivery. Local work can continue.")];
            return ["Local request complete","All requested file checks passed. No action needed."];
        }
        if (progress?.local_result && events.at(-1)?.task===progress.local_result.task)
            return [progress.local_result.state==="blocked"?"Some tasks need attention":"Local results ready","Check the evidence for each task. The original app is unchanged."];
        if (progress?.writing_task)
            return ["Documents waiting","Choose Review documents to see the exact request. Leave live chat off."];
        if (progress?.waiting_builds)
            return ["Build waiting","A separate Codex review is required. Starting chat won’t start this build."];
        const last = events.at(-1);
        const revision=progress?.revision?.state;
        if(revision==="available" && (!plan || storageFollowup(plan,last)))
            return ["Repair available",progress.revision.document?"The browser repair failed. Choose Repair and test to try a separate data file.":"Use the saved feedback to repair storage locally. No need to describe it again."];
        if(revision==="blocked" && !plan) return ["Repair stopped","Read the latest check. The original app is still available."];
        if(revision==="retest" && !plan) return ["Test the revision",progress.revision.document?"Download the app. Save to a new file, then reopen the app and choose Open data file.":"Download the revised file. Edit one card, remove another and reopen the same file in your browser."];
        if(revision==="needs_planner" && !plan) return ["Changes requested","No local repair covers this feedback. Prepare a planning review to continue."];
        if(progress?.preview && (last?.kind==="commit_activity" || plan?.build_state==="committed" ||
            ["merge_queued","merging","checking_default","queued","sending"].includes(progress.preview.delivery?.state))) {
            if(progress.preview.decision==="accepted") {
                const delivery=progress.preview.delivery;
                if(!delivery) return ["Preview accepted","Decision saved locally."];
                const repo=delivery.repository;
                switch(delivery.state) {
                    case "merged": return ["Default branch verified","The accepted commit is on the default branch of "+repo+"."];
                    case "merge_queued": case "merging": case "checking_default": return ["Checking default branch","Waiting for verification from "+repo+"."];
                    case "merge_held": return ["Merge needs attention","Check the branch and repository rules. No automatic retry."];
                    case "queued": return ["Publication queued","Accepted. Waiting for the publisher for "+repo+"."];
                    case "sending": return ["Publishing","Waiting for confirmation from "+repo+"."];
                    case "published": return ["Published","Verified the accepted commit in "+repo+". See the conversation for the link."];
                    case "cancelled": return ["Publication cancelled","The accepted build stays local."];
                    case "conflict": return ["Branch conflict","Check the existing branch in "+repo+". Nothing was overwritten."];
                    case "held": return ["Publication held","Check the repository connection and build. Nothing was pushed."];
                    default: return ["Publication unconfirmed","Inspect the branch in "+repo+" before taking action."];
                }
            }
            if(progress.preview.decision==="changes") return ["Changes requested","Feedback saved. Describe the next change in this conversation."];
            return ["Ready to test","Try the private preview and record your decision."];
        }
        if (plan?.route === "collection") return ["Ready to build","Review the fields and choose Build locally."];
        if (plan?.route === "assisted") {
            switch (plan.state) {
                case "sending": return ["Planning requested","Wait for confirmation. Don’t resend."];
                case "unknown": return ["Planning uncertain","Check the saved result. Don’t resend."];
                case "invalid": return ["Plan unavailable","Review the original request before trying a different approach."];
                case "needs_planner":
                    if (page.planning_task && s.phase==="closed") return ["Ready for planning",
                        (page.resume?.length===2?"I recovered both requests. ":"")+
                        "Choose Review planning to check what Codex will receive."];
                    if ((page.planning_task || page.resume) && s.phase === "ready") return ["Planning waiting","Stop live chat before starting a separate planning review."];
                    if (page.resume) return ["Ready for planning",
                        "I recovered " + (page.resume.length === 1 ? "your request" : "both requests") +
                        ". Start a private Codex planning review to continue. No need to type them again."];
                    return ["Planning blocked","The owner needs to start a separate Codex planning review. Chat access alone won’t start it."];
                case "unavailable": return ["Planning blocked","Narrow the request before starting a planning review. Nothing has been sent."];
                case "planned": return ["Plan unavailable","Check the original request. Nothing will be resent."];
                case "simulated": return ["Preview only","No assignment is running from this preview."];
                default: return ["Check status","Check the saved result before continuing."];
            }
        }
        if (plan?.route === "discussion") {
            if (plan.question) return ["Waiting for you",plan.question];
            if (plan.state === "review") return ["Review the plan","Check the proposed tasks and decisions before saving."];
            if (plan.local_state && plan.local_state !== "planned")
                return ["Local check · " + plan.local_state, "Approved by " + plan.approved_by + ". See the task panel for the check."];
            if (plan.build_state === "committed") return ["Committed locally","Review the result. Publication is separate."];
            if (plan.build_state) return ["Build status",plan.build_state + " · Check project activity."];
            return ["Tasks saved","Review the scope before assigning a build."];
        }
        if (plan?.route === "clarify") return ["Waiting for you",question(plan)];
        if (plan?.draft) return ["Review the plan","Check the suggested behavior and examples before saving."];
        if (last?.kind === "change_saved") return ["Review the plan","Open the saved plan to decide whether to approve it."];
        if (last?.kind === "change_published") return ["Plan prepared","Review work to see available implementation options."];
        if (last?.state === "failed" || progress?.last_build === "failed")
            return ["Needs attention","Check the last job result before continuing."];
        if (last?.kind === "commit_activity" && progress?.last_build === "committed")
            return ["Committed locally","Review activity for test results and any verified GitHub delivery."];
        if (priorRequest(events)) return ["Planning blocked","I have your request. The planner can’t pick it up from earlier in the thread. No answer is needed from you."];
        if (s.phase === "paused") return ["Chat paused","Check your available allowance before starting chat again."];
        if (progress?.saved_tasks) return ["Idle","No job is running. Review saved tasks and activity before assigning work."];
        return ["Idle",last ? "No job is running. No answer is required." : "Describe what you want to build."];
    }
    // Only connect earlier referrals across status questions or catalog checks.
    // Never infer a relationship across a decision, a build or an actual answer.
    function priorRequest(events, limit = 1) {
        const requests = [];
        for (let i = events.length-1; i >= 0; i--) {
            const event = events[i];
            if (event.forgotten) break;
            if (event.planning?.route === "assisted" && event.planning.state === "needs_planner") {
                requests.unshift(event);
                if (requests.length === limit) break;
                continue;
            }
            if (localQuestion(event) || event.operation === "check_catalog") continue;
            if (event.kind === "browser_answer" && events[i-1]?.actor === "owner" &&
                !events[i-1].forgotten && inquiry(events[i-1].text ?? "") === "status") { i--; continue; }
            break;
        }
        return requests.length ? requests : undefined;
    }
    function storageFollowup(plan,last) {
        return plan?.route==="specification" && /\b(reopen(?:ed|ing)?|reload(?:ed)?|refresh(?:ed)?|persist(?:ence)?)\b/i.test(last?.text)
            && /\b(cards?|entries|records?|collection)\b/i.test(last?.text);
    }
    function statusView(page, events, plan, older, query) {
        const [title, next] = guidance(page,events,plan,older);
        const bar = field("project-status");
        bar.hidden = false;
        field("phase").textContent = title;
        field("next-step").textContent = next;
        const prior = page.resume ? events.filter(e => page.resume.includes(e.cursor) &&
            !e.forgotten && e.planning?.state === "needs_planner") : priorRequest(events,2);
        if (older || (!query && (page.resume ? plan?.state !== "needs_planner" :
                !localQuestion(events.at(-1) ?? {})))) return;
        // This is a read, not an action card. Keep any approval or reply target intact.
        const row = part(list,"li","");
        row.className = "status-answer";
        row.append(planner());
        if (query) part(row,"small","Current project check · not saved");
        const p = page.progress;
        if (p) {
            part(row,"p",p.saved_tasks + (p.saved_tasks === 1 ? " saved task" : " saved tasks") +
                " · " + (page.work_pending || page.commit_pending ? "Work pending" : "No job running") +
                " · " + (p.github_linked ? "GitHub linked" : "Working locally"));
        }
        if (prior?.length && (page.resume || prior.at(-1) !== events.at(-1))) {
            part(row,"p","Here’s what I have for planning. No Codex plan was started for these messages.");
            for (const note of prior) part(row,"blockquote",note.text);
        }
        const saved = events.findLast(e => !e.forgotten && e.planning?.route === "discussion" &&
            e.planning.state === "saved" && e.planning.proposal);
        if (p?.saved_tasks && saved) {
            part(row,"p","Most recent saved plan on this page");
            const tasks = part(row,"ol","");
            for (const task of saved.planning.proposal.tasks) part(tasks,"li",task.action);
        }
        part(row,"p",next);
    }

    function present(page, active, older, reads, query) {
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
        work.enable(local,older?undefined:(page.progress?.preview??page.progress?.utility_files));
        // Render the current discussion once, with controls only on Latest.
        const resumed = local && !older && page.resume?.at(-1);
        const source = resumed ? events.find(e => e.cursor === resumed) : events.at(-1);
        const current = local && !older && source?.planning?.route === "discussion";
        events.forEach((event,i) => {
            // A check can emit several transitions in one second. Show one result per run.
            if (event.kind === "assignment" && event.operation === "check_catalog" &&
                event.task && event.task === events[i+1]?.task) return;
            render(current && event === source ? {...event,planning:undefined} : event);
        });
        if (!events.length) {
            if (local) part(reply(),"p","What would you like to build? Describe one change and I’ll help plan it here.");
            else notice.textContent = "Your Git project is ready. Start live chat to begin.";
        }
        ask.disabled = !ready || older;
        compose.hidden = older || (!local && ask.disabled);
        const last = source;
        const plan = !page.progress?.update_target && local && !older && last?.kind === "message" && last.actor === "owner" && !last.forgotten &&
            !localQuestion(last) && last.planning;
        composer(plan?.field ? {source:last.cursor,source_revision:last.revision,field:plan.field} : undefined);
        if (plan?.route === "clarify" && card) card.sourceCursor = last.cursor;
        const repair=page.progress?.revision;
        const repairDraft=repair?.state==="available" && storageFollowup(plan,last);
        if ((!page.progress?.update_target && current) || plan?.route === "collection" || (plan?.draft && !repairDraft) || (plan?.route === "assisted" &&
                !(resumed && plan.state === "needs_planner"))) {
            if(page.progress?.utility_task && plan.route==="assisted") {
                composer();
                part(reply(),"p","This looks like a command-line tool with JSON input and output. I can request code and examples together, then test them locally. Nothing has been shared.");
            } else proposal(last,current && page.progress?.utility_task ? {...plan,build:undefined} : plan);
            card.sourceCursor = last.cursor;
        }
        if (page.work_enabled) statusView(page,events,plan,older,query);
        if(local && !older && page.progress?.utility_files && !page.progress.preview) {
            const row=part(list,"li",""), epoch=generation;
            row.className="plan";
            row.append(planner());
            part(row,"h3",page.name+" · Local program");
            part(row,"p","The example checks passed. Review the source and try your own inputs before relying on the results.");
            const files=part(row,"button","Tested files");
            files.type="button";
            files.onclick=()=>{if(generation===epoch) return field("work-open").onclick();};
            const programAction=(label,act)=>{
                const button=part(row,"button",label);
                button.type="button";
                button.onclick=()=>{if(generation===epoch) return act();};
            };
            if(page.progress.prior_files) programAction("Previous files",()=>work.previous(page.progress.prior_files.commit));
            const target=page.progress.update_target;
            if(s.phase==="closed" && !page.commit_pending && !page.work_pending && /^[a-f0-9]{64}$/.test(target))
                programAction("Revise program",()=>localAction({kind:"revise_program",target}));
        }
        if(local && !older && page.progress?.preview) {
            const build=page.progress.preview, epoch=generation;
            const row=part(list,"li","");
            row.className="plan";
            row.append(planner());
            const state=build.decision==="accepted"?"Accepted":build.decision==="changes"?"Changes requested":"Ready to test";
            part(row,"h3",page.name+" · "+state);
            part(row,"p","Build "+build.commit.slice(0,12)+(build.collection?(repair?" · Private":" · 4 local checks passed · Private"):""));
            function revisionButton(label,action) {
                const button=part(row,"button",label);
                button.type="button";
                button.onclick=()=>{if(epoch===generation) return localAction(action);};
            }
            if(repair?.state==="available" && s.phase==="closed" && !page.commit_pending && !page.work_pending) {
                part(row,"p",repair.document?"The browser repair did not keep your data. I can test saving and reopening a separate local file. Your original versions stay available. No Codex request or push.":"I can test the reported storage loss, repair a private copy and rerun the checks. The original stays available. No Codex request or push.");
                revisionButton("Repair and test",{kind:"revise_application",target:repair.target});
            } else if(repair?.state==="retest") {
                part(row,"p",repair.document?"Try Save to new file in the downloaded app. Edit one sample, remove another and reopen the JSON file before accepting.":"Local checks passed. Test the downloaded file before accepting. This preview forgets cards when closed.");
            } else if(repair?.state==="needs_planner" && !plan && s.phase==="closed") {
                part(row,"p","Use the saved feedback for a separate Codex planning review. Nothing is sent until you approve.");
                revisionButton("Prepare planning review",{kind:"plan_revision",commit:build.commit,key:key()});
            }
            const launch=part(row,"button",build.decision?"Reopen app":"Open app");
            const files=part(row,"button","Tested files");
            launch.type=files.type="button";
            files.className="work-link";
            launch.onclick=()=>openPreview(build.commit,epoch);
            files.onclick=()=>{if(generation===epoch) return field("work-open").onclick();};
        }
        if(local && !older && page.progress?.local_result?.tree) {
            const saved=page.progress.local_result, epoch=generation;
            const row=part(list,"li","");
            row.className="plan";
            row.append(planner());
            const delivery=saved.delivery;
            part(row,"h3",(delivery?"README delivery":saved.state==="verified"?"Verified private README":"Private README")+" · Plan "+saved.source);
            part(row,"small","Based on "+saved.base.slice(0,12)+(delivery?" · "+delivery.repository+" · "+delivery.state:" · No commit or push"));
            const tip=delivery?.state==="merged"?delivery.default_tip:delivery?.oid;
            if(["published","merged"].includes(delivery?.state) && /^[a-f0-9]{40}$/.test(tip) &&
                /^[a-zA-Z0-9-]+\/[a-zA-Z0-9_.-]+$/.test(delivery.repository) && !delivery.repository.includes("..")) {
                const link=part(row,"a","View README on GitHub");
                link.href="https://github.com/"+delivery.repository+"/blob/"+tip+"/README.md";
                link.target="_blank";
                link.rel="noopener noreferrer";
            }
            const open=part(row,"button","Read README");
            open.type="button";
            open.onclick=()=>epoch===generation && localAction({kind:"task_guide",task:saved.task},result=>{
                if(result.tree!==saved.tree || !result.text) throw Error();
                const box=reply();
                part(box,"pre",result.text);
                choice(box,"Download README.md",()=>saveTested("README.md",result.text));
            });
            if(!delivery && saved.state==="verified" && page.progress.github?.linked && s.phase==="closed") {
                const review=part(row,"button","Review delivery");
                review.type="button";
                const action={kind:"publish_guide",task:saved.task};
                review.onclick=()=>epoch===generation && localAction(action,result=>{
                    if(result.state!=="preview" || result.tree!==saved.tree || result.base!==saved.base ||
                        result.repository!==page.progress.github.repository || !result.text || !result.target) throw Error();
                    const box=reply();
                    part(box,"h3","Publish README.md to "+result.repository+"?");
                    part(box,"p","This authorizes a commit and push of this file only, even if the earlier assignment was local. I will use a new branch and verify its contents. GitHub workflows may run."+(result.auto_merge?mergeNotice(result.auto_merge):" The default branch stays unchanged."));
                    part(box,"pre",result.text);
                    choice(box,"Publish README",()=>localAction({...action,target:result.target}));
                    choice(box,"Cancel",()=>show(selected),true);
                });
            }
        }
        if(local && !older && page.progress?.local_offer && s.phase==="closed" && !page.commit_pending && !page.work_pending) {
            const action={kind:"build_tasks",...page.progress.local_offer};
            choice(reply(),"Review local tasks",()=>localAction(action,result=>showTaskReview(reply(),action,result)));
        }
        const other = active && active.id !== selected;
        const canStart = !older && !other && ["closed","expired","paused"].includes(s.phase);
        const reviewButton=field("review-planning");
        reviewButton.textContent="Review planning";
        if(local && canStart && s.phase==="closed" && !page.progress?.local_offer && !page.work_pending && /^[a-f0-9]{64}$/.test(page.progress?.writing_task)) {
            const version=generation;
            reviewButton.textContent="Review documents";
            reviewButton.hidden=false;
            reviewButton.onclick=()=>reviewPlanning(page.progress.writing_task,version,"text");
        } else if(local && canStart && s.phase==="closed" && !page.work_pending && !page.commit_pending &&
            /^[a-f0-9]{64}$/.test(page.progress?.update_task ?? page.progress?.repair_task ?? page.progress?.utility_task)) {
            const version=generation, repair=page.progress.repair_task, update=page.progress.update_task;
            reviewButton.textContent=update?"Review revision":repair?"Review correction":"Review program";
            reviewButton.hidden=false;
            reviewButton.onclick=()=>reviewPlanning(update ?? repair ?? page.progress.utility_task,version,"code",!!repair,!!update);
        } else if(local && canStart && s.phase==="closed" && plan?.state==="needs_planner" &&
           !page.work_pending && !page.commit_pending && /^[a-f0-9]{64}$/.test(page.planning_task)) {
            const version=generation;
            reviewButton.hidden=false;
            reviewButton.onclick=()=>reviewPlanning(page.planning_task,version);
        }
        if (page.planning_task && plan?.state==="needs_planner" && !older && other)
            field("next-step").textContent="Stop live chat in "+active.name+" before starting this planning review.";
        if(page.work_enabled) {
            if(!older && !page.hosted) projectTools(page.progress);
            const count=page.progress?.saved_tasks??0;
            const checked=page.progress?.checked_tasks??0;
            field("queue-title").textContent=page.progress?.utility_files && count ? "Tasks · Review checks" : "Tasks"+(checked?" · "+checked+"/"+count+" checked"+(page.progress.reported_tasks?" · "+page.progress.reported_tasks+" unsupported":""):count?" · "+count+" planned":"");
            void tasks(0,generation);
        }
        controls.show(canStart);
        field("sharing").hidden = !canStart || !field("live-controls");
        if (!local && canStart) field("sharing").open = true;
        const labels = {closed:"Live chat is off.",expired:"Session expired.",
            queued:"Saved. Waiting to send…",sending:s.stopped?"Stopping after this reply…":"Waiting for ChatGPT…",
            interrupted:"Delivery uncertain. Check the receipt before continuing.",
            paused:"Usage paused. Check your available allowance before starting again."};
        note.textContent = other ? "Stop live chat in " + active.name + " to start here." :
            ready ? "Live chat · until " + new Date(s.expires*1000).toLocaleTimeString() +
                " · Includes up to two recent chats. Code proposals stay separate." :
                labels[s.phase] ?? "Live chat unavailable.";
        if (canStart && local && s.phase === "closed") note.textContent = "";
        if (older) notice.textContent = "Earlier messages. Choose Latest to return.";
        const publishing=["merge_queued","merging","checking_default","queued","sending"].includes(page.progress?.preview?.delivery?.state) || ["merge_queued","merging","checking_default","assigned","queued","sending"].includes(page.progress?.local_result?.delivery?.state);
        const fast=hosting?.requests.some(r=>r.state==="pending" || r.state==="unknown") || waiting || page.work_pending || page.commit_pending || plan?.state==="sending";
        if ((fast || publishing) && !older && reads > 0 && !draft.value && !field("work-panel").open)
            poll = setTimeout(() => {
                if (!draft.value && !app.open && !repo.open && !review.open && !field("work-panel").open && field("unlock-form").hidden &&
                    !manage.open && !inbox.open && create.hidden) return show(selected, null, reads-1);
            }, fast ? 1500 : 5000);
        if ((fast || publishing) && !reads) notice.textContent = "Choose Latest to check progress. Do not resend.";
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
            if(action?.kind==="review_issue") {
                const result=await request(action,token);
                if(epoch!==generation) return;
                chosen=result.project??selected;
            } else if (moving) {
                const result = await request(action,token);
                if (epoch !== generation) return;
                if (result.project !== action.project || result.revision !== action.expected+1 ||
                    result.deleted !== (action.kind==="delete_project")) throw Error();
                if (!result.deleted) chosen = result.project;
            } else if (adding) {
                const created = await request(action, token);
                if (epoch !== generation) return;
                chosen = created.id ?? selected;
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
            hosting=index.hosting;
            const active = sidebar(index.projects,chosen);
            if(hosting) for(const row of hosting.requests)
                part(projects,"small",hosting.owner+"/"+row.slug+" · "+row.state);
            const page = await request(wrap({kind:"page",before:action?.before}),token);
            if (epoch !== generation || page.project !== selected) throw Error();
            present(page,active,!!action?.before,reads,action?.query);
            management(index);
            if (moving) notice.textContent = action.kind==="delete_project" ?
                "Moved to Trash. Your repository and history are preserved." : "Project restored.";
            // Status replies extend the thread and controls resize its viewport.
            // Scroll once, after both changes, including on reload and local checks.
            list.scrollTop = list.scrollHeight;
            // Other tabs can poll or finish sends without overwriting the owner's choice.
            if (adding || switching || action?.kind==="review_issue") {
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
    function approveRepository(title) {
        const slug=title.replaceAll(" ","-").toLowerCase();
        if(!/^[a-z0-9](?:[a-z0-9-]{0,62}[a-z0-9])?$/.test(slug)) {
            notice.textContent="Use letters A to Z, numbers, spaces or hyphens, starting and ending with a letter or number.";
            return false;
        }
        const target=hosting.owner+"/"+slug;
        return window.confirm("Create or resume private GitHub repository "+target+" on main? No project files or messages will be uploaded.") ? target : null;
    }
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
        const repository=hosting ? approveRepository(title) : undefined;
        if(hosting && !repository) return;
        if (createKey?.name !== title || createKey.repository !== repository)
            createKey = {kind:"create",name:title,key:key(),repository};
        return show(selected,createKey);
    };
    compose.onsubmit = event => {
        event.preventDefault();
        if (compose.hidden) return;
        if (!local) return ask.onclick();
        const text = draft.value.trim();
        const query = inquiry(text);
        if (query) {
            if (pending || busy || !csrf || !create.hidden || !field("unlock-form").hidden ||
                manage.open || field("work-panel").open) return;
            draft.value = "";
            return show(selected,{kind:"local_status",query});
        }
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
