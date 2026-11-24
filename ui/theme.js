// Colors of the settings window.
//
// Every color the interface uses is listed here once, with its default for
// the light and the dark theme. The stylesheet only refers to the CSS
// variables (`--<key>`); applyTheme() fills them in. Names and descriptions
// shown to the user live in the locale files as `color.<key>.name` and
// `color.<key>.desc`.
//
// The subtitle colors are not part of this list: they are set separately
// under "Subtitle appearance".
// Dark: warm ink tones. Light: paper tones. One warm accent instead of the
// usual blue-violet gradient.
const THEME_COLORS = [
  { key: "bg", dark: "#101114", light: "#f2f0eb" },
  { key: "card", dark: "#17181c", light: "#fbfaf7" },
  { key: "input", dark: "#1e2026", light: "#ebe8e1" },
  { key: "border", dark: "#2a2c33", light: "#dfdad0" },
  { key: "text", dark: "#ecebe8", light: "#1f1d1a" },
  { key: "muted", dark: "#9a9890", light: "#6e695f" },
  { key: "accent", dark: "#ff8a3d", light: "#d9591a" },
  { key: "accent-2", dark: "#ffc861", light: "#e0a000" },
  { key: "on-accent", dark: "#1d1208", light: "#ffffff" },
  { key: "knob", dark: "#ffffff", light: "#ffffff" },
  { key: "danger", dark: "#ff6159", light: "#cf3a33" },
  { key: "ok", dark: "#3ecf8e", light: "#1f9a66" },
  { key: "warn", dark: "#f2b33d", light: "#b97b06" }
];

const systemDark = window.matchMedia("(prefers-color-scheme: dark)");

// "light" or "dark": the theme that is actually shown right now.
function effectiveTheme(appearance) {
  if (appearance.theme === "light" || appearance.theme === "dark") return appearance.theme;
  return systemDark.matches ? "dark" : "light";
}

function themeColor(appearance, mode, key) {
  const entry = THEME_COLORS.find((c) => c.key === key);
  return appearance[mode]?.[key] ?? entry[mode];
}

function applyTheme(appearance) {
  const mode = effectiveTheme(appearance);
  const root = document.documentElement;
  root.dataset.theme = mode;
  // Native parts (drop-down menus, scrollbars, color pickers) follow too.
  root.style.colorScheme = mode;
  for (const { key } of THEME_COLORS) {
    root.style.setProperty(`--${key}`, themeColor(appearance, mode, key));
  }
}
