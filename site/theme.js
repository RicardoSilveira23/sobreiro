// Loaded in <head>, before the stylesheet, so a stored theme is set before the first paint.
// With nothing stored the page follows prefers-color-scheme, live. The nav button is a plain
// light/dark toggle: a moon in light, a sun in dark. A click switches to the other theme: it is
// stored when it differs from the system's, and a click back to the system's own theme clears the
// store, so the page follows the system again.
(function () {
  "use strict";
  var KEY = "sobreiro-theme";
  var COLOURS = { light: "#fcfbff", dark: "#0e081d" };
  var root = document.documentElement;
  var dark = window.matchMedia("(prefers-color-scheme: dark)");

  function stored() {
    try { var t = localStorage.getItem(KEY); return t === "light" || t === "dark" ? t : null; }
    catch (e) { return null; }
  }
  var choice = stored();
  function current() { return choice || (dark.matches ? "dark" : "light"); }

  function label(button, theme) {
    var text = theme === "dark" ? "Switch to light theme" : "Switch to dark theme";
    button.setAttribute("data-now", theme);
    button.setAttribute("aria-label", text);
    button.setAttribute("title", text);
  }

  // The details render: a <picture> whose <source data-theme-source> answers to the system theme.
  // A stored theme overrides it: always its dark render on screen, or never (the <img> is the light
  // one). Print always takes the light render, as it prints the light page.
  function pictures() {
    var s = document.querySelectorAll("source[data-theme-source]");
    for (var i = 0; i < s.length; i++) {
      if (!s[i].hasAttribute("data-media")) s[i].setAttribute("data-media", s[i].media);
      s[i].media = choice === "dark" ? "screen" : choice === "light" ? "not all" : s[i].getAttribute("data-media");
    }
    return s.length;
  }

  function apply() {
    var theme = current();
    pictures();
    if (choice) root.setAttribute("data-theme", choice);
    else root.removeAttribute("data-theme");
    // theme-color: each meta keeps its media query; a stored theme sets both to its colour.
    var metas = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < metas.length; i++) {
      var m = metas[i], own = /dark/.test(m.media) ? "dark" : "light";
      m.content = COLOURS[choice || own];
    }
    var buttons = document.querySelectorAll(".theme");
    for (var j = 0; j < buttons.length; j++) label(buttons[j], theme);
    root.dispatchEvent(new CustomEvent("themechange", { detail: { theme: theme } }));
  }

  root.classList.add("js");
  apply();
  // With a stored theme, set the picture's source as soon as the parser adds it, before it paints.
  if (choice && window.MutationObserver) {
    var watch = new MutationObserver(function () { if (pictures()) watch.disconnect(); });
    watch.observe(root, { childList: true, subtree: true });
    document.addEventListener("DOMContentLoaded", function () { watch.disconnect(); });
  }

  // The button comes later in the page; listen on the document.
  document.addEventListener("click", function (e) {
    var b = e.target.closest && e.target.closest(".theme");
    if (!b) return;
    var next = current() === "dark" ? "light" : "dark";
    choice = next === (dark.matches ? "dark" : "light") ? null : next;
    try { if (choice) localStorage.setItem(KEY, choice); else localStorage.removeItem(KEY); } catch (err) {}
    apply();
  });
  document.addEventListener("DOMContentLoaded", apply);
  dark.addEventListener("change", function () { if (!choice) apply(); });

  window.sobreiroTheme = current;
})();
