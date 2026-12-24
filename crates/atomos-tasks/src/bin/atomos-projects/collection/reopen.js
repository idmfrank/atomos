// Independent acceptance probe. Simulate successful writes followed by a
// missing browser key. Keep the transaction store across fresh app instances.
async function reopen(width,revision) {
    const row=s=>Array.from({length:width},(_,i)=>s+i);
    let key=null,committed,abort=false;
    const transact=async (before,after)=>{
        if(after!==undefined) {
            if(abort)throw Error("abort");
            if(committed!==before)throw Error("stale");
            committed=after;
        }
        return committed;
    };
    const legacy={getItem:()=>key,setItem:(_,value)=>{key=value;}};
    const open=async()=>revision?durableLibrary(transact,()=>key,width):library(legacy,"test",width);
    const app=await open();
    await app.change(-1,row("A"));
    await app.change(-1,row("B"));
    await app.change(1,row("Edited"));
    await app.change(0,null);
    assert.deepEqual(app.shown().map(x=>x.row),[row("Edited")]);
    key=null;
    const restored=await open();
    if(!revision) {
        assert.equal(restored.shown().length,0);
        return;
    }
    assert.deepEqual(restored.shown().map(x=>x.row),[row("Edited")]);
    abort=true;
    await assert.rejects(restored.change(0,null),/abort/);
    assert.equal(restored.shown().length,1);
    assert.deepEqual((await open()).shown()[0].row,row("Edited"));
    abort=false;
    await restored.change(0,null);
    await assert.rejects(app.change(-1,row("Stale")),/stale/);
    key=JSON.stringify([row("Old")]);
    assert.equal((await open()).shown().length,0);
    committed=undefined;
    assert.deepEqual((await open()).shown()[0].row,row("Old"));
    assert.equal(key,committed);
    committed="bad";
    await assert.rejects(open);
    assert.equal(committed,"bad");
    committed=undefined;
    key="bad";
    await assert.rejects(open);
    assert.equal(committed,undefined);
    key=null;
    assert.equal((await open()).emptyStore,true);
}
