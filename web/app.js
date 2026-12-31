const menu = document.querySelector("#menu");
function toggleMenu(open) {
  menu.setAttribute("aria-expanded", String(open));
  document.querySelector("header").classList.toggle("open", open);
}
menu.addEventListener("click", () => toggleMenu(menu.getAttribute("aria-expanded") !== "true"));
document.addEventListener("click", (event) => {
  if (!menu.contains(event.target)) toggleMenu(false);
});
document.addEventListener("keydown", (event) => {
  if (event.key === "Escape") toggleMenu(false);
});

// Preserve deep links from older versions of the single-page site.
if (document.body.classList.contains("index")) {
  const links = new Map([
    ["#changes", "releases.html"],
    ["#download-windows", "download.html#windows"],
    ["#download-linux", "download.html#linux"],
    ["#download", "download.html"],
    ["#privacy", "security.html"],
  ]);
  if (links.has(location.hash)) location.replace(links.get(location.hash));
}

function initTour(video) {
  const panel = video.parentElement;
  const play = panel.querySelector("[data-play]");
  const seek = panel.querySelector("input");
  const label = panel.querySelector("time");
  const scene = panel.querySelector("#scene");
  const chapters = [...document.querySelectorAll("[data-at]")];
  const fullButtons = panel.querySelectorAll("[data-full]");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const clock = (seconds) => "0:" + String(Math.floor(seconds)).padStart(2, "0");
  video.controls = false;
  panel.querySelector(".controls").hidden = false;

  function update() {
    const current = video.currentTime;
    seek.value = current;
    label.textContent = clock(current) + " / 0:20";
    const active = chapters.filter((item) => Number(item.dataset.at) <= current).pop() || chapters[0];
    chapters.forEach((item) => item.setAttribute("aria-pressed", String(item === active)));
    scene.textContent = active.textContent.trim();
    panel.classList.toggle("playing", !video.paused);
    play.setAttribute("aria-label", video.paused ? "Play demo" : "Pause demo");
  }
  async function start(at) {
    if (at !== undefined) video.currentTime = at;
    try {
      await video.play();
    } catch (error) {
      if (error.name !== "AbortError") {
        video.controls = true;
        panel.querySelector(".controls").hidden = true;
        scene.innerHTML = '<a href="media/tour.mp4">Open MP4</a>';
      }
    }
  }
  const toggle = () => (video.paused ? start() : video.pause());
  play.addEventListener("click", toggle);
  video.addEventListener("click", () => {
    if (!video.controls) toggle();
  });
  for (const event of ["timeupdate", "pause", "play", "ended", "seeked"])
    video.addEventListener(event, update);
  seek.addEventListener("input", () => {
    video.currentTime = Number(seek.value);
  });
  function focusTour() {
    panel.scrollIntoView({ behavior: reduced.matches ? "instant" : "smooth", block: "center" });
  }
  document.querySelector("[data-watch]").addEventListener("click", (event) => {
    event.preventDefault();
    focusTour();
    start(0);
    play.focus({ preventScroll: true });
  });
  chapters.forEach((item) =>
    item.addEventListener("click", () => {
      start(Number(item.dataset.at));
      if (panel.getBoundingClientRect().top < 0) focusTour();
    }),
  );
  function fullState() {
    const expanded = !!document.fullscreenElement || panel.classList.contains("expanded");
    fullButtons.forEach((button) => {
      button.setAttribute("aria-label", expanded ? "Exit full screen" : "Expand demo");
      button
        .querySelector("use")
        .setAttribute("href", "media/icons.svg#" + (expanded ? "minimize" : "maximize"));
    });
    document.body.classList.toggle("overlay", panel.classList.contains("expanded"));
  }
  function collapse() {
    panel.classList.remove("expanded");
    fullState();
  }
  fullButtons.forEach((button) =>
    button.addEventListener("click", async () => {
      if (panel.classList.contains("expanded")) return collapse();
      if (document.fullscreenElement) return document.exitFullscreen();
      try {
        await panel.requestFullscreen();
      } catch {
        panel.classList.add("expanded");
        fullState();
      }
    }),
  );
  document.addEventListener("fullscreenchange", fullState);
  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape") collapse();
  });
}

function initDocs(search) {
  const notice = document.querySelector("[data-result]");
  const sections = [...document.querySelectorAll(".reading section")];
  const links = document.querySelectorAll("aside a");
  function filter() {
    const term = search.value
      .toLowerCase()
      .trim()
      .replace(/\bbackups\b/g, "backup");
    let count = 0;
    for (const section of sections) {
      section.hidden = !section.textContent.toLowerCase().includes(term);
      if (!section.hidden) count++;
      section.querySelectorAll("details").forEach((item) => {
        if (term) item.open = item.textContent.toLowerCase().includes(term);
        else item.open = item.hasAttribute("data-open");
      });
    }
    notice.hidden = !term;
    notice.textContent = count
      ? count + (count === 1 ? " section found" : " sections found")
      : "No matching guides. Try “Linux”, “OAuth” or “Vault”.";
  }
  document.querySelectorAll("details[open]").forEach((item) => (item.dataset.open = ""));
  search.addEventListener("input", filter);
  links.forEach((link) =>
    link.addEventListener("click", () => {
      search.value = "";
      filter();
    }),
  );
}
const video = document.querySelector("video");
if (video) initTour(video);
const search = document.querySelector(".search input");
if (search) initDocs(search);
