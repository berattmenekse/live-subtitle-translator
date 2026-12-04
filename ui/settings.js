const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const $ = (id) => document.getElementById(id);

let settings = null;
let models = [];
let downloading = null;
let editingOverlay = false;
let saveTimer = 0;
let lastStatus = { state: "off", source: null, message: null };
let lastWindows = [];

const MODIFIER_LABELS = { ctrl: "Ctrl", shift: "Shift", ctrl_shift: "Ctrl + Shift" };

// ---------- saving ----------

// Sliders fire many events per second while dragged; saving is debounced so
// the settings file and the overlay are updated at most a few times a second.
function save(delay = 0) {
  clearTimeout(saveTimer);
  saveTimer = setTimeout(async () => {
    try {
      settings = await invoke("save_settings", { settings });
    } catch (error) {
      showError(error);
    }
  }, delay);
}

function update(change, delay = 0) {
  change(settings);
  render();
  save(delay);
}

// ---------- status ----------

function renderStatus(status) {
  lastStatus = status;
  const key = `status.${status.state}`;
  $("status-text").textContent = t(key, { source: status.source ?? "" });
  $("status-text").dataset.state = status.state;
  $("rail-dot").dataset.state = status.state;
  const notice = status.message;
  showMessage(notice ? noticeText(notice.key, notice.detail) : null);
}

// Errors arrive as localizable keys plus an optional technical detail.
function noticeText(key, detail) {
  const text = t(`error.${key}`);
  return detail ? `${text}: ${detail}` : text;
}

// Commands report known problems as "error:<key>", anything else verbatim.
function showError(error) {
  const text = String(error);
  showMessage(text.startsWith("error:") ? noticeText(text.slice(6)) : text);
}

function showMessage(message) {
  const banner = $("status-message");
  banner.hidden = !message;
  banner.textContent = message ?? "";
}

// ---------- sources ----------

function sameRule(a, b) {
  return a.exe.toLowerCase() === b.exe.toLowerCase() && (a.title ?? "") === (b.title ?? "");
}

function addRule(rule) {
  if (settings.sources.some((r) => sameRule(r, rule))) return;
  update((s) => s.sources.push({ ...rule, enabled: true }));
}

function renderRules() {
  const list = $("rules");
  // Rebuilding would remove the title field the user is typing in.
  if (list.contains(document.activeElement)) return;
  list.replaceChildren();
  $("rules-empty").hidden = settings.sources.length > 0;

  settings.sources.forEach((rule, index) => {
    const item = document.createElement("li");

    const toggle = document.createElement("label");
    toggle.className = "switch";
    toggle.innerHTML = '<input type="checkbox" /><span class="slider"></span>';
    const checkbox = toggle.querySelector("input");
    checkbox.checked = rule.enabled;
    checkbox.addEventListener("change", () =>
      update((s) => (s.sources[index].enabled = checkbox.checked))
    );

    const body = document.createElement("div");
    body.className = "grow";
    const exe = document.createElement("strong");
    exe.textContent = rule.exe;
    const title = document.createElement("input");
    title.type = "text";
    title.className = "inline-input";
    title.placeholder = t("sources.anyTitle");
    title.value = rule.title ?? "";
    title.title = t("sources.titlePlaceholder");
    title.addEventListener("input", () => {
      settings.sources[index].title = title.value.trim() || null;
      save(500);
    });
    body.append(exe, title);

    const remove = document.createElement("button");
    remove.className = "icon danger";
    remove.title = t("sources.remove");
    remove.textContent = "✕";
    remove.addEventListener("click", () => update((s) => s.sources.splice(index, 1)));

    item.append(toggle, body, remove);
    list.append(item);
  });
}

async function refreshWindows() {
  lastWindows = await invoke("list_windows");
  renderWindows();
}

