// Interface translations. The chosen language is stored in the settings
// (`ui_language`); English is the default and the fallback for missing keys.
// To add a language: copy the `en` block, list it in UI_LANGUAGES below, then
// add its code to `UI_LANGUAGES` in src-tauri/src/settings.rs and its tray menu
// texts to `tray_labels` in src-tauri/src/lib.rs.
const STRINGS = {
  en: {
    "model.en-kroko": "English - Kroko (recommended)",
    "model.en-small": "English - Zipformer 20M (lowest CPU)",
    "model.en-large": "English - Zipformer (most accurate)",
    "general.title": "General",
    "general.language": "Interface language",
    "error.translate_failed": "Translation failed",
    "error.capture_failed": "Audio capture failed",
    "error.model_load_failed": "The speech model could not be loaded. Try downloading it again.",
    "error.download_failed": "Download failed",
    "error.download_busy": "Another download is already running.",
    "error.delete_active_model": "Turn off translation before deleting the active model.",
    "error.unknown_model": "Unknown speech model.",
    "overlay.sample1": "This is how the subtitles will look.",
    "overlay.sample2": "Drag this box to move it.",
    "status.off": "Translation is off",
    "status.waiting": "Waiting for a selected window",
    "status.listening": "Listening to {source}",
    "status.no_model": "Download a speech model to start",
    "status.error": "Something went wrong",
    "sources.title": "Audio sources",
    "sources.refresh": "Refresh",
    "sources.hint": "Subtitles appear while one of the selected windows is in front. Pick a whole app, or a single window or browser tab by its title.",
    "sources.selected": "Selected",
    "sources.open": "Open windows",
    "sources.none": "Nothing selected yet. Add a window from the list below.",
    "sources.addApp": "Whole app",
    "sources.addTitle": "This tab",
    "sources.anyTitle": "Any window of this app",
    "sources.titlePlaceholder": "Title contains…",
    "sources.remove": "Remove",
    "sources.keep": "Keep listening in other apps",
    "sources.keepHint": "Subtitles continue while you take notes in an app that is not selected.",
    "lang.title": "Language",
    "lang.model": "Spoken language (speech model)",
    "lang.download": "Download",
    "lang.cancel": "Cancel",
    "lang.delete": "Delete",
    "lang.installed": "Installed",
    "lang.notInstalled": "Not downloaded ({mb} MB)",
    "lang.downloading": "Downloading… {got} / {total} MB",
    "lang.target": "Translate to",
    "lang.provider": "Translation service",
    "lang.live": "Translate while speaking",
    "lang.liveHint": "Faster subtitles; the line is refined when the sentence ends.",
    "look.title": "Subtitle appearance",
    "look.move": "Move subtitles",
    "look.done": "Done",
    "look.position": "Position",
    "look.bottom": "Bottom",
    "look.top": "Top",
    "look.custom": "Custom",
    "look.width": "Width",
    "look.size": "Text size",
    "look.font": "Font",
    "look.text": "Text color",
    "look.background": "Background",
    "look.opacity": "Background opacity",
    "look.lines": "Lines",
    "look.hide": "Hide after silence (0 = never)",
    "look.bold": "Bold text",
    "look.original": "Show original text",
    "look.originalHint": "Displays the recognized speech under the translation."
  },
  tr: {
    "model.en-kroko": "İngilizce - Kroko (önerilen)",
    "model.en-small": "İngilizce - Zipformer 20M (en düşük işlemci)",
    "model.en-large": "İngilizce - Zipformer (en doğru)",
    "general.title": "Genel",
    "general.language": "Arayüz dili",
    "error.translate_failed": "Çeviri başarısız oldu",
    "error.capture_failed": "Ses yakalanamadı",
    "error.model_load_failed": "Ses modeli yüklenemedi. Modeli yeniden indirmeyi deneyin.",
    "error.download_failed": "İndirme başarısız oldu",
    "error.download_busy": "Başka bir indirme zaten sürüyor.",
    "error.delete_active_model": "Etkin modeli silmeden önce çeviriyi kapatın.",
    "error.unknown_model": "Bilinmeyen ses modeli.",
    "overlay.sample1": "Altyazılar böyle görünecek.",
    "overlay.sample2": "Taşımak için bu kutuyu sürükleyin.",
    "status.off": "Çeviri kapalı",
    "status.waiting": "Seçili bir pencere bekleniyor",
    "status.listening": "Dinleniyor: {source}",
    "status.no_model": "Başlamak için bir ses modeli indirin",
    "status.error": "Bir sorun oluştu",
    "sources.title": "Ses kaynakları",
    "sources.refresh": "Yenile",
    "sources.hint": "Seçili pencerelerden biri öndeyken altyazı gösterilir. Tüm uygulamayı ya da başlığına göre tek bir pencereyi veya tarayıcı sekmesini seçebilirsiniz.",
    "sources.selected": "Seçilenler",
    "sources.open": "Açık pencereler",
    "sources.none": "Henüz seçim yok. Aşağıdaki listeden bir pencere ekleyin.",
    "sources.addApp": "Tüm uygulama",
    "sources.addTitle": "Bu sekme",
    "sources.anyTitle": "Uygulamanın tüm pencereleri",
    "sources.titlePlaceholder": "Başlık içeriyor…",
    "sources.remove": "Kaldır",
    "sources.keep": "Diğer uygulamalarda dinlemeye devam et",
    "sources.keepHint": "Seçili olmayan bir uygulamada not alırken altyazı sürer.",
    "lang.title": "Dil",
    "lang.model": "Konuşma dili (ses modeli)",
    "lang.download": "İndir",
    "lang.cancel": "İptal",
    "lang.delete": "Sil",
    "lang.installed": "Yüklü",
    "lang.notInstalled": "İndirilmedi ({mb} MB)",
    "lang.downloading": "İndiriliyor… {got} / {total} MB",
    "lang.target": "Çevrilecek dil",
    "lang.provider": "Çeviri servisi",
    "lang.live": "Konuşurken çevir",
    "lang.liveHint": "Daha hızlı altyazı; cümle bitince satır düzeltilir.",
    "look.title": "Altyazı görünümü",
    "look.move": "Altyazıyı taşı",
    "look.done": "Tamam",
    "look.position": "Konum",
    "look.bottom": "Alt",
    "look.top": "Üst",
    "look.custom": "Özel",
    "look.width": "Genişlik",
    "look.size": "Yazı boyutu",
    "look.font": "Yazı tipi",
    "look.text": "Yazı rengi",
    "look.background": "Arka plan",
    "look.opacity": "Arka plan opaklığı",
    "look.lines": "Satır sayısı",
    "look.hide": "Sessizlikte gizle (0 = asla)",
    "look.bold": "Kalın yazı",
    "look.original": "Orijinal metni göster",
    "look.originalHint": "Tanınan konuşmayı çevirinin altında gösterir."
  }
};

