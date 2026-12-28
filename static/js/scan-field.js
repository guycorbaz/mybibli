// scan-field.js — prefix detection, ISBN validation, and HTMX submission for scan fields
(function () {
    "use strict";

    function detectPrefix(value) {
        if (/^V\d{4}$/.test(value)) return "vcode";
        if (/^L\d{4}$/.test(value)) return "lcode";
        if (/^(978|979)\d{10}$/.test(value)) return "isbn";
        if (/^977\d{5,10}$/.test(value)) return "issn";
        if (/^\d{8,13}$/.test(value)) return "upc";
        return "unknown";
    }

    /**
     * Validate ISBN-13 checksum using modulo-10 with alternating weights 1 and 3.
     * @param {string} isbn - 13-digit ISBN string
     * @returns {boolean} true if checksum is valid
     */
    function validateIsbn13(isbn) {
        if (isbn.length !== 13) return false;
        if (!/^\d{13}$/.test(isbn)) return false;

        var sum = 0;
        for (var i = 0; i < 12; i++) {
            var digit = parseInt(isbn[i], 10);
            sum += (i % 2 === 0) ? digit : digit * 3;
        }
        var checkDigit = (10 - (sum % 10)) % 10;
        return checkDigit === parseInt(isbn[12], 10);
    }

    /**
     * Validate V-code format: uppercase V + exactly 4 digits, V0001-V9999.
     * @param {string} code - V-code string
     * @returns {boolean} true if format is valid
     */
    function validateVcode(code) {
        if (!/^V\d{4}$/.test(code)) return false;
        return code !== "V0000";
    }

    /**
     * Check if the title form is currently open and has focus.
     */
    function isFormActiveAndFocused() {
        var container = document.getElementById("title-form-container");
        if (!container || !container.innerHTML.trim()) return false;

        var active = document.activeElement;
        return active && container.contains(active);
    }

    /**
     * Inject a client-side error feedback entry (no server round-trip).
     */
    function injectLocalFeedback(variant, message, targetSelector, swap) {
        var feedbackList = document.querySelector(targetSelector || "#feedback-list");
        if (!feedbackList) return;

        var colors = {
            error: {
                border: "border-red-500",
                bg: "bg-red-50 dark:bg-red-900/20",
                icon: "text-red-600 dark:text-red-400",
                svg: '<path fill-rule="evenodd" d="M10 18a8 8 0 100-16 8 8 0 000 16zM8.28 7.22a.75.75 0 00-1.06 1.06L8.94 10l-1.72 1.72a.75.75 0 101.06 1.06L10 11.06l1.72 1.72a.75.75 0 101.06-1.06L11.06 10l1.72-1.72a.75.75 0 00-1.06-1.06L10 8.94 8.28 7.22z" clip-rule="evenodd" />'
            }
        };

        var c = colors[variant] || colors.error;
        var escapedMessage = message
            .replace(/&/g, "&amp;")
            .replace(/</g, "&lt;")
            .replace(/>/g, "&gt;")
            .replace(/"/g, "&quot;")
            .replace(/'/g, "&#x27;");

        var dismissName = window.mybibliFeedback.dismissName().replace(/&/g, "&amp;").replace(/"/g, "&quot;");
        var html = '<div class="p-3 border-l-4 ' + c.border + " " + c.bg +
            ' rounded-r feedback-entry" role="status" data-feedback-variant="' + variant + '">' +
            '<div class="flex items-start gap-2">' +
            '<svg class="' + c.icon + ' w-5 h-5 shrink-0 mt-0.5" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true">' +
            c.svg + '</svg>' +
            '<div class="flex-1"><p class="text-stone-700 dark:text-stone-300">' +
            escapedMessage + '</p></div>' +
            '<button type="button" class="text-stone-500 dark:text-stone-400 hover:text-stone-600 dark:hover:text-stone-200 p-1 min-w-[44px] min-h-[44px] md:min-w-[36px] md:min-h-[36px] flex items-center justify-center" aria-label="' + dismissName + '" data-action="dismiss-feedback">' +
            '<svg class="w-4 h-4" viewBox="0 0 20 20" fill="currentColor" aria-hidden="true"><path d="M6.28 5.22a.75.75 0 00-1.06 1.06L8.94 10l-3.72 3.72a.75.75 0 101.06 1.06L10 11.06l3.72 3.72a.75.75 0 101.06-1.06L11.06 10l3.72-3.72a.75.75 0 00-1.06-1.06L10 8.94 6.28 5.22z" /></svg>' +
            '</button></div></div>';

        // Story 17-2: a field whose answers replace each other (the title
        // page) shows only the latest one, as the server's answer would.
        if (swap === "innerHTML") feedbackList.innerHTML = html;
        else feedbackList.insertAdjacentHTML("afterbegin", html);
    }

    // Story 17-2 (Rule #21): when a modal of #modal-slot closes and nothing
    // holds focus any more (a dialog opened by a scan's answer has no trigger
    // button for modal.js to return to), focus goes back to the element that
    // held it before the modal opened — the scan field that posted, or a
    // row's button — never to a fixed target. Tracked with `focusin`: the
    // last focused element outside the slot.
    function watchModalSlot() {
        var slot = document.getElementById("modal-slot");
        if (!slot || typeof MutationObserver === "undefined") return;
        var lastOutside = null;
        document.addEventListener("focusin", function (e) {
            if (e.target && e.target !== document.body && !slot.contains(e.target)) {
                lastOutside = e.target;
            }
        });
        var hadModal = false;
        new MutationObserver(function () {
            var hasModal = slot.childElementCount > 0;
            if (hadModal && !hasModal && lastOutside && document.contains(lastOutside)) {
                var active = document.activeElement;
                if (!active || active === document.body) {
                    try { lastOutside.focus(); } catch (_) { /* ignore */ }
                }
            }
            hadModal = hasModal;
        }).observe(slot, { childList: true });
    }

    // #574 — a scanner sometimes reads the same barcode twice in a burst
    // (observed 0.17–1 s apart). The second read of an identical code within
    // this window is dropped client-side: the first one already did the work,
    // and posting it again only produced a "label already assigned" refusal.
    var DUPLICATE_SCAN_WINDOW_MS = 1000;

    // Pure decision, exposed for tests: is `code` at time `now` a repeat of
    // the last posted scan `last` ({code, at} or null)? Story 21-8 (#661
    // item 2, D12): compared case-blind — `v0042` then `V0042` is one code
    // read twice, as the server reads both as V0042.
    function isDuplicateScan(last, code, now) {
        return !!last
            && String(last.code).toUpperCase() === String(code).toUpperCase()
            && now - last.at < DUPLICATE_SCAN_WINDOW_MS;
    }

    function initScanFields() {
        var fields = document.querySelectorAll("[data-mybibli-scan-field]");
        fields.forEach(function (field) {
            // Story 17-2: where the field posts and where the answer lands
            // (defaults: the catalog scan). The title page's V-code field
            // posts to /title/{id}/volumes and replaces its own answer.
            var postUrl = field.getAttribute("data-scan-url") || "/catalog/scan";
            var target = field.getAttribute("data-scan-target") || "#feedback-list";
            var swap = field.getAttribute("data-scan-swap") || "afterbegin";
            // Last code this field posted, and when ({code, at}).
            var lastPost = null;
            // A failed post did no work: forget it, so re-pressing Enter on
            // the code the error handler restored (mybibli.js) is not taken
            // for a double read. Only the failure of THAT code's post clears
            // the memory; a successful post stays remembered.
            function forgetFailedScanPost(e) {
                var cfg = (e.detail || {}).requestConfig || {};
                if (cfg.path !== postUrl || !lastPost) return;
                var failedCode = cfg.formData && typeof cfg.formData.get === "function"
                    ? cfg.formData.get("code")
                    : (cfg.parameters || {}).code;
                if (failedCode === lastPost.code) lastPost = null;
            }
            document.body.addEventListener("htmx:responseError", forgetFailedScanPost);
            document.body.addEventListener("htmx:sendError", forgetFailedScanPost);
            document.body.addEventListener("htmx:timeout", forgetFailedScanPost);
            // Posts one code read by this field — typed, from a USB
            // scanner's burst (Enter below) or from the camera
            // (camera-scan.js, through window.mybibliSubmitScan): the same
            // checks, duplicate window and post for every source.
            function submitCode(raw) {
                var code = String(raw == null ? "" : raw).trim();
                if (!code) return;

                var prefix = detectPrefix(code);
                field.setAttribute("data-detected-prefix", prefix);

                // ISBN checksum validation before server submission
                if (prefix === "isbn") {
                    if (!validateIsbn13(code)) {
                        var isbnError = field.getAttribute("data-isbn-error") || "Invalid ISBN checksum";
                        injectLocalFeedback("error", isbnError, target, swap);
                        field.value = "";
                        return;
                    }
                }

                // V-code format validation before server submission
                if (prefix === "vcode") {
                    if (!validateVcode(code)) {
                        var vcodeError = field.getAttribute("data-vcode-error") || "Invalid volume code format";
                        injectLocalFeedback("error", vcodeError, target, swap);
                        field.value = "";
                        return;
                    }
                }

                var now = Date.now();
                if (isDuplicateScan(lastPost, code, now)) {
                    field.value = "";
                    return;
                }
                lastPost = { code: code, at: now };
                // Exposed so E2E specs that deliberately re-scan the same code
                // can wait the window out (helpers/scanner.ts).
                field.setAttribute("data-last-scan-at", String(now));

                // Store last scan code for error recovery (restored by mybibli.js HTMX error handler)
                window.mybibliLastScanCode = code;
                window.mybibliLastScanField = field;

                if (typeof htmx !== "undefined") {
                    htmx.ajax("POST", postUrl, {
                        target: target,
                        swap: swap,
                        values: { code: code },
                    });
                }

                field.value = "";
            }
            submitters.set(field, submitCode);

            field.addEventListener("keydown", function (e) {
                if (e.key !== "Enter") return;

                // If title form is open and focused, let the form handle Enter
                if (isFormActiveAndFocused()) return;

                e.preventDefault();
                submitCode(field.value);
            });
        });
    }

    // The submit function of each initialised scan field.
    var submitters = new WeakMap();

    /**
     * Post `code` as a scan of `field` (a `[data-mybibli-scan-field]`
     * input). Returns false when the field is not an initialised scan field.
     */
    function submitScan(field, code) {
        var submit = submitters.get(field);
        if (!submit) return false;
        submit(code);
        return true;
    }

    // Self-initialize when DOM is ready
    function init() {
        initScanFields();
        watchModalSlot();
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", init);
    } else {
        init();
    }

    // Expose for testing
    window.mybibliDetectPrefix = detectPrefix;
    window.mybibliValidateIsbn13 = validateIsbn13;
    window.mybibliValidateVcode = validateVcode;
    window.mybibliIsDuplicateScan = isDuplicateScan;
    window.mybibliSubmitScan = submitScan;
})();
