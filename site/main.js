(function () {
  "use strict";
  var NS = "http://www.w3.org/2000/svg";
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;

  // The trunk in section: growth rings drawn from a fixed seed, so it is the same on every visit.
  var seed = 23;
  function rnd() { seed = (seed * 16807) % 2147483647; return seed / 2147483647; }
  var G1 = rnd() * 6.28, G2 = rnd() * 6.28;
  function ringPath(r, wobble) {
    var p1 = G1 + (rnd() - 0.5) * 0.5, p2 = G2 + (rnd() - 0.5) * 0.6, p3 = rnd() * 6.28;
    var a1 = wobble * (0.5 + rnd()), a2 = wobble * 0.6 * rnd(), a3 = wobble * 0.25 * rnd();
    var d = "";
    for (var deg = 0; deg <= 360; deg += 3) {
      var t = (deg - 90) * Math.PI / 180;
      var rr = r + a1 * Math.sin(2 * t + p1) + a2 * Math.sin(3 * t + p2) + a3 * Math.sin(7 * t + p3);
      d += (deg === 0 ? "M" : "L") + (rr * Math.cos(t)).toFixed(1) + " " + (rr * Math.sin(t)).toFixed(1);
    }
    return d + "Z";
  }
  function add(g, d, cls) {
    var p = document.createElementNS(NS, "path");
    p.setAttribute("d", d);
    if (cls) p.setAttribute("class", cls);
    g.appendChild(p);
    return p;
  }

  var growth = document.getElementById("growth");
  if (growth) {
    // The markup's plain rings are the no-JS picture; these replace them.
    var plain = growth.querySelector(".growth-static");
    if (plain) plain.remove();
    var woodD = ringPath(290, 7);
    add(growth, woodD, "wood");
    var rings = [];
    for (var r = 14; r < 284; r += 5 + rnd() * rnd() * 18) {
      var p = add(growth, ringPath(r, 1.5 + r * 0.03), rnd() < 0.18 ? "dark" : null);
      if (!p.getAttribute("class")) p.style.setProperty("stroke-width", (0.6 + rnd() * rnd() * 2.6).toFixed(2));
      rings.push(p);
    }
    rings.push(add(growth, woodD, "bark"));

    // One moment: the rings appear from the heart outward.
    if (!reduce) {
      rings.forEach(function (ring, i) {
        ring.style.setProperty("opacity", "0");
        ring.style.setProperty("transition", "opacity 0.8s cubic-bezier(0.16,1,0.3,1)");
        setTimeout(function () { ring.style.removeProperty("opacity"); }, 80 + i * 18);
      });
    }
  }

  // The details: the page theme picks the light or dark render, as the app follows Windows.
  // A stored theme points the <picture>'s source at its render as the page is parsed (theme.js).
  var img = document.getElementById("panel-img");
  function theme() { return window.sobreiroTheme ? window.sobreiroTheme() : "light"; }
  function show(animate) {
    if (!img) return;
    var name = "assets/img/flyout-both-" + theme() + "-purple";
    if (img.getAttribute("src") === name + "-1x.png" && !img.parentNode.querySelector("source")) return;
    var swap = function () {
      var pic = img.parentNode;
      if (pic.tagName === "PICTURE") Array.prototype.slice.call(pic.querySelectorAll("source")).forEach(function (s) { s.remove(); });
      img.src = name + "-1x.png";
      img.srcset = name + "-1x.png 1x, " + name + "-2x.png 2x";
      // The fade back waits for the new render to decode (a short timer without decode()).
      var done = function () { img.classList.remove("swap"); };
      if (img.decode) img.decode().then(done, done); else setTimeout(done, 30);
    };
    if (reduce || !animate) { swap(); return; }
    // A timer, not a frame callback, so the swap also happens in a tab that is not painting.
    img.classList.add("swap");
    setTimeout(swap, 160);
  }
  show(false);
  document.documentElement.addEventListener("themechange", function () { show(true); });
  // Print is the light page (styles.css), so it takes the light render; the screen one comes back after.
  function setRender(name) { img.src = name + "-1x.png"; img.srcset = name + "-1x.png 1x, " + name + "-2x.png 2x"; }
  if (img) {
    window.addEventListener("beforeprint", function () { setRender("assets/img/flyout-both-light-purple"); });
    window.addEventListener("afterprint", function () { setRender("assets/img/flyout-both-" + theme() + "-purple"); });
  }

  // The performance bars: once, when they come into view, each 2.0 bar shrinks from 1.1's length
  // (--from) to its own (styles.css). The page's own state is the final lengths: the start class
  // (m-pre) is added only while the bars are just below the screen, about to come in, so a capture
  // of the whole page or a print shows them as measured (print also forces the lengths in
  // styles.css). Never under reduced motion or in print.
  var charts = document.querySelector(".cmp .charts");
  if (charts && !reduce && "IntersectionObserver" in window && !window.matchMedia("print").matches) {
    var go = new IntersectionObserver(function (es) {
      var e = es[es.length - 1];
      if (!e.isIntersecting || e.intersectionRatio < 0.35) return;
      go.disconnect();
      charts.classList.add("m-go");
      charts.classList.remove("m-pre");
    }, { threshold: [0, 0.35] });
    var near = new IntersectionObserver(function (es) {
      if (!es[es.length - 1].isIntersecting) return;
      near.disconnect();
      var r = charts.getBoundingClientRect();
      if (r.top < window.innerHeight && r.bottom > 0) return;
      charts.classList.add("m-pre");
      go.observe(charts);
    }, { rootMargin: "0px 0px 320px 0px" });
    near.observe(charts);
    window.addEventListener("beforeprint", function () { near.disconnect(); go.disconnect(); charts.classList.remove("m-pre"); });
  }
})();

