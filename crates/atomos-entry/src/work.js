"use strict";
// All actions use the signed-in project route. Only an explicit proposal send uses the private session.
function projectWork(request, key, project, refresh, available, planner) {
    const panel = field("work-panel"), content = field("work-content"), notice = field("work-notice");
    const plan = field("work-plan"), open = field("work-open"), close = field("work-close");
    let commits = false;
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
        plan.hidden = open.hidden = true;
    }
    close.onclick = () => {
        if (busy) return;
        const reload = changed;
        reset();
        if (reload) return refresh();
        plan.hidden = open.hidden = false;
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
        const write = ["note","answer","save","assign","commit_assign","implement","edit","propose","check","cancel"].includes(action.kind);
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
            if (action.kind === "edit_preview" || action.kind === "verify_edit") {
                notice.textContent = "Cannot verify this revision. Check the rule type, current files, Git status and test limits.";
                return;
            }
            if (action.kind === "proposal_preview") {
                notice.textContent = "Check the published numbers or text requirement, matching examples and unused destination.";
                return;
            }
            if (action.kind === "plan" || action.kind === "verify_implementation") {
                notice.textContent = action.kind === "plan" ?
                    "Cannot prepare this rule. Check the supported syntax, published files and destination." :
                    "Cannot verify against the current project. Check the commit, approval and both files.";
                return;
            }
            notice.textContent = write ? "Result uncertain. Close and check Latest before trying again." :
                "Unavailable. Check the latest revision, file type, size and repository state.";
        } finally {
            if (generation === epoch) busy = content.inert = close.disabled = false;
        }
    }
    function edit(record) {
        screen(record.revision ? "Edit OpenSpec draft · revision " + record.revision : "New OpenSpec draft");
        content.append(node("p","Use a short lowercase key such as reading-group. Start each field with a letter or number. Use plain English letters, numbers, spaces, commas, periods, apostrophes and hyphens. Up to 160 characters each."));
        content.append(node("p","For a reusable Python function, choose a rule example below or enter a supported rule. You can edit it before saving."));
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
        if (!record.revision) {
            const example = (label,values) => button(label, () => {
                if (Object.values(fields).some(input=>input.value)) {
                    notice.textContent="Clear your fields to use an example.";
                    return;
                }
                Object.values(fields).forEach((input,i)=>{input.value=values[i];});
            }, content, true);
            example("Number rule example",["score","Calculate a score","Use integers","numbers multiply by 2 then add 1","inputs 0, 3, -1","outputs 1, 7, -1"]);
            example("Text rule example",["slug","Format a label","Use ASCII text","text lowercase then hyphenate","inputs Blue Sky, North","outputs blue-sky, north"]);
        }
        content.append(node("p","Start with numbers or text. Join up to four steps with ‘then’. Numbers support add N, subtract N, multiply by N, at least N, at most N and absolute value. Text supports lowercase, uppercase, trim, collapse spaces, hyphenate and reverse. Use whole numbers from -1000 to 1000 for N. In When, type ‘inputs ’ followed by 2–8 distinct values separated by commas. In Then, type ‘outputs ’ and the matching values."));
        content.append(node("p","For a ChatGPT proposal, you can also describe a calculation or text transformation in plain English after numbers or text. For example, use numbers square the input with inputs 2, 3, -4 and outputs 4, 9, 16. Include every required behavior in the requirement and examples. Only these fields are shared after review."));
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
    function followUp(event, result) {
        const {cursor:source, revision:source_revision} = event;
        const input = document.createElement("textarea");
        input.rows = 2;
        input.maxLength = 256;
        input.setAttribute("aria-label","Planning answer");
        input.placeholder = {
            when:"A reader finishes a book",
            then:"Show the updated reading count",
            examples:"2 -> 4, 3 -> 9"
        }[result.field];
        content.append(node("p", result.question),input,
            node("p","Your answer and the context above will be saved together as a new project note. To resume, choose Plan from message on the latest note. No AI request or job."));
        button("Save answer and continue", async () => {
            const text = input.value.trim();
            if (!text || !/^[ -~]{1,256}$/.test(text)) {
                notice.textContent = "Enter one short line of plain English.";
                return;
            }
            let next;
            await run({kind:"answer",key:key(),source,source_revision,field:result.field,text}, response => {
                if (response.state === "revise") {
                    notice.textContent = result.field === "examples" ?
                        "Check the pairs against the rule. Use 2 to 8 different inputs. Nothing was saved." :
                        "Use a shorter action or result with plain words and punctuation. Nothing was saved.";
                    input.focus();
                    return;
                }
                if (!response.cursor || !response.text) throw Error();
                next = response;
            });
            if (next) return fromSource(next);
        });
        input.focus();
    }
    function fromSource(event) {
        const {cursor:source, revision:source_revision} = event;
        const record = {change:key(), revision:0, source, source_revision};
        return run({kind:"outline",source,source_revision}, result => {
            if (result.route === "clarify") {
                screen("One more detail");
                content.append(planner());
                const tips = {
                    behavior:"Describe a single rule, or write a scenario starting with When.",
                    scenario:"Use one trigger and one result, like “When a report is ready, show the total.”",
                    format:"Use a short plain English request. Keep each draft field under 160 characters.",
                    examples:"Include two to eight different inputs and their results, like “Square the input. Examples: 2 -> 4, 3 -> 9”.",
                    conflict:"Your examples disagree with the rule. Check the inputs, results and order of steps.",
                    limits:"Use at most four operations and whole-number arguments between -1000 and 1000."
                };
                content.append(node("pre",event.text));
                if (result.field && result.question) {
                    if (result.reason==="conflict") content.append(node("p",tips.conflict));
                    followUp(event,result);
                } else {
                    content.append(node("p",tips[result.reason] || tips.behavior),
                        node("p","The original message stays in the conversation. No draft, job or AI request was created."));
                }
                button("Refine request", () => localNote(event.text, true));
                button("Draft manually", () => edit(record),content,true);
                return;
            }
            const routes = {
                local:"The local worker can implement this rule without Codex.",
                codex:"Implementation needs a separate Codex review. Nothing has been sent.",
                specification:"Specification only. The worker cannot implement this kind of task yet."
            };
            if (!result.draft || !routes[result.route]) throw Error();
            screen("Proposed OpenSpec change");
            content.append(planner(),node("pre",event.text),node("h3",result.draft.key),
                node("p",routes[result.route]),node("pre",result.tasks),
                node("p",result.generated ? "Check the suggested examples before saving." : "Check the behavior and expected result before saving."),
                node("p","Saving a draft does not approve or assign work."));
            const draft = result.draft;
            button("Save draft", () => run({kind:"save",change:record.change,expected:0,source,source_revision,draft},saved));
            button("Edit draft", () => edit({...record,draft}),content,true);
            button("Refine request", () => localNote(event.text, true),content,true);
        });
    }
    function localNote(initial = "", planning = false) {
        screen(planning ? "Plan a task" : "Describe the change");
        content.append(node("p","Save one message in this project. Planning works with live chat off and sends nothing to a provider."));
        if (planning) content.append(node("p","Describe your project, like “Build a reading tracker”. Answer one question at a time, or start with a rule like “Double the input, then add 1”."));
        const input = document.createElement("textarea");
        input.setAttribute("aria-label","Source note");
        input.value = initial;
        input.rows = 4;
        input.maxLength = 2048;
        content.append(input);
        button(planning ? "Save request and plan" : "Save note and draft", async () => {
            const text = input.value.trim();
            if (!text || new TextEncoder().encode(text).length > 2048) {
                notice.textContent = "Enter a note of up to 2,048 bytes.";
                return;
            }
            let event;
            await run({kind:"note",key:key(),text}, result => {event = {...result,text};});
            if (!event) return;
            if (planning) return fromSource(event);
            edit({change:key(),revision:0,source:event.cursor,source_revision:event.revision});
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
    function updates(r) {
        return run({kind:"edit_sources"}, result => {
            screen("Update an existing function");
            content.append(node("p", result.sources.length ?
                "Choose a function previously installed by AtomOS. The new requirement must preserve all its earlier cases." :
                "This project has no installed functions yet."));
            for (const item of result.sources) {
                button(item.path + " · " + item.tests + " tests", () => {
                    screen("Update " + item.path);
                    content.append(node("p",r.draft.requirement),node("p",r.draft.when),node("p",r.draft.then));
                    button("Preview local edit", () => reviewEdit(r,item,false));
                    button("Preview ChatGPT edit", () => reviewEdit(r,item,true));
                    button("Back to functions", () => updates(r),content,true);
                });
            }
            button("Back to change", () => saved(r),content,true);
        });
    }
    function reviewEdit(r,item,ai) {
        const change=r.change, previous=item.previous;
        return run({kind:"edit_preview",change,previous,ai}, p => {
            if (p.path!==item.path || p.revision!==r.revision || !!p.prompt!==ai) throw Error();
            screen("Review update · " + p.path);
            if (p.existing) {
                button("View job", () => run({kind:"status",task:p.existing},status));
                return;
            }
            content.append(node("p","Revision " + p.revision + " · Git base " + p.commit),
                node("p","Replace only __init__.py and tests.py in this package. No commit or push."),
                node("h3","Current function"),node("pre",p.before));
            if (ai) content.append(node("p","One message to OpenAI. Only this prompt is shared. Existing files, regression cases and chat history stay local. The worker can install the tested reply automatically."),node("pre",p.prompt));
            else content.append(node("h3","Local replacement"));
            content.append(node("p",p.regression + " regression cases first, then " + p.examples + " examples and " + p.boundary + " boundary checks. Any failure leaves both original files in place."));
            files(p);
            if (!ai || p.grant) {
                button(ai ? "Send, test and update" : "Test and update", () =>
                    run({kind:"edit",change,previous,target:p.target,epoch:p.epoch,grant:p.grant},status));
            } else content.append(node("p","Start live chat and reopen this review to send."));
            button("Back to functions", () => updates(r),content,true);
        });
    }
    function saved(r) {
        screen("OpenSpec · revision " + r.revision + " · " + r.state);
        if (!r.draft) return;
        content.append(node("p","Source " + r.source + " · revision " + r.source_revision));
        for (const [name, value] of Object.entries(r.draft)) content.append(node("p",name + " · " + value));
        const change = r.change;
        if (r.state === "published") {
            if (r.draft.requirement.startsWith("ensure that when ")) {
                content.append(node("p","Specification only. The implementation tasks remain open."));
                button("Verify files", () => verify(change));
                return;
            }
            if (commits) button("Implement and commit", () => run({kind:"commit_plan",change}, plan => {
                if (plan.task) {
                    screen("Task · " + plan.state);
                    content.append(node("p",plan.commit ?? "See project chat for activity."));
                    return;
                }
                if (plan.revision !== r.revision) throw Error();
                screen(plan.github ? "Assign and publish" : "Assign local commit");
                const destination = plan.github
                    ? " Publish the verified branch to " + plan.github + " on GitHub."
                    : " No push.";
                content.append(node("p","Test " + plan.path + " and commit the function, tests and approved spec on a new local branch." + destination),
                    node("p",plan.local ? "A local rule is available. No Codex request needed." :
                        "No matching local rule. The task will wait for a separate Codex review."));
                button("Assign task", () => run({kind:"commit_assign",change,target:plan.target}, result => {
                    screen("Task · " + result.state);
                    content.append(node("p","Follow this task in the project conversation. You can close the browser."));
                }));
            }));
            button("Verify files", () => verify(change));
            button("Update existing function", () => updates(r));
            button("Review ChatGPT proposal", () => run({kind:"proposal_preview",change}, plan => {
                if (plan.task) {
                    screen("Proposal already assigned");
                    button("View job", () => run({kind:"status",task:plan.task},status));
                    return;
                }
                if (plan.revision !== r.revision) throw Error();
                screen("ChatGPT proposal · revision " + plan.revision);
                content.append(node("p","One live message to OpenAI. Only this prompt is shared. No project files or chat history. The exchange stays in the timeline and is excluded from future chat context."),
                    node("pre",plan.prompt),
                    node("p","Base " + plan.commit + " · Add " + plan.path + "/__init__.py and tests.py only. No overwrite, commit or push."),
                    node("p","The worker will check the proposed expression and apply it automatically if it passes " + plan.examples + " examples and " + plan.boundary + " boundary checks. Work continues after you close the tab."),
                    node("p","Passing these tests covers only the cases shown. Review the saved code before using it."));
                files(plan);
                if (plan.grant) {
                    button("Send, test and apply", () => run({kind:"propose",change,target:plan.target,epoch:plan.epoch,grant:plan.grant}, status));
                } else {
                    content.append(node("p","Start live chat in this project and reopen this review to send."));
                }
                button("Back to change", () => saved(r), content, true);
            }));
            button("Review implementation", () => run({kind:"plan",change}, plan => {
                if (plan.task) {
                    screen("Implementation already assigned");
                    button("View job", () => run({kind:"status",task:plan.task},status));
                    return;
                }
                if (plan.revision !== r.revision) throw Error();
                screen("Implement " + plan.path + " · revision " + plan.revision);
                content.append(node("p",plan.reference + " · " + plan.commit),
                    node("p","Run " + plan.examples + " approved examples and five boundary tests. On success, add these two Python files under " + plan.path + "/. No overwrite, commit, model call or network access."));
                files(plan);
                button("Implement and test", () => run({kind:"implement",change,target:plan.target,epoch:plan.epoch}, status));
                button("Back to change", () => saved(r), content, true);
            }));
            return;
        }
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
        const edit=job.operation==="edit", proposal=job.operation==="proposal", implementing=edit || proposal || job.operation==="implement";
        screen((edit ? "Function update" : proposal ? "ChatGPT proposal" : implementing ? "Implementation" : job.operation === "audit_specs" ? "OpenSpec layout" : job.operation === "publish_change" ? "OpenSpec publication" : job.operation === "check_catalog" ? "Catalog check" : "Work") + " · " + job.state);
        if (implementing) {
            const report=job.report;
            if (job.state==="awaiting_proposal") {
                content.append(node("p","Waiting for ChatGPT. Close this panel to stop live chat or follow the job in the conversation. Stopping cannot recall a sent request."));
                button("Refresh status", () => run({kind:"status",task:job.task}, status));
            } else if (job.state==="rejected") {
                content.append(node("p","The answer did not contain a supported expression. No tests run or files installed. Inspect the saved reply."));
            } else if (report) {
                content.append(node("p",report.path + "/ · revision " + report.revision + " · base " + report.commit));
                if (job.state==="failed") {
                    if (edit && report.rolled_back) {
                        const which=report.failed_case<=report.regression ? "Regression" : "New";
                        content.append(node("p",which + " test failed at case " + report.failed_case + ". Update rolled back. Both original files were preserved."));
                    } else content.append(node("p","Test " + report.failed_case + " failed. No files installed. Review the examples and rule before publishing a new change."));
                } else if (job.state==="completed") {
                    content.append(node("p",report.passed + " tests passed · " + report.examples + " examples and " + report.boundary + " boundary checks" + (edit ? " and " + report.regression + " regression cases. Both files updated." : ". Two local files added.")));
                    button("Verify implementation", () => run(edit?{kind:"verify_edit",task:job.task}:{kind:proposal?"verify_proposal":"verify_implementation",change:job.change}, checked => {
                        screen("Implementation files match " + checked.path);
                        files(checked);
                    }));
                }
            } else if (["interrupted","invalidated"].includes(job.state)) {
                content.append(node("p","No verified result. Check the repository, rule and worker before taking further action. An interrupted write may have left files."));
            }
        }
        if (job.audit) {
            const a = job.audit;
            content.append(node("p","Committed paths at " + job.commit + " · " + a.baseline + " baseline specs · " +
                a.changes + " changes · " + a.incomplete + " missing parts of the four-file layout. File names only, up to eight examples."));
            for (const gap of a.examples) content.append(node("p",gap.change + " · Missing " + gap.missing.join(", ")));
        }
        if (job.local_evidence) content.append(node("p","Recorded evidence · " + job.local_evidence));
        if (job.state === "completed" && job.change && !implementing) button("Verify files", () => verify(job.change));
        const task = job.task;
        if (["queued","running"].includes(job.state)) {
            content.append(node("p","Close to follow this job later from the conversation."));
            button("Refresh status", () => run({kind:"status",task}, status));
            if (!implementing || job.state==="queued") button("Cancel job", () => run({kind:"cancel",task}, status), content, true);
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
    plan.onclick = () => start(() => localNote("", true));
    open.onclick = () => start(() => repository());
    function decorate(event, row, text) {
        if (open.hidden) return;
        if (event.kind === "message" && event.actor === "owner" && !event.forgotten)
            button("Plan from message", () => start(() => fromSource(event)), row, true);
        if (event.change) {
            text.textContent = "OpenSpec · " + event.kind.replaceAll("_"," ") + " · revision " + event.revision;
            button("View change", () => start(() => run({kind:"draft",change:event.change}, saved)), row, true);
        }
        if (event.kind === "assignment") {
            text.textContent = (event.operation==="edit" ? "Function update · " : event.operation==="proposal" ? "ChatGPT proposal · " : event.operation==="implement" ? "Implementation · " : "Project work · ") + event.state;
            if (event.tests_passed) text.textContent += " · " + event.tests_passed + " tests passed";
            if (event.failed_case) text.textContent += " · test " + event.failed_case + " failed" + (event.operation==="edit" ? " · rolled back" : "");
            button("View job", () => start(() => run({kind:"status",task:event.task}, status)), row, true);
        }
    }
    return {reset,decorate,enable:(enabled,allowed) => {plan.hidden = open.hidden = !enabled; commits = allowed === true;}};
}