function renderWindows() {
  const windows = lastWindows;
  const list = $("windows");
  list.replaceChildren();
  for (const win of windows) {
    const item = document.createElement("li");
    const body = document.createElement("div");
    body.className = "grow";
    const title = document.createElement("span");
    title.className = "ellipsis";
    title.textContent = win.title;
    title.title = win.title;
    const exe = document.createElement("small");
    exe.textContent = win.exe;
    body.append(title, exe);

    const appButton = document.createElement("button");
    appButton.className = "ghost small";
    appButton.textContent = t("sources.addApp");
    appButton.addEventListener("click", () => addRule({ exe: win.exe, title: null }));

    const titleButton = document.createElement("button");
    titleButton.className = "ghost small";
    titleButton.textContent = t("sources.addTitle");
    titleButton.addEventListener("click", () => addRule({ exe: win.exe, title: win.title }));

    item.append(body, appButton, titleButton);
    list.append(item);
  }
}

// ---------- models ----------

async function refreshModels() {
  models = await invoke("list_models");
  const select = $("model");
  select.replaceChildren(
    ...models.map((m) => {
      const option = document.createElement("option");
      option.value = m.id;
      // English models have their own translated names; for the other
      // languages the native name of the language is shown ("Español").
      const key = `model.${m.id}`;
      option.textContent = t(key) === key ? languageName(m.language) : t(key);
      return option;
    })
  );
  renderModel();
}

function renderModel() {
  const model = models.find((m) => m.id === settings.model_id);
  $("model").value = settings.model_id;
  const busy = downloading !== null;
  $("model-download").hidden = !model || model.installed || busy;
  $("model-delete").hidden = !model || !model.installed || busy;
  $("model-cancel").hidden = !busy;
  $("progress").hidden = !busy;
  if (!busy && model) {
    $("model-state").textContent = model.installed
      ? t("lang.installed")
      : t("lang.notInstalled", { mb: model.download_mb });
  }
}

function renderProgress(p) {
  const total = p.total_mb || models.find((m) => m.id === p.id)?.download_mb || 1;
  $("progress-bar").style.width = `${Math.min(100, (p.received_mb / total) * 100)}%`;
  $("model-state").textContent = t("lang.downloading", {
    got: p.received_mb.toFixed(1),
    total: total.toFixed(0)
  });
}

// ---------- appearance ----------

// Default edge when switching layouts: the sanitizer in Rust uses the same.
const DEFAULT_ANCHOR = { horizontal: "bottom", vertical: "right" };

function renderAppearance() {
  const o = settings.overlay;
  for (const button of $("orientation").querySelectorAll("button")) {
    button.classList.toggle("active", button.dataset.value === o.orientation);
  }
  for (const button of $("anchor").querySelectorAll("button")) {
    button.classList.toggle("active", button.dataset.value === o.anchor);
  }
  // Controls that only apply to one layout are hidden for the other.
  for (const el of document.querySelectorAll("[data-layout]")) {
    el.hidden = el.dataset.layout !== o.orientation;
  }
  $("width").value = o.width_percent;
  $("width-out").textContent = `${o.width_percent}%`;
  $("panel-width").value = o.panel_width_percent;
  $("panel-width-out").textContent = `${o.panel_width_percent}%`;
  $("panel-height").value = o.panel_height_percent;
  $("panel-height-out").textContent = `${o.panel_height_percent}%`;
  $("font-size").value = o.font_size;
  $("font-size-out").textContent = `${o.font_size}px`;
  renderFontButton();
  $("text-color").value = o.text_color;
  $("bg-color").value = o.background_color;
  $("opacity").value = Math.round(o.background_opacity * 100);
  $("opacity-out").textContent = `${Math.round(o.background_opacity * 100)}%`;
  $("max-lines").value = o.max_lines;
  $("lines-out").textContent = o.max_lines;
  $("hide-after").value = o.hide_after_secs;
  $("hide-out").textContent = o.hide_after_secs ? `${o.hide_after_secs}s` : "∞";
  $("bold").checked = o.bold;
  $("show-original").checked = o.show_original;
  $("move-overlay").textContent = t(editingOverlay ? "look.done" : "look.move");
  $("move-overlay").disabled = !settings.enabled;
}

// ---------- navigation ----------