/* The taskbar's clock and the pill's reset date, in the visitor's own time and formats. */
(function () {
  "use strict";
  if (!window.Intl || !Intl.DateTimeFormat) return;
  var time = document.querySelector("[data-time]"), date = document.querySelector("[data-date]");
  var timeS = document.querySelector("[data-time-s]"), dateS = document.querySelector("[data-date-s]");
  // Windows' abbreviated clock, used on the narrowest taskbars: no day period, no year.
  var fDateS = new Intl.DateTimeFormat(undefined, { month: "numeric", day: "numeric" });
  function shortTime(d) {
    if (!fTime.formatToParts) return fTime.format(d);
    return fTime.formatToParts(d).filter(function (p) { return p.type !== "dayPeriod"; }).map(function (p) { return p.value; }).join("").trim();
  }
  var fTime = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
  var fDate = new Intl.DateTimeFormat(undefined, { year: "numeric", month: "numeric", day: "numeric" });
  var timer;
  function tick() {
    var now = new Date();
    if (time) time.textContent = fTime.format(now);
    if (date) date.textContent = fDate.format(now);
    if (timeS) timeS.textContent = shortTime(now);
    if (dateS) dateS.textContent = fDateS.format(now);
    clearTimeout(timer);
    timer = setTimeout(tick, 60000 - (now.getTime() % 60000) + 20);
  }
  tick();
  document.addEventListener("visibilitychange", function () { if (!document.hidden) tick(); });
  // Copilot's AI credits reset on the 1st of the month. The date as the app writes it (chrono's
  // "%-d %b", pill_model.rs): "1 Jan", English month names, whatever the locale. Not Intl's en-GB,
  // which writes September "Sept".
  var MONTHS = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
  var now = new Date(), next = new Date(now.getFullYear(), now.getMonth() + 1, 1);
  window.sobreiroReset = next.getDate() + " " + MONTHS[next.getMonth()];
})();

/* The live pills: the taskbar's pill at real size and the hero's at twice its size are the same
   drawing, played by one clock. A short session plays through them: session and week count up and
   the rings fill, the session crosses 70% (amber) and 90% (red), Copilot's credits creep up; then a
   calm reset to the fresh figures. Twice: shortly after load, then 20 s later, counted only while the
   hero is on screen and the tab is visible; then both rest on the fresh figures. Under reduced motion
   they stay at the fresh figures. The button by the hero chip pauses the play (WCAG 2.2.2: it starts on
   its own and lasts over 5 s): the pills ease back to the fresh figures and hold, for the visit
   (sessionStorage); play starts a fresh one. Once
   the plays are over it offers one more. Both pills take every frame from the one clock, so a pause
   and a resume keep them in step. */
