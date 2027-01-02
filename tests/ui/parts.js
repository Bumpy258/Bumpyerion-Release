// Loads the pages and page scripts straight from src/, so the tests always check the current code.
const fs = require("fs"), path = require("path");
const top = (f) => fs.readFileSync(path.join(__dirname, "../..", f), "utf8");
const src = (f) => f !== "ui.html" ? raw(f) : raw(f).replace('"__IC__"', () => icons);
const raw = (f) => fs.readFileSync(path.join(__dirname, "../../src", f), "utf8")
  .replace('"__EVENTS__"', (m) => (f === "corner.html" ? top("events.json") : m)).replace('"__NEWS__"', (m) => (f === "ui.html" ? top("news.json") : m));
const main = src("main.rs"), icons = main.split('const ICONS: &str = r#"')[1].split('"#;')[0];
const embedded = (name) => main.split(`const ${name}: &str = r#"`)[1].split('"#;')[0];
const fill = (s, v) => s.replace(/__([A-Z]+)__/g, (m, k) => (k in v ? v[k] : m));
const tab = (o = {}) => fill(embedded("TAB_SCRIPT"), { GPC: true, POPUPS: true, SIDE: false, PWGEN: true, STEAM: true, CTX: true, SWIPE: false, COOKIES: true, KEYS: "[]", ...o });
const parts = {
  "tab_script.js": () => tab(),
  "video_script.js": () => fill(embedded("VIDEO_SCRIPT"), { AUTO: "sound", FREE: '["youtube.com"]' }),
  "junk_script.js": () => fill(embedded("JUNK_SCRIPT"), { POPOK: "[]" }),
  "tab_script_nocookie.js": () => tab({ COOKIES: false }),
  "pip_script.js": (o = {}) => fill(src("pip.js"), { T: "42.0", PAUSED: false, BOX: false, OP: "1.00", ...o }),
  "pip_button.js": (sites = ["example.com"]) => src("pip_button.js").replace("__SITES__", JSON.stringify(sites)),
  "head.html": () => embedded("HEAD_HTML"),
  "menu.html": () => embedded("MENU_HTML").replace("__IC__", icons),
  "suggest.html": () => src("suggest.html").replace("__IC__", icons),
  "shot.html": () => embedded("SHOT_HTML"),
  "ui_script.js": () => src("ui.html").split("<script>")[1].split("</script>")[0],
};
module.exports = { src, top, embedded, part: (n, o) => parts[n](o) };
