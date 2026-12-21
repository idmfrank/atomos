// Exercise the actual browser scripts with a minimal DOM and an in-memory peer.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {webcrypto} from "node:crypto";

function element() {
    return {value:"", hidden:true, children:[], addEventListener(name, fn) { this[name] = fn; },
        append(...items) { this.children.push(...items); }, replaceChildren() { this.children = []; },
        set innerHTML(_) { throw Error("unsafe markup"); }, focus() {}};
}
const file = name => readFileSync(new URL("../crates/atomos-entry/src/"+name,import.meta.url),"utf8");
const elements = Object.fromEntries([...file("owner.html").concat(file("chat.html"),file("unlock.html")).matchAll(/id="([^"]+)"/g)]
    .map(m => [m[1],element()]));
const form = element(), window = element(), e = elements;
const document = {getElementById:id=>e[id],createElement:element,querySelector:()=>form,querySelectorAll:()=>[]};
const calls = [];
let refresh,follow,poll,controlState;
const controls=[];
let fail = false, expire = false, release;
const token = "a".repeat(64);
const page = {live:false, name:"Sample", more:true, events:[
    {cursor:"first",actor:"owner",text:"<img src=x>"},
    {actor:"instance",kind:"replay_started"},
    {actor:"provider",provider:"openai",text:"5"}]};
async function fetch(path, options) {
    assert.equal(options.headers["X-AtomOS-Project"],"offline");
    if (path === "/session") return new Response(token);
    if (path === "/logout") return new Response("");
    if(path==="/chat-session") {
        assert.equal(options.headers["Content-Type"],"application/octet-stream");
        assert.equal(options.headers["X-AtomOS-CSRF"],token);
        const frame = new TextDecoder().decode(options.body);
        assert.match(frame,/^[a-f0-9]{32}/);
        const action = frame.slice(32);
        controls.push(options.body);
        if (action.startsWith("unlock")) {
            assert.equal(action,"unlock2\ndisposable session password");
            controlState="checking";
        } else if (action === "status" && controlState === "checking") {
            controlState="review "+"c".repeat(64)+" 2 18 100 200 "+(Math.floor(Date.now()/1000)+120);
        } else if (action==="cancel") controlState="cancelled";
        else if (action==="approve"+"c".repeat(64)) {
            controlState="active";
            page.chat_session={phase:"ready",remaining:2,expires:2000000000,grant:"d".repeat(64)};
        } else throw Error("unexpected control");
        return new Response(controlState);
    }
    assert.equal(path, "/chat");
    assert.equal(options.headers["X-AtomOS-CSRF"],token);
    const action = JSON.parse(options.body);
    calls.push(action);
    if (expire) return new Response(null,{status:403});
    if (action.kind === "ask" || action.kind === "stop_session") {
        assert.equal(action.grant,page.chat_session.grant);
        page.chat_session.phase = action.kind === "ask" ? "queued" : "closed";
        return Response.json({state:"saved",live:false});
    }
    if (action.kind === "prepare") {
        page.browser_state = "prepared";
        return Response.json({state:"prepared",live:false});
    }
    if (action.kind === "send") {
        if (fail) throw Error("lost reply");
        return Response.json({state:"completed", live:false});
    }
    if (action.before) await new Promise(resolve => { release = resolve; });
    return Response.json(page);
}
runInNewContext(file("owner.js")+"\n"+file("unlock.js")+"\n"+file("chat.js"), {document,window,fetch,crypto:webcrypto,
    TextEncoder, TextDecoder, setTimeout:(fn,ms)=>{ if(ms===1000) poll=fn; if(ms===1200) refresh=fn; if(ms===1500) follow=fn; return fn; },
    clearTimeout:fn=>{ if(refresh===fn) refresh=undefined; }});