(function () {
  "use strict";
  var pills = Array.prototype.map.call(document.querySelectorAll("[data-pill]"), function (el) {
    var p = { el: el, fig: {}, arc: {}, bar: el.querySelector("[data-bar]"), reset: el.querySelector("[data-reset]") };
    ["s", "w", "a"].forEach(function (k) { p.fig[k] = el.querySelector('[data-f="' + k + '"]'); });
    ["s", "w"].forEach(function (k) {
      var c = el.querySelector('[data-r="' + k + '"]');
      p.arc[k] = { el: c, r: +c.getAttribute("r") };
    });
    return p;
  });
  if (!pills.length) return;
  var reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  var FRESH = { s: 15, w: 45, a: 17 }, PEAK = { s: 93, w: 73, a: 31 };
  var UP = 5200, HOLD = 1500, DIP = 320, BACK = 700, TOTAL = UP + HOLD + DIP + BACK, EVERY = 20000, PLAYS = 2;

  // The reset date in the visitor's locale, in every pill (the states' too) and the labels.
  if (window.sobreiroReset) Array.prototype.forEach.call(document.querySelectorAll("[data-reset]"), function (el) { el.textContent = window.sobreiroReset; });
  pills.forEach(function (p) {
    var text = window.sobreiroReset || (p.reset && p.reset.textContent);
    var label = p.el.getAttribute("aria-label");
    if (label && text) p.el.setAttribute("aria-label", label.replace(/(AI credits \d+%)[^.]*\./, "$1, resetting " + text + "."));
  });

  function level(v) { return v >= 90 ? "hot" : v >= 70 ? "warn" : ""; }
  function setLevel(el, v) { var l = level(v); if (l) el.setAttribute("data-level", l); else el.removeAttribute("data-level"); }
  var last = {}, cur = { s: FRESH.s, w: FRESH.w, a: FRESH.a }, opacity = 1;
  // As the app: the arc starts at 12 o'clock with round caps, so it spans its percentage less
  // half a stroke at each end; at least half a degree, and full from 100%.
  function draw(v) {
    ["s", "w", "a"].forEach(function (k) {
      cur[k] = v[k];
      var n = Math.round(v[k]);
      if (last[k] === n) return;
      last[k] = n;
      pills.forEach(function (p) {
        p.fig[k].textContent = n + "%";
        if (k === "a") { p.bar.style.setProperty("--f", n / 100); setLevel(p.bar, n); return; }
        var a = p.arc[k], C = 2 * Math.PI * a.r;
        var len = n >= 100 ? C : Math.max(n / 100 * C - 3, 0.5 * Math.PI / 180 * a.r);
        if (n <= 0) a.el.style.setProperty("visibility", "hidden"); else a.el.style.removeProperty("visibility");
        a.el.setAttribute("stroke-dasharray", len.toFixed(2) + " " + (C + 4).toFixed(2));
        setLevel(a.el, n);
      });
    });
  }
  function fade(o) { opacity = o === "" ? 1 : +o; pills.forEach(function (p) { if (o === "") p.el.style.removeProperty("opacity"); else p.el.style.setProperty("opacity", o); }); }
  draw(FRESH);
  // Print shows the fresh figures, whatever moment the play is at (rest() also ends a pause's easing).
  var settling = 0;
  function rest() { if (settling) { cancelAnimationFrame(settling.raf); clearTimeout(settling.timer); settling = 0; } draw(FRESH); fade(""); }
  window.addEventListener("beforeprint", rest);
  var printing = window.matchMedia("print");
  if (printing.addEventListener) printing.addEventListener("change", function (e) { if (e.matches) rest(); });
  if (reduce) return;

  // A pause eases both pills from wherever the play is back to the fresh figures (about 300 ms, from
  // the one clock, so they stay in step) and holds there. A timer finishes it in a tab not painting.
  var SETTLE = 300;
  function settle() {
    if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) { rest(); return; }
    var from = { s: cur.s, w: cur.w, a: cur.a }, o0 = opacity, t0 = performance.now();
    if (settling) { cancelAnimationFrame(settling.raf); clearTimeout(settling.timer); }
    var s = { raf: 0, timer: setTimeout(rest, SETTLE + 80) };
    settling = s;
    (function tick(now) {
      if (settling !== s) return;
      var k = Math.min(1, (now - t0) / SETTLE), e = 1 - Math.pow(1 - k, 3);
      if (k >= 1) { rest(); return; }
      draw({ s: from.s + (FRESH.s - from.s) * e, w: from.w + (FRESH.w - from.w) * e, a: from.a + (FRESH.a - from.a) * e });
      fade((o0 + (1 - o0) * e).toFixed(3));
      s.raf = requestAnimationFrame(tick);
    })(t0);
  }
  function ease(t) { return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; }
  function mix(t) {
    var e = ease(t);
    return { s: FRESH.s + (PEAK.s - FRESH.s) * e, w: FRESH.w + (PEAK.w - FRESH.w) * Math.min(1, e * 1.08), a: FRESH.a + (PEAK.a - FRESH.a) * e };
  }
  function frame(ms) {
    if (ms < UP) { fade(""); draw(mix(ms / UP)); }
    else if (ms < UP + HOLD) draw(PEAK);
    else if (ms < UP + HOLD + DIP) { var d = (ms - UP - HOLD) / DIP; fade((1 - 0.75 * d).toFixed(3)); }
    else if (ms < TOTAL) { draw(FRESH); var b = (ms - UP - HOLD - DIP) / BACK; fade((0.25 + 0.75 * (1 - Math.pow(1 - b, 3))).toFixed(3)); }
    else { draw(FRESH); fade(""); }
  }

  var KEY = "sobreiro-sample-paused";
  function storedPause() { try { return sessionStorage.getItem(KEY) === "1"; } catch (e) { return false; } }
  var inView = false, playing = false, elapsed = 0, wait = 1200, stamp = 0, pending = 0, plays = 0, paused = storedPause();
  var button = document.querySelector(".play");
  // Its name says what a press does: pause while a play runs or is due, play when paused or over.
  function label() {
    if (!button) return;
    var willPlay = paused || plays >= PLAYS;
    var text = willPlay ? "Play the sample" : "Pause the sample";
    button.setAttribute("data-state", willPlay ? "paused" : "playing");
    button.setAttribute("aria-label", text);
    button.setAttribute("title", text);
  }
  // While the page is printed (or shown as print) the play holds on the fresh figures.
  function active() { return inView && !document.hidden && !paused && !printing.matches; }
  // Each pill is its own layer only while it plays.
  function layer(on) { pills.forEach(function (p) { p.el.classList.toggle("playing", on); }); }
  function step(now) {
    pending = 0;
    // Real elapsed time; a play caps its step so a dropped frame does not jump the figures.
    // Time off screen or in a hidden tab does not count: kick() restarts the stamp.
    var dt = now - stamp;
    stamp = now;
    if (!active()) { if (printing.matches) rest(); return; }
    if (playing) {
      if (settling) rest();
      elapsed += Math.min(dt, 64);
      frame(elapsed);
      if (elapsed >= TOTAL) { playing = false; layer(false); plays++; wait = EVERY; label(); }
    } else {
      wait -= dt;
      if (wait <= 0) { playing = true; elapsed = 0; layer(true); }
    }
    schedule();
  }
  function schedule() {
    if (pending || !active() || plays >= PLAYS) return;
    if (playing) pending = requestAnimationFrame(step);
    else pending = setTimeout(function () { step(performance.now()); }, 250);
  }
  function kick() { stamp = performance.now(); schedule(); }
  document.addEventListener("visibilitychange", kick);
  if (printing.addEventListener) printing.addEventListener("change", function (e) { if (!e.matches) kick(); });
  function store(on) { try { if (on) sessionStorage.setItem(KEY, "1"); else sessionStorage.removeItem(KEY); } catch (e) {} }
  if (button) {
    label();
    button.addEventListener("click", function () {
      if (!paused && plays < PLAYS) {
        // Pause: ease back to the fresh figures and hold. The play stopped part way is dropped;
        // a resume starts a fresh one.
        paused = true;
        store(true);
        layer(false);
        if (playing) settle();
        playing = false; elapsed = 0;
      } else {
        // Play: a fresh play now (once the plays are over, one more).
        rest();
        paused = false;
        store(false);
        if (plays >= PLAYS) plays = PLAYS - 1;
        playing = false; wait = 0;
      }
      label();
      kick();
    });
  }
  // Both pills live in the hero; it plays while any of the hero is on screen.
  var hero = document.querySelector(".hero");
  if ("IntersectionObserver" in window && hero) {
    new IntersectionObserver(function (es) { inView = es[es.length - 1].isIntersecting; kick(); }).observe(hero);
  } else { inView = true; kick(); }
})();

