// mybibli application entry point
(function () {
    "use strict";

    function initKeyboardShortcuts() {
        document.addEventListener("keydown", function (e) {
            var role = document.body.dataset.userRole;
            if (role !== "librarian" && role !== "admin") return;

            // Ctrl+K / Cmd+K → navigate to /catalog
            if ((e.ctrlKey || e.metaKey) && e.key === "k") {
                e.preventDefault();
                window.location.href = "/catalog";
                return;
            }

            // Ctrl+Shift+B → navigate to /borrowers
            if ((e.ctrlKey || e.metaKey) && e.shiftKey && e.key === "B") {
                e.preventDefault();
                window.location.href = "/borrowers";
                return;
            }

            // Ctrl+N / Cmd+N → open title creation form (on /catalog only)
            if ((e.ctrlKey || e.metaKey) && e.key === "n") {
                if (window.location.pathname !== "/catalog") return;
                e.preventDefault();

                var container = document.getElementById("title-form-container");
                if (!container) return;

                // If form already open, don't reload
                if (container.innerHTML.trim()) return;

                if (typeof htmx !== "undefined") {
                    htmx.ajax("GET", "/catalog/title/new", {
                        target: "#title-form-container",
                        swap: "innerHTML",
                    });
                }
            }
        });
    }

    // Auto-dismiss feedback entries: success/info fade at 10s, remove at 20s
    // Skeletons (.feedback-skeleton) are excluded — they persist until replaced by OOB swap
    function initFeedbackAutoDismiss() {
        setInterval(function () {
            var entries = document.querySelectorAll(".feedback-entry");
            var now = Date.now();

            entries.forEach(function (entry) {
                var variant = entry.getAttribute("data-feedback-variant");
                if (variant !== "success" && variant !== "info") return;

                // For resolved entries delivered via OOB, use data-resolved-at as start time
                var created = entry.getAttribute("data-feedback-created");
                if (!created) {
                    var resolvedAt = entry.getAttribute("data-resolved-at");
                    if (resolvedAt) {
                        entry.setAttribute("data-feedback-created", resolvedAt);
                        created = resolvedAt;
                    } else {
                        entry.setAttribute("data-feedback-created", String(now));
                        return;
                    }
                }

                // polish-2 (#9): an entry still showing its Undo button is
                // owned by initScanUndo for the full 30s undo window — do not
                // fade or remove it here (the default 20s removal would kill
                // the button 10s before the server window closes).
                if (entry.querySelector("[data-action='undo-scan']")) return;

                var age = now - parseInt(created, 10);
                if (age >= 20000) {
                    entry.remove();
                } else if (age >= 10000) {
                    // Class-based fade (CSS rule in browse.css). CSP strict
                    // mode blocks `entry.style.opacity = ...` writes, so the
                    // fade lives in CSS and JS only flips the trigger class.
                    entry.classList.add("feedback-fading");
                }
            });
        }, 1000);
    }

    // Escape key handler for title form
    function initFormEscapeHandler() {
        document.addEventListener("keydown", function (e) {
            if (e.key !== "Escape") return;

            var container = document.getElementById("title-form-container");
            if (!container || !container.innerHTML.trim()) return;

            e.preventDefault();
            container.innerHTML = "";

            var scanField = document.getElementById("scan-field");
            if (scanField) scanField.focus();
        });
    }

    // Audio integration: play tone when new feedback entries appear
    function initAudioFeedback() {
        var feedbackList = document.getElementById("feedback-list");
        if (!feedbackList || !window.mybibliAudio) return;

        var observer = new MutationObserver(function (mutations) {
            if (!window.mybibliAudio.isEnabled()) return;

            mutations.forEach(function (mutation) {
                mutation.addedNodes.forEach(function (node) {
                    if (node.nodeType !== 1) return;
                    var entry = node.classList && node.classList.contains("feedback-entry") ? node : node.querySelector && node.querySelector(".feedback-entry");
                    if (!entry) return;

                    var variant = entry.getAttribute("data-feedback-variant");
                    switch (variant) {
                        case "success": window.mybibliAudio.playSuccess(); break;
                        case "info": window.mybibliAudio.playInfo(); break;
                        case "warning": window.mybibliAudio.playWarning(); break;
                        case "error": window.mybibliAudio.playError(); break;
                    }
                });
            });
        });

        observer.observe(feedbackList, { childList: true });
    }

    // Story 19-4 (#689 item 1) — an error or warning entry that lands in a
    // #feedback-list region out of the viewport (a main swap, an OOB update
    // or the responseError insert below) is scrolled into view, so a
    // refusal answered to a control low on a long page is seen. Focus is
    // never touched (Rule #21); success and info entries never scroll.
    // One observer on the body: it sees every path, and a region replaced
    // by a swap is still covered.
    function revealLateFeedback(entry) {
        var variant = entry.getAttribute("data-feedback-variant");
        if (variant !== "error" && variant !== "warning") return;
        if (!entry.closest("#feedback-list")) return;
        // Only an entry above the viewport: the regions sit at the top of
        // the page, so that is a refusal answered to a control further
        // down. An entry below the viewport (an older entry of a long
        // /catalog list updated by a late OOB, e.g. a metadata warning)
        // stays where it is — the page must not jump while scanning.
        // "Above" counts the entry's scroll margin: below `lg` it is the
        // sticky slim bar's height (`**:scroll-mt-*` on <main>), so an
        // entry hidden under the bar is revealed too.
        var margin = 0;
        try {
            margin = parseFloat(window.getComputedStyle(entry).scrollMarginTop) || 0;
        } catch (err) {
            margin = 0;
        }
        if (entry.getBoundingClientRect().top >= margin) return;
        var reduce = false;
        try {
            reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        } catch (err) {
            reduce = false;
        }
        entry.scrollIntoView({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
    }

    function initLateFeedbackReveal() {
        if (!document.body || typeof MutationObserver === "undefined") return;
        var observer = new MutationObserver(function (mutations) {
            mutations.forEach(function (mutation) {
                mutation.addedNodes.forEach(function (node) {
                    if (node.nodeType !== 1) return;
                    // The added node and every entry inside it: a fragment
                    // may carry a success entry before an error entry.
                    var entries = [];
                    if (node.classList && node.classList.contains("feedback-entry")) entries.push(node);
                    if (node.querySelectorAll) {
                        Array.prototype.push.apply(entries, node.querySelectorAll(".feedback-entry"));
                    }
                    for (var i = 0; i < entries.length; i++) {
                        var v = entries[i].getAttribute("data-feedback-variant");
                        if (v === "error" || v === "warning") {
                            revealLateFeedback(entries[i]);
                            break;
                        }
                    }
                });
            });
        });
        observer.observe(document.body, { childList: true, subtree: true });
    }

    // HTMX error recovery: restore UI state and show error feedback
    function initHtmxErrorRecovery() {
        // Scoped to catalog page only (search.js handles home page errors)
        if (!document.getElementById("feedback-list")) return;

        document.body.addEventListener("htmx:responseError", function (e) {
            if (!document.getElementById("feedback-list")) return;
            // Story 19-1 — the open modal's own Confirm failed: modal.js shows
            // the error inside the modal (`[data-modal-error]`: the server's
            // body, or the generic line for an empty one; the
            // server-side ModalConfirmRetargetGuard strips the retarget), so
            // nothing is added behind the modal. Another modal's stale
            // request still gets its line here.
            var modalApi = window.mybibliModal;
            if (modalApi && modalApi.ownsRequest && modalApi.ownsRequest(e.detail.elt)) {
                return;
            }
            var target = e.detail.target;
            if (target) target.classList.add("htmx-opacity-reset");

            var status = e.detail.xhr ? e.detail.xhr.status : 0;
            // Story 18-5 (#526) — an AppError answer carries its own
            // localized FeedbackEntry, addressed to #feedback-list; show it
            // instead of the generic line. HTMX keeps treating the
            // response as an error (no swap, no history, `failed` for
            // afterRequest listeners, every responseError listener runs).
            var entry = serverFeedbackEntry(e.detail.xhr);
            if (entry) {
                injectServerFeedback(entry);
            } else {
                // Issue #403 / story 22-9 — the generic line, from the
                // #i18n-bundle data island (request locale, en/fr/de/it).
                injectErrorFeedback(window.mybibliFeedback.genericErrorText(status));
            }
            restoreScanField(e);
        });

        // Story 9-16 — REMOVED `htmx:sendError` listener that injected a
        // FeedbackEntry "Connection lost — check your network." into
        // `#feedback-list`. The new `static/js/connection-monitor.js`
        // module subsumes this surface with a full-viewport overlay +
        // automatic recovery polling. Without removal, a network drop on
        // the catalog page would surface 3 concurrent "Connection lost"
        // UIs (overlay + this FeedbackEntry + search.js's red banner).
    }

    // Story 23-10 (#802) — the error answering a modal's Confirm whose
    // modal was closed before the answer (Cancel, Escape). htmx sends its
    // events to the Confirm, which left the page with the modal: they no
    // longer reach body, so the request itself is watched. Shown once, in
    // #feedback-list, where the user now is.
    function initClosedModalErrors() {
        document.body.addEventListener("htmx:beforeRequest", function (e) {
            var elt = e.detail && e.detail.elt;
            var xhr = e.detail && e.detail.xhr;
            if (!xhr || !elt || !elt.closest || !elt.closest("#modal-slot, #admin-modal-slot")) return;
            // Its Confirm only, never a lookup made inside the modal.
            if (elt.tagName !== "FORM" && !elt.closest("[data-modal-confirm]")) return;
            var gone = false;
            // Before htmx handles the answer (which may close the modal).
            xhr.addEventListener("readystatechange", function () {
                if (xhr.readyState === 4) gone = !document.contains(elt);
            });
            xhr.addEventListener("loadend", function () {
                // The CSRF refusal closes the modal itself (`csrf-rejected`,
                // modal.js and inline-form.js) before htmx looks for its
                // HX-Retarget, from the Confirm's root: no longer the page,
                // so htmx gives up before csrf.js can let the entry in.
                var refused = xhr.status === 403
                    && /csrf-rejected/.test(xhr.getResponseHeader("HX-Trigger") || "")
                    && !document.contains(elt);
                if (!gone && !refused) return;
                if (xhr.status >= 200 && xhr.status < 400) return;
                var entry = window.mybibliFeedback.entryOf(xhr.responseText);
                if (entry) injectServerFeedback(entry);
                else injectErrorFeedback(window.mybibliFeedback.genericErrorText(xhr.status));
            });
        });
    }

    // Positive shape only: the server addressed the answer to
    // #feedback-list (HX-Retarget, set by AppError::IntoResponse; stripped
    // for modal Confirm requests, which show errors in the modal) and its
    // body is exactly one `.feedback-entry` element. Anything else → null,
    // and the caller falls back to the generic line.
    function serverFeedbackEntry(xhr) {
        if (!xhr || xhr.getResponseHeader("HX-Retarget") !== "#feedback-list") return null;
        return window.mybibliFeedback.entryOf(xhr.responseText);
    }

    function injectServerFeedback(entry) {
        var list = document.getElementById("feedback-list");
        if (!list) return;
        // Newest first, like the generic line and the catalog's scan results.
        list.insertBefore(entry, list.firstChild);
        if (window.htmx && typeof window.htmx.process === "function") window.htmx.process(entry);
    }

    function injectErrorFeedback(message) {
        var list = document.getElementById("feedback-list");
        if (!list) return;
        var escaped = message.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
        var html = '<div class="feedback-entry flex items-start gap-3 p-3 rounded-lg border-l-4 border-red-500 bg-red-50 dark:bg-red-950" data-feedback-variant="error" role="status">'
            + '<div class="shrink-0 text-red-500"><svg class="w-5 h-5" viewBox="0 0 20 20" fill="currentColor"><path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zM8.707 7.293a1 1 0 00-1.414 1.414L8.586 10l-1.293 1.293a1 1 0 101.414 1.414L10 11.414l1.293 1.293a1 1 0 001.414-1.414L11.414 10l1.293-1.293a1 1 0 00-1.414-1.414L10 8.586 8.707 7.293z" clip-rule="evenodd" /></svg></div>'
            + '<div class="flex-1"><p class="text-sm font-medium text-red-800 dark:text-red-200">' + escaped + '</p></div>'
            + '<button type="button" class="text-red-400 hover:text-red-600" data-action="dismiss-feedback">×</button>'
            + '</div>';
        list.insertAdjacentHTML("afterbegin", html);
        // Story 22-9 (#710 item 4) — the dismiss name in the request locale.
        var dismissName = window.mybibliFeedback.dismissName();
        var dismiss = list.firstElementChild && list.firstElementChild.querySelector('[data-action="dismiss-feedback"]');
        if (dismiss && dismissName) dismiss.setAttribute("aria-label", dismissName);
    }

    function restoreScanField(e) {
        // Story 17-2: when the failed request is the post of the field that
        // scanned last (the title page's V-code field is a scan field too),
        // restore into that field; never for another control's error, which
        // would refill a stale code and take focus from the input in use
        // (Rule #21). Otherwise the catalog's #scan-field, as before.
        var posted = window.mybibliLastScanField;
        var path = ((e && e.detail && e.detail.requestConfig) || {}).path;
        var scanField;
        if (posted && document.contains(posted) && posted.id !== "scan-field") {
            if (path !== posted.getAttribute("data-scan-url")) return;
            scanField = posted;
        } else {
            scanField = document.getElementById("scan-field");
        }
        if (!scanField) return;
        if (window.mybibliLastScanCode) {
            scanField.value = window.mybibliLastScanCode;
        }
        scanField.focus();
    }

    // Story 9-17 — the mobile-menu disclosure (basic click-to-toggle that
    // used to live here) is now owned end-to-end by `static/js/nav.js`,
    // which adds outside-click close, Escape, focus trap, link-click
    // close, and scanner-burst auto-close on top of the original toggle.

    // Delegated dismiss for feedback entries — works for templates AND for
    // the JS-injected error fragment in injectErrorFeedback() (which now
    // emits data-action="dismiss-feedback" instead of an inline onclick).
    // CSP blocks inline handlers even when the attribute was written by JS
    // post-load, so the listener has to live here.
    function initFeedbackDismiss() {
        document.addEventListener("click", function (e) {
            var btn = e.target.closest && e.target.closest("[data-action='dismiss-feedback']");
            if (!btn) return;
            var entry = btn.closest(".feedback-entry");
            if (entry) entry.remove();
        });
    }

    // polish-2 (#9): "Undo last scan action" affordance. The button posts to
    // /catalog/undo via HTMX (hx-post on the button, CSRF auto-injected by
    // csrf.js). This module only adds UX guards: (a) disable the button on
    // click so a double-tap can't fire two undos, and (b) remove the button
    // after the server-side 30-second window elapses, so a stale button can't
    // invite a guaranteed-rejected click. The server stays authoritative on
    // the window and on single-use semantics. CSP-clean — no inline handlers.
    function initScanUndo() {
        var list = document.getElementById("feedback-list");
        if (!list) return;

        document.addEventListener("click", function (e) {
            var btn = e.target.closest && e.target.closest("[data-action='undo-scan']");
            if (!btn) return;
            btn.disabled = true;
        });

        var UNDO_WINDOW_MS = 30000;
        var observer = new MutationObserver(function (mutations) {
            mutations.forEach(function (mutation) {
                mutation.addedNodes.forEach(function (node) {
                    if (node.nodeType !== 1) return;
                    var btn = (node.matches && node.matches("[data-action='undo-scan']"))
                        ? node
                        : (node.querySelector && node.querySelector("[data-action='undo-scan']"));
                    if (!btn) return;
                    // The server keeps only the LAST undoable action, so any
                    // older undo button now refers to a superseded action —
                    // remove them so a stale click can't reverse the wrong one.
                    list.querySelectorAll("[data-action='undo-scan']").forEach(function (other) {
                        if (other !== btn) other.remove();
                    });
                    // At the end of the server-authoritative window, remove the
                    // whole entry (button + text). initFeedbackAutoDismiss skips
                    // undo entries, so this is their sole dismissal path.
                    setTimeout(function () {
                        var entry = btn.closest(".feedback-entry");
                        if (entry && entry.parentNode) entry.remove();
                        else if (btn && btn.parentNode) btn.remove();
                    }, UNDO_WINDOW_MS);
                });
            });
        });
        observer.observe(list, { childList: true });
    }

    // Story 8-5: System Settings → Metadata Providers form. Each row has a
    // text input and a "Clear this key on save" checkbox. When the checkbox
    // is checked, the sibling text input is disabled (and its value cleared)
    // so the admin sees that the field is intentionally being wiped.
    // CSP-clean — `data-action` delegated handler.
    function initProviderKeyClearToggle() {
        document.addEventListener("change", function (e) {
            var box = e.target.closest && e.target.closest("[data-action='provider-key-clear-toggle']");
            if (!box) return;
            var inputName = box.getAttribute("data-target-input");
            if (!inputName) return;
            var form = box.closest("form");
            if (!form) return;
            var input = form.querySelector("input[name='" + inputName + "']");
            if (!input) return;
            if (box.checked) {
                input.value = "";
                input.disabled = true;
            } else {
                input.disabled = false;
            }
        });
    }

    // Borrower-detail page: after a successful loan-return POST, reload so
    // the active-loans table reflects the change. The 1500ms delay leaves
    // time for the in-line success feedback to be seen before the reload.
    // Pre-CSP this was an inline <script> at the bottom of
    // borrower_detail.html — moved here behind a data-page guard.
    function initBorrowerDetailReload() {
        if (document.body.dataset.page !== "borrower-detail") return;
        document.body.addEventListener("htmx:afterRequest", function (e) {
            var detail = e.detail;
            if (!detail || !detail.pathInfo || !detail.pathInfo.requestPath) return;
            if (!detail.pathInfo.requestPath.includes("/return")) return;
            if (!detail.successful) return;
            setTimeout(function () { window.location.reload(); }, 1500);
        });
    }

    // Locations tree: ➕ buttons toggle the inline add-child form. The
    // form's id is carried on `data-locations-toggle`. Pre-CSP this was
    // an inline `onclick` written by `src/routes/locations.rs`. Delegated
    // because the tree is server-rendered and may be re-fetched via HTMX.
    function initLocationsTreeToggle() {
        document.body.addEventListener("click", function (e) {
            var btn = e.target.closest && e.target.closest("[data-locations-toggle]");
            if (!btn) return;
            var formId = btn.dataset.locationsToggle;
            if (!formId) return;
            var form = document.getElementById(formId);
            if (form) form.classList.toggle("hidden");
        });
    }

    // CR #275 / #276 (v1.7.0) — auto-submit `<select data-auto-submit>` on
    // change, so the language dropdown in the nav bar saves immediately
    // without a separate Submit button. Delegated at document level so
    // HTMX-injected forms work too. CSP-clean — no inline `onchange`
    // handler (which would be blocked by `script-src 'self'`). The
    // <noscript> fallback in the template surfaces a manual Submit button
    // for JS-disabled clients.
    function initAutoSubmitSelects() {
        document.body.addEventListener("change", function (e) {
            var sel = e.target;
            if (!sel || !sel.dataset || sel.dataset.autoSubmit !== "true") return;
            if (sel.form) sel.form.submit();
        });
    }

    // Title-detail page: omnibus checkbox toggles the end-position field.
    // Pre-CSP this was an inline `onchange="...style.display=..."`.
    function initOmnibusToggle() {
        var cb = document.getElementById("assign-omnibus");
        var grp = document.getElementById("end-position-group");
        if (!cb || !grp || cb.dataset.wired === "true") return;
        cb.dataset.wired = "true";
        cb.addEventListener("change", function () {
            grp.classList.toggle("hidden", !cb.checked);
        });
    }

    // Series form: type=closed reveals the total-count field. Pre-CSP this
    // was an inline `onchange="...style.display=..."`. Delegated (story
    // 22-7): the same fields also arrive in the title page's "New series"
    // modal, swapped in after load.
    function initSeriesTypeToggle() {
        document.body.addEventListener("change", function (e) {
            var sel = e.target;
            if (!sel || sel.id !== "series-type") return;
            var grp = document.getElementById("total-count-group");
            var totalInput = document.getElementById("series-total");
            if (!grp) return;
            var isClosed = sel.value === "closed";
            grp.classList.toggle("hidden", !isClosed);
            if (!isClosed && totalInput) totalInput.value = "";
        });
    }

    // Esc inside the inline title-edit form clicks its cancel button (which
    // re-fetches the read-only metadata fragment via HTMX). Delegated at
    // body level because the form is HTMX-injected into #title-metadata.
    function initTitleEditFormEscape() {
        document.body.addEventListener("keydown", function (e) {
            if (e.key !== "Escape") return;
            var target = e.target;
            if (!target || !target.closest) return;
            if (!target.closest("#title-edit-form")) return;
            var cancel = document.getElementById("cancel-edit");
            if (cancel) cancel.click();
        });
    }

    // Strip the `htmx-opacity-reset` class on every new HTMX request so the
    // `.htmx-request` dimming can re-apply on subsequent requests. Without
    // this, the `!important` reset sticks forever after the first error
    // and the loading state never paints again on that target.
    function initOpacityResetCleanup() {
        document.body.addEventListener("htmx:beforeRequest", function (e) {
            var target = e.detail && e.detail.target;
            if (target && target.classList) target.classList.remove("htmx-opacity-reset");
        });
    }

    // Permanent delete modal: enable confirm button only when user types the correct item name.
    // Uses data-confirm-name and data-confirm-btn attributes instead of inline script.
    //
    // polish-1 AC1: when the input lives inside a UX-DR8 macro modal,
    // there's no stable id on the Confirm button — but `[data-modal-confirm]`
    // is always present. Fallback lookup: if `data-confirm-btn` id is
    // absent OR doesn't resolve, find `[data-modal-confirm]` inside the
    // nearest dialog ancestor.
    function findConfirmButton(input) {
        var btnId = input.dataset.confirmBtn;
        if (btnId) {
            var byId = document.getElementById(btnId);
            if (byId) return byId;
        }
        var dialog = input.closest("dialog");
        if (dialog) return dialog.querySelector("[data-modal-confirm]");
        return null;
    }
    function syncConfirmButtonDisabled(input) {
        var expectedName = input.dataset.confirmName;
        if (!expectedName) return;
        var btn = findConfirmButton(input);
        if (!btn) return;
        btn.disabled = input.value !== expectedName;
    }
    function initConfirmationNameValidation() {
        // Live updates on every keystroke.
        document.addEventListener("input", function (e) {
            var input = e.target.closest && e.target.closest("[data-confirm-name]");
            if (input) syncConfirmButtonDisabled(input);
        });
        // polish-1 AC1: pre-disable the Confirm button when a modal lands
        // in the DOM. The macro doesn't hardcode `disabled` on the
        // button — that responsibility shifts to this listener. Runs on
        // every HTMX swap so freshly-injected modals are caught.
        document.body.addEventListener("htmx:afterSwap", function () {
            var inputs = document.querySelectorAll("[data-confirm-name]");
            for (var i = 0; i < inputs.length; i++) {
                syncConfirmButtonDisabled(inputs[i]);
            }
        });
    }

    // Story 23-7 — an element marked `data-language-code` holds a language
    // code: the browser's own name of it, in the page's language, is added
    // ("néerlandais (nl)"). A code it does not know stays as it is.
    function nameLanguages() {
        if (typeof Intl === "undefined" || !Intl.DisplayNames) return;
        var names = null;
        document.querySelectorAll("[data-language-code]").forEach(function (el) {
            var code = el.textContent.trim();
            el.removeAttribute("data-language-code");
            try {
                names = names || new Intl.DisplayNames([document.documentElement.lang || "en"], { type: "language" });
                var name = names.of(code);
                if (name && name !== code) el.textContent = name + " (" + code + ")";
            } catch (_) {
                // Not a language code.
            }
        });
    }
    function initLanguageNames() {
        nameLanguages();
        document.body.addEventListener("htmx:afterSettle", nameLanguages);
    }

    // Story 20-2 (review passes 1–2) — full-page forms only: a POST form
    // marked `data-submit-once` (not an HTMX form) is sent once. Its
    // submit buttons are disabled on the first submit, so a double click
    // cannot post twice. They come back after SUBMIT_ONCE_RESET_MS (a
    // stopped or failed navigation) and on every `pageshow` (back/forward
    // cache, or a browser restoring disabled controls on back
    // navigation). A submit another listener cancelled is ignored.
    // CSP-clean.
    var SUBMIT_ONCE_RESET_MS = 10000;

    function resetSubmitOnce(form) {
        form.removeAttribute("data-submitting");
        form.querySelectorAll("button[type='submit']").forEach(function (b) {
            b.disabled = false;
        });
    }

    function initSubmitOnce() {
        document.addEventListener("submit", function (e) {
            if (e.defaultPrevented) return;
            var form = e.target;
            if (!form || !form.matches || !form.matches("form[data-submit-once]")) return;
            if (form.getAttribute("data-submitting") === "true") {
                e.preventDefault();
                return;
            }
            form.setAttribute("data-submitting", "true");
            // After this event: the submission keeps its submitter.
            setTimeout(function () {
                form.querySelectorAll("button[type='submit']").forEach(function (b) {
                    b.disabled = true;
                });
            }, 0);
            setTimeout(function () {
                resetSubmitOnce(form);
            }, SUBMIT_ONCE_RESET_MS);
        });
        window.addEventListener("pageshow", function () {
            document.querySelectorAll("form[data-submit-once]").forEach(resetSubmitOnce);
        });
    }

    function init() {
        initKeyboardShortcuts();
        initSubmitOnce();
        initFeedbackAutoDismiss();
        initFormEscapeHandler();
        initAudioFeedback();
        initHtmxErrorRecovery();
        initClosedModalErrors();
        initLateFeedbackReveal();
        initFeedbackDismiss();
        initScanUndo();
        initProviderKeyClearToggle();
        initBorrowerDetailReload();
        initTitleEditFormEscape();
        initOmnibusToggle();
        initSeriesTypeToggle();
        initLocationsTreeToggle();
        initConfirmationNameValidation();
        initLanguageNames();
        initOpacityResetCleanup();
        initAutoSubmitSelects();
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", init);
    } else {
        init();
    }
})();