function showPage(name) {
  const pages = [...document.querySelectorAll(".page")];
  if (!pages.some((p) => p.dataset.page === name)) name = "home";
  for (const page of pages) page.classList.toggle("active", page.dataset.page === name);
  for (const button of document.querySelectorAll("#nav button")) {
    if (button.dataset.page === name) button.setAttribute("aria-current", "page");
    else button.removeAttribute("aria-current");
  }
  moveNavMarker();
  document.querySelector(".content").scrollTop = 0;
  // Remembered for the next time the window opens.
  localStorage.setItem("page", name);
  if (name === "subtitles") renderPreview();
}

function moveNavMarker() {
  const active = document.querySelector('#nav button[aria-current="page"]');
  if (!active) return;
  const marker = document.querySelector(".nav-marker");
  marker.style.height = `${active.offsetHeight}px`;
  marker.style.setProperty("--marker-y", `${active.offsetTop}px`);
}

// ---------- overview ----------

const languageName = (code) => TARGET_LANGUAGES.find(([c]) => c === code)?.[1] ?? code;

function renderHome() {
  const on = settings.enabled;
  $("power-text").textContent = t(on ? "power.on" : "power.off");
  const toggle = $("home-toggle");
  toggle.textContent = t(on ? "home.stop" : "home.start");
  toggle.classList.toggle("stop", on);

  const model = models.find((m) => m.id === settings.model_id);
  const from = document.createElement("b");
  from.textContent = languageName(model?.language ?? "en");
  const arrow = document.createElement("span");
  arrow.className = "arrow";
  arrow.textContent = document.documentElement.dir === "rtl" ? "←" : "→";
  const to = document.createElement("b");
  to.textContent = languageName(settings.target_lang);
  $("home-route").replaceChildren(from, arrow, to);

  $("home-sources").textContent = String(settings.sources.filter((r) => r.enabled).length);
  $("home-model").textContent = !model
    ? "—"
    : model.installed
      ? t("lang.installed")
      : t("lang.notInstalled", { mb: model.download_mb });
  $("home-shortcut").textContent = t("home.shortcutValue", { key: MODIFIER_LABELS[settings.history_modifier] });

  // Getting started: each step is ticked off as soon as it is done and
  // leads to the page where it is done.
  const steps = [
    { key: "home.step1", done: Boolean(model?.installed), go: () => showPage("translation") },
    { key: "home.step2", done: settings.sources.some((r) => r.enabled), go: () => showPage("sources") },
    { key: "home.step3", done: on, go: () => !on && update((s) => (s.enabled = true)) }
  ];
  $("home-steps").replaceChildren(
    ...steps.map((step, index) => {
      const item = document.createElement("li");
      const button = document.createElement("button");
      button.classList.toggle("done", step.done);
      const mark = document.createElement("span");
      mark.className = "step-mark";
      mark.textContent = step.done ? "✓" : String(index + 1);
      const text = document.createElement("span");
      text.className = "step-text";
      text.textContent = t(step.key);
      button.append(mark, text);
      button.addEventListener("click", step.go);
      item.append(button);
      return item;
    })
  );
}

// ---------- subtitle preview ----------

// The preview stands for a 1280 px wide screen (a 1920 px screen at 150 %
// scaling), so text sizes keep the same proportion as on the real screen.
const PREVIEW_SCREEN_WIDTH = 1280;

