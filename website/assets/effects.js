// Jellyfesh website: the home page's motion, after Misty 1.2 clause 16 (motion shows where things
// come from; reveals run once; Reduce Motion shows every state at rest) and clause 11 (glass is
// never animated). No libraries and no third-party code.
//
// * Reveals: `.reveal` rises into place once, as it scrolls into view.
// * Scrubbing: each `[data-scrub]` element gets --p (0 to 1) as the page scrolls past it, and --e
//   as its top comes up the window; the stylesheet turns them into transforms and the lyrics'
//   word-by-word fill. "pin" measures a sticky section, "leave" the hero scrolling away, and the
//   default an element crossing the window. Only elements on screen are measured, once a frame.
// * The opening: the apps' opening animation plays as it comes into view, and again on a click.
// * The tour: the held screen shows the step at the middle of the window.
// * Glows: an image with data-tint lends the hues of its artwork to the glows it names.
(() => {
  window.__fx = true;
  const root = document.documentElement;
  const still = matchMedia("(prefers-reduced-motion: reduce)");
  const clamp = (v) => Math.min(1, Math.max(0, v));

  try {
    words();
    reveals();
    openings();
    tours();
    tints();
    scrubbing();
  } catch (error) {
    root.classList.remove("fx");
    console.error(error);
  }

  // Each sung line's words become spans numbered across the whole lyric (--i of --n); a line
  // knows where its words end (--b), for its translation.
  function words() {
    for (const lyric of document.querySelectorAll("[data-lyric]")) {
      let i = 0;
      for (const sung of lyric.querySelectorAll(".sung")) {
        const list = sung.textContent.trim().split(/\s+/);
        sung.textContent = "";
        list.forEach((word, k) => {
          if (k) sung.append(" ");
          const w = document.createElement("span");
          w.className = "w";
          w.textContent = word;
          w.style.setProperty("--i", i++);
          sung.append(w);
        });
        sung.parentElement.style.setProperty("--b", i);
      }
      lyric.style.setProperty("--n", i);
    }
  }

  function reveals() {
    const items = document.querySelectorAll(".reveal");
    if (still.matches) {
      items.forEach((el) => el.classList.add("in"));
      return;
    }
    const io = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) {
          entry.target.classList.add("in");
          io.unobserve(entry.target);
        }
      }
    }, { rootMargin: "0px 0px -6% 0px" });
    items.forEach((el) => io.observe(el));
    // Someone who turns Reduce Motion on mid-page sees the rest at once.
    still.addEventListener("change", () => still.matches && items.forEach((el) => el.classList.add("in")));
  }

  // With Reduce Motion the finished icon stands there, and there is nothing to press.
  function openings() {
    for (const button of document.querySelectorAll("[data-opening]")) {
      const play = () => {
        button.classList.remove("go");
        void button.offsetWidth; // Read in between, so that the animations start over.
        button.classList.add("go");
      };
      const rest = () => (button.disabled = still.matches);
      rest();
      still.addEventListener("change", rest);
      button.addEventListener("click", play);
      const io = new IntersectionObserver((entries) => {
        if (!entries.some((entry) => entry.isIntersecting)) return;
        io.disconnect();
        play();
      }, { threshold: 0.5 });
      io.observe(button);
    }
  }

  function tours() {
    for (const tour of document.querySelectorAll("[data-tour]")) {
      const steps = [...tour.querySelectorAll("[data-step]")];
      const slides = [...tour.querySelectorAll("[data-slide]")];
      const show = (key) => {
        for (const step of steps) step.classList.toggle("on", step.dataset.step === key);
        for (const slide of slides) slide.classList.toggle("on", slide.dataset.slide === key);
      };
      show(steps[0].dataset.step);
      const io = new IntersectionObserver((entries) => {
        for (const entry of entries) if (entry.isIntersecting) show(entry.target.dataset.step);
      }, { rootMargin: "-45% 0px -45% 0px" });
      steps.forEach((step) => io.observe(step));
    }
  }

  // The two strongest hues of a picture's colourful pixels (greys say nothing about a cover), as
  // [hue, saturation %] pairs, from a 48 × 30 copy of it.
  function hues(img) {
    const canvas = document.createElement("canvas");
    canvas.width = 48;
    canvas.height = 30;
    const ctx = canvas.getContext("2d", { willReadFrequently: true });
    ctx.drawImage(img, 0, 0, canvas.width, canvas.height);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height).data;
    const bins = Array.from({ length: 12 }, () => ({ w: 0, h: 0, s: 0 }));
    for (let i = 0; i < data.length; i += 4) {
      const r = data[i], g = data[i + 1], b = data[i + 2];
      const max = Math.max(r, g, b), min = Math.min(r, g, b), chroma = max - min;
      if (chroma < 28) continue;
      let h = max === r ? (g - b) / chroma : max === g ? 2 + (b - r) / chroma : 4 + (r - g) / chroma;
      h = (h * 60 + 360) % 360;
      const light = (max + min) / 510;
      const s = chroma / 255 / (1 - Math.abs(2 * light - 1) || 1);
      const bin = bins[Math.floor(h / 30) % 12];
      const w = chroma * chroma;
      bin.w += w;
      bin.h += h * w;
      bin.s += s * w;
    }
    const ranked = bins.map((bin, i) => ({ ...bin, i })).filter((bin) => bin.w > 0).sort((a, b) => b.w - a.w);
    if (!ranked.length) return null;
    const first = ranked[0];
    const far = (bin) => Math.min(Math.abs(bin.i - first.i), 12 - Math.abs(bin.i - first.i)) >= 2;
    const second = ranked.find(far) || first;
    const pair = (bin) => [Math.round(bin.h / bin.w), Math.round(Math.min(90, Math.max(45, (bin.s / bin.w) * 100)))];
    return [pair(first), pair(second)];
  }

  function tints() {
    for (const img of document.querySelectorAll("img[data-tint]")) {
      const apply = () => {
        let found;
        try {
          found = hues(img);
        } catch (_) {
          return; // a picture the canvas may not read: the glow keeps its own colours
        }
        if (!found) return;
        for (const id of img.dataset.tint.split(" ")) {
          const glow = document.getElementById(id);
          if (!glow) continue;
          glow.style.setProperty("--h1", found[0][0]);
          glow.style.setProperty("--s1", `${found[0][1]}%`);
          glow.style.setProperty("--h2", found[1][0]);
          glow.style.setProperty("--s2", `${found[1][1]}%`);
          glow.classList.add("tinted");
        }
      };
      if (img.complete && img.naturalWidth) apply();
      img.addEventListener("load", apply);
    }
  }

  function scrubbing() {
    const parts = [...document.querySelectorAll("[data-scrub]")];
    if (!parts.length) return;
    const shown = new Set();
    let queued = false;
    let header = 0;
    const frame = () => {
      queued = false;
      const vh = window.innerHeight;
      // Every measurement first, then every write, so the page is laid out once a frame.
      const values = [...shown].map((el) => {
        const r = el.getBoundingClientRect();
        const mode = el.dataset.scrub;
        const p = mode === "pin" ? (header - r.top) / Math.max(1, r.height - vh + header)
          : mode === "leave" ? -r.top / Math.max(1, r.height)
          : (vh - r.top) / (vh + r.height);
        return [el, clamp(p), clamp((vh - r.top) / vh)];
      });
      for (const [el, p, e] of values) {
        el.style.setProperty("--p", p.toFixed(4));
        el.style.setProperty("--e", e.toFixed(4));
      }
    };
    const queue = () => {
      if (queued || still.matches) return;
      queued = true;
      requestAnimationFrame(frame);
    };
    const io = new IntersectionObserver((entries) => {
      for (const entry of entries) {
        if (entry.isIntersecting) shown.add(entry.target);
        else shown.delete(entry.target);
      }
      queue();
    });
    parts.forEach((el) => io.observe(el));
    const measure = () => {
      const top = document.querySelector(".top");
      header = top ? top.offsetHeight : 0;
      queue();
    };
    measure();
    window.addEventListener("scroll", queue, { passive: true });
    window.addEventListener("resize", measure);
    still.addEventListener("change", queue);
  }
})();
