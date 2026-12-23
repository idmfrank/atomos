"use strict";
function mount(doc, storage, create) {
    const field = id => doc.getElementById(id);
    const status = field("status");
    const form = field("expense");
    const month = field("month");
    const currency = field("currency");
    const today = new Date();
    const pad = n => String(n).padStart(2,"0");
    month.value = today.getFullYear() + "-" + pad(today.getMonth()+1);
    field("day").value = month.value + "-" + pad(today.getDate());
    let book;
    function node(tag, value) {
        const el = doc.createElement(tag);
        el.textContent = value;
        return el;
    }
    function draw() {
        const report = book.month(month.value);
        const money = n => book.currency + " " + Math.floor(n/100) + "." + pad(n%100);
        currency.value = book.currency;
        currency.disabled = book.count > 0;
        field("categories").replaceChildren(...book.categories.map(c => node("option", c)));
        field("total").textContent = money(report.sum);
        field("groups").replaceChildren(...Array.from(report.totals, ([name, sum]) =>
            node("li", name + " · " + money(sum))));
        field("items").replaceChildren(...report.rows.slice().reverse().map(row => {
            const tr = doc.createElement("tr");
            for (const v of [row.date, row.category, row.note, money(row.cents)])
                tr.append(node("td", v));
            return tr;
        }));
    }
    try {
        book = create(storage(), "expense-ledger-v1");
    } catch {
        status.textContent = "Cannot read this browser’s data. Saving is disabled.";
        field("save").disabled = true;
        return;
    }
    draw();
    month.onchange = draw;
    form.onsubmit = event => {
        event.preventDefault();
        const date = field("day").value;
        try {
            book = book.add({date, amount:field("amount").value,
                category:field("category").value, note:field("note").value},
                currency.value.trim().toUpperCase());
        } catch (error) {
            status.textContent = "Could not confirm save. " + error.message;
            return;
        }
        field("amount").value = field("note").value = "";
        month.value = date.slice(0,7);
        draw();
        status.textContent = "Saved in this browser.";
    };
}
if (typeof module !== "undefined") module.exports = mount;
else mount(document, () => window.localStorage, ledger);