function renderPreview() {
  const box = $("preview");
  const subs = $("preview-subs");
  if (!box.clientWidth) return; // page not visible; drawn when it is opened
  const o = settings.overlay;
  const scale = box.clientWidth / PREVIEW_SCREEN_WIDTH;
  const vertical = o.orientation === "vertical";

  const samples = ["overlay.sample1", "overlay.sample2", "font.sample", "overlay.sample1"];
  const count = Math.min(o.max_lines, vertical ? samples.length : 3);
  const background = hexToRgba(o.background_color, o.background_opacity);

  subs.replaceChildren(
    ...samples.slice(0, count).map((key) => {
      const line = document.createElement("div");
      line.className = "line";
      line.textContent = t(key);
      line.style.background = background;
      if (o.show_original && UI_LANG !== "en") {
        const original = document.createElement("small");
        original.textContent = STRINGS.en[key];
        line.append(original);
      }
      return line;
    })
  );
  Object.assign(subs.style, {
    fontFamily: fontStack(o.font_family),
    fontWeight: o.bold ? "700" : "400",
    fontSize: `${Math.max(6, o.font_size * scale)}px`,
    color: o.text_color,
    top: "",
    bottom: "",
    left: "",
    right: "",
    width: "",
    height: "",
    alignItems: vertical ? "stretch" : "center",
    justifyContent: "flex-end"
  });
  for (const line of subs.children) line.style.textAlign = vertical ? "start" : "center";

  if (vertical) {
    const height = o.panel_height_percent;
    subs.style.width = `${o.panel_width_percent}%`;
    subs.style.height = `${height}%`;
    subs.style.top = `${(100 - height) / 2}%`;
    subs.style[o.anchor === "left" ? "left" : "right"] = "3%";
  } else {
    subs.style.width = `${o.width_percent}%`;
    subs.style.left = `${(100 - o.width_percent) / 2}%`;
    subs.style[o.anchor === "top" ? "top" : "bottom"] = "5%";
  }
}

function hexToRgba(hex, alpha) {
  const value = parseInt(hex.replace("#", ""), 16);
  return `rgba(${(value >> 16) & 255}, ${(value >> 8) & 255}, ${value & 255}, ${alpha})`;
}

// ---------- theme and colors ----------

function renderTheme() {
  const appearance = settings.appearance;
  const mode = effectiveTheme(appearance);
  applyTheme(appearance);
  for (const button of $("theme-mode").querySelectorAll("button")) {
    button.classList.toggle("active", button.dataset.value === appearance.theme);
  }
  $("theme-editing").textContent = t("theme.editing", { theme: t(`theme.${mode}`) });

  const list = $("theme-colors");
  // Rebuilding while a color picker is open would close it mid-choice; the
  // list is rebuilt on the next change instead.
  if (list.contains(document.activeElement) && document.activeElement.type === "color") return;
  list.replaceChildren(
    ...THEME_COLORS.map(({ key }) => {
      const item = document.createElement("li");
      item.classList.toggle("changed", key in (appearance[mode] ?? {}));

      const picker = document.createElement("input");
      picker.type = "color";
      picker.value = themeColor(appearance, mode, key);
      picker.title = t(`color.${key}.name`);
      // Applied live while dragging in the picker, saved shortly after.
      picker.addEventListener("input", () => {
        settings.appearance[mode] = { ...settings.appearance[mode], [key]: picker.value };
        applyTheme(settings.appearance);
        item.classList.add("changed");
        reset.disabled = false;
        save(250);
      });

      const text = document.createElement("div");
      text.className = "grow";
      const name = document.createElement("strong");
      name.textContent = t(`color.${key}.name`);
      const desc = document.createElement("small");
      desc.textContent = t(`color.${key}.desc`);
      text.append(name, desc);

      const reset = document.createElement("button");
      reset.className = "icon";
      reset.textContent = "↺";
      reset.title = t("theme.reset");
      reset.disabled = !(key in (appearance[mode] ?? {}));
      reset.addEventListener("click", () =>
        update((s) => {
          const colors = { ...s.appearance[mode] };
          delete colors[key];
          s.appearance[mode] = colors;
        })
      );

      item.append(picker, text, reset);
      return item;
    })
  );
}

// ---------- history and saving ----------

async function renderHistory() {
  for (const button of $("history-modifier").querySelectorAll("button")) {
    button.classList.toggle("active", button.dataset.value === settings.history_modifier);
  }
  $("history-hint").textContent = t("history.hint", { key: MODIFIER_LABELS[settings.history_modifier] });
  $("history-size").value = settings.history_size;
  $("history-size-out").textContent = settings.history_size;
  $("save-enabled").checked = settings.transcript.enabled;
  $("save-original").checked = settings.transcript.include_original;
  // The resolved folder only changes with the setting, so it is asked for once
  // instead of on every render.
  const setting = settings.transcript.folder ?? null;
  if (shownFolder.setting !== setting) {
    shownFolder = { setting, path: await invoke("transcript_folder") };
  }
  $("save-folder").textContent = shownFolder.path;
  $("save-folder").title = shownFolder.path;
}

