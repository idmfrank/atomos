const notice=el("notice");
const controls=[el("add"),el("first"),facet,query];
const temporary=window.parent!==window;
function saving(active) {
    for(const c of el("form").elements)c.disabled=active;
    dialog.oncancel=active?event=>event.preventDefault():null;
}
let busy=false;
async function save(values) {
    if(busy)return;
    busy=true;
    saving(true);
    try {
        await data.change(selected,values);
        dialog.close();
        reset();
        notice.textContent=temporary?"Temporary preview only.":"Saved on this device in this browser profile.";
    } catch(e) {
        el("error").textContent=e.message==="stale"?"Another window changed this collection. Copy your edits and reload.":e.message==="full"?"This collection holds 500 cards. Remove one to add another.":"Save failed. Keep this window open and copy your edits before retrying.";
    } finally {saving(false);busy=false;}
}
el("form").onsubmit=e=>{e.preventDefault();if(!editors[0].value.trim()){el("error").textContent="Fill in "+fields[0]+".";editors[0].focus();return;}save(editors.map(e=>e.value));};
el("remove").onclick=()=>{if(el("remove").textContent==="Confirm removal")save(null);else el("remove").textContent="Confirm removal";};
el("cancel").onclick=()=>dialog.close();
el("add").onclick=el("first").onclick=()=>edit();
el("clear").onclick=reset;
query.oninput=facet.onchange=draw;
async function startCollection(){
    try {
        if(temporary) {
            let value=null;
            data=library({getItem:()=>value,setItem:(_,next)=>{value=next;}},key,fields.length);
            notice.textContent="Temporary preview only.";
        } else {
            for(const control of controls)control.disabled=true;
            const store=await databaseStore(window.indexedDB,key);
            data=await durableLibrary(store,()=>window.localStorage.getItem(key),fields.length);
            if(data.emptyStore)notice.textContent="No saved collection found here. If you expected cards, check the original browser profile and file location before adding more.";
        }
        draw();
        for(const control of controls)control.disabled=false;
    } catch {
        notice.textContent="Cannot open saved cards. Check browser storage access and reopen the file. No changes were made.";
        for(const control of controls)control.disabled=true;
    }
}
startCollection();
