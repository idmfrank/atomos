// Exercise the shipped browser code with in-memory responses and no networking.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {webcrypto,createHash} from "node:crypto";

const icons=[];
function el() {
    return {naturalWidth:96,naturalHeight:96,decode(){icons.push(this.src);return Promise.resolve();},
        getContext(){return {drawImage:image=>{this.src=image.src;}};},
        children:[],value:"",hidden:true,scrollIntoView(){},showModal(){this.open=true;},close(){this.open=false;},focus(){},removeEventListener(name,fn){if(this[name]===fn)delete this[name];},addEventListener(name,fn){this[name]=fn;},
        append(...items){this.children.push(...items);},replaceChildren(){this.children=[];},
        setAttribute(name,val){this[name]=val;},set innerHTML(_){throw Error("unsafe content");}};
}
const file = name => readFileSync(new URL("../crates/atomos-entry/src/"+name,import.meta.url),"utf8");
const html = ["owner.html","workspace.html","unlock.html"].map(file).join("");
const e = Object.fromEntries([...html.matchAll(/id="([^"]+)"/g)].map(m=>[m[1],el()]));
const window=el(), login=el();
const document = {getElementById:id=>e[id],querySelector:()=>login,querySelectorAll:()=>[],createElement:tag=>Object.assign(el(),{tagName:tag.toUpperCase(),click(){assert.equal(this.href,"blob:test");assert.equal(this.download,"index.html");}})};
const a="a".repeat(32), b="b".repeat(32);
const projects=[{name:"First",id:a,phase:"closed",created_s:1700000000}];
const messages=[], control=[];
let grant, blocked=false, mismatch=false, workEnabled=false, record;
let published=false, assistedBuild=false, inbox;
const turns=[];
let resume, planning_task, planFrame, savedVault=false, probes=0;
let taskRows=[];
let progress={saved_tasks:0,waiting_builds:0,github_linked:false}, pendingWork=false;
const sample={route:"local",generated:true,draft:{key:"sample",objective:"Implement numbers add 3",
    requirement:"numbers add 3",when:"inputs 1, 2",then:"outputs 4, 5",constraint:"Use whole numbers"}};
const question={route:"clarify",reason:"behavior",field:"when",question:"What starts it?"};
function turn(cursor,text,planning) {
    const event={kind:"message",actor:"owner",cursor,revision:1,text,planning};
    turns.push(event);
    return event;
}

const jobs=[], removed=[], moves=[];
const storage=new Map();
const preference="atomos.workspace.lastProject";
window.localStorage={getItem:k=>storage.get(k) ?? null, setItem:(k,v)=>storage.set(k,v)};
async function fetch(path, options) {
    if(path==="/session") return new Response("c".repeat(64));
    if(path==="/logout") return new Response("");
    assert.equal(options.headers["X-AtomOS-CSRF"],"c".repeat(64));
    if(path==="/chat-session") {
        const frame=new TextDecoder().decode(options.body);
        assert.equal(frame.slice(0,32),b);
        if(frame.slice(64)==="vault") {
            probes++;
            if(savedVault==="offline") return new Response("",{status:409});
            if(probes===2) {
                assert.equal(e["unlock-fields"].hidden,true);
                throw new TypeError("cold service");
            }
            return new Response(savedVault?"saved":"unavailable");
        }
        if(planFrame) return new Response(planFrame(frame.slice(64)));
        control.push(frame.slice(64,70));
        return new Response("unavailable");
    }
    const request=JSON.parse(options.body);
    if(request.kind==="projects") return Response.json({live:false,projects,trash:removed,inbox});
    if(["delete_project","restore_project"].includes(request.kind)) {
        moves.push(request);
        const deleting=request.kind==="delete_project";
        const p=deleting ? projects.pop() : removed.pop();
        assert.deepEqual([request.name,request.project,request.expected],[p.name,p.id,p.revision]);
        p.revision++;
        (deleting ? removed : projects).push(p);
        return Response.json({live:false,project:p.id,revision:p.revision,deleted:deleting});
    }
    if(request.kind==="create") {
        projects.push({id:b,name:request.name,phase:"closed"});
        return Response.json({live:false,id:b});
    }
    const {project,action}=request;
    const p=projects.find(item=>item.id===project);
    if(request.kind==="work") {
        assert.equal(project,b);
        if(action.kind==="revise_application"){
            assert.deepEqual(action,{kind:"revise_application",target:"c".repeat(64)});
            progress.revision.state="queued";
            return Response.json({live:false,project,result:{state:"queued"}});
        }
        if(action.kind==="build_collection"){
            assert.deepEqual(action,{kind:"build_collection",source:"collection",target:"b".repeat(64)});
            turns.push({kind:"commit_activity",actor:"instance",text:"Collection queued",task:action.target});
            return Response.json({live:false,project,result:{state:"queued",task:action.target}});
        }
        if(action.kind==="link_github"){
            assert.deepEqual(action,{kind:"link_github",ticket:"7".repeat(32)});
            progress.github={linked:true,repository:"example/assembly"};
            return Response.json({live:false,project,result:progress.github});
        }
        if(action.kind==="revise_program") {
            assert.deepEqual(action,{kind:"revise_program",target:planning_task});
            versionCalls.push(action);
            return Response.json({live:false,project,result:{state:"checking"}});
        }
        if(action.kind==="tested_files" && progress.prior_files) {
            versionCalls.push(action);
            return Response.json({live:false,project,result:{commit:action.commit,files:["program/main.py"]}});
        }
        if(action.kind==="tested_files") {
            assert.equal(action.commit,progress.preview.commit);
            const name="app/index.html", commit=action.commit;
            if(action.slot===undefined) return Response.json({live:false,project,result:{files:[name],commit}});
            assert.equal(action.slot,0);
            const raw=Buffer.from("<script>literal</script>"+"•".repeat(8400));
            const part=action.part;
            const digest=damage?"0".repeat(64):createHash("sha256").update(raw).digest("hex");
            return Response.json({live:false,project,result:{commit,name,part,digest,size:raw.length,
                data:raw.subarray(part*24000,(part+1)*24000).toString("hex")}});
        }
        if(action.kind==="open_preview") {
            assert.equal(action.commit,progress.preview.commit);
            assert.equal(action.part,0);
            const raw=Buffer.from("<title>Preview</title>");
            return Response.json({live:false,project,result:{part:0,commit:action.commit,tests:[{check:"<test>",passed:4}],
                ...(progress.preview.collection?{collection_scope:"1".repeat(64)}:
                    {publish:{screenshot:true,repository:"example/assembly",branch:"atomos-"+"3".repeat(64),target:"4".repeat(64)}}),
                data:raw.toString("hex"),size:raw.length,digest:createHash("sha256").update(raw).digest("hex")}});
        }
        if(action.kind==="review_preview") {
            if(progress.preview.collection) {
                assert.deepEqual(action,{kind:"review_preview",commit:progress.preview.commit,scope:"1".repeat(64),decision:"changes",note:"Add color"});
                progress.preview.decision=action.decision;
                return Response.json({live:false,project,result:progress.preview});
            }
            assert.deepEqual(action,{kind:"review_preview",commit:progress.preview.commit,decision:"accepted",note:"",publish:"4".repeat(64)});
            progress.preview.decision=action.decision;
            progress.preview.delivery={state:"queued",repository:"example/assembly"};
            return Response.json({live:false,project,result:progress.preview});
        }
        if(action.kind==="task_queue") return Response.json({live:false,project,result:{
            items:taskRows.slice(action.offset,action.offset+16),more:taskRows.length>action.offset+16}});
        if(action.kind==="plan_preview" || action.kind==="utility_preview" || action.kind==="document_preview") {
            assert.equal(action.task,planning_task);
            return Response.json({live:false,project,result:{task:planning_task,prompt:"<svg> scope"}});
        }
        jobs.push(action);
        if(action.kind==="plan_reply"){
            const previous=turns.at(-1).planning;
            assert.deepEqual(action.review,previous.review);
            const result=turn("decision",action.text,{...previous,state:"review",question:null,
                answers:[action.text],review:{source:1,target:"final"}});
            return Response.json({live:false,project,result});
        }
        if(action.kind==="publish_guide"){
            assert.equal(action.task,"task");
            if(!action.target) return Response.json({live:false,project,result:{
                state:"preview",target:"guide-bound",auto_merge:progress.github.auto_merge,tree:"tree",base:"b".repeat(40),
                repository:"example/reading",text:"<b>Private guide</b>"}});
            assert.equal(action.target,"guide-bound");
            progress.local_result.delivery={state:"assigned",repository:"example/reading"};
            return Response.json({live:false,project,result:{state:"assigned"}});
        }
        if(action.kind==="task_guide"){
            assert.equal(action.task,"task");
            return Response.json({live:false,project,result:{tree:"tree",text:"<b>Private guide</b>"}});
        }
        if(action.kind==="build_tasks" && assistedBuild===true)
            return Response.json({live:false,project,result:{state:"unsupported"}});
        if(action.kind==="build_tasks" || action.kind==="design_tasks"){
            assert.equal(action.saved,"saved");
            assert.equal(action.source,1);
            if(action.target) assert.equal(action.target,"bound");
            const result=action.target?{state:"queued"}:
                {state:"preview",local_tasks:assistedBuild==="local",documents:assistedBuild==="writing",steps:["One","Two","Three","Four","Five"],base:"unborn",branch:"branch",target:"bound"};
            return Response.json({live:false,project,result});
        }
        if(action.kind==="save_tasks"){
            const view=turns.at(-1).planning;
            assert.deepEqual(action.review,view.review);
            view.state="saved";
            delete view.review;
            return Response.json({live:false,project,result:{state:"saved",tasks:2}});
        }
        if(action.kind==="note" || action.kind==="answer") {
            if(action.kind==="answer" && action.text==="invalid")
                return Response.json({live:false,project,result:{state:"revise"}});
            const result=action.kind==="note"?turn("source",action.text,action.text==="unclear"?question:sample):
                turn("next","Goal: Reading tracker\nWhen: A book is finished",
                    {route:"clarify",field:"then",question:"What should happen?"});
            return Response.json({live:false,project,result});
        }
        if(action.kind==="save") {
            record={...action,revision:1,state:"draft"};
            turns.push({kind:"change_saved",actor:"owner",revision:1,change:action.change});
        }
        const result={
            inspect:{reference:"main",commit:"123",eligible:1,total:1,counts:{Source:1},files:[{path:"demo.js",category:"Source"}]},
            read:{commit:"123",path:"demo.js",content:"<img src=x>",summary:{lines:1,outline:[],requirements:0,scenarios:0,unchecked:0}},
            save:record,outline:sample,review:{record,target:"pin",files:{"tasks.md":"- [ ] Check"}},
            assign:{state:"queued",operation:"publish_change",task:"job"},status:{state:"completed",change:record?.change},
            commit_plan:{revision:1,target:"approved",path:"rule_score",local:true,github:"example/assembly"},
            commit_assign:{state:"queued",task:"t"},
            draft:published?{...record,state:"published"}:record,plan:{target:"rule",epoch:2,revision:1,path:"rule_score",examples:2,
                files:{"__init__.py":"def apply(value):","tests.py":"<unsafe>"}},
            edit_sources:{sources:[{path:"rule_score",previous:"first",tests:7}]},
            edit_preview:{target:"pin2",epoch:4,path:"rule_score",revision:1,before:"prior code",examples:2,boundary:5,regression:7,
                files:{"tests.py":"combined cases"},grant:action.ai?"session":null,prompt:action.ai?"isolated prompt":null},
            edit:{operation:"edit",task:action.grant?"external":"local",state:"queued"},
            verify_edit:{path:"rule_score",files:{"__init__.py":"updated code"}},
            proposal_preview:{target:"pin",epoch:3,revision:1,path:"rule_square",grant:"session",prompt:"<prompt>",examples:3,boundary:0,files:{"tests.py":"cases"}},
            propose:{operation:"proposal",task:"proposal",state:"awaiting_proposal"},
            verify_proposal:{path:"rule_square",files:{"__init__.py":"checked source"}},
            implement:{operation:"implement",task:"implementation",state:"queued"},
            verify_implementation:{path:"rule_score",files:{"tests.py":"exact files"}},
            verify:{path:"openspec",files:{"tasks.md":"- [ ] Check"}}
        }[action.kind];
        if (action.kind==="status" && action.task==="implementation")
            Object.assign(result,{operation:"implement",report:{examples:2,boundary:5,passed:7}});
        if (action.kind==="status" && action.task==="local")
            Object.assign(result,{operation:"edit",report:{examples:2,boundary:5,regression:7,passed:14}});
        if (action.kind==="status" && action.task==="external")
            Object.assign(result,{operation:"edit",state:"failed",report:{regression:7,failed_case:2,rolled_back:true}});
        if (action.kind==="status" && action.task==="proposal")
            Object.assign(result,{operation:"proposal",report:{examples:3,boundary:0,passed:3}});
        return Response.json({live:false,project:mismatch?a:project,result});
    }
    if(action.kind==="ask") {
        messages.push(request);
        if(blocked) throw Error("lost receipt");
    }
    if(action.kind==="stop_session") p.phase="closed";
    return Response.json({live:false,more:!action.before,progress,resume,planning_task,work_pending:pendingWork,work_enabled:workEnabled,commit_enabled:workEnabled,name:p.name,project:mismatch?a:project,events:[
        {kind:"message",cursor:"existing",revision:2,recorded_s:1700000001,actor:"owner",text:p.name},{kind:"browser_answer",text:"<img src=x>"},...(published ? [{kind:"change_published",actor:"instance",revision:1,change:record.change}, {kind:"commit_activity",actor:"codex",task:"abc12345",text:"<test>"},{kind:"commit_activity",actor:"codex_live",task:"abc12346",text:"<result>"},
        ...["instance","codex_live"].map(actor=>({kind:"commit_activity",actor,task:"a".repeat(64),
            text:"Verified GitHub branch atomos-"+"a".repeat(64)+". https://github.com/example/assembly/commit/"+"b".repeat(40)}))] : project===b?turns:[])],
        chat_session:{grant,phase:p.phase,remaining:2,expires:2000000000}});
}
let damage=false,download;
const context={document,window,fetch,Blob,URL:{createObjectURL(blob){download=blob;return "blob:test";}},crypto:webcrypto,TextEncoder,TextDecoder,setTimeout(){},clearTimeout(){}};
runInNewContext(["owner.js","unlock.js","work.js","workspace.js"].map(file).join("\n"),context);
const tick=()=>new Promise(resolve=>setImmediate(resolve));
const event={preventDefault(){}};
await window.pageshow();
await tick();
assert.equal(e.project.textContent,"First");
assert.equal(e.compose.hidden,true);
assert.equal(e.projects.children[0].children.at(-1).dateTime,"2023-11-14T22:13:20.000Z");
assert.equal(e.timeline.children[0].children[0].children.at(-1).dateTime,"2023-11-14T22:13:21.000Z");
assert.equal(e.timeline.children[1].children[0].children.at(-1).textContent,"Date unavailable");
e["new-project"].onclick();
e.name.value="Second";
await e.create.onsubmit(event);
assert.equal(e.projects.children.length,2);
assert.equal(e.project.textContent,"Second");
e["new-project"].onclick();
e.name.value="FIRST";
await e.create.onsubmit(event);
assert.equal(e.projects.children.length,2);
e.dismiss.onclick();
// Only an explicit, successful selection or creation writes the browser preference.
assert.deepEqual([...storage],[[preference,b]]);
async function reconnect(expected) {
    window.pagehide();
    await window.pageshow();
    await tick();
    assert.equal(e.project.textContent,expected);
    assert.equal(e.timeline.children[0].children[1].textContent,expected);
}
await reconnect("Second");
projects[0].phase="ready";
await reconnect("Second");
assert.equal(e["live-controls"].hidden,true);
storage.set(preference,"e".repeat(32)); // No longer in the authenticated index
await reconnect("First");
projects[0].phase="closed";
storage.set(preference,"<invalid>");
await reconnect("First");
const available=window.localStorage;
Object.defineProperty(window,"localStorage",{configurable:true,get(){throw Error("blocked");}});
await reconnect("First");
e.projects.children[1].onclick();
await tick();
assert.equal(e.project.textContent,"Second");
Object.defineProperty(window,"localStorage",{value:available});
storage.set(preference,a); // Another tab selected First
await e.latest.onclick();
assert.equal(e.project.textContent,"Second");
assert.equal(storage.get(preference),a);
await reconnect("First");
mismatch=true;
e.projects.children[1].onclick();
await tick();
assert.equal(e.project.textContent,"Unavailable");
assert.equal(storage.get(preference),a);
mismatch=false;
await reconnect("First");
e.projects.children[1].onclick();
await tick();
assert.deepEqual([...storage],[[preference,b]]);
await e.logout.onclick();
await reconnect("Second");
assert.deepEqual(messages,[]);
assert.deepEqual(control,[]);
assert.equal(e.timeline.children[1].children[1].textContent,"<img src=x>");
assert.equal(probes,0);
await e["begin-live"].onclick();
assert.equal(probes,1);
assert.equal(e["session-saved-option"].hidden,true);
e["session-pass"].value="temporary test passphrase";
e["session-limit"].value="2";
await e["unlock-form"].onsubmit(event);
assert.equal(e["session-pass"].value,"");
assert.deepEqual(control,["unlock"]);
await e["cancel-live"].onclick();
await tick();
savedVault=true;
e["session-pass"].value="autofilled";
await e["begin-live"].onclick();
assert.equal(e["session-pass"].value,"");
assert.equal(probes,3);
assert.equal(e["session-count"].hidden,true);
assert.equal(e["session-limit"].disabled,true);
assert.equal(e["session-saved"].checked,true);
assert.equal(e["session-pass"].disabled,true);
const savedFrames=[];
planFrame=action=>{savedFrames.push(action);return "unavailable";};
await e["unlock-form"].onsubmit(event);
assert.deepEqual(savedFrames,["saved unlock*\n"]);
await e["cancel-live"].onclick();
await tick();
savedVault="offline";
await e["begin-live"].onclick();
assert.equal(probes,5);
assert.equal(e["unlock-fields"].hidden,true);
assert.match(e["unlock-note"].textContent,/Couldn’t check saved access/);
assert.equal(savedFrames.length,1);
planFrame=undefined;
savedVault=false;
e["cancel-live"].onclick();
await tick();
grant="d".repeat(64);
projects[1].phase="ready";
await e.latest.onclick();
assert.equal(e.ask.disabled,false);
e.draft.value="Test";
e.projects.children[0].onclick();
assert.equal(e.project.textContent,"Second");
await e.compose.onsubmit(event);
assert.equal(messages.length,1);
assert.equal(messages[0].project,b);
assert.equal(messages[0].action.grant,grant);
e.projects.children[0].onclick();
await tick();
assert.equal(e.project.textContent,"First");
assert.equal(e.compose.hidden,true);
assert.equal(e["live-controls"].hidden,true);
e.projects.children[1].onclick();
await tick();
blocked=true;
e.draft.value="No retries";
await e.compose.onsubmit(event);
await e.latest.onclick();
assert.equal(messages.length,2);
await e["stop-session"].onclick();
assert.equal(e.compose.hidden,true);
assert.equal(e["work-open"].hidden,true);
workEnabled=true;
projects[1].revision=0;
await e.latest.onclick();
assert.equal(e["work-open"].hidden,false);
const items=()=>e["work-content"].children;
const click=label=>items().find(item=>item.textContent===label).onclick();
await e["work-open"].onclick();
await click("demo.js · Source");
assert.ok(items().some(item=>item.textContent==="<img src=x>"));
await e["work-close"].onclick();
assert.equal(items().length,0);
assert.equal(e["work-panel"].open,false);
const last=()=>e.timeline.children.at(-1);
const choice=(title,row=last())=>row.children.find(i=>i.textContent===title) ??
    row.children.find(i=>i.className==="message-actions")?.children.find(i=>i.textContent===title);
const post=async value=>{e.draft.value=value;await e.compose.onsubmit(event);};
assert.equal(e.compose.hidden,false);
await post("Add 3");
assert.equal(jobs[2].text,"Add 3");
assert.equal(jobs[2].kind,"note");
assert.equal(e["work-panel"].open,false);
assert.ok(last().children.some(i=>i.textContent?.includes("suggested examples")));
await choice("Save plan").onclick();
assert.equal(jobs[3].source,"source");
assert.equal(jobs[3].draft.requirement,"numbers add 3");
assert.ok(choice("Approve plan"));
await e.latest.onclick();
await choice("View plan").onclick();
assert.ok(last().children.some(i=>i.children.some(c=>c.textContent==="Requirement · numbers add 3")));
const approve=choice("Approve plan");
await Promise.all([approve.onclick(),approve.onclick()]);
assert.equal(jobs.at(-1).target,"pin");
assert.deepEqual(jobs.map(j=>j.kind),["inspect","read","note","save","draft","review","draft","review","assign"]);
turns.length=0;
published=true;
window.location = {hostname:"example.test"};
await reconnect("Second");
const portrait = i=>e.timeline.children[i].children[0].children[0].children[0]?.src;
assert.deepEqual([0,1,2,3,4,5,6].map(portrait),["/owner-icon",undefined,"/instance-icon","/codex-icon","/codex-icon","/instance-icon","/codex-icon"]);
assert.deepEqual(icons.slice(-3),["/owner-icon","/instance-icon","/codex-icon"]);
assert.equal(e.timeline.children[2].children[0].children[1],"Example");
assert.equal(e.timeline.children[3].children[0].children[1],"Codex · offline simulation");
assert.equal(e.timeline.children[3].children[1].textContent,"<test>");
assert.equal(e.timeline.children[4].children[0].children[1],"Codex · unverified");
assert.equal(e.timeline.children[5].children[1].children[0].href,"https://github.com/example/assembly/commit/"+"b".repeat(40));
assert.equal(e.timeline.children[6].children[1].children.length,0);
assert.equal(e.timeline.children[4].children[1].textContent,"<result>");
await choice("Review work",e.timeline.children[2]).onclick();
assert.ok(last().children.some(v=>v.textContent?.includes("example/assembly")));
assert.ok(last().children.some(v=>v.textContent?.includes("locally")));
const start=choice("Start work");
await Promise.all([start.onclick(),start.onclick()]);
assert.equal(jobs.filter(j=>j.kind==="commit_assign").length,1);
assert.deepEqual({...jobs.at(-1)},{kind:"commit_assign",change:record.change,target:"approved"});
await reconnect("Second");
await choice("Details",e.timeline.children[2]).onclick();
await click("Review implementation");
assert.ok(items().some(item=>item.textContent==="<unsafe>"));
await Promise.all([click("Implement and test"),click("Implement and test")]);
assert.equal(jobs.filter(j=>j.kind==="implement").length,1);
assert.deepEqual([jobs.at(-1).epoch,jobs.at(-1).target],[2,"rule"]);
await click("Refresh status");
assert.ok(items().some(item=>item.textContent?.includes("7 tests passed")));
await click("Verify implementation");
assert.ok(items().some(item=>item.textContent==="exact files"));
await e["work-close"].onclick();
await reconnect("Second");
await choice("Details",e.timeline.children[2]).onclick();
await click("Review ChatGPT proposal");
assert.ok(items().some(item=>item.textContent==="<prompt>"));
assert.equal(jobs.filter(j=>j.kind==="propose").length,0);
await Promise.all([click("Send, test and apply"),click("Send, test and apply")]);
assert.equal(jobs.filter(j=>j.kind==="propose").length,1);
assert.deepEqual({...jobs.at(-1)},{kind:"propose",change:record.change,target:"pin",grant:"session",epoch:3});
await click("Refresh status");
assert.ok(items().some(item=>item.textContent?.includes("3 tests passed")));
await click("Verify implementation");
assert.ok(items().some(item=>item.textContent==="checked source"));
await e["work-close"].onclick();
for (const ai of [false,true]) {
    await reconnect("Second");
    await choice("Details",e.timeline.children[2]).onclick();
    await click("Update existing function");
    click("rule_score · 7 tests");
    await click(ai?"Preview ChatGPT edit":"Preview local edit");
    assert.ok(items().some(x=>x.textContent==="prior code"));
    assert.ok(items().some(x=>x.textContent==="combined cases"));
    assert.equal(items().some(x=>x.textContent==="isolated prompt"),ai);
    const apply=ai?"Send, test and update":"Test and update";
    await Promise.all([click(apply),click(apply)]);
    assert.equal(jobs.filter(j=>j.kind==="edit").length,ai?2:1);
    assert.deepEqual({...jobs.at(-1)},{kind:"edit",change:record.change,previous:"first",target:"pin2",epoch:4,grant:ai?"session":null});
    await click("Refresh status");
    if (ai) assert.ok(items().some(x=>x.textContent?.includes("rolled back")));
    else {
        assert.ok(items().some(x=>x.textContent?.includes("14 tests passed")));
        await click("Verify implementation");
        assert.ok(items().some(x=>x.textContent==="updated code"));
    }
    await e["work-close"].onclick();
}
published=false;
assert.doesNotMatch(file("workspace.html")+file("work.js")+file("workspace.js"),/openspec|Plan a task/i);
const ownerRow=e.timeline.children[0], answerRow=e.timeline.children[1];
assert.equal(choice("Continue here",answerRow),undefined);
await choice("Continue here",ownerRow).onclick();
assert.deepEqual({...jobs.at(-1)},{kind:"outline",source:"existing",source_revision:2});
assert.equal(e["work-panel"].open,false);
await e.older.onclick();
assert.equal(e.compose.hidden,true);
await choice("Continue here",e.timeline.children[0]).onclick();
assert.equal(e.compose.hidden,false);
assert.equal(e.ask.hidden,true);
assert.equal(jobs.at(-1).source,"existing");
await e.latest.onclick();
// A real status detour must not post a new requirement or consume a live send.
// A status answer extends the thread. The header and controls also take
// space away from the viewport. Model how the browser clamps scrollTop.
let top = 0;
Object.defineProperties(e.timeline, {
    scrollHeight: {get() { return this.children.length * 100; }},
    clientHeight: {get() { return 400 + (e["project-status"].hidden ? 50 : 0) + (e.sharing.hidden ? 40 : 0); }},
    scrollTop: {
        get() { return top; },
        set(value) { top = Math.max(0, Math.min(value, this.scrollHeight - this.clientHeight)); }
    }
});
const atEnd = () => assert.equal(e.timeline.scrollTop + e.timeline.clientHeight, e.timeline.scrollHeight,
    "Latest answer should be visible after layout");
const baseline = [jobs.length,messages.length,control.length];
turn("collection","Offline cards",{route:"collection",fields:["Title","Shelf"],target:"b".repeat(64)});
await reconnect("Second");
assert.equal(e.phase.textContent,"Ready to build");
assert.equal(e["review-planning"].hidden,true);
await choice("Build locally").onclick();
const lines=()=>e.timeline.children.flatMap(row=>row.children.map(v=>v.textContent??""));
assert.ok(lines().includes("Collection queued"));
assert.deepEqual([jobs.length,messages.length,control.length],baseline);
turns.splice(-2);
turn("goal","Build a team calendar with shifts and alerts",{route:"assisted",state:"needs_planner"});
for (const state of ["queued","running","completed"])
    turns.push({kind:"assignment",task:"check",operation:"check_catalog",state,actor:"instance"});
turn("question","What are your tasks?",question);
turn("request","Include recurring shifts and exports",{route:"assisted",state:"needs_planner"});
turn("direct","What is the project status?");
turns.push({kind:"browser_answer",text:"No access",actor:"provider"});
turn("follow","Example, what are you doing now?",question);
turn("repeat","I already told you.",question);
await reconnect("Second");
assert.equal(e.phase.textContent,"Planning blocked");
assert.match(e["next-step"].textContent,/No answer/);
atEnd();
assert.equal(e["local-send"].textContent,"Send");
assert.equal(e["direct-chat"].open,false);
assert.equal(e.sharing.open,false);
assert.deepEqual(last().children.filter(x=>x.tagName==="BLOCKQUOTE").map(x=>x.textContent),
    [turns[0].text,turns[5].text]);

assert.equal(lines().filter(t=>t.includes("Catalog check")).length,1);
assert.ok(lines().some(t=>t.includes("didn’t build")));
assert.ok(!lines().includes(question.question));
for(const prompt of ["What are your tasks?","Example, what are you actually doing now?",
    "What stage is my project in and which tasks are running?", "I already told you.","What do you need from me?"]){
    await post(prompt);
    atEnd();
    assert.equal(e.phase.textContent,"Planning blocked");
    assert.ok(lines().some(t=>t.includes("0 saved tasks")&&t.includes("No job running")));
}
resume=["goal","request"];
await reconnect("Second");
assert.equal(e.phase.textContent,"Ready for planning");
assert.match(e["next-step"].textContent,/both requests/);
assert.deepEqual(last().children.filter(x=>x.tagName==="BLOCKQUOTE").map(x=>x.textContent),
    [turns[0].text,turns[5].text]);
await post("status");
atEnd();
assert.equal(e.phase.textContent,"Ready for planning");
assert.deepEqual([jobs.length,messages.length,control.length],baseline);
taskRows=[{kind:"inbox",label:"Inbox #1 · <svg>",state:"requested",created_s:1700000002}];
await reconnect("Second");
assert.equal(e["queue-list"].children[0].children[0].textContent,"Inbox #1 · <svg>");
assert.equal(e["queue-list"].children[0].children[1].textContent,"Ready to plan");
assert.equal(e["queue-status"].textContent,"No jobs queued or running.");
planning_task="d".repeat(64);
taskRows=Array.from({length:17},(_,i)=>({created_s:1700000002,label:"<svg> "+i,number:i+1,plan:"2",kind:"step",state:"planned",check:"Output",after:i?[1]:[]}));
await reconnect("Second");
assert.equal(e["queue-list"].children.length,16);
assert.equal(e["queue-list"].children[0].children.at(-1).dateTime,"2023-11-14T22:13:22.000Z");
assert.equal(e["queue-status"].textContent,"No jobs queued or running.");
assert.match(file("workspace.css"),/#queue \{ grid-column:3; grid-row:1/);
assert.equal(e["queue-list"].children[1].children[1].children[1].textContent,"After task 1");
progress.checked_tasks=1;
progress.saved_tasks=17;
taskRows[0].state="checked";
await reconnect("Second");
assert.equal(e["queue-title"].textContent,"Tasks · 1/17 checked");
assert.equal(e["queue-list"].children[0].children[2].textContent,"Offline checks passed");
assert.equal(e["queue-list"].children[1].children[2].textContent,"Planned");
progress.github={linked:false};
await reconnect("Second");
e["repo-open"].onclick();
assert.match(e["repo-info"].textContent,/Work continues.*connect GitHub later/);
assert.equal(e["repo-connect"].hidden,true);
e["repo-close"].onclick();
progress.github={linked:false,repository:"example/assembly",ticket:"7".repeat(32)};
progress.preview={commit:"e".repeat(40),decision:null};
await reconnect("Second");
assert.equal(e["repo-open"].textContent,"Link GitHub repository");
e["repo-open"].onclick();
assert.match(e["repo-info"].textContent,/example\/assembly/);
await e["repo-connect"].onclick();
assert.equal(e["repo-open"].textContent,"GitHub · example/assembly");
await e["preview-open"].onclick();
const preview=e["app-stage"].children[0];
assert.equal(preview.sandbox,"allow-scripts");
assert.equal(preview.src,"/preview-frame");
assert.equal(e["app-actions"].hidden,true);
assert.equal(e["app-tests"].children[0].textContent,"<test> · 4 passed");
preview.contentWindow={};
let delivered=0;
const port={close(){},postMessage(text){assert.equal(text,"<title>Preview</title>");delivered++;}};
const hello={source:preview.contentWindow,origin:"null",data:"atomos-preview",ports:[port]};
window.message({...hello,origin:"https://example.invalid"});
window.message({...hello,source:{}});
assert.equal(delivered,0);
window.message(hello);
assert.equal(delivered,1);
port.onmessage({data:"loaded"});
assert.equal(e["app-actions"].hidden,false);
assert.equal(e["app-pass"].textContent,"Accept and publish");
assert.match(e["app-disclosure"].textContent,/tests, task briefs and specifications.*README and screenshot.*example\/assembly/);
await e["app-pass"].onclick();
await tick();
assert.equal(progress.preview.decision,"accepted");
assert.equal(e["preview-open"].textContent,"Reopen preview");
assert.equal(e.phase.textContent,"Publication queued");
const receiptTask="3".repeat(64);
turns.push({kind:"commit_activity",actor:"instance",task:receiptTask,
    text:"Verified GitHub branch atomos-"+receiptTask+". https://github.com/example/assembly/commit/"+progress.preview.commit});
for(const [state,expected] of [["sending","Publishing"],["unknown","Publication unconfirmed"],
        ["conflict","Branch conflict"],["held","Publication held"],["published","Published"]]) {
    progress.preview.delivery.state=state;
    await e.latest.onclick();
    await tick();
    assert.equal(e.phase.textContent,expected);
}
assert.ok(e.timeline.children.some(row=>row.children[1]?.children[0]?.href===
    "https://github.com/example/assembly/commit/"+progress.preview.commit));
turns.pop();
assert.equal(e["app-stage"].children.length,0);
delete progress.github;
{
progress.preview={commit:"a".repeat(40),decision:null,collection:true};
await e.latest.onclick();
const deliveryButton=(id,label)=>e[id].children.flatMap(r=>[r,...r.children]).find(x=>x.textContent===label);
await deliveryButton("timeline","Tested files").onclick();
await deliveryButton("work-content","app/index.html").onclick();
const full="<script>literal</script>"+"•".repeat(8400);
assert.equal(e["work-content"].children.at(-1).textContent,full);
deliveryButton("work-content","Download file").onclick();
assert.equal(await download.text(),full);
await deliveryButton("work-content","Back to tested files").onclick();
damage=true;
await deliveryButton("work-content","app/index.html").onclick();
assert.match(e["work-notice"].textContent,/Unavailable/);
assert.equal(deliveryButton("work-content","Download file"),undefined);
damage=false;
e["work-close"].onclick();
await deliveryButton("timeline","Open app").onclick();
assert.equal(e["app-actions"].hidden,true);
e["app-close"].onclick();
assert.equal(progress.preview.decision,null);
await deliveryButton("timeline","Open app").onclick();
const frame=e["app-stage"].children[0];
frame.contentWindow={};
port.postMessage=payload=>{
    assert.equal(payload.kind,"collection");
    assert.equal(payload.html,"<title>Preview</title>");
};
window.message({...hello,source:frame.contentWindow});
port.onmessage({data:"loaded"});
assert.equal(e["app-local"].hidden,false);
assert.equal(e["app-pass"].textContent,"Accept this build");
e["app-download"].onclick();
assert.equal(await download.text(),"<title>Preview</title>");
await e["app-change"].onclick();
assert.equal(progress.preview.decision,null);
e["app-feedback"].value="Add color";
await e["app-change"].onclick();
await tick();
assert.equal(progress.preview.decision,"changes");
assert.equal(e["app-download"].onclick,null);
assert.ok(deliveryButton("timeline","Reopen app"));
progress.revision={state:"available",target:"c".repeat(64)};
const priorResume=resume;
resume=undefined;
turn("storage","When I reopen the file the edited card should remain.",{...sample,route:"specification"});
await e.latest.onclick();
assert.equal(e.phase.textContent,"Repair available");
turns.pop();
turn("other","I also want a dark theme.",{...sample,route:"specification"});
await e.latest.onclick();
assert.notEqual(e.phase.textContent,"Repair available");
turns.pop();
resume=priorResume;
progress.revision.document=true;
await e.latest.onclick();
assert.ok(lines().some(s=>s.includes("separate local file")));
await deliveryButton("timeline","Repair and test").onclick();
assert.equal(progress.revision.state,"queued");
assert.equal(deliveryButton("timeline","Repair and test"),undefined);
progress.revision={state:"retest"};
progress.preview.decision=null;
await e.latest.onclick();
assert.ok(deliveryButton("timeline","Open app"));
assert.ok(deliveryButton("timeline","Local checks passed. Test the downloaded file before accepting. This preview forgets cards when closed."));
progress.revision.document=true;
await e.latest.onclick();
assert.ok(lines().some(s=>s.includes("reopen the JSON file")));
await tick();
delete progress.revision;
delete progress.preview;
}
delete progress.checked_tasks;
progress.saved_tasks=0;
await e["queue-next"].onclick();
assert.equal(e["queue-list"].children.length,1);
assert.equal(e["queue-list"].children[0].children[1].children[0].textContent,"<svg> 16");
assert.equal(e["review-planning"].hidden,false);
await e["review-planning"].onclick();
assert.equal(e["plan-text"].textContent,"<svg> scope");
e["plan-close"].onclick();
assert.deepEqual([jobs.length,messages.length,control.length],baseline);
const prompts=[];
planFrame=cmd=>{
    prompts.push(cmd.split("\n")[0]);
    return cmd.startsWith("plan ")?"review "+"f".repeat(64)+" 1 20 200 300 4000000000":"imported";
};
await e["review-planning"].onclick();
e["plan-secret"].value="private sample passphrase";
await e["plan-form"].onsubmit(event);
assert.equal(prompts.length,0);
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(e["plan-secret"].value,"");
assert.equal(e["plan-send"].hidden,false);
const sendPlan=e["plan-send"].onclick;
await sendPlan();
await sendPlan();
assert.deepEqual(prompts,["plan "+planning_task,"approve"+"f".repeat(64)]);
assert.equal(e["plan-text"].textContent,"");
savedVault=true;
planFrame=action=>{savedFrames.push(action);return "review "+"a".repeat(64)+" 1 20 200 300 4000000000";};
await e["review-planning"].onclick();
assert.equal(e["plan-secret"].disabled,true);
assert.equal(e["plan-saved"].checked,true);
e["plan-saved"].checked=false;
e["plan-saved"].onchange();
assert.equal(e["plan-secret"].required,true);
e["plan-saved"].checked=true;
e["plan-saved"].onchange();
await e["plan-form"].onsubmit(event);
assert.equal(savedFrames.length,1);
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(e["plan-send"].hidden,false);
e["plan-close"].onclick();
assert.deepEqual(savedFrames,["saved unlock*\n","saved plan "+planning_task+"\n","cancel"]);
assert.equal(e["plan-secret"].disabled,false);
progress.writing_task=planning_task;
progress.waiting_builds=1;
await e.latest.onclick();
assert.equal(e["review-planning"].textContent,"Review documents");
await e["review-planning"].onclick();
assert.equal(e["plan-send"].textContent,"Accept limits and request documents");
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(savedFrames.at(-1),"saved text "+planning_task+"\n");
e["plan-close"].onclick();
assert.equal(savedFrames.at(-1),"cancel");
delete progress.writing_task;
progress.waiting_builds=0;
progress.utility_task=planning_task;
await e.latest.onclick();
assert.equal(e["review-planning"].textContent,"Review program");
await e["review-planning"].onclick();
assert.match(e["plan-scope"].textContent,/test the proposed Python code in isolation/);
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(savedFrames.at(-1),"saved code "+planning_task+"\n");
e["plan-close"].onclick();
assert.equal(savedFrames.at(-1),"cancel");
delete progress.utility_task;
progress.repair_task=planning_task;
progress.utility_state="failed";
await e.latest.onclick();
assert.equal(e["review-planning"].textContent,"Review correction");
await e["review-planning"].onclick();
assert.match(e["plan-scope"].textContent,/Saved checks stay private/);
assert.equal(e["plan-send"].textContent,"Accept limits and request correction");
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(savedFrames.at(-1),"saved code "+planning_task+"\n");
e["plan-close"].onclick();
assert.equal(savedFrames.at(-1),"cancel");
delete progress.repair_task;
delete progress.utility_state;
progress.utility_files={commit:"b".repeat(40)};
await e.latest.onclick();
assert.ok(lines().includes("Tested files"));
assert.ok(!lines().includes("Open app"));
const versionCalls=[];
progress.update_target=planning_task;
await e.latest.onclick();
assert.ok(lines().includes("Revise program"));
assert.equal(e.phase.textContent,"Change ready");
await choice("Revise program").onclick();
assert.equal(versionCalls.at(-1).kind,"revise_program");
delete progress.update_target;
progress.update_task=planning_task;
await e.latest.onclick();
assert.equal(e["review-planning"].textContent,"Review revision");
await e["review-planning"].onclick();
assert.match(e["plan-scope"].textContent,/change and generated source/);
assert.equal(e["plan-send"].textContent,"Accept limits and request revision");
e["plan-capacity"].checked=true;
await e["plan-form"].onsubmit(event);
assert.equal(savedFrames.at(-1),"saved code "+planning_task+"\n");
e["plan-close"].onclick();
assert.equal(savedFrames.at(-1),"cancel");
delete progress.update_task;
progress.prior_files={commit:"a".repeat(40)};
progress.update_state="committed";
await e.latest.onclick();
assert.ok(lines().includes("Previous files"));
await choice("Previous files").onclick();
assert.equal(versionCalls.at(-1).commit,progress.prior_files.commit);
await e["work-close"].onclick();
await choice("Tested files").onclick();
assert.equal(versionCalls.at(-1).commit,progress.utility_files.commit);
await e["work-close"].onclick();
delete progress.prior_files;
delete progress.update_state;
delete progress.utility_files;
savedVault=false;
planning_task=planFrame=undefined;
taskRows=[];
resume=undefined;
pendingWork=true;
await post("status");
assert.equal(e.phase.textContent,"Work in progress");
pendingWork=false;
progress.waiting_builds=1;
await post("status");
assert.equal(e.phase.textContent,"Build waiting");
progress.waiting_builds=0;
for (const [state,title] of [["failed","Needs attention"],["interrupted","Needs attention"],
    ["paused","Usage paused"],["tool_missing","Build blocked"]]) {
    progress.last_build=state;
    await post("status");
    assert.equal(e.phase.textContent,title);
}
delete progress.last_build;
turns[5].forgotten=true;
delete turns[5].text;
await post("status");
assert.equal(last().children.some(x=>x.tagName==="BLOCKQUOTE"),false);
turns.length=0;
turn("active","A shared goal",question);
await post("What's running?");
assert.equal(e.phase.textContent,"Waiting for you");
assert.equal(e["next-step"].textContent,question.question);
assert.equal(e["local-send"].textContent,"Reply");
assert.deepEqual([jobs.length,messages.length,control.length],baseline);
turns.length=0;
progress.waiting_builds=1;
progress.local_offer={source:1,saved:"saved"};
assistedBuild="local";
await e.latest.onclick();
assert.equal(e.phase.textContent,"Local tasks available");
await choice("Review local tasks").onclick();
assert.equal(jobs.at(-1).target,undefined);
assert.equal(choice("Review assisted build"),undefined);
await choice("Run local tasks").onclick();
assert.equal(jobs.at(-1).target,"bound");
assert.equal(jobs.at(-1).kind,"build_tasks");
delete progress.local_offer;
progress.waiting_builds=0;
assistedBuild=false;
progress.local_result={tree:"tree",task:"task",source:1,base:"b".repeat(40)};
await e.latest.onclick();
await choice("Read README").onclick();
assert.equal(jobs.at(-1).kind,"task_guide");
assert.equal(choice("<b>Private guide</b>").tagName,"PRE");
assert.ok(choice("Download README.md"));
turns.push({kind:"commit_activity",actor:"instance",text:"Verified report",task:"task"});
Object.assign(progress.local_result,{state:"verified",reported:true});
Object.assign(progress,{reported_tasks:1,saved_tasks:2,checked_tasks:1});
taskRows=["verified","reported"].map((state,i)=>({kind:"step",plan:"1",label:"Inspect",check:"Evidence",number:i+1,after:[],state}));
await e.latest.onclick();
await tick();
assert.equal(e.phase.textContent,"README verified locally");
assert.equal(choice("Review delivery"),undefined);
assert.match(e["next-step"].textContent,/No restart test ran/);
assert.equal(e["queue-title"].textContent,"Tasks · 1/2 checked · 1 unsupported");
assert.equal(e["queue-list"].children[0].children[2].textContent,"Verified");
assert.equal(e["queue-list"].children[1].children[2].textContent,"Unsupported · documented");
assert.ok(choice("Read README"));
progress.github={linked:true,repository:"example/reading"};
await e.latest.onclick();
await choice("Review delivery").onclick();
assert.ok(choice("Publish README.md to example/reading?"));
assert.equal(choice("<b>Private guide</b>").tagName,"PRE");
await choice("Cancel").onclick();
assert.equal(progress.local_result.delivery,undefined);
progress.github.auto_merge="release/current";
progress.github.synced_tip="fe".repeat(20);
await e.latest.onclick();
e["repo-open"].onclick();
assert.match(e["repo-advice"].textContent,/verified commit fefefefefefe/);
e["repo-close"].onclick();
await choice("Review delivery").onclick();
assert.ok(last().children.some(x=>x.textContent?.includes("default branch (release/current)")));
assert.ok(!last().children.some(x=>x.textContent?.includes("default branch stays unchanged")));
await choice("Publish README").onclick();
assert.equal(e.phase.textContent,"Delivering README");
assert.equal(choice("Review delivery"),undefined);
progress.local_result.delivery.state="held";
await e.latest.onclick();
assert.equal(e.phase.textContent,"Delivery needs attention");
Object.assign(progress.local_result.delivery,{state:"published",oid:"8".repeat(40)});
await e.latest.onclick();
assert.equal(e.phase.textContent,"GitHub delivery verified");
assert.equal(choice("View README on GitHub").href,"https://github.com/example/reading/blob/"+"8".repeat(40)+"/README.md");
for (const state of ["merge_queued","merging","checking_default","merge_held"]) {
    progress.local_result.delivery.state=state;
    await e.latest.onclick();
    assert.equal(e.phase.textContent,state==="merge_held"?"Delivery needs attention":"Checking default branch");
    assert.equal(choice("View README on GitHub"),undefined);
}
Object.assign(progress.local_result.delivery,{state:"merged",default_tip:"9".repeat(40)});
await e.latest.onclick();
assert.equal(e.phase.textContent,"Default branch verified");
assert.equal(choice("View README on GitHub").href,"https://github.com/example/reading/blob/"+"9".repeat(40)+"/README.md");
delete progress.github;
turns.pop();
taskRows=[];
delete progress.reported_tasks;
delete progress.local_result;
assert.deepEqual(jobs.slice(baseline[0]).map(x=>x.kind),["build_tasks","build_tasks","task_guide","publish_guide","publish_guide","publish_guide"]);
assert.deepEqual([messages.length,control.length],baseline.slice(1));
const assisted = turn("complex","Build a project", {route:"assisted",state:"needs_planner",authorized_requests:0});
await e.latest.onclick();
assert.ok(last().children.some(x=>x.textContent?.includes("needs Codex planning")));
const count=e.timeline.children.length;
await choice("Continue here",e.timeline.children.at(-2)).onclick();
assert.equal(e.timeline.children.length,count);
assert.equal(choice("Save plan"),undefined);
for (const [state, expected] of Object.entries({
    sending:"Waiting for confirmation", paused:"usage limit", unknown:"couldn’t confirm", invalid:"validation"
})) {
    assisted.planning={route:"assisted",state};
    await e.latest.onclick();
    assert.ok(last().children.some(x=>x.textContent?.includes(expected)));
    assert.equal(choice("Save plan"),undefined);
}
assisted.planning={route:"assisted",state:"simulated",proposal:{
    objective:"<img src=x>",assumptions:["One owner"],questions:["Which currency?"],
    tasks:[{action:"Save records",check:"Reopen",after:[]},{action:"List records",check:"Check total",after:[1]}]
}};
await e.latest.onclick();
assert.ok(choice("<img src=x>"));
assert.ok(choice("Decision needed · Which currency?"));
assert.equal(last().children[0].children[1],"Codex · simulated plan");
assert.equal(choice("Approve plan"),undefined);
assert.equal(choice("Start work"),undefined);
assert.equal(messages.length,2);
assisted.planning={...assisted.planning,route:"discussion",state:"question",question:"Which currency?",
    usage:{input:5,output:20},number:1,count:1,review:{source:1,target:"first"}};
await e.latest.onclick();
assert.ok(choice("Which currency?"));
assert.equal(e["local-send"].textContent,"Reply");
assert.equal(e.ask.hidden,true);
assert.equal(choice("Save tasks"),undefined);
turn("detour","What are your tasks?",question);
resume=["complex"];
await reconnect("Second");
assert.equal(e.phase.textContent,"Waiting for you");
assert.equal(e["next-step"].textContent,"Which currency?");
assert.equal(e["local-send"].textContent,"Reply");
assert.equal(lines().filter(t=>t==="Which currency?").length,1);
turns.pop();
resume=undefined;
await post("<svg>USD");
assert.equal(jobs.at(-1).kind,"plan_reply");
assert.ok(choice("<svg>USD"));
await reconnect("Second");
assert.ok(choice("Save tasks"));
await choice("Save tasks").onclick();
assert.equal(jobs.at(-1).kind,"save_tasks");
assert.ok(choice("Saved 2 tasks in this project. Work has not started."));
assert.equal(choice("Review local build"),undefined);
const originalPlan=turns.at(-1).planning;
turns.at(-1).planning={...originalPlan,local_plan:true,approved_by:"Assistant",local_state:"checked"};
await e.latest.onclick();
assert.ok(lines().includes("Local plan. No model call."));
assert.ok(choice("Approved by Assistant · checked"));
assert.equal(choice("Review local build"),undefined);
turns.at(-1).planning=originalPlan;
turns.at(-1).planning.build={source:1,saved:"saved"};
await e.latest.onclick();
await choice("Review local build").onclick();
assert.equal(jobs.at(-1).target,undefined);
assert.ok(last().children.some(row=>choice("Five",row)));
await choice("Build and test").onclick();
assert.equal(jobs.at(-1).target,"bound");
assistedBuild="writing";
await e.latest.onclick();
await choice("Review local build").onclick();
assert.ok(choice("Written deliverables"));
assert.equal(choice("Build and test"),undefined);
assert.equal(choice("Review assisted build"),undefined);
assert.equal(jobs.at(-1).target,undefined);
await choice("Queue documents").onclick();
assert.equal(jobs.at(-1).kind,"design_tasks");
assert.equal(jobs.at(-1).target,"bound");
assistedBuild=true;
await e.latest.onclick();
await choice("Review local build").onclick();
await choice("Review assisted build").onclick();
assert.equal(jobs.at(-1).kind,"design_tasks");
assert.equal(jobs.at(-1).target,undefined);
await choice("Queue assisted build").onclick();
assert.equal(jobs.at(-1).kind,"design_tasks");
assert.equal(jobs.at(-1).target,"bound");
assert.equal(choice("Save tasks"),undefined);
assert.equal(messages.length,2);
turns.pop();
turns.pop();
const firstTurn=jobs.length;
await post("unclear");
assert.ok(choice("What starts it?"));
const rows=e.timeline.children.length;
await choice("Continue here",e.timeline.children.at(-2)).onclick();
assert.equal(e.timeline.children.length,rows);
await post(" ");
assert.equal(jobs.at(-1).kind,"note");
await post("invalid");
assert.match(e.notice.textContent,/Nothing was saved/);
assert.equal(e.draft.value,"invalid");
await post("A book is finished");
assert.equal(jobs.at(-1).field,"when");
assert.equal(jobs.at(-1).source,"source");
assert.ok(choice("What should happen?"));
assert.deepEqual(jobs.slice(firstTurn).map(j=>j.kind),["note","answer","answer"]);
await reconnect("Second");
assert.ok(choice("What should happen?"));
assert.equal(e["local-send"].textContent,"Reply");
assert.equal(last().children[0].children[0].children[0].src,"/instance-icon");
projects[1].phase="ready";
await e.latest.onclick();
assert.equal(e.ask.hidden,true);
e["new-topic"].onclick();
assert.equal(e.ask.hidden,false);
assert.equal(e["direct-chat"].open,false);
await post("What is the project status?");
assert.equal(e["local-send"].textContent,"Reply");
assert.equal(messages.length,2);
e["new-topic"].onclick();
await post("Add 3");
assert.equal(jobs.at(-1).kind,"note");
assert.equal(messages.length,2);
assert.equal(e["work-panel"].open,false);
choice("Rephrase").onclick();
assert.equal(e.draft.value,"Add 3");
e.draft.value="";
e.projects.children[0].onclick();
await tick();
assert.equal(e.project.textContent,"First");
assert.equal(e["local-send"].textContent,"Send");
assert.equal(e.ask.hidden,true);
projects[1].phase="closed";
e.projects.children[1].onclick();
await tick();
assert.equal(e.project.textContent,"Second");
assert.equal(e["work-panel"].open,false);
e["delete-project"].onclick();
e["confirm-name"].value="First";
e["confirm-name"].oninput();
assert.equal(e["confirm-delete"].disabled,true);
e["cancel-project"].onclick();
assert.equal(moves.length,0);
e["delete-project"].onclick();
assert.equal(e["confirm-name"].value,"");
e["confirm-name"].value="Second";
e["confirm-name"].oninput();
assert.equal(e["confirm-delete"].disabled,false);
await e["confirm-delete"].onclick();
assert.equal(e.project.textContent,"First");
assert.equal(e["delete-project"].hidden,true);
assert.equal(e.trash.hidden,false);
await reconnect("First");
e.trash.onclick();
assert.equal(e["trash-list"].children[0].textContent,"Restore Second");
await e["trash-list"].children[0].onclick();
assert.equal(e.project.textContent,"Second");
assert.equal(e.trash.hidden,true);
assert.equal(moves.length,2);
mismatch=true;
await e["work-open"].onclick();
assert.equal(items().length,0);
assert.equal(messages.length,2);
mismatch=false;
blocked=false;
projects[1].phase="ready";
await e.latest.onclick();
e.draft.value="Explicit synthetic chat";
await e.ask.onclick();
assert.equal(messages.length,3);
assert.equal(messages.at(-1).action.kind,"ask");
assert.equal(messages.at(-1).action.text,"Explicit synthetic chat");
inbox={repository:"example/mail",alias:"Assistant",items:[{name:"Library",number:4,actor:7,body:"<request>",state:"pending",receipt:"a".repeat(64)}]};
await e.latest.onclick();
assert.equal(e["inbox-open"].hidden,false);
e["inbox-open"].onclick();
const received=e["inbox-list"].children.at(-1);
assert.equal(received.children[0].children.at(-1),"Assistant · #4 · New project · Library");
assert.equal(received.children[0].children[0].textContent,"✿");
assert.ok(received.children.some(x=>x.textContent==="<request>"));
e["inbox-close"].onclick();
assert.equal(e["inbox-list"].children.length,0);
await e.logout.onclick();
assert.equal(e["work-panel"].open,false);
assert.equal(e.projects.children.length,0);
assert.equal(e.timeline.children.length,0);
assert.equal(e.phase.textContent,"");
assert.equal(e["project-status"].hidden,true);
assert.deepEqual([...storage],[[preference,b]]);
console.log("PASS local project status, saved context, project recall, fallback, tab isolation, drafts, safe text, scoped unlock, no retry, project work, single assignment, stop and logout");
