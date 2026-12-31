// The site's Access options (#264), matching the game's: colour palette and
// the dyslexia-friendly font. Remembered in this browser only (no cookies).
(function () {
  var root = document.documentElement;
  function get(k) { try { return localStorage.getItem(k); } catch (e) { return null; } }
  function set(k, v) { try { localStorage.setItem(k, v); } catch (e) { /* private mode */ } }
  var palettes = ["standard", "colourblind", "high-contrast"];
  var saved = get("palette");
  if (palettes.indexOf(saved) >= 0) root.setAttribute("data-palette", saved);
  if (get("dyslexic") === "1") root.classList.add("dyslexic");
  document.addEventListener("DOMContentLoaded", function () {
    var sel = document.getElementById("palette");
    var dys = document.getElementById("dyslexic");
    if (sel) {
      sel.value = root.getAttribute("data-palette");
      sel.addEventListener("change", function () { root.setAttribute("data-palette", sel.value); set("palette", sel.value); });
    }
    if (dys) {
      dys.checked = root.classList.contains("dyslexic");
      dys.addEventListener("change", function () { root.classList.toggle("dyslexic", dys.checked); set("dyslexic", dys.checked ? "1" : "0"); });
    }
  });
})();

// The Features page (#265): filter the cards by area, and open screenshots
// in a lightbox. Without JavaScript every card shows and each screenshot is
// a plain link to the image.
document.addEventListener("DOMContentLoaded", function () {
  var list = document.querySelector(".feature-list");
  if (!list) return;
  var cards = Array.prototype.slice.call(list.querySelectorAll(".feature"));
  var filter = document.querySelector(".filter");
  var count = document.querySelector(".filter-count");
  var buttons = Array.prototype.slice.call(filter.querySelectorAll("button"));
  function show(area) {
    var n = 0;
    cards.forEach(function (c) {
      var on = !area || c.getAttribute("data-area") === area;
      c.hidden = !on;
      if (on) n += 1;
    });
    buttons.forEach(function (b) { b.setAttribute("aria-pressed", String(b.getAttribute("data-area") === area)); });
    count.textContent = "Showing " + n + " of " + cards.length + " features.";
  }
  buttons.forEach(function (b) { b.addEventListener("click", function () { show(b.getAttribute("data-area")); }); });
  filter.hidden = false;

  lightbox(function () {
    return cards.filter(function (c) { return !c.hidden; }).map(function (c) { return c.querySelector("a.shot"); });
  });
});

// Opens the page's `a.shot` links in its lightbox. `links` gives the ones to
// step through.
function lightbox(links) {
  var box = document.querySelector(".lightbox");
  if (!box || typeof box.showModal !== "function") return;
  var img = box.querySelector("img");
  var cap = box.querySelector("figcaption");
  var current = null;
  function open(link) {
    current = link;
    img.src = link.getAttribute("href");
    img.alt = link.querySelector("img").alt;
    cap.textContent = link.getAttribute("data-caption");
    if (!box.open) box.showModal();
  }
  function step(d) {
    var all = links();
    var i = all.indexOf(current);
    if (i < 0) return;
    open(all[(i + d + all.length) % all.length]);
  }
  document.addEventListener("click", function (e) {
    var link = e.target.closest("a.shot");
    if (!link) return;
    e.preventDefault();
    open(link);
  });
  box.addEventListener("click", function (e) {
    if (e.target === box || e.target.hasAttribute("data-close")) box.close();
    var s = e.target.getAttribute("data-step");
    if (s) step(Number(s));
  });
  box.addEventListener("keydown", function (e) {
    if (e.key === "ArrowLeft") { e.preventDefault(); step(-1); }
    if (e.key === "ArrowRight") { e.preventDefault(); step(1); }
  });
  // Escape closes the dialog natively; give focus back to the card.
  box.addEventListener("close", function () { if (current) current.focus(); });
}

