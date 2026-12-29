// feedback-shape.js — what the other scripts share about feedback entries
// (story 22-9, #710; #701): the positive shape of a server entry, the entry
// a script shows by itself, and the generic line's text. Loaded before them.
// Strings come from the #i18n-bundle data island (request locale); no
// English text lives here. CSP-clean.
(function () {
    "use strict";

    if (window.mybibliFeedback) return;

    function bundle() {
        try {
            var el = document.getElementById("i18n-bundle");
            return el ? JSON.parse(el.textContent) : {};
        } catch (_) {
            return {};
        }
    }

    // Positive shape only: `body` is exactly one element, and that element
    // is a `.feedback-entry` (what `AppError` and `feedback_html` answer).
    // Returns the parsed element; null for anything else — a proxy's error
    // page, plain text, several elements, an empty body.
    function entryOf(body) {
        var text = typeof body === "string" ? body.trim() : "";
        if (!text) return null;
        var tpl = document.createElement("template");
        tpl.innerHTML = text;
        var content = tpl.content;
        var el = content.firstElementChild;
        if (content.childElementCount !== 1 || !el || !el.classList.contains("feedback-entry")) return null;
        // Text beside the element is not the shape either.
        for (var node = content.firstChild; node; node = node.nextSibling) {
            if (node.nodeType === 3 && node.textContent.trim() !== "") return null;
        }
        return el;
    }

    // The localized "Server error (N) — please try again." line. Without a
    // readable bundle (no page ships that way): the status alone. No status
    // means no answer at all (network error, timeout, abort): its own text,
    // "(0)" says nothing to a reader (story 23-10, #805).
    function genericErrorText(status) {
        if (!status) return (bundle().errors || {}).no_answer || "";
        var shown = String(status);
        var template = (bundle().errors || {}).server_error_retry || "";
        return template ? template.replace("%{status}", shown) : shown;
    }

    // An entry the browser shows by itself (#701): a copy of the server's own
    // markup (`variant` "error" or "warning"), with `message` as plain text.
    // Without a readable bundle: the text alone.
    function entry(variant, message) {
        var el = entryOf((bundle().feedback || {})[variant]);
        var text = el && el.querySelector("[data-feedback-message]");
        if (!text) {
            el = document.createElement("div");
            el.className = "feedback-entry";
            el.setAttribute("role", "status");
            el.setAttribute("data-feedback-variant", variant);
            text = el;
        }
        text.textContent = message;
        return el;
    }

    window.mybibliFeedback = {
        entryOf: entryOf,
        genericErrorText: genericErrorText,
        entry: entry,
    };
})();
