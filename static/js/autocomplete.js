// autocomplete.js — one combobox for every "type part of a name, choose
// from the list" field (story 22-6, #789): the contributor name on
// /catalog and the series field on the title page. Moved here from
// contributor.js.
//
// Wired declaratively, so a field swapped in by HTMX is picked up too:
//   <input data-autocomplete-url="/series/search"
//          data-autocomplete-listbox="<id of the listbox element>"
//          data-autocomplete-hidden="<id of the hidden id input>"     (optional)
//          data-autocomplete-status="<id of a polite status element>" (optional)
//          data-label-none="No series matches “%{q}”."               (with status)
//          data-label-count-one="1 series found"
//          data-label-count-other="%{count} series found"
//          data-autocomplete-required-error="<id of the hint>">       (optional)
// Story 22-7 (#789 part 2, D8) — with
//          data-label-create="Create series “%{name}”"
//          data-autocomplete-create-url="/title/1/series/create"
//          data-autocomplete-created-event="series-created"
//          data-autocomplete-created-focus="<id of the next field>"
// the list ends with a "create" option when no listed name equals the
// typed text (case and accents ignored, as the server's duplicate rule).
// Choosing it opens the creation modal in #modal-slot (GET the URL with
// `?name=`); the server's `series-created` event ({id, name}) fills the
// field, and the focus moves on to the next field once the modal closed.
// With a required-error hint, submitting the form while no name was
// chosen from the list (the hidden id is empty) posts nothing: the hint
// shows under the field, the field is marked invalid and keeps the focus.
// The URL answers JSON `[{id, name}]` for `?q=`.
//
// Keyboard: ArrowDown / ArrowUp move the highlight, Enter chooses it (and
// never submits the form while an option is highlighted), Escape closes;
// a click outside closes. Typing clears the hidden id: only a name chosen
// from the list carries one.
(function () {
    "use strict";

    var DEBOUNCE_MS = 300;
    var MIN_CHARS = 2;
    var OPTION_CLASS = "px-3 py-2 cursor-pointer hover:bg-indigo-50 dark:hover:bg-indigo-900/20 text-sm text-stone-700 dark:text-stone-300";
    var ACTIVE_CLASSES = ["bg-indigo-100", "dark:bg-indigo-900/40"];

    function byId(id) {
        return id ? document.getElementById(id) : null;
    }

    function fill(template, key, value) {
        return (template || "").split("%{" + key + "}").join(value);
    }

    function setup(input, listbox) {
        var url = input.dataset.autocompleteUrl;
        var hidden = byId(input.dataset.autocompleteHidden);
        var status = byId(input.dataset.autocompleteStatus);
        var requiredError = byId(input.dataset.autocompleteRequiredError);
        var timer = null;
        var requestSeq = 0;

        // A reload may restore the hidden id (Firefox) but not the text
        // (autocomplete="off"): an id is only ever kept with its name.
        if (hidden && !input.value) hidden.value = "";

        input.setAttribute("role", "combobox");
        input.setAttribute("aria-expanded", "false");
        input.setAttribute("aria-autocomplete", "list");
        input.setAttribute("aria-controls", listbox.id);
        listbox.setAttribute("role", "listbox");
        // Pressing anywhere in the list (an option, its scrollbar) keeps
        // the focus in the field, so the blur handler does not close it.
        listbox.addEventListener("mousedown", function (e) { e.preventDefault(); });
        if (!status) {
            // Without a status line the list itself is announced (the
            // contributor field's behaviour before story 22-6).
            listbox.setAttribute("aria-live", "polite");
        }

        function announce(text) {
            if (status) status.textContent = text;
        }

        function options() {
            return listbox.querySelectorAll("[role='option']");
        }

        // Drops a pending keystroke timer and any answer still on its way,
        // so a closed or chosen list is never reopened by a late answer.
        function cancel() {
            clearTimeout(timer);
            requestSeq++;
        }

        function hide() {
            listbox.innerHTML = "";
            listbox.classList.add("hidden");
            input.setAttribute("aria-expanded", "false");
            input.removeAttribute("aria-activedescendant");
        }

        function highlight(idx) {
            var items = options();
            Array.prototype.forEach.call(items, function (item) {
                item.setAttribute("aria-selected", "false");
                ACTIVE_CLASSES.forEach(function (c) { item.classList.remove(c); });
            });
            var item = items[idx];
            if (!item) {
                input.removeAttribute("aria-activedescendant");
                return;
            }
            item.setAttribute("aria-selected", "true");
            ACTIVE_CLASSES.forEach(function (c) { item.classList.add(c); });
            input.setAttribute("aria-activedescendant", item.id);
            if (item.scrollIntoView) item.scrollIntoView({ block: "nearest" });
        }

        function showRequiredError(shown) {
            if (!requiredError) return;
            requiredError.classList.toggle("hidden", !shown);
            if (shown) {
                // Re-written each time so its role="alert" is announced
                // again on every refused submit.
                var text = requiredError.dataset.message || requiredError.textContent;
                requiredError.dataset.message = text;
                requiredError.textContent = "";
                setTimeout(function () { requiredError.textContent = text; }, 0);
                input.setAttribute("aria-invalid", "true");
                input.setAttribute("aria-describedby", requiredError.id);
            } else {
                input.removeAttribute("aria-invalid");
                input.removeAttribute("aria-describedby");
            }
        }

        var createLabel = input.dataset.labelCreate;
        var createUrl = input.dataset.autocompleteCreateUrl;
        var canCreate = !!(createLabel && createUrl && window.htmx);

        // The root collation where the browser has one ("und" may fall
        // back to its default locale; base strength is the same for
        // en/fr/de/it): case and accents ignored, as the server's
        // utf8mb4_unicode_ci duplicate rule does. A mismatch only adds or
        // hides the create option; the server still refuses a duplicate.
        var collator = window.Intl && Intl.Collator
            ? new Intl.Collator("und", { sensitivity: "base" })
            : null;
        function sameName(a, b) {
            a = a.trim();
            b = b.trim();
            return collator ? collator.compare(a, b) === 0 : a.toLowerCase() === b.toLowerCase();
        }

        // Opens the creation modal; the field is its trigger, so Cancel and
        // Escape give the focus back here (modal.js, Rule #21).
        function openCreate(name) {
            cancel();
            hide();
            announce("");
            var pressed = document.querySelectorAll('[data-modal-trigger][data-pressed="true"]');
            Array.prototype.forEach.call(pressed, function (el) { el.removeAttribute("data-pressed"); });
            input.setAttribute("data-modal-trigger", "");
            input.setAttribute("data-pressed", "true");
            // modal.js reads the trigger once, when the dialog lands, and
            // keeps it; the field is a trigger for this opening only, so a
            // later modal of the page never takes it for its own.
            function untrigger() {
                input.removeAttribute("data-modal-trigger");
                input.removeAttribute("data-pressed");
            }
            var request = window.htmx.ajax("GET", createUrl + "?name=" + encodeURIComponent(name), {
                // Its own source: a request on body (the session keepalive)
                // would queue this one and resolve the promise at once.
                source: input,
                target: "#modal-slot",
                swap: "innerHTML",
            });
            // After the swap's microtasks (modal.js opens the dialog from a
            // MutationObserver), never before.
            function later() { setTimeout(untrigger, 0); }
            if (request && request.then) request.then(later, later);
            else later();
        }

        function choose(item) {
            if (item.hasAttribute("data-autocomplete-create")) {
                openCreate(item.getAttribute("data-autocomplete-create"));
                return;
            }
            cancel();
            input.value = item.textContent;
            if (hidden) hidden.value = item.getAttribute("data-autocomplete-id") || "";
            showRequiredError(false);
            hide();
            announce("");
            input.dispatchEvent(new CustomEvent("autocomplete:chosen", {
                bubbles: true,
                detail: { id: item.getAttribute("data-autocomplete-id"), name: item.textContent },
            }));
        }

        function render(items, query) {
            listbox.innerHTML = "";
            var offerCreate = canCreate && !items.some(function (entry) {
                return sameName(String(entry.name), query);
            });
            if (!items.length && !offerCreate) {
                hide();
                announce(fill(input.dataset.labelNone, "q", query));
                return;
            }
            items.forEach(function (entry, idx) {
                var opt = document.createElement("div");
                opt.id = listbox.id + "-option-" + idx;
                opt.setAttribute("role", "option");
                opt.setAttribute("aria-selected", "false");
                opt.setAttribute("data-autocomplete-id", String(entry.id));
                opt.className = OPTION_CLASS;
                opt.textContent = entry.name;
                opt.addEventListener("click", function () { choose(opt); });
                listbox.appendChild(opt);
            });
            if (offerCreate) {
                var create = document.createElement("div");
                create.id = listbox.id + "-option-create";
                create.setAttribute("role", "option");
                create.setAttribute("aria-selected", "false");
                create.setAttribute("data-autocomplete-create", query);
                create.className = OPTION_CLASS + " italic border-t border-stone-200 dark:border-stone-700";
                create.textContent = fill(createLabel, "name", query);
                create.addEventListener("click", function () { choose(create); });
                listbox.appendChild(create);
            }
            listbox.classList.remove("hidden");
            input.setAttribute("aria-expanded", "true");
            if (!items.length) {
                announce(fill(input.dataset.labelNone, "q", query));
                return;
            }
            announce(items.length === 1
                ? (input.dataset.labelCountOne || "")
                : fill(input.dataset.labelCountOther, "count", String(items.length)));
        }

        function fetchFor(query) {
            var seq = ++requestSeq;
            fetch(url + "?q=" + encodeURIComponent(query), {
                headers: { "Accept": "application/json" },
                credentials: "same-origin",
            })
                .then(function (r) {
                    if (!r.ok) throw new Error("search " + r.status);
                    return r.json();
                })
                .then(function (data) {
                    // A late answer for an older query is dropped.
                    if (seq !== requestSeq) return;
                    render(Array.isArray(data) ? data : [], query);
                })
                .catch(function () {
                    if (seq !== requestSeq) return;
                    hide();
                    announce("");
                });
        }

        input.addEventListener("input", function () {
            if (hidden) hidden.value = "";
            input.dispatchEvent(new CustomEvent("autocomplete:cleared", { bubbles: true }));
            var query = input.value.trim();
            cancel();
            // Characters, as the server counts them (not UTF-16 units).
            if (Array.from(query).length < MIN_CHARS) {
                hide();
                announce("");
                return;
            }
            timer = setTimeout(function () { fetchFor(query); }, DEBOUNCE_MS);
        });

        input.addEventListener("keydown", function (e) {
            if (e.key === "Escape") {
                // As contributor.js did: Escape in the field never reaches
                // the page's other Escape handlers.
                cancel();
                hide();
                announce("");
                e.stopImmediatePropagation();
                return;
            }
            var items = options();
            var active = listbox.querySelector("[aria-selected='true']");
            var idx = Array.prototype.indexOf.call(items, active);
            if (e.key === "ArrowDown") {
                if (!items.length) return;
                e.preventDefault();
                highlight(Math.min(idx + 1, items.length - 1));
            } else if (e.key === "ArrowUp") {
                if (!items.length) return;
                e.preventDefault();
                highlight(Math.max(idx - 1, 0));
            } else if (e.key === "Enter" && active) {
                e.preventDefault();
                e.stopImmediatePropagation();
                choose(active);
            }
        });

        var createdEvent = input.dataset.autocompleteCreatedEvent;
        if (createdEvent) {
            document.body.addEventListener(createdEvent, function onCreated(e) {
                if (!document.contains(input)) {
                    document.body.removeEventListener(createdEvent, onCreated);
                    return;
                }
                var detail = (e && e.detail) || {};
                if (detail.id === undefined || detail.id === null) return;
                cancel();
                hide();
                input.value = String(detail.name || "");
                if (hidden) hidden.value = String(detail.id);
                showRequiredError(false);
                announce("");
                // The modal closes right after (modal-close), restoring the
                // focus to this field; the next field takes it then.
                var next = byId(input.dataset.autocompleteCreatedFocus);
                if (next) setTimeout(function () { next.focus(); }, 0);
            });
        }

        if (requiredError && hidden && input.form) {
            input.form.addEventListener("submit", function (e) {
                if (hidden.value) return;
                e.preventDefault();
                cancel();
                hide();
                showRequiredError(true);
                input.focus();
            });
        }

        input.addEventListener("blur", function () {
            // Options keep the focus in the field (mousedown), so a blur
            // means the user left it: Tab, a click elsewhere.
            cancel();
            hide();
            announce("");
        });

        document.addEventListener("click", function onClick(e) {
            if (!document.contains(input)) {
                // The field was swapped out (HTMX): stop listening.
                document.removeEventListener("click", onClick);
                return;
            }
            if (!input.contains(e.target) && !listbox.contains(e.target)) {
                cancel();
                hide();
                announce("");
            }
        });
    }

    function scan(root) {
        var fields = (root || document).querySelectorAll("input[data-autocomplete-url]");
        Array.prototype.forEach.call(fields, function (input) {
            if (input.dataset.autocompleteInit === "true") return;
            // Wired only once its listbox is in the page (a later mutation
            // may bring it).
            var listbox = byId(input.dataset.autocompleteListbox);
            if (!listbox) return;
            input.dataset.autocompleteInit = "true";
            setup(input, listbox);
        });
    }

    function init() {
        scan(document);
        new MutationObserver(function () { scan(document); })
            .observe(document.body, { childList: true, subtree: true });
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", init);
    } else {
        init();
    }
})();
