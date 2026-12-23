"use strict";
// Money is stored in minor units, never accumulated as floating point amounts.
function ledger(storage, key) {
    const initial = ["Food", "Home", "Transport", "Other"];
    function valid(ok) {
        if (!ok) throw Error("Check amount, date, category and description.");
    }
    function entry({date, amount, category, note = ""}) {
        valid(typeof date === "string" && /^[1-9]\d{3}-\d\d-\d\d$/.test(date));
        const day = new Date(date + "T00:00:00Z");
        valid(Number.isFinite(day.valueOf()) && day.toISOString().startsWith(date));
        valid(typeof amount === "string" && /^\d{1,8}(\.\d{1,2})?$/.test(amount));
        const [units, fraction = ""] = amount.split(".");
        const cents = Number(units) * 100 + Number(fraction.padEnd(2, "0"));
        valid(cents > 0 && typeof category === "string" && category.trim().length &&
              category.length <= 48 && typeof note === "string" && note.length <= 200);
        return {date, amount, category:category.trim(), note:note.trim(), cents};
    }
    const raw = storage.getItem(key);
    const data = raw === null ? {currency:"USD", items:[]} : JSON.parse(raw);
    valid(typeof data.currency === "string" && /^[A-Z]{3}$/.test(data.currency));
    valid(Array.isArray(data.items) && data.items.length <= 10000);
    const items = data.items.map(entry);
    function month(period) {
        const rows = items.filter(e => e.date.slice(0,7) === period);
        const totals = new Map();
        let sum = 0;
        for (const row of rows) {
            sum += row.cents;
            totals.set(row.category, (totals.get(row.category) || 0) + row.cents);
        }
        return {rows, totals, sum};
    }
    function add(fields, currency) {
        const row = entry(fields);
        valid(/^[A-Z]{3}$/.test(currency) && (!items.length || currency === data.currency));
        if (items.length >= 10000) throw Error("Expense limit reached.");
        if (storage.getItem(key) !== raw) throw Error("Reload before adding another expense.");
        storage.setItem(key, JSON.stringify({currency, items:[...items, row]}));
        return ledger(storage, key);
    }
    return {month, add, currency:data.currency, count:items.length,
            categories:[...new Set([...initial, ...items.map(e => e.category)])]};
}
if (typeof module !== "undefined") module.exports = ledger;
