// inline-form.js — UX-DR21 InlineForm component (story 8-4).
//
// Powers the Reference Data tab's four CRUD sub-sections (genres, volume
// states, contributor roles, location node types). Pure delegated event
// handlers, CSP-clean (no inline handlers, no inline styles, no globals).
// All server I/O routes through htmx.ajax so the existing CSRF + OOB-swap
// plumbing applies unchanged.
//
// Handlers (matched by `data-action` attributes):
//   - inline-form-add-toggle    → reveal/hide the Add form, focus its input.
//   - inline-form-add-cancel    → close the Add form, reset its input.
//   - inline-form-edit          → swap a row's name <span> for a text input.
//   - inline-form-edit-cancel   → revert the input back to a span (no roundtrip).
//   - inline-form-slot-cancel   → hide a server-rendered edit slot, reset its form
//                                 (story 11-19, proposal line edits; the slot is
//                                 revealed by inline-form-add-toggle).
//
// Delete + loanable-toggle use straight HTMX attributes on the buttons
// themselves (hx-get for the modal, hx-post for the toggle); no JS handler
// needed beyond the framework's own.
(function () {
    "use strict";

    if (window.__mybibliInlineFormWired) return;
    window.__mybibliInlineFormWired = true;

    // Story 8-4 P37 (D6-b): refuse concurrent modal opens. The
    // `#admin-modal-slot` is a single global slot; opening modal B while A
    // is open silently destroyed A's state (incl. typed delete-confirmation
    // text). We block the second request at htmx:beforeRequest level and
    // surface a localized feedback message. Issue #403 — the string comes
    // from the server-rendered #i18n-bundle data island (resolved in the
    // request locale, en/fr/de/it), replacing the hand-synced {en, fr}
    // object that drifted from locales/*.yml. Degrades to "" if the data
    // island is missing/malformed, same contract as session-timeout.js.
    function bundleText(key) {
        try {
            var el = document.getElementById("i18n-bundle");
            var bundle = el ? JSON.parse(el.textContent) : {};
            return (bundle.inline_form || {})[key] || "";
        } catch (e) {
            return "";
        }
    }
    function getModalBusyMessage() {
        return bundleText("modal_busy");
    }
    function modalSlotIsOccupied() {
        var slot = document.getElementById("admin-modal-slot");
        if (!slot) return false;
        // A `<dialog open>` element in the slot indicates an active modal.
        return !!slot.querySelector("dialog[open]");
    }
    // After a successful Add-form submission, auto-close the slot. Without
    // this, the slot stays visible carrying the just-saved name, and a
    // subsequent click on the same "Add ..." toggle button TOGGLES it back
    // to hidden — surprising the admin who expected a fresh open. Listen
    // on the form, not the slot, so we only close on actual successful
    // form submissions (not arbitrary HTMX traffic from the row buttons).
    document.body.addEventListener("htmx:afterRequest", function (evt) {
        var detail = evt.detail || {};
        var elt = detail.elt;
        if (!elt) return;
        // Only react to form elements that target a list inside an Add slot.
        if (elt.tagName !== "FORM") return;
        // A network error, a timeout or an abort carries `detail.error`
        // and neither flag (story 22-9, as modal.js): not a success.
        var requestSucceeded = !detail.failed && detail.successful !== false && !detail.error;
        if (!requestSucceeded) return;
        // The form lives INSIDE the Add slot div. Walk up to find it.
        var slot = elt.closest('[id$="-add"]');
        if (!slot) return;
        if (slot.id.indexOf("admin-ref-") !== 0) return;
        slot.classList.add("hidden");
        var nameInput = slot.querySelector('input[name="name"]');
        if (nameInput) nameInput.value = "";
    }, false);

    document.body.addEventListener("htmx:beforeRequest", function (evt) {
        var elt = evt.detail && evt.detail.elt;
        if (!elt || !elt.getAttribute) return;
        if (elt.getAttribute("hx-target") !== "#admin-modal-slot") return;
        if (!modalSlotIsOccupied()) return;
        evt.preventDefault();
        var fbList = document.getElementById("feedback-list");
        if (!fbList) return;
        var entry = document.createElement("div");
        entry.className = "feedback-entry p-3 border-l-4 border-amber-500 bg-amber-50 dark:bg-amber-900/20 rounded-r";
        entry.setAttribute("role", "status");
        entry.setAttribute("data-feedback-variant", "warning");
        var msg = document.createElement("p");
        msg.className = "text-stone-700 dark:text-stone-300";
        msg.textContent = getModalBusyMessage();
        entry.appendChild(msg);
        fbList.appendChild(entry);
        setTimeout(function () {
            if (entry.parentNode) entry.parentNode.removeChild(entry);
        }, 5000);
    }, false);

    document.body.addEventListener("click", function (evt) {
        var target = evt.target;
        if (!target) return;

        var action = target.getAttribute && target.getAttribute("data-action");
        if (!action) {
            // Allow event delegation from a child icon by walking up until we
            // hit an element carrying data-action (or until we leave the body).
            var node = target;
            while (node && node !== document.body) {
                if (node.getAttribute && node.getAttribute("data-action")) {
                    target = node;
                    action = node.getAttribute("data-action");
                    break;
                }
                node = node.parentElement;
            }
        }
        if (!action) return;

        if (action === "inline-form-add-toggle") {
            evt.preventDefault();
            var slot = document.getElementById(target.getAttribute("data-slot"));
            if (!slot) return;
            slot.classList.toggle("hidden");
            var open = !slot.classList.contains("hidden");
            if (target.hasAttribute("aria-expanded")) {
                target.setAttribute("aria-expanded", open ? "true" : "false");
            }
            if (open) {
                // Story 11-19: a slot without a text input (number fields,
                // a textarea) focuses its first field instead.
                var input = slot.querySelector('input[type="text"], input:not([type])') ||
                    slot.querySelector('input:not([type="hidden"]), select, textarea');
                if (input) input.focus();
            }
            return;
        }

        if (action === "inline-form-add-cancel") {
            evt.preventDefault();
            var slotId = target.getAttribute("data-slot");
            var addSlot = slotId ? document.getElementById(slotId) : null;
            if (!addSlot) return;
            var nameInput = addSlot.querySelector('input[name="name"]');
            if (nameInput) nameInput.value = "";
            addSlot.classList.add("hidden");
            return;
        }

        // Story 11-19: close a server-rendered edit slot and put its form
        // back to the values it was rendered with (no field cleared by
        // name — the slot may hold several fields).
        if (action === "inline-form-slot-cancel") {
            evt.preventDefault();
            var editSlot = document.getElementById(target.getAttribute("data-slot"));
            if (!editSlot) return;
            var editForm = editSlot.querySelector("form");
            if (editForm) editForm.reset();
            editSlot.classList.add("hidden");
            var trigger = document.querySelector(
                '[data-action="inline-form-add-toggle"][data-slot="' + cssEscape(editSlot.id) + '"]'
            );
            if (trigger) {
                trigger.setAttribute("aria-expanded", "false");
                trigger.focus();
            }
            return;
        }

        if (action === "inline-form-edit") {
            evt.preventDefault();
            startInlineEdit(target);
            return;
        }

        if (action === "inline-form-edit-cancel") {
            evt.preventDefault();
            var rowId = target.getAttribute("data-row-id");
            if (rowId) cancelInlineEdit(document.getElementById(rowId));
            return;
        }

        if (action === "admin-modal-close") {
            evt.preventDefault();
            var slot = document.getElementById("admin-modal-slot");
            if (slot) slot.innerHTML = "";
            return;
        }

        if (action === "admin-modal-close-revert-row") {
            evt.preventDefault();
            // Story 8-4 P14: close modal AFTER the revert HTMX call resolves
            // (or rejects) so the user does not see the row in its flicker
            // state during the refetch. Disable the button while in-flight to
            // prevent double-clicks. If the revert fails, still close the
            // modal so the user is not stranded.
            var revertTarget = target.getAttribute("data-row-revert-target");
            var revertEndpoint = target.getAttribute("data-row-revert-endpoint");
            var slot2 = document.getElementById("admin-modal-slot");
            var closeModal = function () {
                if (slot2) slot2.innerHTML = "";
            };
            if (revertEndpoint && revertTarget && window.htmx) {
                target.disabled = true;
                var p = window.htmx.ajax("GET", revertEndpoint, {
                    target: revertTarget,
                    swap: "outerHTML",
                });
                if (p && typeof p.then === "function") {
                    p.then(closeModal, closeModal);
                } else {
                    closeModal();
                }
            } else {
                closeModal();
            }
            return;
        }
    }, false);

    // Story 8-4 P15: <dialog open aria-modal="true"> does NOT trap Escape
    // automatically (only <dialog>.showModal() does). Add a document-level
    // listener so Escape closes the active admin modal — and, when the
    // close button carries a `revert-row` data-action, triggers the
    // associated revert by synthesizing a click instead of duplicating the
    // close-with-revert logic here.
    document.body.addEventListener("keydown", function (evt) {
        if (evt.key !== "Escape") return;
        var slot = document.getElementById("admin-modal-slot");
        if (!slot) return;
        var dialog = slot.querySelector("dialog[open]");
        if (!dialog) return;
        var closeBtn = dialog.querySelector(
            '[data-action="admin-modal-close-revert-row"], [data-action="admin-modal-close"]'
        );
        if (closeBtn) {
            evt.preventDefault();
            closeBtn.click();
        } else {
            evt.preventDefault();
            slot.innerHTML = "";
        }
    }, false);

    // Story 8-4 P22: WAI-ARIA contract for `role="button"` requires BOTH
    // Enter AND Space to activate. Without Space, the row span is keyboard-
    // unreachable for users following the standard "tab to focus, Space to
    // activate" pattern.
    document.body.addEventListener("keydown", function (evt) {
        var t = evt.target;
        if (!t || !t.getAttribute) return;
        var action = t.getAttribute("data-action");
        if (action === "inline-form-edit" && (evt.key === "Enter" || evt.key === " ")) {
            evt.preventDefault();
            startInlineEdit(t);
        }
    }, false);

    function startInlineEdit(span) {
        if (!span) return;
        if (span.dataset.editing === "1") return;
        // Story 8-4 P8: guard against detached / re-swapped DOM. If the row
        // was OOB-replaced (e.g., after a successful rename) but our click
        // handler still has a stale reference to the old span, calling
        // span.parentNode.insertBefore() below would throw. Bail out
        // silently — the user can click again on the new row.
        if (!span.parentNode || !span.isConnected) return;
        var rowId = span.getAttribute("data-row-id");
        var endpoint = span.getAttribute("data-rename-endpoint");
        var version = span.getAttribute("data-version");
        var currentName = span.textContent || "";
        if (!rowId || !endpoint || version === null) return;

        span.dataset.editing = "1";

        var form = document.createElement("form");
        form.setAttribute("data-inline-edit-form", rowId);
        form.className = "flex gap-2 items-center";

        var input = document.createElement("input");
        input.type = "text";
        input.name = "name";
        input.value = currentName.trim();
        input.required = true;
        input.maxLength = 255;
        input.className = "px-2 py-1 border border-stone-300 dark:border-stone-700 rounded-md dark:bg-stone-800";
        form.appendChild(input);

        var versionInput = document.createElement("input");
        versionInput.type = "hidden";
        versionInput.name = "version";
        versionInput.value = version;
        form.appendChild(versionInput);

        // CSRF token from the meta tag — same idiom as csrf.js.
        var meta = document.querySelector('meta[name="csrf-token"]');
        var csrfInput = document.createElement("input");
        csrfInput.type = "hidden";
        csrfInput.name = "_csrf_token";
        csrfInput.value = meta ? (meta.getAttribute("content") || "") : "";
        form.appendChild(csrfInput);

        var saveBtn = document.createElement("button");
        saveBtn.type = "submit";
        saveBtn.className = "px-2 py-1 bg-blue-600 text-white rounded-md text-sm";
        saveBtn.textContent = bundleText("save");
        form.appendChild(saveBtn);

        var cancelBtn = document.createElement("button");
        cancelBtn.type = "button";
        cancelBtn.setAttribute("data-action", "inline-form-edit-cancel");
        cancelBtn.setAttribute("data-row-id", rowId);
        cancelBtn.className = "px-2 py-1 bg-stone-300 dark:bg-stone-700 rounded-md text-sm";
        cancelBtn.textContent = bundleText("cancel");
        form.appendChild(cancelBtn);

        // Stash original markup so cancel can restore it.
        span.dataset.originalText = currentName;
        span.style.display = "none";
        span.parentNode.insertBefore(form, span.nextSibling);

        input.focus();
        input.select();

        input.addEventListener("keydown", function (e) {
            if (e.key === "Escape") {
                e.preventDefault();
                cancelInlineEdit(span);
            }
        });

        form.addEventListener("submit", function (e) {
            e.preventDefault();
            if (!window.htmx) return;
            window.htmx.ajax("POST", endpoint, {
                source: form,
                target: "#" + rowId,
                swap: "outerHTML",
                values: {
                    name: input.value,
                    version: version,
                    _csrf_token: csrfInput.value,
                },
            });
        });
    }

    function cancelInlineEdit(span) {
        if (!span) return;
        var rowId = span.getAttribute("data-row-id");
        var form = document.querySelector('[data-inline-edit-form="' + cssEscape(rowId) + '"]');
        if (form && form.parentNode) form.parentNode.removeChild(form);
        span.style.display = "";
        delete span.dataset.editing;
    }

    // Story 8-4 P7: prefer the standard CSS.escape (widely supported since
    // 2017 — Chrome 46, Firefox 31, Safari 10). Falls back to a hand-rolled
    // escape only on legacy browsers where CSS.escape is missing. The old
    // hand-rolled escape produced invalid backslash sequences for hyphens
    // and was a foot-gun for any future ID scheme drift.
    function cssEscape(value) {
        if (!value) return "";
        if (typeof CSS !== "undefined" && typeof CSS.escape === "function") {
            return CSS.escape(value);
        }
        return String(value).replace(/[^a-zA-Z0-9_-]/g, function (ch) {
            return "\\" + ch;
        });
    }

    // polish-1 AC3: promote declarative `<dialog open>` to native top-layer
    // modal for fragments mounting into `#admin-modal-slot` (legacy
    // ref-data delete + loanable-warning fragments from story 8-4 that
    // stay on Pattern B per the spec). Symmetric to modal.js's promotion
    // for `#modal-slot`. Fixes issue #65 for ref-data modals.
    function promoteAdminModal() {
        var slot = document.getElementById("admin-modal-slot");
        if (!slot) return;
        var dialog = slot.querySelector("dialog[open]");
        if (!dialog || dialog.matches(":modal")) return;
        // removeAttribute("open") is a synchronous attribute change with no
        // events fired — unlike dialog.close() which would dispatch a
        // `close` event. The dialog goes from declarative-open → no-open →
        // modal-open atomically.
        dialog.removeAttribute("open");
        try { dialog.showModal(); } catch (_) { /* ignore — fall back */ }
        if (!dialog.hasAttribute("open")) {
            dialog.setAttribute("open", "");
        }
    }
    function watchAdminModalSlot() {
        var slot = document.getElementById("admin-modal-slot");
        if (!slot || typeof MutationObserver !== "function") return;
        var observer = new MutationObserver(promoteAdminModal);
        observer.observe(slot, { childList: true, subtree: true });
        // Initial check in case a dialog was already in the slot.
        promoteAdminModal();
    }
    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", watchAdminModalSlot);
    } else {
        watchAdminModalSlot();
    }

    // polish-1 P1: track whether a recently in-flight HTMX request
    // originated from `#admin-modal-slot`. Used by the modal-close
    // listener below to scope the close to OUR slot — without this,
    // a Pattern A trash success would empty `#admin-modal-slot.innerHTML`
    // and destroy any open ref-data modal (cross-slot coupling).
    var lastRequestFromAdminSlot = null;
    document.body.addEventListener("htmx:beforeRequest", function (evt) {
        var detail = evt.detail || {};
        var slot = document.getElementById("admin-modal-slot");
        if (slot && detail.elt && slot.contains(detail.elt)) {
            // Forgotten when the request ends (story 23-10, #802), as modal.js.
            var request = { xhr: detail.xhr, elt: detail.elt };
            lastRequestFromAdminSlot = request;
            request.xhr.addEventListener("loadend", function () {
                if (lastRequestFromAdminSlot === request) lastRequestFromAdminSlot = null;
            });
        }
    }, false);

    // polish-1 AC2: server-driven modal close via `HX-Trigger: modal-close`.
    // Same event-name as modal.js's listener, but this handler targets
    // `#admin-modal-slot`. Broadcast on document.body. polish-1 P1: only
    // close when the recently-finished request originated from THIS slot
    // (cross-slot guard — Pattern A's modal-close doesn't nuke an open
    // Pattern B modal and vice versa).
    document.body.addEventListener("modal-close", function () {
        // As modal.js: only for the modal that asked, never the next one.
        var last = lastRequestFromAdminSlot;
        if (!last || last.xhr.readyState !== 4) return;
        lastRequestFromAdminSlot = null;
        var slot = document.getElementById("admin-modal-slot");
        if (slot && slot.contains(last.elt)) slot.innerHTML = "";
    }, false);

    // polish-1 P8 (decision D1): close any open ref-data modal when the
    // server signals CSRF rejection — symmetric with modal.js so the
    // user always sees the "Session expired" FeedbackEntry in
    // `#feedback-list` rather than a frozen modal masking it.
    document.body.addEventListener("csrf-rejected", function () {
        var slot = document.getElementById("admin-modal-slot");
        if (slot) slot.innerHTML = "";
    }, false);
})();
