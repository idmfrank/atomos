// Exercise the shipped browser code with in-memory responses and no networking.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";
import {webcrypto} from "node:crypto";

function el() {
    return {children:[],value:"",hidden:true,focus(){},addEventListener(name,fn){this[name]=fn;},
        append(...items){this.children.push(...items);},replaceChildren(){this.children=[];},
        setAttribute(name,val){this[name]=val;},set innerHTML(_){throw Error("unsafe content");}};
}
const file = name => readFileSync(new URL("../crates/atomos-entry/src/"+name,import.meta.url),"utf8");
const html = ["owner.html","workspace.html","unlock.html"].map(file).join("");
const e = Object.fromEntries([...html.matchAll(/id="([^"]+)"/g)].map(m=>[m[1],el()]));
const window=el(), login=el();
const document = {getElementById:id=>e[id],querySelector:()=>login,querySelectorAll:()=>[],createElement:el};
const a="a".repeat(32), b="b".repeat(32);
const projects=[{name:"First",id:a,phase:"closed"}];
const messages=[], control=[];
let grant, blocked=false;
async function fetch(path, options) {
    if(path==="/session") return new Response("c".repeat(64));
    if(path==="/logout") return new Response("");
    assert.equal(options.headers["X-AtomOS-CSRF"],"c".repeat(64));
    if(path==="/chat-session") {
        const frame=new TextDecoder().decode(options.body);
        assert.equal(frame.slice(0,32),b);
        control.push(frame.slice(64,70));
        return new Response("unavailable");
    }
    const request=JSON.parse(options.body);
    if(request.kind==="projects") return Response.json({live:false,projects});
    if(request.kind==="create") {
        projects.push({id:b,name:request.name,phase:"closed"});
        return Response.json({live:false,id:b});
    }
    const {project,action}=request;
    const p=projects.find(item=>item.id===project);
    if(action.kind==="ask") {
        messages.push(request);
        if(blocked) throw Error("lost receipt");
    }
    if(action.kind==="stop_session") p.phase="closed";
    return Response.json({live:false,name:p.name,project,events:[
        {actor:"owner",text:p.name},{kind:"browser_answer",text:"<img src=x>"}],
        chat_session:{grant,phase:p.phase,remaining:2,expires:2000000000}});
}
const context={document,window,fetch,crypto:webcrypto,TextEncoder,setTimeout(){},clearTimeout(){}};
runInNewContext(["owner.js","unlock.js","workspace.js"].map(file).join("\n"),context);
const tick=()=>new Promise(resolve=>setImmediate(resolve));
const event={preventDefault(){}};
await window.pageshow();
await tick();
assert.equal(e.project.textContent,"First");
assert.equal(e.compose.hidden,true);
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
assert.equal(e.timeline.children[1].children[1].textContent,"<img src=x>");
e["begin-live"].onclick();
e["session-pass"].value="temporary test passphrase";
e["session-limit"].value="2";
await e["unlock-form"].onsubmit(event);
assert.equal(e["session-pass"].value,"");
assert.deepEqual(control,["unlock"]);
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
await e.logout.onclick();
assert.equal(e.projects.children.length,0);
assert.equal(e.timeline.children.length,0);
console.log("PASS project selection, drafts, safe text, scoped unlock, no retry, stop and logout");