const tick = () => new Promise(resolve=>setImmediate(resolve));
const submit = () => e.compose.onsubmit({preventDefault() {}});
await window.pageshow();
await tick();
assert.equal(e.project.textContent,"Sample");
assert.deepEqual(e.timeline.children.map(row=>row.children[0].textContent),["You","AtomOS","OpenAI · simulated"]);
assert.equal(e.timeline.children[0].children[1].textContent,"<img src=x>");
e.example.onclick();
submit();
submit();
await tick();
assert.equal(calls[1].text,"Reply with only the digit for 2 + 3.");
assert.match(calls[1].key,/^[a-f0-9]{32}$/);
assert.deepEqual(calls.map(c=>c.kind),["page","send","page"]);
fail=true;
e.draft.value="private";
submit();
await tick();
assert.match(e.notice.textContent,/uncertain/);
assert(e.draft.disabled);
window.pagehide();
assert.equal(e.timeline.children.length,0);
await window.pageshow();
await tick();
assert.equal(calls.at(-1).kind,"page");
assert.equal(calls.filter(c=>c.kind==="send").length,2);
assert(e.sdk.hidden && e.sdk.disabled);
page.sdk_ready = true;
await e.latest.onclick();
assert(!e.sdk.hidden && !e.sdk.disabled);
fail=false;
e.draft.value="Review this synthetic project";
const sendSdk = () => e.compose.onsubmit({submitter:e.sdk,preventDefault() {}});
sendSdk();
sendSdk();
page.sdk_ready=false;
Object.assign(page.events.at(-1),{sdk:true,simulated_usage:{input:35,output:12}});
await tick();
assert.equal(calls.filter(c=>c.sdk).length,1);
assert.equal(calls.at(-2).text,"Review this synthetic project");
assert.match(e.timeline.children.at(-1).children[0].textContent,/SDK · simulated · 35 in/);
assert(e.sdk.disabled && !e.send.disabled);
assert.match(e["sdk-note"].textContent,/paused/);
assert(e.prepare.hidden && e.prepare.disabled);
page.browser_state="empty";
await e.latest.onclick();
assert(!e.prepare.hidden && !e.prepare.disabled);
const prepare = () => e.compose.onsubmit({submitter:e.prepare,preventDefault() {}});
e.draft.value="two\nlines";
prepare();
assert.match(e.notice.textContent,/ASCII/);
e.draft.value="Sample color?";
prepare();
prepare();
await tick();
assert.equal(calls.filter(c=>c.kind==="prepare").length,1);
assert.equal(calls.at(-2).text,"Sample color?");
assert(e.prepare.disabled);
assert.match(e["plan-note"].textContent,/owner terminal/);
page.browser_state="answered";
page.events.push({kind:"browser_answer",actor:"provider",provider:"openai",text:"<b>Azure</b>"});
await e.latest.onclick();
assert.equal(e.timeline.children.at(-1).children[0].textContent,"ChatGPT · live · unverified");
assert.equal(e.timeline.children.at(-1).children[1].textContent,"<b>Azure</b>");
assert(e.prepare.disabled);
assert(e["session-panel"].hidden);
page.chat_session={phase:"closed",serial:0};
await e.latest.onclick();
assert.equal(e["live-controls"].hidden,false);
const reviewSession = async () => {
    e["begin-live"].onclick();
    e["session-limit"].value="2";
    e["session-pass"].value="disposable session password";
    const submitForm=()=>e["unlock-form"].onsubmit({preventDefault(){}});
    const starting=submitForm();
    submitForm();
    await starting;
    assert.equal(e["session-pass"].value,"");
    await poll();
    assert.equal(e.approval.hidden,false);
    assert(e["approve-live"].disabled);
    e["approve-live"].onclick();
    assert.match(e["unlock-note"].textContent,/18 prior/);
};
await reviewSession();
assert.equal(controls.length,2);
await e["cancel-live"].onclick();
await tick();
assert.equal(controlState,"cancelled");
await reviewSession();
e.included.checked=true;
e.included.onchange();
await e["approve-live"].onclick();
await tick();
assert.equal(controls.length,6);
assert(controls.every(bytes=>bytes.every(b=>b===0)));
assert(!JSON.stringify(calls).includes("disposable session password"));
assert(!e.ask.disabled);
assert.equal(e["live-controls"].hidden,true);
page.chat_session={phase:"ready",remaining:8,expires:2000000000,grant:"d".repeat(64)};
await e.latest.onclick();
assert(!e.ask.disabled && !e["stop-session"].hidden);
assert.match(e["session-note"].textContent,/two previous live/);
e.draft.value="A sample question";
e.ask.onclick();
e.ask.onclick();
await tick();
assert.equal(calls.filter(a=>a.kind==="ask").length,1);
assert(e.ask.disabled);
assert.match(e["session-note"].textContent,/Waiting/);
page.chat_session.phase="ready";
follow();
await tick();
assert.equal(calls.at(-1).kind,"page");
assert(!e.ask.disabled);
e.draft.value="Keep this draft";
e["stop-session"].onclick();
await tick();
assert.equal(calls.at(-2).kind,"stop_session");
assert(e.ask.disabled && e["stop-session"].hidden);
assert.equal(e.draft.value,"Keep this draft");
for (const phase of ["paused","interrupted","expired"]) {
    page.chat_session.phase=phase;
    await e.latest.onclick();
    assert(e.ask.disabled);
}
delete page.chat_session;
e.draft.value="";
page.sdk_state="queued";
await e.latest.onclick();
assert.match(e["sdk-note"].textContent,/queued/);
page.sdk_state="running";
refresh();
await tick();
assert.match(e["sdk-note"].textContent,/running/);
for (let i=0; i<4; i++) {
    refresh();
    await tick();
}
assert.equal(refresh,undefined);
assert(calls.slice(-6).every(a=>a.kind==="page"));
await e.latest.onclick();
assert.equal(typeof refresh,"function");
const pending=e.older.onclick();
assert.equal(refresh,undefined);
assert.equal(calls.at(-1).before,"first");
await e.logout.onclick();
release();
await pending;
assert.equal(e.timeline.children.length,0);
expire=true;
await window.pageshow();
await tick();
assert.equal(e.signed.hidden,true);
assert.equal(form.hidden,false);
console.log("PASS attribution, text rendering, double submit, lost response, reconnect, logout and expiry");