let shownFolder = { setting: undefined, path: "" };

// ---------- font picker ----------

let systemFonts = null;
let customFonts = [];
// Rows of the font picker by font value, so selecting a font only moves the
// highlight instead of rebuilding a few hundred rows.
let fontItems = new Map();

async function renderFontButton() {
  const value = settings.overlay.font_family;
  const button = $("font-button");
  button.textContent = fontLabel(value);
  await ensureFont(value);
  button.style.fontFamily = fontStack(value);
}

async function openFontDialog() {
  // The system font list is read once per window; it rarely changes.
  systemFonts ??= await invoke("list_system_fonts");
  customFonts = await invoke("list_custom_fonts");
  $("font-search").value = "";
  buildFontLists();
  renderFontPreview(settings.overlay.font_family);
  $("font-dialog").showModal();
  $("font-search").focus();
}

function renderFontPreview(value) {
  const preview = $("font-preview");
  const o = settings.overlay;
  preview.textContent = t("font.sample");
  preview.style.fontFamily = fontStack(value);
  // Shown with the real subtitle colors, so the preview matches the screen.
  preview.style.color = o.text_color;
  preview.style.background = o.background_color;
  preview.style.fontWeight = settings.overlay.bold ? "700" : "400";
}

function selectFont(value) {
  settings.overlay.font_family = value;
  markActiveFont();
  renderFontPreview(value);
  renderFontButton();
  renderPreview();
  save();
}

function markActiveFont() {
  for (const item of $("font-dialog").querySelectorAll(".font-list li.active")) {
    item.classList.remove("active");
  }
  fontItems.get(settings.overlay.font_family)?.classList.add("active");
}

function fontRow(value, label, removable) {
  const item = document.createElement("li");
  item.classList.toggle("active", value === settings.overlay.font_family);
  item.dataset.search = label.toLowerCase();
  fontItems.set(value, item);

  const pick = document.createElement("button");
  pick.className = "font-pick";
  const name = document.createElement("span");
  name.className = "font-name";
  name.textContent = label;
  const sample = document.createElement("span");
  sample.className = "font-sample";
  sample.textContent = t("font.sample");
  sample.style.fontFamily = fontStack(value);
  pick.append(name, sample);
  pick.addEventListener("click", () => selectFont(value));
  pick.addEventListener("mouseenter", () => renderFontPreview(value));
  pick.addEventListener("mouseleave", () => renderFontPreview(settings.overlay.font_family));
  item.append(pick);

  if (removable) {
    const remove = document.createElement("button");
    remove.className = "icon danger";
    remove.title = t("font.remove");
    remove.textContent = "✕";
    remove.addEventListener("click", async () => {
      try {
        await invoke("remove_custom_font", { file: customFontFile(value) });
        customFonts = await invoke("list_custom_fonts");
        settings = await invoke("get_settings");
        render();
        buildFontLists();
        renderFontPreview(settings.overlay.font_family);
      } catch (error) {
        showError(error);
      }
    });
    item.append(remove);
  }
  return item;
}

// Builds every row once per opening of the dialog.
function buildFontLists() {
  fontItems = new Map();
  $("custom-fonts").replaceChildren(
    ...customFonts.map((f) => fontRow(CUSTOM_FONT_PREFIX + f.file, f.name, true))
  );
  for (const f of customFonts) ensureFont(CUSTOM_FONT_PREFIX + f.file);
  $("system-fonts").replaceChildren(...(systemFonts ?? []).map((name) => fontRow(name, name, false)));
  filterFontLists();
}

// Searching only hides and shows rows that already exist.
function filterFontLists() {
  const query = $("font-search").value.trim().toLowerCase();
  let customShown = 0;
  let shown = 0;
  for (const item of fontItems.values()) {
    const visible = !query || item.dataset.search.includes(query);
    item.hidden = !visible;
    if (visible) {
      shown += 1;
      if (item.parentElement.id === "custom-fonts") customShown += 1;
    }
  }
  $("custom-heading").hidden = customShown === 0;
  $("fonts-empty").hidden = shown > 0;
}

