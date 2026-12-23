"use strict";
{
    const get=id=>document.getElementById(id);
    const api=records(design);
    const key="records/v1/APP_BINDING";
    let rows=[],docs=[],writable=false;
    function notice(text){get("notice").textContent=text;}
    function inputs(def,group) {
        return def.map(([title,type])=>{
            const label=document.createElement("label"),input=document.createElement("input");
            label.textContent=title;
            input.placeholder=type==="duration"?"m:ss":type==="number"?"0":title;
            input.required=true;
            input.maxLength=100;
            label.append(input);
            get(group).insertBefore(label,get(group).lastElementChild);
            return [input,type];
        });
    }
    function values(inputs){
        return inputs.map(([input,type])=>{
            try{return api.parse(type,input.value);}
            catch{input.focus();throw Error("Check the highlighted field. Durations use m:ss.");}
        });
    }
    function refresh() {
        get("name").textContent=get("doc").value;
        let data=null;
        try{data=valuesWithoutFocus();}catch{}
        render(design,api,data,rows,r=>{ rows=r;refresh();notice("Unsaved changes"); });
    }
    function valuesWithoutFocus(){return fields.map(([el,type])=>api.parse(type,el.value));}
    function menu(){
        get("list").replaceChildren(...docs.map(([name],i)=>new Option(name,String(i))));
    }
    function load([name,settings,items]) {
        get("doc").value=name;
        fields.forEach(([el,type],i)=>el.value=settings.length?api.format(type,settings[i]):"");
        rows=items.slice();
        get("entry").reset();
        refresh();
        notice("");
    }
    const fields=inputs(design.fields,"fields"),cols=inputs(design.columns,"entry");
    document.title=get("title").textContent=design.title;
    get("add").textContent="Add "+design.item;
    get("fields").oninput=()=>{refresh();notice("Unsaved changes");};
    get("entry").onsubmit=e=>{
        e.preventDefault();
        try{
            const next=[...rows,values(cols)];
            api.evaluate(values(fields),next);
            rows=next;
            get("entry").reset();
            refresh();
            notice("Unsaved changes");
        }catch(error){notice(error.message);}
    };
    get("save").onclick=()=>{
        try{
            if(!writable)throw Error();
            const name=api.parse("text",get("doc").value);
            const next=docs.filter(d=>d[0]!==name);
            next.push([name,values(fields),rows]);
            const data=JSON.stringify(next);
            api.restore(data);
            localStorage.setItem(key,data);
            docs=next;
            menu();
            get("list").value=String(docs.length-1);
            notice("Saved on this device.");
        } catch {notice("Could not save. Check the name, fields and browser storage.");}
    };
    get("open").onclick=()=>{if(docs.length)load(docs[+get("list").value]);};
    get("new").onclick=()=>load(["",[],[]]);
    get("print").onclick=()=>{
        try{values(fields);refresh();window.print();}
        catch(error){notice(error.message);}
    };
    refresh();
    try{docs=api.restore(localStorage.getItem(key)||"[]");menu();writable=true;}
    catch{notice("Storage unavailable. Existing data has not been overwritten.");}
}
