// The manual's two small jobs. Without it the page reads the same: the drawn pills and the tooltip
// example keep the sample reset date in the markup, and there is no "where you are" bar (each part
// still ends with "Back to contents").
(function () {
  "use strict";

  // Copilot's AI credits reset on the 1st of the month, written as the app writes it (chrono's
  // "%-d %b", pill_model.rs): "1 Jan", English month names, whatever the locale. The tooltip example
  // writes the reset as when.rs does: the day name within six days ("Fri"), the date further out
  // ("1 Jan"), never both. The days are counted to local midnight on the 1st, as the example
  // reads 12:00 AM.
  var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  var DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
  var today = new Date(), next = new Date(today.getFullYear(), today.getMonth() + 1, 1);
  var midnight = new Date(today.getFullYear(), today.getMonth(), today.getDate());
  var away = Math.round((next - midnight) / 86400000);
  var els = document.querySelectorAll("[data-reset]");
  for (var i = 0; i < els.length; i++) els[i].textContent = next.getDate() + " " + MONTHS[next.getMonth()];
  var when = document.querySelectorAll("[data-reset-when]");
  for (var j = 0; j < when.length; j++) {
    var el = when[j];
    if (away <= 6) {
      el.textContent = DAYS[next.getDay()];
    } else {
      var n = document.createElement("span");
      n.className = "n";
      n.textContent = String(next.getDate());
      el.textContent = "";
      el.appendChild(n);
      el.appendChild(document.createTextNode(" " + MONTHS[next.getMonth()]));
    }
  }

  // Where you are: once the contents have scrolled away, a slim bar keeps a link back to them and
  // the name of the part on screen. Off again above the contents and past the last part.
  var where = document.querySelector(".m-where");
  var toc = document.getElementById("contents");
  var parts = document.querySelectorAll(".m-sec");
  if (where && toc && parts.length) {
    var name = where.querySelector("[data-where]");
    where.hidden = false;
    var queued = false;
    var update = function () {
      queued = false;
      // A jump from the contents lands the part's scroll margin below the bar: count it, or the
      // bar would still name the part before.
      var edge = where.offsetHeight + parseFloat(getComputedStyle(parts[0]).scrollMarginTop || 0) + 1;
      var current = null;
      for (var i = 0; i < parts.length; i++) {
        if (parts[i].getBoundingClientRect().top <= edge) current = parts[i];
      }
      var on = toc.getBoundingClientRect().bottom < 0 && current !== null && current.getBoundingClientRect().bottom > edge;
      if (current) {
        var h = current.querySelector("h2");
        if (h && name.textContent !== h.textContent) name.textContent = h.textContent;
      }
      if (on !== where.classList.contains("on")) where.classList.toggle("on", on);
    };
    var queue = function () {
      if (!queued) { queued = true; requestAnimationFrame(update); }
    };
    window.addEventListener("scroll", queue, { passive: true });
    window.addEventListener("resize", queue);
    update();
  }
})();
