// Exercise the embedded file view with a simulated picker and real temporary files.
// The child receives only the field schema and file path. No project code runs.
import {execFileSync} from "node:child_process";
import {fileURLToPath} from "node:url";
import {mkdtempSync, writeFileSync, renameSync, rmSync} from "node:fs";
import {tmpdir} from "node:os";
import {join} from "node:path";
import assert from "node:assert/strict";
import {readFileSync} from "node:fs";
import {runInNewContext} from "node:vm";

const root=new URL("../crates/atomos-tasks/src/bin/atomos-projects/collection/",import.meta.url);
const read=file=>readFileSync(new URL(file,root),"utf8");
const html=read("index.html")+read("files.html")+' id="location"';
const program=[read("model.js"),read("files.js"),read("previous.js"),
    read("view.js").split("function save(values)")[0],read("files-view.js")].join("\n");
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

const tick=()=>new Promise(resolve=>setImmediate(resolve));
function picker(path) {
    return {
        name:"test.json",
        async getFile() {
            const data=readFileSync(path);
            return {size:data.length,arrayBuffer:async()=>Uint8Array.from(data).buffer};
        },
        async createWritable(options) {
            assert.equal(options.mode,"exclusive");
            const temp=path+".new";
            return {
                async write(text){writeFileSync(temp,text,{flag:"wx"});},
                async close(){renameSync(temp,path);},
                async abort(){rmSync(temp,{force:true});}
            };
        }
    };
}
function view(handle,{preview=false,native=true}={}) {
    const e=Object.fromEntries([...html.matchAll(/ id="([^"]+)"/g)].map(([,id])=>[id,new Element()]));
    e.profile={textContent:JSON.stringify(profile)};
    e.form.elements=[];
    e.storage.hidden=true;
    const document={createElement:()=>new Element(),getElementById:id=>e[id]};
    const window={confirm:()=>true,addEventListener:(k,v)=>window[k]=v};
    if(native) {
        window.showSaveFilePicker=async()=>handle;
        window.showOpenFilePicker=async()=>[handle];
    }
    window.parent=preview?{}:window;
    runInNewContext(program,{document,window,Option,TextEncoder,TextDecoder,Blob,URL,setTimeout},{timeout:1000});
    const titles=()=>e.cards.children.map(card=>card.children[1].textContent);
    async function submit(title) {
        e.fields.children[0].children[0].value=title;
        e.form.onsubmit({preventDefault(){}});
        await tick();
    }
    const add=async title=>{e.add.onclick();await submit(title);};
    const edit=i=>e.cards.children[i].children[0].children[1].onclick();
    return {e,window,titles,submit,add,edit};
}
const edited="Edited · café";
if(process.argv[3]) {
    const {e,titles}=view(picker(process.argv[3]));
    assert.deepEqual(titles(),[]);
    e.openFile.onclick();
    await tick();
    assert.match(e.notice.textContent,/File verified/);
    assert.deepEqual(titles(),[edited]);
    assert.equal(e.count.textContent,"1 of 1 card");
    console.log("PASS edited card alone restored from disk in a fresh process");
} else {
    const root=mkdtempSync(join(tmpdir(),"collection-"));
    try {
        const path=join(root,"cards.json");
        writeFileSync(path,"");
        const handle=picker(path);
        const {e,titles,add,submit,edit,window}=view(handle);
        await e.createFile.onclick();
        assert.match(e.notice.textContent,/File verified/);
        await add("First");
        await add("Second");
        edit(1);
        await submit(edited);
        edit(0);
        e.remove.onclick();
        e.remove.onclick();
        await tick();
        assert.deepEqual(titles(),[edited]);
        assert.match(e.notice.textContent,/Saved and verified/);
        execFileSync(process.execPath,[fileURLToPath(import.meta.url),JSON.stringify(profile),path],{stdio:"inherit"});

        const original=readFileSync(path,"utf8");
        const changed=JSON.parse(original);
        changed.rows[0][0]="Elsewhere";
        writeFileSync(path,JSON.stringify(changed));
        await add("Do not overwrite");
        assert.equal(e.editor.open,true);
        assert.match(e.error.textContent,/File changed/);
        assert.deepEqual(titles(),[edited]);
        assert.equal(readFileSync(path,"utf8"),JSON.stringify(changed));
        e.cancel.onclick();
        window.showOpenFilePicker=async()=>{throw {name:"AbortError"};};
        e.openFile.onclick();
        await tick();
        assert.match(e.notice.textContent,/Canceled/);
        window.showOpenFilePicker=async()=>[handle];
        for(const bad of ["{}",original.slice(0,-1),JSON.stringify({...changed,key:"other"}),Buffer.from([255])]) {
            writeFileSync(path,bad);
            e.openFile.onclick();
            await tick();
            assert.match(e.notice.textContent,/File not verified/);
            assert.deepEqual(titles(),[edited]);
        }
        writeFileSync(path,original);
        const manual=view(handle,{native:false});
        assert.equal(manual.e.createFile.hidden,true);
        manual.e.loadCopy.files=[await handle.getFile()];
        manual.e.loadCopy.onchange();
        await tick();
        assert.deepEqual(manual.titles(),[edited]);
        await manual.add("Copy");
        assert.match(manual.e.notice.textContent,/Unsaved/);
        assert.equal(readFileSync(path,"utf8"),original);
        const event={preventDefault(){this.stopped=true;}};
        manual.window.beforeunload(event);
        assert.equal(event.stopped,true);
        manual.window.confirm=()=>false;
        manual.e.loadCopy.onchange();
        await tick();
        assert.deepEqual(manual.titles(),["Copy",edited]);
        const old=view(handle);
        old.window.localStorage={getItem:key=>key===profile.key?JSON.stringify(changed.rows):null};
        old.e.recover.onclick();
        await tick();
        assert.deepEqual(old.titles(),["Elsewhere"]);
        assert.match(old.e.notice.textContent,/Working on a copy/);
        await old.e.createFile.onclick();
        assert.match(old.e.notice.textContent,/Existing contents/);
        assert.equal(readFileSync(path,"utf8"),original);
        // A committed empty database is authoritative even if the older
        // profile still contains deleted cards. Never create an old store.
        const migrated=view(handle);
        let legacyReads=0;
        migrated.window.localStorage={getItem:()=>{legacyReads++;return JSON.stringify(changed.rows);}};
        let stored="[]";
        let closed=0;
        migrated.window.indexedDB={open(key){
            assert.equal(key,profile.key);
            const request={result:{
                transaction(name,mode){
                    assert.equal(name,"cards");
                    assert.equal(mode,"readonly");
                    const tx={objectStore:()=>({get:k=>{
                        assert.equal(k,"current");
                        queueMicrotask(()=>tx.oncomplete());
                        return {result:stored};
                    }})};
                    return tx;
                },
                close(){closed++;}
            }};
            queueMicrotask(()=>request.onsuccess());
            return request;
        }};
        await migrated.add("Scratch");
        migrated.e.recover.onclick();
        await tick();
        assert.deepEqual(migrated.titles(),[]);
        assert.equal(legacyReads,0);
        stored=JSON.stringify(changed.rows);
        migrated.e.recover.onclick();
        await tick();
        assert.deepEqual(migrated.titles(),["Elsewhere"]);
        stored="{";
        migrated.e.recover.onclick();
        await tick();
        assert.match(migrated.e.notice.textContent,/File not verified/);
        assert.deepEqual(migrated.titles(),["Elsewhere"]);
        assert.equal(closed,3);
        assert.equal(legacyReads,0);
        const temp=view(handle,{preview:true});
        assert.equal(temp.e.storage.hidden,true);
        assert.equal(temp.e.createFile.onclick,undefined);
        assert.equal(temp.e.openFile.onclick,undefined);
        await temp.add("Temporary");
        assert.equal(temp.e.notice.textContent,"Temporary preview only.");
        assert.equal(readFileSync(path,"utf8"),original);
        console.log("PASS stale, canceled, damaged and foreign files, copy mode, earlier data and temporary preview");
    } finally {
        rmSync(root,{recursive:true,force:true});
    }
}
