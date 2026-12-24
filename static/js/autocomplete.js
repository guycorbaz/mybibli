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

    function setup(input) {
        var listbox = byId(input.dataset.autocompleteListbox);
        if (!listbox) return;
        var url = input.dataset.autocompleteUrl;
        var hidden = byId(input.dataset.autocompleteHidden);
        var status = byId(input.dataset.autocompleteStatus);
        var requiredError = byId(input.dataset.autocompleteRequiredError);
        var timer = null;
        var requestSeq = 0;

        input.setAttribute("role", "combobox");
        input.setAttribute("aria-expanded", "false");
        input.setAttribute("aria-autocomplete", "list");
        input.setAttribute("aria-controls", listbox.id);
        listbox.setAttribute("role", "listbox");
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
                input.setAttribute("aria-invalid", "true");
                input.setAttribute("aria-describedby", requiredError.id);
            } else {
                input.removeAttribute("aria-invalid");
                input.removeAttribute("aria-describedby");
            }
        }

        function choose(item) {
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
            if (!items.length) {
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
                // mousedown keeps the focus in the field; click chooses.
                opt.addEventListener("mousedown", function (e) { e.preventDefault(); });
                opt.addEventListener("click", function () { choose(opt); });
                listbox.appendChild(opt);
            });
            listbox.classList.remove("hidden");
            input.setAttribute("aria-expanded", "true");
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
                    if (seq === requestSeq) hide();
                });
        }

        input.addEventListener("input", function () {
            if (hidden) hidden.value = "";
            input.dispatchEvent(new CustomEvent("autocomplete:cleared", { bubbles: true }));
            var query = input.value.trim();
            clearTimeout(timer);
            if (query.length < MIN_CHARS) {
                requestSeq++;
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
                hide();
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

        if (requiredError && hidden && input.form) {
            input.form.addEventListener("submit", function (e) {
                if (hidden.value) return;
                e.preventDefault();
                hide();
                showRequiredError(true);
                input.focus();
            });
        }

        document.addEventListener("click", function (e) {
            if (!input.contains(e.target) && !listbox.contains(e.target)) hide();
        });
    }

    function scan(root) {
        var fields = (root || document).querySelectorAll("input[data-autocomplete-url]");
        Array.prototype.forEach.call(fields, function (input) {
            if (input.dataset.autocompleteInit === "true") return;
            input.dataset.autocompleteInit = "true";
            setup(input);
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
