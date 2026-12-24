// Read only on explicit request. Never create, upgrade, merge or delete an old store.
async function previousRows(key) {
    let raw;
    if(window.indexedDB) {
        raw=await new Promise((resolve,reject)=>{
            const request=window.indexedDB.open(key);
            let absent=false;
            request.onupgradeneeded=()=>{absent=true;request.transaction.abort();};
            request.onblocked=()=>reject(Error("blocked"));
            request.onerror=()=>absent?resolve(undefined):reject(request.error);
            request.onsuccess=()=>{
                const db=request.result;
                try {
                    const tx=db.transaction("cards","readonly");
                    const current=tx.objectStore("cards").get("current");
                    tx.oncomplete=()=>resolve(current.result);
                    tx.onabort=()=>reject(tx.error);
                } catch(e) {reject(e);}
                finally {db.close();}
            };
        });
    }
    if(raw===undefined)raw=window.localStorage.getItem(key)??undefined;
    if(raw===undefined)return;
    if(typeof raw!=="string"||raw.length>8000000)throw Error("legacy");
    return JSON.parse(raw);
}
