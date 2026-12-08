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

  var box = document.querySelector(".lightbox");
  if (!box || typeof box.showModal !== "function") return;
  var img = box.querySelector("img");
  var cap = box.querySelector("figcaption");
  var current = null;
  function visibleLinks() {
    return cards.filter(function (c) { return !c.hidden; }).map(function (c) { return c.querySelector("a.shot"); });
  }
  function open(link) {
    current = link;
    img.src = link.getAttribute("href");
    img.alt = link.querySelector("img").alt;
    cap.textContent = link.getAttribute("data-caption");
    if (!box.open) box.showModal();
  }
  function step(d) {
    var links = visibleLinks();
    var i = links.indexOf(current);
    if (i < 0 || links.length === 0) return;
    open(links[(i + d + links.length) % links.length]);
  }
  list.addEventListener("click", function (e) {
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
});
