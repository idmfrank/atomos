// Pure collection operations. Browser storage is the only I/O.
function library(storage, key, width) {
    const valid = row => Array.isArray(row) && row.length === width &&
        row.every((s,i)=>typeof s === "string" && s.length <= (i ? 1200 : 160)) && !!row[0].trim();
    let saved = storage.getItem(key);
    let rows = saved === null ? [] : JSON.parse(saved);
    if (!Array.isArray(rows) || rows.length > 500 || !rows.every(valid)) throw Error("invalid data");
    const clean = s => s.trim().toLowerCase();
    const shown = (term="",facet="") => rows.map((row,i)=>({row:row.slice(),i})).filter(({row})=>
        (!facet || clean(row[1])===clean(facet)) && row.some(s=>clean(s).includes(clean(term))));
    function change(index, values) {
        if (!Number.isInteger(index) || index < -1 || index >= rows.length) throw Error("missing");
        if (storage.getItem(key) !== saved) throw Error("stale");
        const copy=rows.slice();
        if (values===null && index>=0) copy.splice(index,1);
        else {
            if (!valid(values)) throw Error("invalid");
            if (index<0 && rows.length===500) throw Error("full");
            const entry=values.map(s=>s.trim());
            if (index<0) copy.unshift(entry);
            else copy[index]=entry;
        }
        const next=JSON.stringify(copy);
        storage.setItem(key,next);
        rows=copy;
        saved=next;
    }
    return {shown,change};
}
