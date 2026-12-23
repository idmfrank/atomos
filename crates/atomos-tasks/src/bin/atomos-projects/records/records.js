"use strict";
// Pure document operations. All external inputs are data, including formulas.
function records(spec) {
    function check(ok) { if (!ok) throw Error("Invalid document or design"); }
    function value(type, v) {
        if (type === "text") {
            check(typeof v === "string" && v.trim().length && v.length <= 100 && !/[\x00-\x1f]/.test(v));
        } else {
            check(Number.isSafeInteger(v) && v <= 1000000 && v >= (type === "duration" ? 1 : 0));
        }
        return v;
    }
    function parse(type, raw) {
        if (type === "text") return value(type,raw.trim());
        if (type === "number") {
            check(/^\d+$/.test(raw));
            return value(type,Number(raw));
        }
        const m = /^(\d+):([0-5]\d)$/.exec(raw);
        check(m);
        return value(type,60*Number(m[1])+Number(m[2]));
    }
    function format(type, n) {
        if (type !== "duration") return String(n);
        return (n<0?"−":"")+Math.floor(Math.abs(n)/60)+":"+String(Math.abs(n)%60).padStart(2,"0");
    }
    function validate(keys, row) {
        check(Array.isArray(row) && row.length === keys.length);
        keys.forEach(([,type],i)=>value(type,row[i]));
    }
    function evaluate(fields,rows) {
        validate(spec.fields,fields);
        check(Array.isArray(rows) && rows.length<=500);
        rows.forEach(row=>validate(spec.columns,row));
        return spec.outputs.map(([, ,formula])=>{
            const stack=[];
            for (const t of formula) {
                let result;
                if (Number.isSafeInteger(t)) result=t;
                else if (t==="count") result=rows.length;
                else if (/^f[0-5]$/.test(t)) result=fields[+t[1]];
                else if (/^sum[0-7]$/.test(t)) {
                    const i=+t[3];
                    check(spec.columns[i] && spec.columns[i][1]!=="text");
                    result=rows.reduce((s,r)=>s+r[i],0);
                } else {
                    check(stack.length>=2 && ["+","-","*"].includes(t));
                    const b=stack.pop(),a=stack.pop();
                    result=t==="+"?a+b:t==="-"?a-b:a*b;
                }
                check(Number.isSafeInteger(result));
                stack.push(result);
            }
            check(stack.length===1);
            return stack[0];
        });
    }
    function move(rows, from, to) {
        check([from,to].every(i=>Number.isInteger(i)&&i>=0&&i<rows.length));
        const next=rows.slice();
        next.splice(to,0,next.splice(from,1)[0]);
        return next;
    }
    function restore(raw) {
        const docs=JSON.parse(raw);
        check(Array.isArray(docs)&&docs.length<=100);
        for(const [name,fields,rows] of docs) {
            value("text",name);
            evaluate(fields,rows);
        }
        return docs;
    }
    return {parse,format,evaluate,move,restore};
}
if(typeof module!=="undefined") module.exports=records;