// The Press kit: the lightbox, and a copy button after each description.
// Without JavaScript the pictures are plain links and there are no buttons.
document.addEventListener("DOMContentLoaded", function () {
  var words = document.querySelector("[data-copy]");
  if (!words) return;
  lightbox(function () { return Array.prototype.slice.call(document.querySelectorAll("a.shot")); });
  if (!navigator.clipboard) return;
  words.querySelectorAll("h2").forEach(function (h) {
    var text = [];
    for (var p = h.nextElementSibling; p && p.tagName === "P"; p = p.nextElementSibling) {
      text.push(p.textContent.replace(/\s+/g, " ").trim());
    }
    var button = document.createElement("button");
    button.type = "button";
    button.className = "button copy";
    button.textContent = "Copy";
    button.setAttribute("aria-label", "Copy: " + h.textContent);
    button.addEventListener("click", function () {
      navigator.clipboard.writeText(text.join("\n\n")).then(
        function () { button.textContent = "Copied"; },
        function () { button.textContent = "Couldn't copy"; }
      );
      setTimeout(function () { button.textContent = "Copy"; }, 2000);
    });
    h.after(button);
  });
});

// Compare two versions (#266): the same screenshots from two releases, side
// by side or stacked under a before/after slider. The slider is a native
// range input, so arrow keys move it; reduced motion turns off its easing.
document.addEventListener("DOMContentLoaded", function () {
  var dataEl = document.getElementById("cmp-data");
  if (!dataEl) return;
  var data = JSON.parse(dataEl.textContent);
  data.base = data.base.replace(/\/?$/, "/");
  var form = document.querySelector(".compare-form");
  var selA = document.getElementById("cmp-a");
  var selB = document.getElementById("cmp-b");
  var out = document.querySelector(".compare-shots");
  var count = document.querySelector(".compare-count");
  var b = new URLSearchParams(window.location.search).get("b");
  if (b && data.versions[b]) {
    selB.value = b;
    var opts = Array.prototype.map.call(selA.options, function (o) { return o.value; });
    var older = opts[opts.indexOf(b) + 1];
    if (older) selA.value = older;
  }
  function el(tag, cls, text) {
    var e = document.createElement(tag);
    if (cls) e.className = cls;
    if (text) e.textContent = text;
    return e;
  }
  function img(version, shot, label) {
    var i = el("img");
    i.src = data.base + "v" + version + "/" + shot;
    i.alt = label + " in v" + version;
    i.loading = "lazy";
    return i;
  }
  function render() {
    var a = selA.value, bv = selB.value;
    var mode = form.querySelector("input[name=cmp-mode]:checked").value;
    var shots = data.versions[a].filter(function (s) { return data.versions[bv].indexOf(s) >= 0; });
    out.textContent = "";
    shots.forEach(function (s) {
      var label = s.replace(/^screenshot-/, "").replace(/\.png$/, "").replace(/-/g, " ");
      label = "The " + label + " screen";
      var fig = el("figure", "frame cmp-" + mode);
      if (mode === "side") {
        [[a, "Before"], [bv, "After"]].forEach(function (pair) {
          var col = el("div", "cmp-col");
          col.appendChild(img(pair[0], s, label));
          col.appendChild(el("span", "tag", pair[1] + ": v" + pair[0]));
          fig.appendChild(col);
        });
      } else {
        var stage = el("div", "cmp-stage");
        stage.appendChild(img(a, s, label));
        var top = img(bv, s, label);
        top.className = "cmp-after";
        stage.appendChild(top);
        fig.appendChild(stage);
        var range = el("input");
        range.type = "range"; range.min = 0; range.max = 100; range.value = 50;
        range.setAttribute("aria-label", "Slide between v" + a + " (left) and v" + bv + " (right): " + label);
        range.addEventListener("input", function () { stage.style.setProperty("--cut", range.value + "%"); });
        stage.style.setProperty("--cut", "50%");
        fig.appendChild(range);
        var tags = el("p", "cmp-tags");
        tags.appendChild(el("span", "tag", "Left: v" + a));
        tags.appendChild(el("span", "tag", "Right: v" + bv));
        fig.appendChild(tags);
      }
      fig.appendChild(el("figcaption", null, label));
      out.appendChild(fig);
    });
    count.textContent = a === bv ? "Pick two different versions."
      : shots.length + " screen" + (shots.length === 1 ? "" : "s") + " in both v" + a + " and v" + bv + ".";
  }
  form.addEventListener("change", render);
  form.hidden = false;
  render();
});
