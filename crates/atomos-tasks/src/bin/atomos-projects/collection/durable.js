// Transactions serialize competing tabs. A save becomes visible only after
// the readback matches and the browser has committed the transaction.
function databaseStore(factory,key) {
    return new Promise((resolve,reject)=>{
        const req=factory.open(key,1);
        let blocked=false;
        req.onblocked=()=>{ blocked=true; reject(Error("blocked")); };
        req.onerror=()=>reject(req.error);
        req.onupgradeneeded=()=>req.result.createObjectStore("cards");
        req.onsuccess=()=>{
            const db=req.result;
            if(blocked) { db.close(); return; }
            db.onversionchange=()=>db.close();
            resolve((expected,next)=>new Promise((done,fail)=>{
                const write=next!==undefined;
                const tx=write?db.transaction("cards","readwrite",{durability:"strict"}):db.transaction("cards");
                const store=tx.objectStore("cards");
                let result,reason;
                tx.onabort=()=>fail(reason||tx.error||Error("abort"));
                tx.oncomplete=()=>done(result);
                const read=store.get("current");
                read.onsuccess=()=>{
                    result=read.result;
                    if(!write)return;
                    if(result!==expected) { reason=Error("stale"); tx.abort(); return; }
                    store.put(next,"current");
                    const check=store.get("current");
                    check.onsuccess=()=>{
                        result=check.result;
                        if(result!==next)tx.abort();
                    };
                };
            }));
        };
    });
}

// Reuse the original model to validate legacy rows and every proposed edit.
// Keep the legacy snapshot intact. A committed empty array is a real deletion.
async function durableLibrary(transaction,legacy,width) {
    function snapshot(raw) {
        if(typeof raw!=="string" || raw.length>8000000)throw Error("invalid");
        let next=raw;
        const model=library({getItem:()=>next,setItem:(_,value)=>{next=value;}}, "",width);
        return {model,serialize:()=>next};
    }
    let saved=await transaction();
    const fresh=saved===undefined;
    if(fresh) {
        const raw=legacy();
        if(raw!==null) {
            snapshot(raw);
            if(await transaction(undefined,raw)!==raw)throw Error("migration");
            saved=raw;
        }
    }
    let current=snapshot(saved===undefined?"[]":saved);
    return {
        emptyStore:saved===undefined,
        shown:(...args)=>current.model.shown(...args),
        async change(index,values) {
            const candidate=snapshot(current.serialize());
            candidate.model.change(index,values);
            const next=candidate.serialize();
            if(await transaction(saved,next)!==next)throw Error("save");
            saved=next;
            current=candidate;
        }
    };
}
