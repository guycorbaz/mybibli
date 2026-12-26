// feedback-shape.js — what modal.js and mybibli.js share when a request
// fails (story 22-9, #710): the positive shape of a server feedback entry,
// and the generic line's text and dismiss name. Loaded before both.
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

    // The accessible name of a JS-built entry's dismiss button; "" when
    // the bundle is unreadable (the button then keeps its visible text).
    function dismissName() {
        return (bundle().feedback || {}).dismiss_aria || "";
    }

    window.mybibliFeedback = {
        entryOf: entryOf,
        genericErrorText: genericErrorText,
        dismissName: dismissName,
    };
})();
