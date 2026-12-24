async function fileChecks(width) {
    const fields=Array.from({length:width},(_,i)=>"field"+i);
    const row=x=>fields.map(f=>x+f);
    let bytes="",failure;
    const handle={
        async getFile(){
            const buffer=new TextEncoder().encode(bytes);
            return {size:buffer.length,arrayBuffer:async()=>buffer.buffer};
        },
        async createWritable(){
            let pending;
            return {
                async write(s){pending=s;},
                async close(){if(failure==="close")throw Error("full");bytes=failure==="verify"?"bad":pending;},
                async abort(){}
            };
        }
    };
    const fresh=()=>cardFile("one",fields);
    const app=await fresh().create(handle,fresh().blank());
    await app.change(-1,row("First"));
    await app.change(-1,row("Second"));
    await app.change(1,row("Edited café"));
    await app.change(0,null);
    const restored=await fresh().load(handle);
    assert.deepEqual(restored.shown().map(x=>x.row),[row("Edited café")]);
    const original=bytes;
    await assert.rejects(fresh().create(handle,fresh().blank()),/stale/);
    await assert.rejects(cardFile("other",fields).load(handle));
    await assert.rejects(cardFile("one",fields.slice().reverse()).load(handle));
    failure="close";
    await assert.rejects(restored.change(0,null),/full/);
    assert.equal(bytes,original);
    assert.equal(restored.shown().length,1);
    failure="";
    await restored.change(0,null);
    await assert.rejects(app.change(0,row("stale")),/stale/);
    assert.deepEqual((await fresh().load(handle)).shown(),[]);
    failure="verify";
    await assert.rejects(restored.change(-1,row("bad")),/verify/);
    assert.deepEqual(restored.shown(),[]);
    await assert.rejects(fresh().load(handle));
    bytes="\ufeff";
    await assert.rejects(fresh().create(handle,fresh().blank()),/stale/);
    assert.equal(bytes,"\ufeff");
    assert.throws(()=>fresh().fromRows([["wrong"]]));
    assert.throws(()=>fresh().fromRows(Array(501).fill(row("large"))));
}