/* The requests drawing, live: one calm beat. Each time the drawing comes into view a dot leaves
   Sobreiro for each address, together, and comes back hollow, once (about 3 s, under WCAG 2.2.2's
   5 s, so it needs no pause control); then it stops.
   Nothing else moves. Only while the drawing is on screen and the tab is visible; under reduced
   motion it stays still. Paths come from the boxes themselves, so the dots follow the lines in both
   layouts. */
(function () {
  "use strict";
  var map = document.querySelector(".flow-map"), flow = map && map.closest(".flow");
  if (!map || !("IntersectionObserver" in window)) return;
  if (window.matchMedia("(prefers-reduced-motion: reduce)").matches) return;
  var app = map.querySelector(".node-app"), out = map.querySelector(".out"), outs = map.querySelectorAll(".out .node");
  var dots = [map.querySelector('[data-pk="req-a"]'), map.querySelector('[data-pk="req-g"]')];
  if (!app || !out || outs.length < 2 || !dots[0] || !dots[1]) return;
  flow.classList.add("live");

  var START = 700, GO = 1000, STAY = 350, END = START + 2 * GO + STAY, paths = [];
  function box(el, m) {
    var r = el.getBoundingClientRect();
    return { l: r.left - m.left, t: r.top - m.top, r: r.right - m.left, b: r.bottom - m.top, cy: (r.top + r.bottom) / 2 - m.top };
  }
  function measure() {
    var m = map.getBoundingClientRect(), a = box(app, m), o = box(out, m);
    var spine = o.l + (parseFloat(getComputedStyle(out, "::before").left) || 0);
    var row = o.l > a.r;
    paths = [0, 1].map(function (i) {
      var t = box(outs[i], m), p0 = row ? [a.r, a.cy] : [spine, a.b];
      return [p0, [spine, p0[1]], [spine, t.cy], [t.l - 4, t.cy]];
    });
  }
  function at(pts, f) {
    var lens = [], total = 0, i;
    for (i = 1; i < pts.length; i++) { var d = Math.hypot(pts[i][0] - pts[i - 1][0], pts[i][1] - pts[i - 1][1]); lens.push(d); total += d; }
    var want = f * total;
    for (i = 0; i < lens.length; i++) {
      if (want <= lens[i] || i === lens.length - 1) {
        var k = lens[i] ? Math.min(1, want / lens[i]) : 1;
        return [pts[i][0] + (pts[i + 1][0] - pts[i][0]) * k, pts[i][1] + (pts[i + 1][1] - pts[i][1]) * k];
      }
      want -= lens[i];
    }
    return pts[pts.length - 1];
  }
  function ease(t) { return t < 0.5 ? 4 * t * t * t : 1 - Math.pow(-2 * t + 2, 3) / 2; }
  // Out from START, a short stay at the address, then back hollow.
  function frame(t) {
    dots.forEach(function (el, i) {
      var f, back = false;
      if (t >= START && t < START + GO) f = (t - START) / GO;
      else if (t >= START + GO + STAY && t < START + 2 * GO + STAY) { f = (t - START - GO - STAY) / GO; back = true; }
      else { el.style.setProperty("opacity", "0"); return; }
      var p = at(paths[i], ease(back ? 1 - f : f));
      el.classList.toggle("back", back);
      el.style.setProperty("opacity", String(Math.min(1, f * 6, (1 - f) * 6)));
      el.style.setProperty("transform", "translate(" + p[0].toFixed(1) + "px," + p[1].toFixed(1) + "px)");
    });
  }

  var inView = false, raf = 0, stamp = 0, t = END;
  function active() { return inView && !document.hidden && t < END; }
  function step(now) {
    raf = 0;
    if (!active()) { flow.classList.remove("beat"); return; }
    t = Math.min(t + Math.min(now - stamp, 250), END);
    stamp = now;
    frame(t);
    if (t >= END) { dots.forEach(function (el) { el.style.setProperty("opacity", "0"); }); flow.classList.remove("beat"); return; }
    raf = requestAnimationFrame(step);
  }
  function kick() { if (!raf && active()) { flow.classList.add("beat"); stamp = performance.now(); raf = requestAnimationFrame(step); } }
  measure();
  if ("ResizeObserver" in window) new ResizeObserver(measure).observe(map);
  if (document.fonts && document.fonts.ready) document.fonts.ready.then(measure);
  document.addEventListener("visibilitychange", kick);
  // Each entry into view plays the beat again from its start.
  new IntersectionObserver(function (es) {
    var now = es[es.length - 1].isIntersecting;
    if (now && !inView) t = 0;
    inView = now;
    kick();
  }, { threshold: 0.25 }).observe(map);
})();
