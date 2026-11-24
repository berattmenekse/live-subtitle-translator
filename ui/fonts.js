// Font helpers shared by the settings page and the overlay.
//
// A font setting is either a system family name ("Segoe UI") or
// "custom:<file name>" for a font the user added. Custom fonts are not
// installed into Windows; their bytes are loaded with the FontFace API under a
// private family name, so they only exist inside this app.
const CUSTOM_FONT_PREFIX = "custom:";

// One load per file and page, shared by every caller that needs it.
const loadedFonts = new Map();

function isCustomFont(value) {
  return value.startsWith(CUSTOM_FONT_PREFIX);
}

function customFontFile(value) {
  return value.slice(CUSTOM_FONT_PREFIX.length);
}

function cssFamily(value) {
  return isCustomFont(value) ? `LST custom ${customFontFile(value)}` : value;
}

// Full CSS font-family value with fallbacks for missing glyphs and scripts.
function fontStack(value) {
  return `"${cssFamily(value).replace(/"/g, "")}", "Segoe UI", "Nirmala UI", "Microsoft YaHei UI", sans-serif`;
}

// Name shown to the user: the file name without extension for custom fonts.
function fontLabel(value) {
  return isCustomFont(value) ? customFontFile(value).replace(/\.[^.]+$/, "") : value;
}

// Makes sure a custom font is usable before it is displayed. System fonts
// need no loading. Errors are swallowed: the fallback fonts are used instead.
async function ensureFont(value) {
  if (!isCustomFont(value)) return;
  const file = customFontFile(value);
  if (!loadedFonts.has(file)) {
    loadedFonts.set(
      file,
      (async () => {
        const data = await window.__TAURI__.core.invoke("custom_font_data", { file });
        const face = new FontFace(cssFamily(value), data);
        await face.load();
        document.fonts.add(face);
      })().catch(() => loadedFonts.delete(file))
    );
  }
  await loadedFonts.get(file);
}
