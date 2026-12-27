// search-session.js — the JSON lookup behind the "type part of a name"
// fields (story 23-10, #796): autocomplete.js (series, contributor) and
// loan-borrower-search.js. Loaded before both.
//
// These addresses redirect only when nobody is logged in any more. The
// redirect is not followed (the login page is no answer to a search, and
// asking for it would open a new anonymous session): the field says so
// under its list, with a link that comes back to this page after login.
// The message leaves with the next search that gets an answer. Strings
// come from the #i18n-bundle data island. CSP-clean.
(function () {
    "use strict";

    if (window.mybibliSearch) return;

    function errors() {
        try {
            return JSON.parse(document.getElementById("i18n-bundle").textContent).errors || {};
        } catch (_) {
            return {};
        }
    }

    function messageId(input) {
        return input.id + "-session-expired";
    }

    // Add `id` to, or take it out of, the field's aria-describedby.
    function describe(input, id, on) {
        var ids = (input.getAttribute("aria-describedby") || "").split(/\s+/)
            .filter(function (known) { return known && known !== id; });
        if (on) ids.push(id);
        if (ids.length) input.setAttribute("aria-describedby", ids.join(" "));
        else input.removeAttribute("aria-describedby");
    }

    function clear(input) {
        var shown = document.getElementById(messageId(input));
        if (shown) shown.remove();
        describe(input, messageId(input), false);
    }

    function show(input, list) {
        // Said once: typing on does not announce it again.
        if (document.getElementById(messageId(input))) return;
        var texts = errors();
        var line = document.createElement("p");
        line.id = messageId(input);
        line.setAttribute("role", "alert");
        line.className = "mt-1 text-xs text-red-600 dark:text-red-400";
        var link = document.createElement("a");
        link.href = "/login?next=" + encodeURIComponent(location.pathname + location.search);
        link.className = "underline font-medium";
        link.textContent = texts.log_in_again || "";
        list.insertAdjacentElement("afterend", line);
        // Filled once in the page, so the alert is announced.
        line.append((texts.search_session_expired || "") + " ", link);
        describe(input, line.id, true);
    }

    // Resolves to the parsed answer, or to null when the session expired
    // (the message is then shown); rejects on any other failure. Only the
    // field's newest search shows or removes the message: a late answer
    // says nothing about the session of now.
    var newest = new WeakMap();
    function json(url, input, list) {
        var seq = (newest.get(input) || 0) + 1;
        newest.set(input, seq);
        return fetch(url, {
            headers: { "Accept": "application/json" },
            credentials: "same-origin",
            redirect: "manual",
        }).then(function (r) {
            if (r.type === "opaqueredirect") {
                if (newest.get(input) === seq) show(input, list);
                return null;
            }
            if (!r.ok) throw new Error("search " + r.status);
            if (newest.get(input) === seq) clear(input);
            return r.json();
        });
    }

    window.mybibliSearch = { json: json, describe: describe };
})();
