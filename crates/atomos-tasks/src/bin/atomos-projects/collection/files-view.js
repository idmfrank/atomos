const file=cardFile(key,fields);
const temp=window.parent!==window;
const notice=el("notice"),form=el("form");
const actions=el("storage");
let busy=false,dirty=false;
function lock(active) {
    busy=active;
    for(const c of [...form.elements,...actions.children,el("add"),el("first")])c.disabled=active;
    dialog.oncancel=active?event=>event.preventDefault():null;
    list.inert=active;
}
function showFileStatus(message) {
    notice.textContent=message;
    el("location").textContent=temp?"Temporary preview":data.handle?
        "Saving to "+data.handle.name:dirty?"Unsaved changes":"No data file connected";
}
function canReplace() {
    return !dirty || window.confirm("Discard unsaved changes and open a different collection?");
}
async function select(work) {
    if(busy)return;
    lock(true);
    try {
        const next=await work();
        if(next) {
            data=next;
            dirty=!data.handle;
            reset();
            showFileStatus(dirty?"Working on a copy. Save a new file to keep changes.":
                "File verified. Open this same data file next time.");
        }
    } catch(e) {
        showFileStatus(e.name==="AbortError"?"Canceled. Current cards unchanged.":
            e.message==="stale"?"Choose an empty new file. Existing contents were left alone.":
            "File not verified. Check permission and format, or use Download copy. Current cards unchanged.");
    } finally {lock(false);}
}
async function save(values) {
    if(busy)return;
    lock(true);
    try {
        await data.change(selected,values);
        dirty=!temp&&!data.handle;
        dialog.close();
        reset();
        showFileStatus(temp?"Temporary preview only.":dirty?
            "Unsaved. Save a new file or download a copy before closing.":
            "Saved and verified. Open this data file next time.");
    } catch(e) {
        el("error").textContent=e.message==="stale"?"File changed. Copy your edits and reopen the data file.":
            e.message==="full"?"This collection holds 500 cards.":
            "Save not verified. Keep this window open and copy your edits. Check the file before continuing.";
    } finally {lock(false);}
}
form.onsubmit=e=>{
    e.preventDefault();
    if(!editors[0].value.trim()){el("error").textContent="Fill in "+fields[0]+".";editors[0].focus();return;}
    save(editors.map(e=>e.value));
};
el("remove").onclick=()=>{if(el("remove").textContent==="Confirm removal")save(null);else el("remove").textContent="Confirm removal";};
el("cancel").onclick=()=>dialog.close();
el("add").onclick=el("first").onclick=()=>edit();
el("clear").onclick=reset;
query.oninput=facet.onchange=draw;
data=file.blank();
draw();
if(temp)showFileStatus("Temporary preview only.");
else {
    actions.hidden=false;
    const native=typeof window.showSaveFilePicker==="function" && typeof window.showOpenFilePicker==="function";
    const types=[{description:"Collection data",accept:{"application/json":[".json"]}}];
    const suggestedName="cards-"+key.slice(-6)+".json";
    el("createFile").hidden=!native;
    el("createFile").onclick=()=>select(async()=>{
        const handle=await window.showSaveFilePicker({suggestedName,types});
        return file.create(handle,data);
    });
    const input=el("loadCopy");
    input.onchange=()=>{
        const chosen=input.files[0];
        input.value="";
        if(chosen&&canReplace())select(()=>file.importCopy(chosen));
    };
    el("openFile").onclick=()=>{
        if(!native){input.click();return;}
        if(canReplace())select(async()=>{
            const [handle]=await window.showOpenFilePicker({types,multiple:false});
            return file.load(handle);
        });
    };
    el("importCopy").hidden=!native;
    el("importCopy").onclick=()=>input.click();
    el("downloadCopy").onclick=()=>{
        const url=URL.createObjectURL(new Blob([data.contents()],{type:"application/json"}));
        const link=document.createElement("a");
        link.download=suggestedName;
        link.setAttribute("href",url);
        link.click();
        setTimeout(()=>URL.revokeObjectURL(url),60000);
        showFileStatus("Download requested. Check that the copy exists and opens before closing.");
    };
    el("recover").onclick=()=>{
        if(!canReplace())return;
        select(async()=>{
            const rows=await previousRows(key);
            if(rows===undefined){showFileStatus("No earlier data found here. Current cards unchanged.");return;}
            return file.fromRows(rows);
        });
    };
    window.addEventListener("beforeunload",e=>{if(dirty||busy){e.preventDefault();e.returnValue=true;}});
    showFileStatus(native?"Open a data file or create a new one to save each edit. The HTML file contains no cards.":
        "Open a copy and download a new copy after editing. Check your download before closing.");
}
