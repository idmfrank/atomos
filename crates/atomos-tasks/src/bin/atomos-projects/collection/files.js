// A versioned document, independent of the browser's storage profile.
// Only the user can supply a file handle. No paths or code come from the file.
function cardFile(key,fields) {
    const limit=20000000;
    function encode(rows) {
        const text=JSON.stringify({format:"collection-v1",key,fields,rows});
        if(new TextEncoder().encode(text).length>limit)throw Error("size");
        return text;
    }
    function decode(text) {
        const doc=JSON.parse(text);
        if(!Array.isArray(doc?.rows)||encode(doc.rows)!==text)throw Error("format");
        // Apply the original field, row count and size constraints too.
        const raw=JSON.stringify(doc.rows);
        return library({getItem:()=>raw},"",fields.length);
    }
    async function read(handle) {
        const file=await handle.getFile();
        if(file.size>limit)throw Error("size");
        return new TextDecoder("utf-8",{fatal:true,ignoreBOM:true}).decode(await file.arrayBuffer());
    }
    async function write(handle,before,next) {
        const writer=await handle.createWritable({mode:"exclusive"});
        try {
            if(await read(handle)!==before)throw Error("stale");
            await writer.write(next);
            await writer.close();
        } catch(error) {
            try {await writer.abort();} catch {}
            throw error;
        }
        if(await read(handle)!==next)throw Error("verify");
    }
    function open(text,handle) {
        let model=decode(text);
        return {
            handle,
            shown:(...args)=>model.shown(...args),
            contents:()=>text,
            async change(index,values) {
                let rows=JSON.stringify(model.shown().map(item=>item.row));
                const copy=library({getItem:()=>rows,setItem:(_,s)=>{rows=s;}},"",fields.length);
                copy.change(index,values);
                const next=encode(JSON.parse(rows));
                const checked=decode(next);
                if(handle)await write(handle,text,next);
                text=next;
                model=checked;
            }
        };
    }
    return {
        blank:()=>open(encode([])),
        fromRows:rows=>open(encode(rows)),
        load:async handle=>open(await read(handle),handle),
        importCopy:async file=>open(await read({getFile:()=>file})),
        async create(handle,document) {
            const text=document.contents();
            await write(handle,"",text);
            return open(text,handle);
        }
    };
}
