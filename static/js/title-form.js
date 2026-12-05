// title-form.js — required-field validation, type-specific fields lazy-load,
// cancel button, and Esc-key cancel for the title creation form.
//
// Loaded from base.html and idempotently re-wires after every HTMX swap so
// the form works whether it's present at page load OR inserted later by
// `htmx.ajax("GET", "/catalog/title/new", ...)`.
//
// Pre-CSP this lived as an inline <script> inside templates/components/title_form.html.
// Strict CSP (`script-src 'self'`) requires it to be an external module.
(function () {
    "use strict";

    var REQUIRED_IDS = ["title-field", "media-type-field", "genre-field", "language-field"];

    function isEmpty(el) {
        var v = el.value;
        if (el.tagName === "SELECT") {
            return v === "" || v === "0";
        }
        return v.trim() === "";
    }

    function showError(el) {
        var errP = el.parentElement && el.parentElement.querySelector(".field-error");
        if (!errP) return;
        var msg = el.getAttribute("data-required-error") || "Required";
        errP.textContent = msg;
        errP.classList.remove("hidden");
        el.classList.add("border-red-500");
    }

    function hideError(el) {
        var errP = el.parentElement && el.parentElement.querySelector(".field-error");
        if (!errP) return;
        errP.textContent = "";
        errP.classList.add("hidden");
        el.classList.remove("border-red-500");
    }

    function wireRequiredFields(form) {
        REQUIRED_IDS.forEach(function (id) {
            var el = form.querySelector("#" + id);
            if (!el || el.dataset.wired === "true") return;
            el.dataset.wired = "true";
            el.addEventListener("blur", function () {
                if (isEmpty(el)) showError(el);
            });
            el.addEventListener("input", function () { hideError(el); });
            el.addEventListener("change", function () { hideError(el); });
        });
        // Submit handler is registered ONCE at script load via document-level
        // delegation (see bottom of this module). Doing it here would race
        // with HTMX's own `hx-post` listener (HTMX wins, form submits before
        // our validation runs).
    }

    // Media-type dropdown triggers lazy-load of the type-specific fields
    // fragment via HTMX. Pre-CSP this was an inline onchange. #458:
    // document-level delegation registered ONCE, like the submit guard
    // below — the former per-element wiring ran on `htmx:load`, which
    // HTMX only fires after its settle phase (~20 ms after the swap), so
    // the form was visible-but-unwired for a beat and a change event in
    // that window was silently lost (no request, no type fields).
    document.addEventListener("change", function (e) {
        var sel = e.target;
        if (!sel || sel.id !== "media-type-field") return;
        var fields = document.getElementById("type-specific-fields");
        if (!fields) return;
        if (sel.value && typeof htmx !== "undefined") {
            htmx.ajax("GET", "/catalog/title/fields/" + sel.value, {
                target: "#type-specific-fields",
                swap: "innerHTML",
            });
        } else {
            fields.innerHTML = "";
        }
    });

    // Story 17-4 — a UPC warning (and its "keep as entered" box) is about
    // the code it was shown for: once the librarian changes the field, it no
    // longer applies. Issue #676 — the same for a field refusal's hint. Any
    // `[data-field-slot]` a field names in its `aria-describedby` is emptied
    // when that field changes. Delegated, for every form of the app.
    document.addEventListener("input", function (e) {
        var field = e.target;
        var ids = field && field.getAttribute ? field.getAttribute("aria-describedby") : null;
        if (!ids) return;
        ids.split(/\s+/).forEach(function (id) {
            var slot = id ? document.getElementById(id) : null;
            if (slot && slot.hasAttribute("data-field-slot") && slot.firstChild) slot.innerHTML = "";
        });
    });

    // Story 21-8 (#679 item 1) — a field whose refusal slot holds a hint
    // is marked `aria-invalid="true"`; the mark goes when the slot empties
    // (the field changed, a new request started, the media type changed).
    // Watched with a MutationObserver, so every way a slot fills or empties
    // (HTMX retarget, the handlers below) is covered. Only fields naming a
    // `[data-field-slot]` in their `aria-describedby` are touched.
    function slotHasContent(slot) {
        return slot.children.length > 0 || slot.textContent.trim() !== "";
    }

    function syncInvalid(slot) {
        if (!slot.id) return;
        var invalid = slotHasContent(slot);
        document.querySelectorAll("[aria-describedby]").forEach(function (field) {
            var ids = field.getAttribute("aria-describedby").split(/\s+/);
            if (ids.indexOf(slot.id) === -1) return;
            if (invalid) field.setAttribute("aria-invalid", "true");
            else field.removeAttribute("aria-invalid");
        });
    }

    if (typeof MutationObserver !== "undefined") {
        new MutationObserver(function (records) {
            var seen = [];
            function add(slot) {
                if (slot && seen.indexOf(slot) === -1) seen.push(slot);
            }
            records.forEach(function (r) {
                var node = r.target.nodeType === 1 ? r.target : r.target.parentElement;
                add(node && node.closest ? node.closest("[data-field-slot]") : null);
                // A slot swapped in already filled (a form re-rendered with
                // its refusal) is synced too (review pass 1, L3).
                (r.addedNodes || []).forEach(function (n) {
                    if (n.nodeType !== 1) return;
                    if (n.hasAttribute("data-field-slot")) add(n);
                    n.querySelectorAll("[data-field-slot]").forEach(add);
                });
            });
            seen.forEach(syncInvalid);
        }).observe(document.documentElement, { childList: true, subtree: true, characterData: true });
    }

    function emptySlot(slot) {
        if (slot && slot.hasAttribute("data-field-slot") && slot.firstChild) slot.innerHTML = "";
    }

    // Story 21-8 (#679 item 2) — a form's refusal hints are emptied when its
    // request starts, so the same refusal twice in a row is announced again
    // (identical text swapped into a live region can stay silent). A slot
    // holding a control — the UPC warning's "keep as entered" box, which is
    // part of what the form submits — is kept. Focus is not touched.
    // `htmx:beforeSend`: the request is really leaving (no listener of
    // `htmx:beforeRequest` cancelled it), its values already collected.
    document.addEventListener("htmx:beforeSend", function (e) {
        var elt = e.detail && e.detail.elt;
        if (!elt || elt.tagName !== "FORM") return;
        elt.querySelectorAll("[data-field-slot]").forEach(function (slot) {
            if (!slot.querySelector("input, select, textarea, button")) emptySlot(slot);
        });
    });

    // Story 21-8 (#679 item 3) — a UPC refusal or warning depends on the
    // medium (an ISBN-10 is refused on a book, not on a CD): a change of
    // the form's media type empties the UPC field's slot. Focus stays.
    document.addEventListener("change", function (e) {
        var sel = e.target;
        if (!sel || sel.name !== "media_type" || !sel.form) return;
        var upc = sel.form.querySelector('[name="upc"]');
        var ids = upc ? upc.getAttribute("aria-describedby") : null;
        if (!ids) return;
        ids.split(/\s+/).forEach(function (id) {
            emptySlot(id ? document.getElementById(id) : null);
        });
    });

    function wireCancelButton(form) {
        var btn = form.querySelector("#title-form-cancel");
        if (!btn || btn.dataset.wired === "true") return;
        btn.dataset.wired = "true";
        btn.addEventListener("click", function () {
            var container = document.getElementById("title-form-container");
            if (container) container.innerHTML = "";
            var scan = document.getElementById("scan-field");
            if (scan) scan.focus();
        });
    }

    function init() {
        var container = document.getElementById("title-form-container");
        var form = container && container.querySelector("form");
        if (!form) return;
        wireRequiredFields(form);
        wireCancelButton(form);
    }

    // Document-level delegated submit guard. Registered ONCE, in the
    // capture phase, so it runs before HTMX's `hx-post` listener and can
    // call preventDefault() to block submission when required fields
    // are empty. Capture is essential — bubble-phase handlers race with
    // HTMX and lose under stricter timing.
    document.addEventListener(
        "submit",
        function (e) {
            var form = e.target;
            if (!form || form.id !== "title-create-form") return;
            var hasError = false;
            REQUIRED_IDS.forEach(function (id) {
                var el = form.querySelector("#" + id);
                if (el && isEmpty(el)) {
                    showError(el);
                    hasError = true;
                }
            });
            if (hasError) {
                e.preventDefault();
                e.stopImmediatePropagation();
            }
        },
        true,
    );

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", init);
    } else {
        init();
    }
    // `htmx:load` fires synchronously after content is swapped into the
    // DOM, so per-field blur/input listeners get wired before the user
    // can interact with the freshly-loaded form.
    document.body.addEventListener("htmx:load", init);
})();
