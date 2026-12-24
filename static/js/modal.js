// modal.js — UX-DR8 Modal focus-trap + lifecycle (story 9-10).
// Watches `#modal-slot` for `<dialog open>` swaps; installs Tab/Shift+Tab
// cycle, Escape/Cancel/backdrop close, background tabindex sweep (NOT
// aria-hidden — Chrome warning), aria-expanded toggle on the trigger,
// focus restoration. Scanner-guard.js (story 7-5) handles keystroke routing
// via the same `<dialog open aria-modal="true">` shape — the two modules
// cooperate via DOM, never call each other. CSP-clean.
(function () {
    "use strict";

    if (window.__mybibliModalWired) return;
    window.__mybibliModalWired = true;

    var SLOT_ID = "modal-slot";
    var FOCUSABLE_SELECTOR = [
        'a[href]:not([tabindex="-1"])',
        "button:not([disabled])",
        'input:not([disabled]):not([type="hidden"])',
        "select:not([disabled])",
        "textarea:not([disabled])",
        '[tabindex]:not([tabindex="-1"])',
    ].join(", ");

    var state = null; // { dialog, restoredTabindexes, triggerEl, onKeydown, onClick }

    function getSlot() { return document.getElementById(SLOT_ID); }

    function focusableInside(dialog) {
        return Array.prototype.slice
            .call(dialog.querySelectorAll(FOCUSABLE_SELECTOR))
            .filter(function (el) { return el.offsetParent !== null; });
    }

    function findInitialFocus(dialog) {
        var preferred = dialog.querySelector("[data-modal-default-focus]");
        if (preferred && !preferred.disabled) return preferred;
        var fallback = focusableInside(dialog)[0];
        if (fallback && typeof console !== "undefined" && console.warn) {
            console.warn("modal.js: dialog missing [data-modal-default-focus]; using first focusable");
        }
        return fallback || null;
    }

    function sweepBackgroundTabindex(dialog) {
        var saved = [];
        var all = document.querySelectorAll(FOCUSABLE_SELECTOR);
        for (var i = 0; i < all.length; i++) {
            var el = all[i];
            if (el === dialog || dialog.contains(el)) continue;
            saved.push({ el: el, prior: el.hasAttribute("tabindex") ? el.getAttribute("tabindex") : null });
            el.setAttribute("tabindex", "-1");
        }
        return saved;
    }

    function restoreBackgroundTabindex(saved) {
        for (var i = 0; i < saved.length; i++) {
            var item = saved[i];
            if (item.prior === null) item.el.removeAttribute("tabindex");
            else item.el.setAttribute("tabindex", item.prior);
        }
    }

    function open(dialog) {
        // polish-1 P7: rapid 2nd modal swap into the same slot — the new
        // dialog is already in the slot by the time MutationObserver
        // fires; `close()` would wipe `slot.innerHTML` and destroy it.
        // Pass `skipSlotWipe` so cleanup runs on the OLD state without
        // touching the slot content (the new dialog stays put).
        // Story 19-8 review (pass 1): a dialog that REPLACES another one
        // (the restore's outcome line) inherits its trigger, so closing it
        // later still gives the focus back somewhere (Rule #21).
        var carriedTrigger = null;
        if (state) {
            carriedTrigger = state.triggerEl;
            close({ skipFocusRestore: true, skipSlotWipe: true });
        }

        // polish-1 AC3: promote declarative `<dialog open>` to a native
        // top-layer modal. The `:modal` pseudo is true ONLY when opened
        // via `showModal()`; the declarative `open` attribute alone
        // doesn't grant native modal semantics (top-layer, inert
        // background, ::backdrop). Fixes #65 for every Pattern A modal.
        //
        // showModal() throws InvalidStateError if the dialog is already
        // marked open — so we remove the declarative `open` attribute
        // first (a synchronous attribute change, no events fired —
        // unlike dialog.close() which would dispatch a `close` event
        // that could race with our subsequent listener registration).
        if (!dialog.matches(":modal")) {
            dialog.removeAttribute("open");
            try { dialog.showModal(); } catch (_) { /* ignore — fall back to declarative open below */ }
            if (!dialog.hasAttribute("open")) {
                // showModal() failed (e.g. very old browser, dialog detached
                // mid-promotion). Restore declarative open so the test
                // assertion `dialog[open]` still matches and the existing
                // manual handlers (Escape, backdrop click, focus trap)
                // provide degraded but functional UX.
                dialog.setAttribute("open", "");
            }
        }

        // polish-1 AC3: catch native close events (Escape, native
        // form method=dialog submit) so cleanup runs even when the
        // close didn't go through our manual handlers. Native Escape
        // on a showModal()'d dialog fires the browser's close path
        // (clearing :modal + open) which would otherwise leave our
        // `state` variable stale.
        function onNativeClose() { if (state && state.dialog === dialog) close({ skipFocusRestore: false }); }
        dialog.addEventListener("close", onNativeClose, { once: true });

        var triggerEl = document.querySelector('[data-modal-trigger][data-pressed="true"]') || carriedTrigger;
        if (triggerEl) triggerEl.setAttribute("aria-expanded", "true");
        var restoredTabindexes = sweepBackgroundTabindex(dialog);
        var initialFocus = findInitialFocus(dialog);
        if (initialFocus) {
            try { initialFocus.focus(); } catch (_) { /* ignore */ }
        }

        function onKeydown(evt) {
            if (evt.key === "Escape") {
                evt.preventDefault();
                // Story 19-8: a locked modal stays while its Confirm runs.
                if (state && state.busy) return;
                close();
                return;
            }
            if (evt.key !== "Tab") return;
            var items = focusableInside(dialog);
            if (items.length === 0) return;
            var first = items[0];
            var last = items[items.length - 1];
            var active = document.activeElement;
            if (evt.shiftKey) {
                if (active === first || !dialog.contains(active)) { evt.preventDefault(); last.focus(); }
            } else {
                if (active === last || !dialog.contains(active)) { evt.preventDefault(); first.focus(); }
            }
        }

        // Track mousedown target so a drag that started inside the modal
        // (e.g., text-selection inside the body) does not count as a
        // backdrop click on mouseup outside.
        var mousedownTarget = null;
        function onMousedown(evt) { mousedownTarget = evt.target; }
        function onClick(evt) {
            if (state && state.busy) {
                var inCancel = evt.target && evt.target.closest && evt.target.closest("[data-modal-cancel]");
                if (inCancel || evt.target === dialog) evt.preventDefault();
                return;
            }
            var cancelBtn = evt.target && evt.target.closest && evt.target.closest("[data-modal-cancel]");
            if (cancelBtn && dialog.contains(cancelBtn)) {
                evt.preventDefault();
                close();
                return;
            }
            // Backdrop click — only when BOTH mousedown AND click target IS
            // the dialog itself (not a child, and not a drag that started
            // inside).
            if (evt.target === dialog && mousedownTarget === dialog) {
                evt.preventDefault();
                close();
            }
        }

        document.addEventListener("keydown", onKeydown, false);
        // The native close request (Escape on a showModal() dialog) is
        // refused too while a locked modal's Confirm runs.
        dialog.addEventListener("cancel", function (evt) {
            if (state && state.dialog === dialog && state.busy) evt.preventDefault();
        }, false);
        dialog.addEventListener("mousedown", onMousedown, false);
        dialog.addEventListener("click", onClick, false);

        state = { dialog: dialog, restoredTabindexes: restoredTabindexes, triggerEl: triggerEl, onKeydown: onKeydown, onMousedown: onMousedown, onClick: onClick };
    }

    function close(opts) {
        var slot = getSlot();
        if (!state) {
            if (slot) slot.innerHTML = "";
            return;
        }
        var s = state;
        state = null;
        // The modal owned the trigger's focus restore (below): the afterSettle
        // fallback must not fire later for it (Rule #21, review 19-1).
        lastPressedTrigger = null;

        document.removeEventListener("keydown", s.onKeydown, false);
        if (s.dialog) {
            if (s.onMousedown) s.dialog.removeEventListener("mousedown", s.onMousedown, false);
            if (s.onClick) s.dialog.removeEventListener("click", s.onClick, false);
        }
        restoreBackgroundTabindex(s.restoredTabindexes);
        // polish-1 P7: skipSlotWipe protects against destroying a newly
        // swapped-in dialog when this close() is the "cleanup-old-state"
        // path inside open().
        if (slot && !(opts && opts.skipSlotWipe)) slot.innerHTML = "";

        if (s.triggerEl) {
            s.triggerEl.removeAttribute("data-pressed");
            if (s.triggerEl.hasAttribute("aria-expanded")) {
                s.triggerEl.setAttribute("aria-expanded", "false");
            }
            if (!opts || !opts.skipFocusRestore) {
                if (document.contains(s.triggerEl)) {
                    try { s.triggerEl.focus(); } catch (_) { /* ignore */ }
                } else {
                    focusFallbackOf(s.triggerEl);
                }
            }
        }
    }

    // Story 19-1 (Rule #21) — a trigger that left the page with what an
    // answer removed (e.g. a deleted tree row) hands focus to the element its
    // `data-modal-focus-fallback` selector names (read on the detached
    // trigger), if that element is still on the page. Story 19-4 (#538):
    // the value may list alternatives separated by " || ", tried in turn
    // (the first that matches wins) — a selector list alone always picks
    // the element first in document order.
    function focusFallbackOf(trigger) {
        var value = trigger && trigger.getAttribute("data-modal-focus-fallback");
        if (!value) return;
        var alternatives = value.split(" || ");
        for (var i = 0; i < alternatives.length; i++) {
            var sel = alternatives[i].trim();
            var fallback = null;
            try { fallback = sel ? document.querySelector(sel) : null; } catch (_) { fallback = null; }
            if (fallback) {
                try { fallback.focus(); } catch (_) { /* ignore */ }
                return;
            }
        }
    }

    // The last pressed trigger, for an answer that removes it without
    // opening a modal (the row was already gone): see afterSettle below.
    var lastPressedTrigger = null;
    document.body.addEventListener("htmx:afterSettle", function () {
        var t = lastPressedTrigger;
        if (!t || state || document.contains(t)) return;
        lastPressedTrigger = null;
        var active = document.activeElement;
        if (!active || active === document.body) focusFallbackOf(t);
    }, false);

    // Mark the trigger as pressed on click — gives close() a focus anchor.
    // Delegated (capture) so HTMX-swapped buttons are picked up.
    document.addEventListener("click", function (evt) {
        var trigger = evt.target && evt.target.closest && evt.target.closest("[data-modal-trigger]");
        if (!trigger) return;
        var prior = document.querySelectorAll('[data-modal-trigger][data-pressed="true"]');
        for (var i = 0; i < prior.length; i++) prior[i].removeAttribute("data-pressed");
        trigger.setAttribute("data-pressed", "true");
        lastPressedTrigger = trigger;
    }, true);

    // polish-1 AC4.a: tag every Pattern A modal Confirm request with
    // `X-Modal-Confirm: true`. The server-side `ModalConfirmRetargetGuard`
    // middleware reads this header and strips `HX-Retarget`/`HX-Reswap`
    // from error responses so the body lands in our data-modal-error
    // region instead of being retargeted behind the backdrop. Same
    // isConfirm detection shape used by every modal.js listener.
    //
    // CR #217: the predicate previously returned true for ANY descendant
    // FORM of state.dialog. That was correct for today's UX-DR8 macro
    // (the macro emits exactly one form — the Confirm action), but if a
    // future modal ever ships a nested form (e.g., an inline edit-mode
    // form inside the dialog), its submissions would also carry the
    // X-Modal-Confirm header and trigger the retarget-strip middleware
    // server-side. Tightened to match ONLY the dialog's primary form
    // (the first FORM descendant — `querySelector` is document-order)
    // and the explicit `[data-modal-confirm]` button hook.
    function originatesFromConfirm(elt) {
        if (!elt || !state || !state.dialog || !state.dialog.contains(elt)) return false;
        if (elt.tagName === "FORM") {
            return elt === state.dialog.querySelector("form");
        }
        return (elt.matches && elt.matches("[data-modal-confirm]"))
            || (elt.closest && elt.closest("[data-modal-confirm]"));
    }
    document.body.addEventListener("htmx:configRequest", function (evt) {
        var detail = evt.detail || {};
        if (!originatesFromConfirm(detail.elt)) return;
        if (!detail.headers) detail.headers = {};
        detail.headers["X-Modal-Confirm"] = "true";
    }, false);

    // polish-1 AC4.c (clear-on-retry): when a Confirm fires a NEW request,
    // clear any stale error message in the modal's data-modal-error
    // region. A retry after an error starts with a clean slate.
    document.body.addEventListener("htmx:beforeRequest", function (evt) {
        var detail = evt.detail || {};
        if (!originatesFromConfirm(detail.elt)) return;
        var region = state.dialog.querySelector("[data-modal-error]");
        if (region) {
            region.innerHTML = "";
            region.classList.add("hidden");
        }
        // Story 19-8 review (pass 1): a modal carrying
        // `[data-modal-lock-while-busy]` (the restore: the server decides,
        // a closed dialog would hide its answer) keeps Cancel, Escape and
        // the backdrop inert until the answer arrives.
        if (state.dialog.querySelector("[data-modal-lock-while-busy]")) setBusy(true);
    }, false);

    function setBusy(busy) {
        if (!state) return;
        state.busy = busy;
        state.dialog.querySelectorAll("[data-modal-cancel]").forEach(function (b) { b.disabled = busy; });
    }

    // polish-1 P1: track whether a recently in-flight HTMX request
    // originated from THIS slot's modal Confirm. Used by the modal-close
    // listener below to avoid cross-slot coupling (Pattern B success
    // would otherwise close an open Pattern A modal). Also feeds the P9
    // fallback path (user-cancelled modal mid-flight → 4xx still surfaces
    // in #feedback-list instead of being silently dropped).
    var lastConfirmFromOurSlot = false;
    function eltLooksLikeConfirm(elt) {
        if (!elt) return false;
        return elt.tagName === "FORM"
            || (elt.matches && elt.matches("[data-modal-confirm]"))
            || (elt.closest && elt.closest("[data-modal-confirm]"));
    }
    document.body.addEventListener("htmx:beforeRequest", function (evt) {
        var detail = evt.detail || {};
        if (state && originatesFromConfirm(detail.elt)) {
            lastConfirmFromOurSlot = true;
        }
    }, false);

    // After Confirm submit, either close on success OR inject the error
    // body into data-modal-error on failure. HX-Redirect drives
    // navigation; clearing the slot first avoids a stale modal frame.
    // Filter to Confirm form/button only — child HTMX (autocomplete, etc.)
    // must not close the modal.
    document.body.addEventListener("htmx:afterRequest", function (evt) {
        var detail = evt.detail || {};
        // Story 22-9 (#710 item 2): a network error, a timeout or an abort
        // reaches here with `detail.error` and neither `failed` nor
        // `successful` — a failure too, never a close.
        var isFailed = detail.failed || detail.successful === false || !!detail.error;

        // Path A: modal still open AND request originated from our Confirm.
        if (originatesFromConfirm(detail.elt)) {
            if (isFailed) {
                setBusy(false);
                // polish-1 AC4.c failed-Confirm path: show the answer in
                // data-modal-error. Defensive (story 22-9 review): an
                // answer that kept its HX-Retarget (no layer sends one to
                // a modal Confirm today; a future one outside the retarget
                // guard could) is shown here too — htmx drops an error
                // body and mybibli.js leaves this request to the modal, so
                // returning would leave the modal open with no message.
                // The csrf-rejected 403 never comes here: its trigger
                // closed the modal first.
                var xhr = detail.xhr || { responseText: "", status: 0 };
                var region = state.dialog.querySelector("[data-modal-error]");
                if (!region) return;
                // Story 22-9 (#710 item 1) — the body is shown only when it
                // is exactly one `.feedback-entry` (what the server answers);
                // anything else (a reverse proxy's 502 page, plain text, an
                // empty body, no answer at all) gets the localized generic
                // line, inside the modal where the user is looking
                // (mybibli.js adds nothing behind it).
                var entry = window.mybibliFeedback.entryOf(xhr.responseText);
                region.textContent = "";
                if (entry) {
                    region.appendChild(entry);
                } else {
                    region.textContent = window.mybibliFeedback.genericErrorText(xhr.status);
                }
                region.classList.remove("hidden");
                return;
            }
            // Success: close.
            close();
            return;
        }

        // Path B (polish-1 P9): user closed the modal mid-flight (state is
        // now null). If our beforeRequest had marked this request as a
        // Confirm originating from our slot, the 4xx body would otherwise
        // be silently discarded (the middleware stripped HX-Retarget at
        // request time). Append to `#feedback-list` so optimistic-lock
        // conflicts and validation errors stay visible even when the user
        // cancelled before the response arrived.
        if (!state && lastConfirmFromOurSlot && isFailed && eltLooksLikeConfirm(detail.elt)) {
            lastConfirmFromOurSlot = false;
            var fallbackXhr = detail.xhr;
            if (!fallbackXhr) return;
            var feedbackList = document.getElementById("feedback-list");
            // Story 22-9 review: the same positive shape as Path A — a
            // foreign body (a proxy's page) is never inserted raw. Under
            // htmx 2 this path is not reached in practice: closing the
            // modal detaches the Confirm, and the events of a detached
            // element do not bubble to body (#802).
            var fallbackEntry = window.mybibliFeedback.entryOf(fallbackXhr.responseText);
            if (feedbackList && fallbackEntry) {
                feedbackList.appendChild(fallbackEntry);
            }
        }
    }, false);

    // polish-1 AC2: server-driven modal close via `HX-Trigger: modal-close`.
    // Variant A of the HX-Trigger idiom (post-swap addEventListener
    // native — HTMX dispatches a DOM event from the header value).
    // Broadcast on document.body. polish-1 P1: only close when the
    // recently-finished Confirm originated from OUR slot — otherwise a
    // Pattern B success would close a Pattern A modal that the user
    // never confirmed.
    document.body.addEventListener("modal-close", function () {
        if (lastConfirmFromOurSlot && state) close();
        lastConfirmFromOurSlot = false;
    }, false);

    // polish-1 P8 (decision D1): when the server emits
    // `HX-Trigger: csrf-rejected` (CSRF synchronizer-token middleware
    // story 8-2), close any open modal before the swap reveals the
    // "Session expired" FeedbackEntry. Without this, the entry lands in
    // `#feedback-list` which is rendered beneath the showModal()-promoted
    // dialog's `::backdrop` — user sees a frozen modal with no signal.
    document.body.addEventListener("csrf-rejected", function () {
        if (state) close({ skipFocusRestore: true });
    }, false);

    function observeSlot() {
        var slot = getSlot();
        if (!slot) return;
        var observer = new MutationObserver(function () {
            var dialog = slot.querySelector("dialog[open]");
            if (dialog && (!state || state.dialog !== dialog)) open(dialog);
            else if (!dialog && state) close({ skipFocusRestore: true });
        });
        observer.observe(slot, { childList: true, subtree: true });
        var existing = slot.querySelector("dialog[open]");
        if (existing) open(existing);
    }

    if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", observeSlot);
    else observeSlot();

    window.mybibliModal = {
        isOpen: function () { return state !== null; },
        close: close,
        // Story 19-1 — true when `elt` is the open modal's Confirm, i.e.
        // when Path A above shows the request's error inside the modal.
        ownsRequest: function (elt) { return !!originatesFromConfirm(elt); },
    };
})();
