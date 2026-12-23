"use strict";
const assert = require("node:assert/strict");
const create = require("./ledger.js");
const show = require("./ui.js");
const store = new Map();
const memory = {getItem:k => store.get(k) ?? null, setItem:(k,v) => store.set(k,v)};
const first = {amount:"0.10", date:"2024-02-29", category:"Food", note:"Lunch"};
let book = create(memory, "fixture");
for (const amount of ["0", "-1", "2.123", "1e3", "0.00", "123456789", ""]) {
    assert.throws(() => book.add({...first,amount},"EUR"));
}
for (const date of ["2023-02-29", "2024-04-31", "2024-13-01", ""]) {
    assert.throws(() => book.add({...first,date},"EUR"));
}
assert.throws(() => book.add({...first,category:" "},"EUR"));
assert.equal(store.size,0);
const stale = book;
book = book.add(first,"EUR");
assert.equal(book.month("2024-02").rows[0].note,"Lunch");
assert.throws(() => stale.add(first,"EUR"));
assert.throws(() => book.add(first,"USD"));
assert(book.categories.includes("Food"));
book = book.add({...first,amount:"0.20"},"EUR");
book = book.add({...first,amount:"1.05",category:"Dance"},"EUR");
book = book.add({...first,date:"2024-03-01",amount:"52"},"EUR");
book = create(memory,"fixture");
assert.equal(book.currency,"EUR");
assert(book.categories.includes("Dance"));
const report = book.month("2024-02");
assert.equal(report.rows.length,3);
assert.equal(report.sum,135);
assert.deepEqual([...report.totals],[["Food",30],["Dance",105]]);
assert.equal(book.month("2024-03").sum,5200);
assert.equal(book.month("2025-02").sum,0);
assert.throws(() => create({getItem:() => "bad"},"bad"));
assert.throws(() => create({...memory,setItem:() => {throw Error();}},"fixture").add(first,"EUR"));
assert.equal(create(memory,"fixture").count,4);

function element() {
    return {value:"",children:[],append(child){this.children.push(child);},
        replaceChildren(...items){this.children=items;}};
}
const fields = new Map();
function field(id) {
    if (!fields.has(id)) fields.set(id,element());
    return fields.get(id);
}
const doc = {getElementById:field,createElement:element};
show(doc,()=>memory,create);
field("amount").value = "7.30";
field("day").value = first.date;
field("category").value = "Art";
field("note").value = "<b>Paper</b>";
field("expense").onsubmit({preventDefault(){}});
assert.equal(field("total").textContent,"USD 7.30");
fields.clear();
show(doc,()=>memory,create);
field("month").value = "2024-02";
field("month").onchange();
assert.equal(field("items").children[0].children[2].textContent,"<b>Paper</b>");
assert.equal(field("groups").children[0].textContent,"Art · USD 7.30");
assert(field("categories").children.some(item => item.textContent === "Art"));
show(doc,()=>{throw Error();},create);
assert(field("save").disabled);
