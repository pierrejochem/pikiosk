(function () {
  var root = document.documentElement, KEY = "pikiosk-theme";
  function apply(t) {
    if (t === "aurora") root.removeAttribute("data-theme"); else root.setAttribute("data-theme", t);
    document.querySelectorAll(".themes button").forEach(function (b) { b.setAttribute("aria-pressed", String(b.dataset.t === t)); });
  }
  try { var saved = localStorage.getItem(KEY); if (saved) apply(saved); } catch (e) {}
  document.querySelectorAll(".themes button").forEach(function (b) {
    b.addEventListener("click", function () {
      apply(b.dataset.t);
      try { localStorage.setItem(KEY, b.dataset.t); } catch (e) {}
    });
  });
  document.querySelectorAll(".code-wrap").forEach(function (w) {
    var pre = w.querySelector("pre"); if (!pre) return;
    var btn = document.createElement("button");
    btn.type = "button"; btn.className = "copy"; btn.textContent = "Copy";
    btn.addEventListener("click", function () {
      var text = pre.innerText;
      (navigator.clipboard ? navigator.clipboard.writeText(text) : Promise.reject()).then(function () {
        btn.textContent = "Copied"; setTimeout(function () { btn.textContent = "Copy"; }, 1400);
      }, function () {
        var r = document.createRange(); r.selectNodeContents(pre);
        var s = getSelection(); s.removeAllRanges(); s.addRange(r);
      });
    });
    w.appendChild(btn);
  });
})();
