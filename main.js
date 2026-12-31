// ScribaDemon landing page: only language switching and the footer year.
// Both languages are present in the HTML; CSS shows one based on <html lang>.
(function () {
  var root = document.documentElement;
  var button = document.getElementById("lang");
  var STORAGE_KEY = "scriba-site-lang";

  function setLang(lang) {
    var value = lang === "en" ? "en" : "ru";
    root.setAttribute("lang", value);
    if (button) button.textContent = value === "en" ? "RU" : "EN";
    try {
      localStorage.setItem(STORAGE_KEY, value);
    } catch (error) {
      /* storage can be unavailable (file://, privacy mode) */
    }
    var meta = document.querySelector('meta[name="description"]');
    if (meta) {
      meta.setAttribute(
        "content",
        value === "en"
          ? "ScribaDemon is free local dictation for Windows 10/11: offline speech recognition (Vosk, GigaAM), a floating window at the caret, drafts, translation and spell check. Audio and text never leave your computer."
          : "ScribaDemon — бесплатная локальная диктовка для Windows 10/11: офлайн-распознавание русской и английской речи (Vosk, GigaAM), плавающее окно у курсора, черновики, перевод и проверка орфографии. Текст не отправляется в облако. Local offline dictation for Windows."
      );
    }
  }

  var initial = null;
  try {
    initial = localStorage.getItem(STORAGE_KEY);
  } catch (error) {
    /* ignore */
  }
  try {
    var query = new URLSearchParams(window.location.search).get("lang");
    if (query === "en" || query === "ru") initial = query;
  } catch (error) {
    /* ignore */
  }
  setLang(initial === "en" ? "en" : "ru");

  if (button) {
    button.addEventListener("click", function () {
      setLang(root.getAttribute("lang") === "en" ? "ru" : "en");
    });
  }

  var year = document.getElementById("year");
  if (year) year.textContent = String(new Date().getFullYear());

  // Reveal blocks on scroll; without IntersectionObserver (or with reduced
  // motion) everything stays visible, so the content never depends on JS.
  var reveals = Array.prototype.slice.call(document.querySelectorAll(".reveal"));
  var reduce = window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  if (!reduce && "IntersectionObserver" in window && reveals.length) {
    var observer = new IntersectionObserver(function (entries) {
      entries.forEach(function (entry) {
        if (entry.isIntersecting) {
          entry.target.classList.add("in");
          observer.unobserve(entry.target);
        }
      });
    }, { rootMargin: "0px 0px -8% 0px", threshold: 0.08 });
    reveals.forEach(function (node) { observer.observe(node); });
  } else {
    reveals.forEach(function (node) { node.classList.add("in"); });
  }
})();
