// Interface translations. Each language lives in `locales/<code>.js` and adds
// itself to STRINGS. The chosen language is stored in the settings
// (`ui_language`); English is the default and the fallback for missing keys.
//
// To add a language: copy `locales/en.js`, translate it, load it in
// index.html and overlay.html, list it in UI_LANGUAGES below, then add its code
// to `UI_LANGUAGES` in src-tauri/src/settings.rs and its tray menu texts to
// `tray_labels` in src-tauri/src/lib.rs.
const STRINGS = {};

// Languages offered for the interface itself, shown in their own language.
const UI_LANGUAGES = [
  ["en", "English"], ["zh", "中文"], ["hi", "हिन्दी"], ["es", "Español"],
  ["fr", "Français"], ["ar", "العربية"], ["bn", "বাংলা"], ["pt", "Português"],
  ["ru", "Русский"], ["ur", "اردو"], ["id", "Bahasa Indonesia"], ["tr", "Türkçe"]
];

// Languages written from right to left.
const RTL_LANGUAGES = ["ar", "ur"];

let UI_LANG = "en";

function setUiLanguage(lang) {
  UI_LANG = STRINGS[lang] ? lang : "en";
  applyTranslations();
}

function t(key, vars = {}) {
  const text = STRINGS[UI_LANG]?.[key] ?? STRINGS.en?.[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (_, name) => vars[name] ?? "");
}

function applyTranslations(root = document) {
  document.documentElement.lang = UI_LANG;
  document.documentElement.dir = RTL_LANGUAGES.includes(UI_LANG) ? "rtl" : "ltr";
  for (const el of root.querySelectorAll("[data-i18n]")) {
    el.textContent = t(el.dataset.i18n);
  }
  for (const el of root.querySelectorAll("[data-i18n-placeholder]")) {
    el.placeholder = t(el.dataset.i18nPlaceholder);
  }
  for (const el of root.querySelectorAll("[data-i18n-title]")) {
    el.title = t(el.dataset.i18nTitle);
  }
}

// Target languages for the subtitles. Codes are what the translation services
// expect. Keep in step with TARGET_LANGUAGES in src-tauri/src/settings.rs.
const TARGET_LANGUAGES = [
  ["tr", "Türkçe"], ["en", "English"], ["de", "Deutsch"], ["fr", "Français"],
  ["es", "Español"], ["it", "Italiano"], ["pt", "Português"], ["nl", "Nederlands"],
  ["pl", "Polski"], ["ru", "Русский"], ["uk", "Українська"], ["ar", "العربية"],
  ["fa", "فارسی"], ["he", "עברית"], ["hi", "हिन्दी"], ["bn", "বাংলা"],
  ["ur", "اردو"], ["ja", "日本語"], ["ko", "한국어"], ["zh-CN", "中文 (简体)"],
  ["zh-TW", "中文 (繁體)"], ["id", "Bahasa Indonesia"], ["vi", "Tiếng Việt"], ["th", "ไทย"],
  ["sv", "Svenska"], ["no", "Norsk"], ["da", "Dansk"], ["fi", "Suomi"],
  ["el", "Ελληνικά"], ["cs", "Čeština"], ["ro", "Română"], ["hu", "Magyar"],
  ["bg", "Български"], ["az", "Azərbaycanca"]
];