// ---------- render everything ----------

function render() {
  $("ui-language").value = settings.ui_language;
  $("enabled").checked = settings.enabled;
  $("keep-last").checked = settings.keep_last_source;
  $("target-lang").value = settings.target_lang;
  $("provider").value = settings.provider;
  $("live-partial").checked = settings.live_partial;
  renderTheme();
  renderRules();
  renderModel();
  renderAppearance();
  renderHistory();
  renderHome();
  renderPreview();
}

// Re-renders every text that is built in JavaScript after a language change.
function changeLanguage(lang) {
  if (lang === UI_LANG) return;
  setUiLanguage(lang);
  renderStatus(lastStatus);
  renderWindows();
  refreshModels();
  render();
}

function bind() {
  $("ui-language").addEventListener("change", (e) => {
    // The value is read once and stored before anything re-renders: render()
    // writes the stored language back into this <select>.
    const lang = e.target.value;
    settings.ui_language = lang;
    changeLanguage(lang);
    save();
  });
  for (const button of $("theme-mode").querySelectorAll("button")) {
    button.addEventListener("click", () => update((s) => (s.appearance.theme = button.dataset.value)));
  }
  $("theme-reset-all").addEventListener("click", () =>
    update((s) => (s.appearance[effectiveTheme(s.appearance)] = {}))
  );
  // In "System" mode the window follows Windows switching between light and dark.
  systemDark.addEventListener("change", () => renderTheme());
  $("enabled").addEventListener("change", (e) => update((s) => (s.enabled = e.target.checked)));
  $("home-toggle").addEventListener("click", () => update((s) => (s.enabled = !s.enabled)));
  for (const button of document.querySelectorAll("#nav button")) {
    button.addEventListener("click", () => showPage(button.dataset.page));
  }
  for (const tile of document.querySelectorAll("[data-goto]")) {
    tile.addEventListener("click", () => showPage(tile.dataset.goto));
  }
  $("keep-last").addEventListener("change", (e) => update((s) => (s.keep_last_source = e.target.checked)));
  $("refresh-windows").addEventListener("click", refreshWindows);

  $("model").addEventListener("change", (e) => update((s) => (s.model_id = e.target.value)));
  $("model-download").addEventListener("click", async () => {
    try {
      downloading = settings.model_id;
      renderModel();
      renderProgress({ id: downloading, received_mb: 0, total_mb: 0 });
      await invoke("download_model", { id: settings.model_id });
    } catch (error) {
      downloading = null;
      renderModel();
      showError(error);
    }
  });
  $("model-cancel").addEventListener("click", () => invoke("cancel_download"));
  $("model-delete").addEventListener("click", async () => {
    try {
      await invoke("delete_model", { id: settings.model_id });
      await refreshModels();
    } catch (error) {
      showError(error);
    }
  });

  $("target-lang").addEventListener("change", (e) => update((s) => (s.target_lang = e.target.value)));
  $("provider").addEventListener("change", (e) => update((s) => (s.provider = e.target.value)));
  $("live-partial").addEventListener("change", (e) => update((s) => (s.live_partial = e.target.checked)));

  for (const button of $("orientation").querySelectorAll("button")) {
    button.addEventListener("click", () =>
      update((s) => {
        if (s.overlay.orientation === button.dataset.value) return;
        s.overlay.orientation = button.dataset.value;
        s.overlay.anchor = DEFAULT_ANCHOR[button.dataset.value];
        // A panel shows more lines than a bar by default.
        s.overlay.max_lines = button.dataset.value === "vertical" ? 8 : 2;
      })
    );
  }
  for (const button of $("anchor").querySelectorAll("button")) {
    button.addEventListener("click", () => update((s) => (s.overlay.anchor = button.dataset.value)));
  }
  $("move-overlay").addEventListener("click", async () => {
    editingOverlay = !editingOverlay;
    try {
      settings = await invoke("set_overlay_edit", { editing: editingOverlay });
    } catch (error) {
      showError(error);
    }
    render();
  });

  const slider = (id, apply) =>
    $(id).addEventListener("input", (e) => update((s) => apply(s.overlay, Number(e.target.value)), 150));
  slider("width", (o, v) => (o.width_percent = v));
  slider("panel-width", (o, v) => (o.panel_width_percent = v));
  slider("panel-height", (o, v) => (o.panel_height_percent = v));
  slider("font-size", (o, v) => (o.font_size = v));
  slider("opacity", (o, v) => (o.background_opacity = v / 100));
  slider("max-lines", (o, v) => (o.max_lines = v));
  slider("hide-after", (o, v) => (o.hide_after_secs = v));

  $("font-button").addEventListener("click", openFontDialog);
  $("font-close").addEventListener("click", () => $("font-dialog").close());
  $("font-search").addEventListener("input", filterFontLists);
  $("font-add").addEventListener("click", async () => {
    try {
      const added = await invoke("add_custom_font");
      if (!added) return;
      customFonts = await invoke("list_custom_fonts");
      buildFontLists();
      selectFont(CUSTOM_FONT_PREFIX + added.file);
      await ensureFont(CUSTOM_FONT_PREFIX + added.file);
    } catch (error) {
      showError(error);
    }
  });
  $("text-color").addEventListener("input", (e) => update((s) => (s.overlay.text_color = e.target.value), 150));
  $("bg-color").addEventListener("input", (e) => update((s) => (s.overlay.background_color = e.target.value), 150));
  $("bold").addEventListener("change", (e) => update((s) => (s.overlay.bold = e.target.checked)));
  $("show-original").addEventListener("change", (e) => update((s) => (s.overlay.show_original = e.target.checked)));

  for (const button of $("history-modifier").querySelectorAll("button")) {
    button.addEventListener("click", () => update((s) => (s.history_modifier = button.dataset.value)));
  }
  $("history-size").addEventListener("input", (e) =>
    update((s) => (s.history_size = Number(e.target.value)), 150)
  );
  $("save-enabled").addEventListener("change", (e) => update((s) => (s.transcript.enabled = e.target.checked)));
  $("save-original").addEventListener("change", (e) =>
    update((s) => (s.transcript.include_original = e.target.checked))
  );
  $("save-change").addEventListener("click", async () => {
    try {
      const updated = await invoke("pick_transcript_folder");
      if (updated) {
        settings = updated;
        render();
      }
    } catch (error) {
      showError(error);
    }
  });
  $("save-open").addEventListener("click", () => invoke("open_transcript_folder").catch(showError));
}

