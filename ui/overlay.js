const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const linesEl = document.getElementById("lines");
const stage = document.getElementById("stage");

let style = null;
let lastLines = [];
let editing = false;
let hideTimer = 0;

function hexToRgba(hex, alpha) {
  const value = parseInt(hex.replace("#", ""), 16);
  return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

function applyStyle(next) {
  style = next;
  const root = document.documentElement.style;
  root.setProperty("--font-size", `${style.font_size}px`);
  root.setProperty("--font-family", `"${style.font_family}"`);
  root.setProperty("--font-weight", style.bold ? "700" : "400");
  root.setProperty("--text-color", style.text_color);
  root.setProperty("--bg", hexToRgba(style.background_color, style.background_opacity));
  document.body.classList.toggle("top", style.anchor === "top");
  render(lastLines);
}

// Preview text shown while the overlay is being moved, in the interface
// language chosen in the settings.
function sampleLines() {
  return [
    { id: -2, original: "", translation: t("overlay.sample1") },
    { id: -1, original: "", translation: t("overlay.sample2") }
  ];
}

// Only the newest lines are rendered, and the DOM is rebuilt from scratch each
// time. With at most five small nodes this is cheaper and simpler than diffing,
// and it guarantees that old nodes never accumulate.
function render(lines) {
  if (!style) return;
  const source = editing ? sampleLines() : lines;
  const visible = source.filter((l) => l.original || l.translation).slice(-style.max_lines);

  const nodes = visible.map((line) => {
    const box = document.createElement("div");
    box.className = "line";

    const main = document.createElement("span");
    main.className = "translation";
    if (line.translation) {
      main.textContent = line.translation;
    } else {
      main.textContent = line.original;
      main.classList.add("pending");
    }
    box.append(main);

    if (style.show_original && line.translation && line.original) {
      const original = document.createElement("span");
      original.className = "original";
      original.textContent = line.original;
      box.append(original);
    }
    return box;
  });
  linesEl.replaceChildren(...nodes);
  linesEl.classList.remove("hidden");
  scheduleHide();
}

function scheduleHide() {
  clearTimeout(hideTimer);
  if (editing || !style || style.hide_after_secs === 0) return;
  hideTimer = setTimeout(() => linesEl.classList.add("hidden"), style.hide_after_secs * 1000);
}

async function setEditing(value) {
  if (value) {
    const settings = await invoke("get_settings");
    setUiLanguage(settings.ui_language);
  }
  editing = value;
  document.body.classList.toggle("editing", editing);
  if (editing) {
    stage.setAttribute("data-tauri-drag-region", "");
  } else {
    stage.removeAttribute("data-tauri-drag-region");
  }
  render(lastLines);
}

async function init() {
  await listen("subtitles", (e) => {
    lastLines = e.payload;
    render(lastLines);
  });
  await listen("overlay-style", (e) => applyStyle(e.payload));
  await listen("overlay-edit", (e) => setEditing(e.payload));
  applyStyle(await invoke("overlay_style"));
}

init();
