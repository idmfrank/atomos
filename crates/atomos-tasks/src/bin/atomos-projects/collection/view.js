"use strict";
const {name,fields,key}=JSON.parse(document.getElementById("profile").textContent);
const el=id=>document.getElementById(id);
const make=(tag,parent,text,cls)=>{
    const n=document.createElement(tag);
    n.textContent=text;
    if(cls)n.className=cls;
    parent.append(n);
    return n;
};
document.title=name;
el("title").textContent=name;
el("facet").setAttribute("aria-label","Filter by "+fields[1]);
const editors=fields.map((field,i)=>{
    const label=make("label",el("fields"),field+(i?"":" *"));
    const input=make(i>1?"textarea":"input",label,"");
    input.maxLength=i?1200:160;
    input.required=!i;
    return input;
});
const all="All · "+fields[1];
let data, selected;
const query=el("query"), facet=el("facet"), dialog=el("editor"), list=el("cards");
function edit(index=-1,row=[]) {
    selected=index;
    el("formTitle").textContent=index<0?"New card":"Edit card";
    el("error").textContent="";
    el("remove").hidden=index<0;
    el("remove").textContent="Remove card";
    editors.forEach((input,i)=>input.value=row[i]??"");
    dialog.showModal(); editors[0].focus();
}
function draw() {
    const entries=data.shown();
    const facets=new Map();
    for(const {row} of entries)if(row[1])facets.set(row[1].toLowerCase(),row[1]);
    const keep=facet.value;
    facet.replaceChildren(new Option(all,""));
    for(const value of [...facets.values()].sort())facet.add(new Option(value,value));
    if([...facets.values()].includes(keep))facet.value=keep;
    const visible=data.shown(query.value,facet.value);
    el("count").textContent=visible.length+" of "+entries.length+(entries.length===1?" card":" cards");
    list.replaceChildren();
    el("clear").hidden=!query.value&&!facet.value;
    el("welcome").hidden=entries.length>0;
    el("noMatch").hidden=!entries.length||visible.length>0;
    for(const {i,row} of visible) {
        const card=make("article",list,"");
        card.className="t"+(i%4);
        const top=make("header",card,"");
        make("span",top,row[1]||"Unfiled","tag");
        const button=make("button",top,"Edit");
        button.setAttribute("aria-label","Edit "+row[0]);
        button.onclick=()=>edit(i,row);
        make("h2",card,row[0]);
        for(let j=2;j<fields.length;j++)if(row[j]){
            make("small",card,fields[j]);
            make("p",card,row[j]);
        }
    }
}
function reset(){query.value="";facet.value="";draw();}
function save(values) {
    try { data.change(selected,values); }
    catch(e) {
        el("error").textContent=e.message==="stale"?"Another window changed your cards. Copy any edits and reload.":e.message==="full"?"This collection holds 500 cards. Remove one to add another.":"Could not save. Check your browser’s local storage and try again.";
        return;
    }
    dialog.close();reset();
}
el("form").onsubmit=e=>{e.preventDefault();if(!editors[0].value.trim()){el("error").textContent="Fill in "+fields[0]+".";editors[0].focus();return;}save(editors.map(e=>e.value));};
el("remove").onclick=()=>{if(el("remove").textContent==="Confirm removal")save(null);else el("remove").textContent="Confirm removal";};
el("cancel").onclick=()=>dialog.close();
el("add").onclick=el("first").onclick=()=>edit();
el("clear").onclick=reset;
query.oninput=facet.onchange=draw;
try {data=library(window.localStorage,key,fields.length);draw();}
catch {el("notice").textContent="Cannot open local data. Check this browser’s storage permissions. No cards were changed.";for(const id of ["add","first","facet","query"])el(id).disabled=true;}
