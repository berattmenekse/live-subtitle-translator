const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const linesEl = document.getElementById("lines");
const stage = document.getElementById("stage");

let style = null;
let lastLines = [];
let editing = false;
let history = false;
let hideTimer = 0;

function hexToRgba(hex, alpha) {
  const value = parseInt(hex.replace("#", ""), 16);
  return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

async function applyStyle(next) {
  style = next;
  await ensureFont(style.font_family);
  const root = document.documentElement.style;
  root.setProperty("--font-size", `${style.font_size}px`);
  root.setProperty("--font-family", fontStack(style.font_family));
  root.setProperty("--font-weight", style.bold ? "700" : "400");
  root.setProperty("--text-color", style.text_color);
  root.setProperty("--bg", hexToRgba(style.background_color, style.background_opacity));
  document.body.classList.toggle("top", style.orientation === "horizontal" && style.anchor === "top");
  document.body.classList.toggle("vertical", style.orientation === "vertical");
  render(lastLines);
}

// The overlay shows texts of its own (preview, history header) in the
// interface language chosen in the settings.
async function syncLanguage() {
  const settings = await invoke("get_settings");
  setUiLanguage(settings.ui_language);
}

// Preview text shown while the overlay is being moved.
function sampleLines() {
  return [
    { id: -2, original: "", translation: t("overlay.sample1"), is_final: true },
    { id: -1, original: "", translation: t("overlay.sample2"), is_final: true }
  ];
}

function lineNode(line) {
  const box = document.createElement("div");
  box.className = "line";
  box.classList.toggle("live", !line.is_final);

  const main = document.createElement("span");
  main.className = "translation";
  if (line.translation) {
    main.textContent = line.translation;
  } else {
    main.textContent = line.original;
    main.classList.add("pending");
  }
  box.append(main);

  const showOriginal = style.show_original || history;
  if (showOriginal && line.translation && line.original) {
    const original = document.createElement("span");
    original.className = "original";
    original.textContent = line.original;
    box.append(original);
  }
  return box;
}

// The DOM is rebuilt from scratch on each update. Even the history view has
// at most a few hundred small nodes, so this stays cheap, and it guarantees
// that old nodes never accumulate.
function render(lines) {
  if (!style) return;
  const withText = (editing ? sampleLines() : lines).filter((l) => l.original || l.translation);

  if (history) {
    // Stay at the newest sentence unless the user scrolled up to read.
    const atBottom = linesEl.scrollHeight - linesEl.scrollTop - linesEl.clientHeight < 40;
    if (withText.length === 0) {
      const empty = document.createElement("div");
      empty.className = "empty-history";
      empty.textContent = t("history.empty");
      linesEl.replaceChildren(empty);
    } else {
      linesEl.replaceChildren(...withText.map(lineNode));
    }
    if (atBottom) linesEl.scrollTop = linesEl.scrollHeight;
    return;
  }

  linesEl.replaceChildren(...withText.slice(-style.max_lines).map(lineNode));
  dropOverflowingLines();
  linesEl.classList.remove("hidden");
  scheduleHide();
}

// When sentences wrap onto more rows than the window has room for, the oldest
// ones are removed entirely instead of being shown cut in half. The newest
// sentence always stays, even if it alone is too tall.
function dropOverflowingLines() {
  const box = getComputedStyle(stage);
  const room = stage.clientHeight - parseFloat(box.paddingTop) - parseFloat(box.paddingBottom);
  while (linesEl.children.length > 1 && linesEl.offsetHeight > room) {
    linesEl.firstElementChild.remove();
  }
}

function scheduleHide() {
  clearTimeout(hideTimer);
  if (editing || history || !style || style.hide_after_secs === 0) return;
  hideTimer = setTimeout(() => linesEl.classList.add("hidden"), style.hide_after_secs * 1000);
}

async function setEditing(value) {
  if (value) await syncLanguage();
  editing = value;
  document.body.classList.toggle("editing", editing);
  if (editing) {
    stage.setAttribute("data-tauri-drag-region", "");
  } else {
    stage.removeAttribute("data-tauri-drag-region");
  }
  render(lastLines);
}

async function setHistory(value) {
  if (value) await syncLanguage();
  history = value;
  document.body.classList.toggle("history", history);
  document.getElementById("history-head").hidden = !history;
  render(lastLines);
  if (history) linesEl.scrollTop = linesEl.scrollHeight;
}

async function init() {
  document.getElementById("history-close").addEventListener("click", () => invoke("close_history"));
  await listen("subtitles", (e) => {
    lastLines = e.payload;
    render(lastLines);
  });
  await listen("overlay-style", (e) => applyStyle(e.payload));
  await listen("overlay-edit", (e) => setEditing(e.payload));
  await listen("overlay-history", (e) => setHistory(e.payload));
  await applyStyle(await invoke("overlay_style"));
}

init();
