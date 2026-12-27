// camera-scan.js — read a barcode with the device's camera, for households
// without a USB scanner (a phone or a laptop webcam).
//
// Every `[data-mybibli-scan-field]` gets a "Camera" button next to it, when
// the browser can open a camera at all: a secure context (HTTPS, or
// localhost) with `navigator.mediaDevices.getUserMedia`. On plain HTTP the
// button is not shown, since the browser would refuse the camera anyway.
//
// The button opens a native `<dialog>` (showModal: top layer, Escape closes
// it, and scanner-guard.js treats it as an open modal, so a USB scanner
// burst meanwhile never reaches the field behind it). The first barcode
// read closes the dialog, focus returns to the button (Rule #21), and the
// code is posted exactly as a typed or USB-scanned one — through
// scan-field.js's `window.mybibliSubmitScan`, so the same prefix checks,
// duplicate window and endpoint apply.
//
// Decoding: the browser's own `BarcodeDetector` when it reads both EAN-13
// (books, CDs, films) and Code-128 (V-code and L-code labels); otherwise
// ZXing (`/static/js/vendor/zxing.min.js`, @zxing/library v0.23.0 UMD
// build, Apache-2.0, SHA256
// 3ede94153fb0c5b67a12d7adff6decd827c2b22714fdc6faecf27a8f20937ea6),
// loaded only when the dialog first needs it. ZXing is plain JavaScript —
// no eval, no WebAssembly — so the strict CSP is unchanged.
//
// Strings come from the `camera_scan` group of the #i18n-bundle island, in
// the request locale. CSP-clean: no inline handlers or styles; the dialog
// is built with DOM calls and `textContent`, never from markup strings.
(function () {
    "use strict";

    var ZXING_SRC = "/static/js/vendor/zxing.min.js";
    // How often a frame is decoded while the camera is open.
    var DECODE_INTERVAL_MS = 120;
    // Widest frame handed to ZXing: wider costs time and reads no better.
    var MAX_DECODE_WIDTH = 960;
    // Symbologies mybibli reads: EAN-13 (ISBN, ISSN, CD and film codes),
    // EAN-8 / UPC (some CDs and films), Code-128 (its V- and L-labels).
    var NATIVE_FORMATS = ["ean_13", "ean_8", "upc_a", "upc_e", "code_128"];

    var strings = {};
    try {
        var island = document.getElementById("i18n-bundle");
        strings = (island && JSON.parse(island.textContent).camera_scan) || {};
    } catch (_) {
        strings = {};
    }
    function text(key) {
        return strings[key] || "";
    }

    function cameraAvailable() {
        return !!(window.isSecureContext
            && navigator.mediaDevices
            && typeof navigator.mediaDevices.getUserMedia === "function");
    }

    // ── Decoders ──────────────────────────────────────────────────────────

    var decoderPromise = null;

    // UPC-A (CDs, films) is an EAN-13 with a leading 0, and decoders differ
    // on which one they report: ZXing gives the 12 digits when UPC-A is among
    // its formats, some BarcodeDetector platforms give the 13. A USB scanner
    // sends a UPC-A as its 12 digits (the default setting), and mybibli keeps
    // a UPC as read, so the camera gives the 12 digits too: the same disc is
    // never catalogued twice. Other codes are untouched.
    function asScannerSends(format, value) {
        if (format === "ean_13" && /^0\d{12}$/.test(value)) return value.slice(1);
        return value;
    }

    function nativeDecoder() {
        if (typeof window.BarcodeDetector !== "function"
            || typeof window.BarcodeDetector.getSupportedFormats !== "function") {
            return Promise.resolve(null);
        }
        return window.BarcodeDetector.getSupportedFormats().then(function (supported) {
            var formats = NATIVE_FORMATS.filter(function (f) {
                return supported.indexOf(f) !== -1;
            });
            if (formats.indexOf("ean_13") === -1 || formats.indexOf("code_128") === -1) {
                return null;
            }
            var detector = new window.BarcodeDetector({ formats: formats });
            return {
                name: "native",
                detect: function (source) {
                    return detector.detect(source).then(function (found) {
                        return found.length
                            ? asScannerSends(found[0].format, found[0].rawValue)
                            : null;
                    });
                },
            };
        }).catch(function () {
            return null;
        });
    }

    var zxingScript = null;

    function loadZxing() {
        if (window.ZXing) return Promise.resolve(window.ZXing);
        if (zxingScript) return zxingScript;
        zxingScript = new Promise(function (resolve, reject) {
            var script = document.createElement("script");
            script.src = ZXING_SRC;
            script.async = true;
            script.addEventListener("load", function () {
                if (window.ZXing) resolve(window.ZXing);
                else reject(new Error("ZXing did not load"));
            });
            script.addEventListener("error", function () {
                zxingScript = null;
                reject(new Error("ZXing did not load"));
            });
            document.head.appendChild(script);
        });
        return zxingScript;
    }

    function zxingDecoder() {
        return loadZxing().then(function (Z) {
            var hints = new Map();
            hints.set(Z.DecodeHintType.POSSIBLE_FORMATS, [
                Z.BarcodeFormat.EAN_13,
                Z.BarcodeFormat.EAN_8,
                Z.BarcodeFormat.UPC_A,
                Z.BarcodeFormat.UPC_E,
                Z.BarcodeFormat.CODE_128,
            ]);
            hints.set(Z.DecodeHintType.TRY_HARDER, true);
            var reader = new Z.MultiFormatReader();
            reader.setHints(hints);
            var canvas = document.createElement("canvas");
            var ctx = canvas.getContext("2d", { willReadFrequently: true });

            return {
                name: "zxing",
                detect: function (source) {
                    var w = source.videoWidth || source.width;
                    var h = source.videoHeight || source.height;
                    if (!w || !h) return Promise.resolve(null);
                    var scale = Math.min(1, MAX_DECODE_WIDTH / w);
                    canvas.width = Math.round(w * scale);
                    canvas.height = Math.round(h * scale);
                    ctx.drawImage(source, 0, 0, canvas.width, canvas.height);
                    try {
                        var luminance = new Z.HTMLCanvasElementLuminanceSource(canvas);
                        var bitmap = new Z.BinaryBitmap(new Z.HybridBinarizer(luminance));
                        var result = reader.decodeWithState(bitmap);
                        var format = result.getBarcodeFormat() === Z.BarcodeFormat.EAN_13
                            ? "ean_13" : "other";
                        return Promise.resolve(asScannerSends(format, result.getText()));
                    } catch (e) {
                        // Nothing readable in this frame (NotFound, or a
                        // read that failed its checksum / format): next one.
                        if (e instanceof Z.NotFoundException
                            || e instanceof Z.ChecksumException
                            || e instanceof Z.FormatException) {
                            return Promise.resolve(null);
                        }
                        return Promise.reject(e);
                    } finally {
                        reader.reset();
                    }
                },
            };
        });
    }

    function getDecoder() {
        if (!decoderPromise) {
            decoderPromise = nativeDecoder().then(function (native) {
                return native || zxingDecoder();
            });
            decoderPromise.catch(function () {
                decoderPromise = null; // a failed load is retried next time
            });
        }
        return decoderPromise;
    }

    // ── Dialog ────────────────────────────────────────────────────────────

    var dialog = null;
    var video = null;
    var status = null;
    // The session open now: { field, trigger, stream, timer, id }.
    var session = null;
    var sessionCounter = 0;

    function el(tag, className, attrs) {
        var node = document.createElement(tag);
        if (className) node.className = className;
        if (attrs) {
            Object.keys(attrs).forEach(function (name) {
                node.setAttribute(name, attrs[name]);
            });
        }
        return node;
    }

    function buildDialog() {
        dialog = el("dialog",
            "camera-scan-dialog m-auto w-full max-w-lg rounded-lg p-0 bg-white dark:bg-stone-900 text-stone-900 dark:text-stone-100 border border-stone-200 dark:border-stone-700 shadow-xl backdrop:bg-black/60",
            {
                id: "camera-scan-dialog",
                "aria-labelledby": "camera-scan-title",
                "aria-describedby": "camera-scan-hint",
            });
        var body = el("div", "p-4 flex flex-col gap-3");

        var title = el("h2", "text-lg font-bold", { id: "camera-scan-title" });
        title.textContent = text("title");

        var frame = el("div", "relative w-full aspect-[4/3] bg-black rounded-md overflow-hidden");
        video = el("video", "w-full h-full object-cover", {
            id: "camera-scan-video",
            playsinline: "",
            muted: "",
            "aria-hidden": "true",
        });
        video.muted = true;
        // The aiming line: a barcode held across it is read.
        var aim = el("div", "absolute inset-x-6 top-1/2 h-0.5 bg-red-500/80 pointer-events-none", {
            "aria-hidden": "true",
        });
        frame.appendChild(video);
        frame.appendChild(aim);

        var hint = el("p", "text-sm text-stone-600 dark:text-stone-300", { id: "camera-scan-hint" });
        hint.textContent = text("hint");

        status = el("p", "text-sm font-medium text-stone-700 dark:text-stone-200 min-h-[1.25rem]", {
            id: "camera-scan-status",
            role: "status",
            "aria-live": "polite",
        });

        var close = el("button",
            "self-end px-4 py-2 min-h-[44px] md:min-h-[36px] bg-stone-300 dark:bg-stone-700 rounded-md font-semibold hover:bg-stone-400 dark:hover:bg-stone-600 focus:outline-none focus:ring-2 focus:ring-indigo-500",
            { type: "button", id: "camera-scan-close", "data-camera-scan-close": "" });
        close.textContent = text("close");
        close.addEventListener("click", function () {
            dialog.close();
        });

        body.appendChild(title);
        body.appendChild(frame);
        body.appendChild(hint);
        body.appendChild(status);
        body.appendChild(close);
        dialog.appendChild(body);

        // Escape, the Close button and a successful read all end here.
        dialog.addEventListener("close", endSession);
        // Escape belongs to this dialog: the page's own Escape handlers
        // (mybibli.js clears #title-form-container and prevents the
        // default) must not see it, or the first Escape empties the title
        // form behind the dialog and leaves the dialog open. Only the
        // propagation stops: the browser's close request still runs.
        dialog.addEventListener("keydown", function (e) {
            if (e.key === "Escape") e.stopPropagation();
        });
        // A click on the backdrop (the dialog element itself, outside its
        // content box) closes it too.
        dialog.addEventListener("click", function (e) {
            if (e.target === dialog) dialog.close();
        });
        document.body.appendChild(dialog);
    }

    function setStatus(key, variant) {
        if (!status) return;
        status.textContent = text(key);
        status.setAttribute("data-camera-scan-state", key);
        status.classList.toggle("text-red-700", variant === "error");
        status.classList.toggle("dark:text-red-300", variant === "error");
    }

    function errorKey(err) {
        var name = err && err.name;
        if (name === "NotAllowedError" || name === "SecurityError") return "error_denied";
        if (name === "NotFoundError" || name === "OverconstrainedError") return "error_no_camera";
        if (name === "NotReadableError" || name === "AbortError") return "error_busy";
        return "error_failed";
    }

    function stopStream(s) {
        if (s && s.stream) {
            s.stream.getTracks().forEach(function (track) {
                try { track.stop(); } catch (_) { /* ignore */ }
            });
            s.stream = null;
        }
        if (s && s.timer) {
            clearTimeout(s.timer);
            s.timer = null;
        }
    }

    function endSession() {
        var s = session;
        session = null;
        if (video) {
            try { video.pause(); } catch (_) { /* ignore */ }
            video.srcObject = null;
        }
        if (!s) return;
        stopStream(s);
        // Rule #21 — focus goes back to what held it before the dialog
        // opened (the Camera button), if it is still on the page.
        if (s.trigger && document.contains(s.trigger)) {
            try { s.trigger.focus(); } catch (_) { /* ignore */ }
        }
        if (s.code) {
            window.mybibliSubmitScan(s.field, s.code);
        }
    }

    function scanLoop(s, decoder) {
        if (session !== s) return;
        var ready = video.readyState >= 2 && video.videoWidth > 0;
        var attempt = ready ? decoder.detect(video) : Promise.resolve(null);
        attempt.then(function (code) {
            if (session !== s) return;
            code = code ? String(code).trim() : "";
            if (code) {
                s.code = code;
                dialog.close(); // endSession posts it
                return;
            }
            s.timer = setTimeout(function () { scanLoop(s, decoder); }, DECODE_INTERVAL_MS);
        }, function () {
            if (session !== s) return;
            stopStream(s);
            setStatus("error_failed", "error");
        });
    }

    function open(field, trigger) {
        if (!dialog) buildDialog();
        if (dialog.open) return;
        sessionCounter += 1;
        var s = { field: field, trigger: trigger, stream: null, timer: null, code: "", id: sessionCounter };
        session = s;
        setStatus("starting");
        dialog.showModal();

        navigator.mediaDevices.getUserMedia({
            audio: false,
            video: {
                facingMode: { ideal: "environment" },
                width: { ideal: 1280 },
                height: { ideal: 720 },
            },
        }).then(function (stream) {
            if (session !== s) {
                stream.getTracks().forEach(function (t) { t.stop(); });
                return null;
            }
            s.stream = stream;
            video.srcObject = stream;
            return Promise.all([video.play(), getDecoder()]);
        }).then(function (started) {
            if (!started || session !== s) return;
            setStatus("scanning");
            scanLoop(s, started[1]);
        }).catch(function (err) {
            if (session !== s) return;
            stopStream(s);
            setStatus(errorKey(err), "error");
        });
    }

    // ── Buttons ───────────────────────────────────────────────────────────

    var CAMERA_ICON = "M4 7h3l2-2h6l2 2h3a1 1 0 011 1v10a1 1 0 01-1 1H4a1 1 0 01-1-1V8a1 1 0 011-1zm8 3a3 3 0 100 6 3 3 0 000-6z";

    function addButton(field) {
        if (field.hasAttribute("data-camera-scan-wired")) return;
        field.setAttribute("data-camera-scan-wired", "");

        var button = el("button",
            "camera-scan-button shrink-0 inline-flex items-center gap-2 px-3 min-h-[44px] md:min-h-[36px] text-sm font-medium rounded-md border border-stone-300 dark:border-stone-600 bg-white dark:bg-stone-800 text-stone-700 dark:text-stone-200 hover:bg-stone-50 dark:hover:bg-stone-700 focus:outline-none focus:ring-2 focus:ring-indigo-500",
            { type: "button", "data-camera-scan-for": field.id || "" });
        var svgNs = "http://www.w3.org/2000/svg";
        var svg = document.createElementNS(svgNs, "svg");
        svg.setAttribute("viewBox", "0 0 24 24");
        svg.setAttribute("class", "w-5 h-5");
        svg.setAttribute("fill", "none");
        svg.setAttribute("stroke", "currentColor");
        svg.setAttribute("stroke-width", "1.75");
        svg.setAttribute("aria-hidden", "true");
        var path = document.createElementNS(svgNs, "path");
        path.setAttribute("stroke-linejoin", "round");
        path.setAttribute("d", CAMERA_ICON);
        svg.appendChild(path);
        var label = el("span");
        label.textContent = text("button");
        button.appendChild(svg);
        button.appendChild(label);
        button.addEventListener("click", function () {
            open(field, button);
        });

        // Field and button side by side; the field keeps its own width
        // classes and grows to fill the row. Moving a focused input drops
        // its focus, so it is given back (the catalog field is autofocused).
        var hadFocus = document.activeElement === field;
        var row = el("div", "flex items-stretch gap-2");
        field.parentNode.insertBefore(row, field);
        row.appendChild(field);
        row.appendChild(button);
        field.classList.add("min-w-0");
        if (hadFocus) {
            try { field.focus(); } catch (_) { /* ignore */ }
        }
    }

    function init() {
        if (!cameraAvailable() || typeof window.mybibliSubmitScan !== "function") return;
        document.querySelectorAll("[data-mybibli-scan-field]").forEach(addButton);
    }

    if (document.readyState === "loading") {
        document.addEventListener("DOMContentLoaded", init);
    } else {
        init();
    }

    // Exposed for tests: decode a canvas or image with the decoder the
    // dialog would use; resolves to the code read, or null.
    window.mybibliCameraScan = {
        decode: function (source) {
            return getDecoder().then(function (d) { return d.detect(source); });
        },
        decoderName: function () {
            return getDecoder().then(function (d) { return d.name; });
        },
    };
})();
