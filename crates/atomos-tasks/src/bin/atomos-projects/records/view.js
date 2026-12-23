"use strict";
function render(spec,api,fields,rows,change) {
    const get=id=>document.getElementById(id);
    function put(container,tag,text,hidden=false) {
        const e=document.createElement(tag);
        e.textContent=text;
        if(hidden)e.className="screen";
        container.append(e);
        return e;
    }
    get("head").replaceChildren();
    const h=put(get("head"),"tr","");
    put(h,"th","#");
    spec.columns.forEach(([label],i)=>put(h,"th",label,!spec.print.includes(i)));
    put(h,"th","Edit",true);
    get("body").replaceChildren();
    rows.forEach((row,i)=>{
        const tr=put(get("body"),"tr","");
        put(tr,"td",String(i+1));
        row.forEach((v,j)=>put(tr,"td",api.format(spec.columns[j][1],v),!spec.print.includes(j)));
        const tools=put(tr,"td","",true);
        for(const [label,delta] of [["Up",-1],["Down",1],["Remove",0]]) {
            const button=put(tools,"button",label);
            button.disabled=i+delta<0||i+delta>=rows.length;
            button.onclick=()=>change(delta?api.move(rows,i,i+delta):rows.filter((_,j)=>j!==i));
        }
    });
    const panel=get("metrics");
    panel.replaceChildren();
    if(!fields)return;
    api.evaluate(fields,rows).forEach((value,i)=>{
        const [label,type,,warning]=spec.outputs[i];
        const alert=value<0 && warning;
        const card=put(panel,"div",alert||label,!spec.totals.includes(i));
        if(alert)card.className+=" warn";
        put(card,"strong",api.format(type,alert?-value:value));
    });
}
if(typeof module!=="undefined")module.exports=render;
