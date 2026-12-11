/* Minimal progressive enhancements for pdflatex-rs landing page.
   Everything renders and functions cleanly without JavaScript. */
(function () {
  "use strict";

  var liveStatus = document.getElementById("live-status");

  function announce(message) {
    if (!liveStatus) return;
    liveStatus.textContent = "";
    window.setTimeout(function () {
      liveStatus.textContent = message;
    }, 20);
  }

  /* 1. Copy-to-clipboard buttons for the TeX specimen and CLI commands */
  function copyText(text) {
    if (navigator.clipboard && window.isSecureContext) {
      return navigator.clipboard.writeText(text);
    }
    return new Promise(function (resolve, reject) {
      var ta = document.createElement("textarea");
      ta.value = text;
      ta.setAttribute("readonly", "");
      ta.style.position = "fixed";
      ta.style.left = "-9999px";
      document.body.appendChild(ta);
      ta.select();
      try {
        var ok = document.execCommand("copy");
        document.body.removeChild(ta);
        if (ok) resolve();
        else reject(new Error("Copy failed"));
      } catch (err) {
        document.body.removeChild(ta);
        reject(err);
      }
    });
  }

  document.querySelectorAll("[data-copy-target]").forEach(function (btn) {
    btn.addEventListener("click", function () {
      var targetId = btn.getAttribute("data-copy-target");
      var el = targetId ? document.getElementById(targetId) : null;
      if (!el) return;
      var raw = el.getAttribute("data-copy-text") || el.textContent || "";
      var originalLabel = btn.textContent;

      copyText(raw.trim()).then(
        function () {
          btn.textContent = "Copied";
          announce("Copied to clipboard.");
          window.setTimeout(function () {
            btn.textContent = originalLabel;
          }, 1600);
        },
        function () {
          btn.textContent = "Copy manually";
          announce("Clipboard unavailable; select and copy manually.");
          window.setTimeout(function () {
            btn.textContent = originalLabel;
          }, 2000);
        }
      );
    });
  });

  /* 2. Knuthian TeX box inspector toggle on the typeset folio */
  var boxToggle = document.getElementById("toggle-boxes");
  var folioPage = document.getElementById("specimen-folio");

  if (boxToggle && folioPage) {
    boxToggle.addEventListener("click", function () {
      var showing = folioPage.classList.toggle("show-boxes");
      boxToggle.setAttribute("aria-pressed", showing ? "true" : "false");
      boxToggle.textContent = showing ? "Hide TeX boxes" : "Inspect TeX boxes";
      announce(
        showing
          ? "Showing TeX box boundaries on the typeset specimen."
          : "Hidden TeX box boundaries."
      );
    });
  }

  /* 3. Benchmark view switch: total wall time vs compile/export + warm Poppler */
  var benchCard = document.getElementById("bench-card");
  var modeButtons = document.querySelectorAll("[data-bench-mode]");

  if (benchCard && modeButtons.length) {
    modeButtons.forEach(function (btn) {
      btn.addEventListener("click", function () {
        var mode = btn.getAttribute("data-bench-mode");
        var isPhases = mode === "phases";
        benchCard.classList.toggle("mode-phases", isPhases);
        modeButtons.forEach(function (other) {
          other.setAttribute(
            "aria-pressed",
            other === btn ? "true" : "false"
          );
        });
        announce(
          isPhases
            ? "Showing compile/export and warm Poppler raster phase medians."
            : "Showing total edit-to-viewport median wall times."
        );
      });
    });
  }
})();