async function init() {
  settings = await invoke("get_settings");
  setUiLanguage(settings.ui_language);
  $("ui-language").replaceChildren(
    ...UI_LANGUAGES.map(([code, name]) => {
      const option = document.createElement("option");
      option.value = code;
      option.textContent = name;
      return option;
    })
  );
  $("target-lang").replaceChildren(
    ...TARGET_LANGUAGES.map(([code, name]) => {
      const option = document.createElement("option");
      option.value = code;
      option.textContent = name;
      return option;
    })
  );

  bind();
  await refreshModels();
  showPage(localStorage.getItem("page") ?? "home");
  render();
  renderStatus(await invoke("get_status"));
  refreshWindows();

  await listen("status", (e) => renderStatus(e.payload));
  await listen("settings-changed", (e) => {
    // Every save comes back as this event. When nothing changed elsewhere
    // (tray menu, overlay drag), re-rendering would only disturb the control
    // the user is working with.
    const unchanged = JSON.stringify(e.payload) === JSON.stringify(settings);
    settings = e.payload;
    if (unchanged) return;
    changeLanguage(settings.ui_language);
    render();
  });
  await listen("model-progress", async (e) => {
    const p = e.payload;
    if (p.done) {
      downloading = null;
      if (p.error?.startsWith("error:")) showError(p.error);
      else if (p.error && p.error !== "cancelled") showMessage(noticeText("download_failed", p.error));
      await refreshModels();
    } else {
      downloading = p.id;
      renderModel();
      renderProgress(p);
    }
  });
}

// Moving the overlay ends when the settings window closes.
window.addEventListener("beforeunload", () => {
  if (editingOverlay) invoke("set_overlay_edit", { editing: false });
});

init();
