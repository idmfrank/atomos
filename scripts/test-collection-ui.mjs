// Exercise the reviewed view and model with synthetic elements and persisted data.
// No browser, network, working tree contents or executable project input.
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";

const root=new URL("../crates/atomos-tasks/src/bin/atomos-projects/collection/",import.meta.url);
const read=file=>readFileSync(new URL(file,root),"utf8");
const html=read("index.html");
const program=[read("model.js"),read("view.js")].join("\n");
assert.ok(html.includes("connect-src 'none'"));
assert.doesNotMatch(html,/\b(src|href|action)=|url\(/i);
const profile=process.argv[2] ? JSON.parse(process.argv[2]) :
    {name:"Library",fields:["Title","Shelf","Notes"],key:"one"};

class Element {
    children=[];
    value="";
    textContent="";
    append(child){ this.children.push(child); }
    add(option){ this.append(option); }
    replaceChildren(...children){ this.children=children; this.value=children[0]?.value??""; }
    setAttribute(k,v){ this[k]=v; }
    focus(){}
    showModal(){ this.open=true; }
    close(){ this.open=false; }
}
class Option {
    constructor(label,value){ this.textContent=label; this.value=value; }
}

const db=new Map();
const localStorage={getItem:k=>db.get(k)??null,setItem:(k,v)=>db.set(k,v)};
function open(storage=localStorage) {
    const e=Object.fromEntries([...html.matchAll(/ id="([^"]+)"/g)].map(([,id])=>[id,new Element()]));
    e.profile={textContent:JSON.stringify(profile)};
    const document={createElement:()=>new Element(),getElementById:id=>e[id]};
    runInNewContext(program,{document,window:{localStorage:storage},Option},{timeout:1000});
    assert.equal(document.title,profile.name);
    assert.equal(e.facet["aria-label"],"Filter by "+profile.fields[1]);
    return e;
}
let page=open();
const save=values=>{
    assert.equal(page.editor.open,true);
    page.fields.children.forEach((label,i)=>label.children[0].value=values[i]??"");
    page.form.onsubmit({preventDefault(){}});
};
const rows=()=>page.cards.children;
const edit=()=>rows()[0].children[0].children[1].onclick();
assert.equal(page.welcome.hidden,false);
page.first.onclick();
save(["   "]);
assert.ok(page.error.textContent);
save(["Moon","Night","<b>Phases</b>"]);
assert.equal(page.editor.open,false);
page.add.onclick();
save(["Cloud","Sky","Rain"]);
assert.equal(rows().length,2);
page.query.value="pHasEs";
page.query.oninput();
assert.equal(rows().length,1);
assert.equal(rows()[0].children[1].textContent,"Moon");
assert.equal(rows()[0].children[0].children[0].textContent,"Night");
assert.equal(rows()[0].children.at(-1).textContent,"<b>Phases</b>");
page.facet.value="Sky";
page.facet.onchange();
assert.equal(page.noMatch.hidden,false);
page.clear.onclick();
assert.equal(rows().length,2);
page.facet.value="Night";
page.facet.onchange();
assert.equal(rows().length,1);
edit();
save(["Moon revised","Night","Waxing"]);
page=open();
assert.equal(rows().length,2);
assert.equal(rows()[1].children[1].textContent,"Moon revised");
edit();
page.remove.onclick();
assert.equal(page.remove.textContent,"Confirm removal");
page.cancel.onclick();
assert.equal(rows().length,2);
edit();
page.remove.onclick();
page.remove.onclick();
page=open();
assert.equal(rows().length,1);
assert.equal(rows()[0].children[1].textContent,"Moon revised");
assert.equal(open({getItem(){throw Error("denied");}}).add.disabled,true);
assert.equal(db.size,1);
console.log("PASS simulated form, validation, literal text, filtering, search, clear, edit, cancel, removal, reopen and storage denial");

// Exercise the same receiver that runs in the opaque preview. The frame can
// use the collection model, but cannot read or modify a persistent profile.
const receiver=readFileSync(new URL("../crates/atomos-entry/src/preview-frame.html",import.meta.url),"utf8")
    .split("<script>")[1].split("</script>")[0];
function preview() {
    const channel={port1:{postMessage(value){this.ack=value;},close(){}},port2:{}};
    let current;
    const saveButton={type:"submit",click(){this.onclick();}};
    const window={get localStorage(){throw Error("opaque origin");}};
    const document={open(){},write(s){
        assert.equal(s,html);
        current=open(window.localStorage);
        current.saveButton=saveButton;
        current.form.querySelector=selector=>selector==="button.primary"?saveButton:null;
        current.form.reportValidity=()=>!!current.fields.children[0].children[0].value;
        current.form.dispatchEvent=event=>{
            assert.equal(event.type,"submit");
            current.form.onsubmit(event);
            assert.ok(event.defaultPrevented);
        };
    },close(){},getElementById:id=>current[id]};
    const parent={postMessage(kind,origin,ports){
        assert.equal(kind,"atomos-preview");
        assert.equal(ports[0],channel.port2);
    }};
    runInNewContext(receiver,{window,parent,document,Event,self:{origin:"null"},location:{origin:"https://example.invalid"},
        MessageChannel:class{constructor(){return channel;}}},{timeout:1000});
    channel.port1.onmessage({data:{kind:"collection",html}});
    assert.equal(channel.port1.ack,"loaded");
    assert.equal(channel.port1.onmessage,null);
    return current;
}
const saved=db.get(profile.key);
page=preview();
assert.equal(rows().length,0);
page.first.onclick();
// No native submit occurs in a script-only frame. Exercise the actual click.
assert.equal(page.saveButton.type,"button");
page.saveButton.click();
assert.equal(rows().length,0);
assert.equal(page.editor.open,true);
const question=page.fields.children[0].children[0];
question.value="   ";
page.saveButton.click();
assert.ok(page.error.textContent);
question.value="First";
page.saveButton.click();
assert.equal(page.editor.open,false);
assert.equal(rows().length,1);
edit();
question.value="Edited";
const enter=tagName=>page.form.onkeydown({key:"Enter",target:{tagName},preventDefault(){}});
enter("TEXTAREA");
assert.equal(page.editor.open,true);
enter("INPUT");
assert.equal(page.editor.open,false);
assert.equal(rows()[0].children[1].textContent,"Edited");
page=preview();
assert.equal(rows().length,0);
assert.equal(db.get(profile.key),saved);
console.log("PASS isolated preview, temporary cards, fresh reopening and unchanged profile");

// Model a transaction boundary separately from the original synchronous store.
// Deliberately withhold completion until after a successful readback.
const programV2=[read("model.js"),read("durable.js"),
    read("view.js").split("function save(values)")[0],read("durable-view.js")].join("\n");
let committed,failCommit=false,delayed=false,complete,corrupt=false;
const factory={open(name,version) {
    assert.equal(name,profile.key);
    assert.equal(version,1);
    const req={result:{transaction(table,mode,options) {
        assert.equal(table,"cards");
        const write=mode==="readwrite";
        if(write)assert.equal(options.durability,"strict");
        let staged=committed;
        let aborted=false;
        const tx={abort(){aborted=true;tx.onabort();},objectStore(){
            return {get() {
                const request={result:corrupt?null:staged};
                queueMicrotask(()=>request.onsuccess());
                return request;
            },put(value) {
                staged=value;
            }};
        }};
        setImmediate(()=>{
            if(aborted)return;
            const settle=()=>{
                if(write && failCommit){tx.abort();return;}
                if(write)committed=staged;
                tx.oncomplete();
            };
            if(write && delayed)complete=settle;
            else settle();
        });
        return tx;
    }}};
    queueMicrotask(()=>req.onsuccess());
    return req;
}};
const settle=async()=>{for(let i=0;i<4;i++)await new Promise(resolve=>setImmediate(resolve));};
async function revised(embedded=false) {
    const e=Object.fromEntries([...html.matchAll(/ id="([^"]+)"/g)].map(([,id])=>[id,new Element()]));
    e.profile={textContent:JSON.stringify(profile)};
    e.form.elements=[e.remove,e.cancel];
    const document={createElement:()=>new Element(),getElementById:id=>e[id]};
    const window={localStorage,indexedDB:factory};
    window.parent=embedded?{}:window;
    runInNewContext(programV2,{document,window,Option},{timeout:1000});
    await settle();
    return e;
}
const old=db.get(profile.key);
page=await revised();
assert.equal(committed,old);
assert.equal(rows().length,1);
edit();
delayed=true;
save(["Changed","Night","After edit"]);
await settle();
assert.equal(page.editor.open,true);
assert.equal(page.cancel.disabled,true);
assert.equal(committed,old);
complete();
await settle();
delayed=false;
assert.equal(page.editor.open,false);
assert.match(page.notice.textContent,/Saved/);
page.add.onclick(); save(["Remove","Day"]);
await settle();
edit();page.remove.onclick();page.remove.onclick();
await settle();
db.delete(profile.key);
page=await revised();
assert.equal(rows().length,1);
assert.equal(rows()[0].children[1].textContent,"Changed");
failCommit=true;
edit();save(["Failed","Day"]);
await settle();
assert.ok(page.editor.open);
assert.match(page.error.textContent,/failed/);
failCommit=false;
const retained=committed;
page=await revised(true);
assert.equal(rows().length,0);
page.first.onclick();save(["Test","Day"]);
await settle();
assert.equal(rows().length,1);
assert.equal(committed,retained);
page=await revised(true);
assert.equal(rows().length,0);
corrupt=true;
page=await revised();
assert.equal(page.add.disabled,true);
assert.match(page.notice.textContent,/Cannot open/);
corrupt=false;
committed=undefined;
page=await revised();
assert.match(page.notice.textContent,/No saved collection/);
console.log("PASS simulated migration, delayed commit, save failure, cold reopen, malformed data, missing data and temporary repair preview");
