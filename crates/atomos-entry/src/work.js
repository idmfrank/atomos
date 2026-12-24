"use strict";
// Verify the complete byte stream before displaying or saving a tested file.
async function checkedText(first, read, current) {
    const {size,digest}=first;
    if(!Number.isInteger(size) || size<1 || size>65536) throw Error();
    const bytes=new Uint8Array(size);
    for(let i=0;i*24000<size;i++) {
        const chunk=i===0?first:await read(i);
        const raw=chunk.data;
        if(!current() || chunk.size!==size || chunk.part!==i || chunk.digest!==digest ||
            raw.length!==Math.min(size-i*24000,24000)*2 || !/^[0-9a-f]+$/.test(raw)) throw Error();
        for(let j=0;j<raw.length;j+=2) bytes[i*24000+j/2]=parseInt(raw.slice(j,j+2),16);
    }
    const sum=new Uint8Array(await crypto.subtle.digest("SHA-256",bytes));
    if(!current() || Array.from(sum,b=>b.toString(16).padStart(2,"0")).join("")!==digest) throw Error();
    return new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(bytes);
}

function saveTested(name, text) {
    const url=URL.createObjectURL(new Blob([text],{type:"application/octet-stream"}));
    try {
        const link=document.createElement("a");
        link.download=name.split("/").pop();
        link.href=url;
        link.click();
    } finally {
        setTimeout(()=>URL.revokeObjectURL(url),1000);
    }
}

// All actions use the signed-in project route. Only an explicit proposal send uses the private session.
function projectWork(request, key, project, refresh, available, resume, reviewPlan) {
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
        return b;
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
        const write = ["note","answer","save","assign","commit_assign","implement","edit","propose","check","cancel"].includes(action.kind);
        changed ||= write;
        notice.textContent = "Checking project…";
        try {
            const response = await request({kind:"work",project:id,action}, csrf);
            if (epoch !== generation || project() !== id) return;
            if (response.project !== id || !response.result) throw Error();
            notice.textContent = "";
            await render(response.result);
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
    function files(result) {
        for (const [name,body] of Object.entries(result.files)) content.append(node("h3",name),node("pre",body));
    }
    function verify(change) {
        return run({kind:"verify",change}, result => {
            screen("The saved plan matches the project");
            content.append(node("p","Local plan verified. Implementation is checked separately."));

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
            button("Back to plan", () => saved(r),content,true);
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
        screen("Plan details · version " + r.revision);
        if (!r.draft) return;
        content.append(node("p",r.draft.objective),node("p",r.draft.requirement),
            node("p",r.draft.when + " → " + r.draft.then));
        const change = r.change;
        if (r.state === "published") {
            if (r.draft.requirement.startsWith("ensure that when ")) {
                content.append(node("p","This plan needs a separate implementation."));
                button("Verify files", () => verify(change));
                return;
            }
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
                button("Back to plan", () => saved(r), content, true);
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
                button("Back to plan", () => saved(r), content, true);
            }));
            return;
        }
    }
    function status(job) {
        const edit=job.operation==="edit", proposal=job.operation==="proposal", implementing=edit || proposal || job.operation==="implement";
        screen((edit ? "Function update" : proposal ? "ChatGPT proposal" : implementing ? "Implementation" : job.operation === "audit_specs" ? "Plan check" : job.operation === "publish_change" ? "Prepare plan" : job.operation === "check_catalog" ? "Catalog check" : "Work") + " · " + job.state);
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
            content.append(node("p","Committed paths at " + job.commit + " · " + a.baseline + " existing plans · " +
                a.changes + " changes · " + a.incomplete + " missing parts of a plan. File names only, up to eight examples."));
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
            content.append(node("p",page.commit === "unborn" ? "This branch has no commits yet." :
                page.commit + " · " + page.eligible + " eligible paths of " + page.total),
                node("p",Object.entries(page.counts).map(([kind,n]) => kind + " " + n).join(" · ")));
            if (page.commit !== "unborn") button("Queue Plan check check", () =>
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
                    button("Back to files", () => repository(offset), content, true);
                }), content, true);
            }
            if (offset) button("Previous files", () => repository(offset - 48));
            if (page.more) button("More files", () => repository(offset + 48));
            button("Queue catalog check", () => run({kind:"check",task:key()}, status), content, true);
        });
    }
    let build;
    function tested(commit) {
        return run({kind:"tested_files",commit}, result => {
            if (result.commit!==commit || !Array.isArray(result.files)) throw Error();
            screen("Tested files · "+commit.slice(0,12));
            content.append(node("p","Read-only copies from this build. Choose a file to read or download."));
            result.files.forEach((name,slot) => {
                button(name,()=>run({kind:"tested_files",commit,slot,part:0},async first=>{
                    const id=project(), version=epoch;
                    const current=()=>project()===id && version===epoch && panel.open;
                    if(first.commit!==commit || first.name!==name) throw Error();
                    const text=await checkedText(first,async part=>{
                        const action={kind:"tested_files",commit,slot,part};
                        const reply=await request({kind:"work",project:id,action},csrf);
                        if(!current() || reply.project!==id || reply.result.commit!==commit ||
                            reply.result.name!==name) throw Error();
                        return reply.result;
                    },current);
                    if(!current()) return;
                    screen(name);
                    content.append(node("p","Verified · "+commit.slice(0,12)+" · "+first.size+" bytes"));
                    button("Back to tested files",()=>tested(commit),content,true);
                    button("Download file",()=>{if(current()) saveTested(name,text);});
                    content.append(node("pre",text));
                }),content,true);
            });
            button("Browse default branch",()=>repository(),content,true);
        });
    }
    open.onclick = () => start(() => build ? tested(build.commit) : repository());
    function decorate(event, row, text) {
        if (open.hidden) return;
        if (event.kind === "message" && event.actor === "owner" && !event.forgotten) {
            const actions = node("details", "");
            actions.className = "message-actions";
            actions.append(node("summary", "Options"));
            button("Continue here", () => resume(event), actions, true).className = "work-link resume";
            row.append(actions);
        }
        if (event.change) {
            text.textContent = ({
                change_saved:"Plan saved", change_approved:"Plan approved",
                change_pending:"Preparing the plan", change_published:"Plan ready in the project",
                change_rejected:"Plan declined"
            }[event.kind] ?? "Plan updated") + " · version " + event.revision;
            button(event.kind === "change_published" ? "Review work" : "View plan", () => reviewPlan(event), row, true);
            if (event.kind === "change_published")
                button("Details", () => start(() => run({kind:"draft",change:event.change}, saved)), row, true);
        }
        if (event.kind === "assignment") {
            const names = {edit:"Function update",proposal:"ChatGPT proposal",implement:"Implementation",
                check_catalog:"Catalog check",audit_specs:"Plan check",publish_change:"Plan preparation"};
            text.textContent = (names[event.operation] ?? "Job") + " · " + event.state;
            if (event.operation === "check_catalog" && event.state === "completed")
                text.textContent += ". This check didn’t build or change any files.";
            if (event.tests_passed) text.textContent += " · " + event.tests_passed + " tests passed";
            if (event.failed_case) text.textContent += " · test " + event.failed_case + " failed" + (event.operation==="edit" ? " · rolled back" : "");
            button("View job", () => start(() => run({kind:"status",task:event.task}, status)), row, true);
        }
    }
    return {reset,decorate,previous:commit=>start(()=>tested(commit)),enable:(enabled,preview) => {build=preview; open.hidden = !enabled;}};
}