// Languages offered for the interface itself, shown in their own language.
const UI_LANGUAGES = [["en", "English"], ["tr", "Türkçe"]];

let UI_LANG = "en";

function setUiLanguage(lang) {
  UI_LANG = STRINGS[lang] ? lang : "en";
  applyTranslations();
}

function t(key, vars = {}) {
  const text = STRINGS[UI_LANG]?.[key] ?? STRINGS.en[key] ?? key;
  return text.replace(/\{(\w+)\}/g, (_, name) => vars[name] ?? "");
}

function applyTranslations(root = document) {
  document.documentElement.lang = UI_LANG;
  for (const el of root.querySelectorAll("[data-i18n]")) {
    el.textContent = t(el.dataset.i18n);
  }
}

// Target languages. Codes are what the translation services expect.
const TARGET_LANGUAGES = [
  ["tr", "Türkçe"], ["en", "English"], ["de", "Deutsch"], ["fr", "Français"],
  ["es", "Español"], ["it", "Italiano"], ["pt", "Português"], ["nl", "Nederlands"],
  ["pl", "Polski"], ["ru", "Русский"], ["uk", "Українська"], ["ar", "العربية"],
  ["fa", "فارسی"], ["he", "עברית"], ["hi", "हिन्दी"], ["ja", "日本語"],
  ["ko", "한국어"], ["zh-CN", "中文 (简体)"], ["zh-TW", "中文 (繁體)"], ["id", "Bahasa Indonesia"],
  ["vi", "Tiếng Việt"], ["th", "ไทย"], ["sv", "Svenska"], ["no", "Norsk"],
  ["da", "Dansk"], ["fi", "Suomi"], ["el", "Ελληνικά"], ["cs", "Čeština"],
  ["ro", "Română"], ["hu", "Magyar"], ["bg", "Български"], ["az", "Azərbaycanca"]
];
