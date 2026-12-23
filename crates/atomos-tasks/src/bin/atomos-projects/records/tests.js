"use strict";
function test(records,spec) {
    const api=records(spec);
    const eq=(a,b)=>{if(JSON.stringify(a)!==JSON.stringify(b))throw Error("Check failed");};
    function reject(f){try{f();}catch{return;}throw Error("Accepted invalid value");}
    for(const [fields,rows,expected] of spec.tests) {
        eq(api.evaluate(fields,rows),expected);
        api.evaluate(fields,[]);
        const docs=[["First",fields,rows],["Second",fields,[]]];
        eq(api.restore(JSON.stringify(docs)),docs);
        for (const [keys,values] of [[spec.fields,fields],...rows.map(r=>[spec.columns,r])]) {
            keys.forEach(([,type],i)=>eq(api.parse(type,api.format(type,values[i])),values[i]));
        }
    }
    eq(api.move([[1],[2]],0,1),[[2],[1]]);
    reject(()=>api.move([[1]],0,-1));
    reject(()=>api.parse("text"," "));
    reject(()=>api.parse("duration","1:60"));
    reject(()=>api.parse("duration","0:00"));
    reject(()=>api.parse("number","3x"));
    reject(()=>api.restore("null"));
}
if(typeof module!=="undefined") test(require("./records.js"),require("./design.js"));
