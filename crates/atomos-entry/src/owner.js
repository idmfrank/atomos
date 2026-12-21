"use strict";
const form = document.querySelector("form");
const field = id => document.getElementById(id);
const secret = field("secret");
let csrf = "";
let busy = false;
let conversation;
const scope = field("timeline") ? "offline" : "entry";

function display(message, state) {
    field("message").textContent = message;
    form.hidden = state !== "login";
    field("signed").hidden = state !== "signed";
    field("refresh").hidden = state !== "unknown";
}

async function exchange(action) {
    if (busy) return;
    busy = true;
    const headers = {"X-AtomOS-Project": scope};
    const options = {method: action === "session" ? "GET" : "POST",
        headers, cache: "no-store", credentials: "same-origin", redirect: "error"};
    try {
        document.querySelectorAll("button:not(#chat button)").forEach(b => b.disabled = true);
        if (action === "login") {
            headers["X-AtomOS-User"] = field("account").value;
            headers["Content-Type"] = "application/octet-stream";
            options.body = new TextEncoder().encode(secret.value);
            secret.value = "";
        }
        if (action === "logout") headers["X-AtomOS-CSRF"] = csrf;
        conversation?.clear();
        csrf = "";
        const reply = await fetch("/" + action, options);
        if (reply.status === 403) {
            display(action === "login" ? "Sign-in failed. Check your details or try again later."
                : "Sign in with the Linux account on this server.", "login");
        } else if (reply.ok && action === "logout") {
            display("You’re signed out.", "login");
        } else if (reply.ok && /^[a-f0-9]{64}$/.test(csrf = await reply.text())) {
            display("You’re signed in with your Linux account.", "signed");
        } else {
            throw new Error();
        }
    } catch {
        csrf = "";
        display("Session status unknown. Check again before signing in.", "unknown");
    } finally {
        if (options.body) options.body.fill(0);
        secret.value = "";
        busy = false;
        document.querySelectorAll("button:not(#chat button)").forEach(b => b.disabled = false);
        if (csrf && !field("signed").hidden) conversation?.latest();
    }
}

form.addEventListener("submit", event => {
    event.preventDefault();
    exchange("login");
});
field("logout").onclick = () => exchange("logout");
field("refresh").onclick = () => exchange("session");
window.addEventListener("pageshow", () => exchange("session"));
