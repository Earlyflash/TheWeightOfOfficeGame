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
