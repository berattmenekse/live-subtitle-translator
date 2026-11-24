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
      // Models without a translation fall back to the name from the catalog.
      const key = `model.${m.id}`;
      option.textContent = t(key) === key ? m.name : t(key);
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

function renderAppearance() {
  const o = settings.overlay;
  for (const button of $("anchor").querySelectorAll("button")) {
    button.classList.toggle("active", button.dataset.value === o.anchor);
  }
  $("width").value = o.width_percent;
  $("width-out").textContent = `${o.width_percent}%`;
  $("font-size").value = o.font_size;
  $("font-size-out").textContent = `${o.font_size}px`;
  $("font-family").value = o.font_family;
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

// ---------- render everything ----------

function render() {
  $("ui-language").value = settings.ui_language;
  $("enabled").checked = settings.enabled;
  $("keep-last").checked = settings.keep_last_source;
  $("target-lang").value = settings.target_lang;
  $("provider").value = settings.provider;
  $("live-partial").checked = settings.live_partial;
  renderRules();
  renderModel();
  renderAppearance();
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
  $("enabled").addEventListener("change", (e) => update((s) => (s.enabled = e.target.checked)));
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
  slider("font-size", (o, v) => (o.font_size = v));
  slider("opacity", (o, v) => (o.background_opacity = v / 100));
  slider("max-lines", (o, v) => (o.max_lines = v));
  slider("hide-after", (o, v) => (o.hide_after_secs = v));

  $("font-family").addEventListener("change", (e) => update((s) => (s.overlay.font_family = e.target.value)));
  $("text-color").addEventListener("input", (e) => update((s) => (s.overlay.text_color = e.target.value), 150));
  $("bg-color").addEventListener("input", (e) => update((s) => (s.overlay.background_color = e.target.value), 150));
  $("bold").addEventListener("change", (e) => update((s) => (s.overlay.bold = e.target.checked)));
  $("show-original").addEventListener("change", (e) => update((s) => (s.overlay.show_original = e.target.checked)));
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
  render();
  renderStatus(await invoke("get_status"));
  refreshWindows();

  await listen("status", (e) => renderStatus(e.payload));
  await listen("settings-changed", (e) => {
    settings = e.payload;
    changeLanguage(settings.ui_language);
    render();
  });
  await listen("model-progress", async (e) => {
    const p = e.payload;
    if (p.done) {
      downloading = null;
      if (p.error && p.error !== "cancelled") showMessage(noticeText("download_failed", p.error));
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
