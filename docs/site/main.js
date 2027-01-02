"use strict";
const GUIDE = "https://github.com/iagoesteevezz/toysRust/blob/main/docs/utilities.md#";
// [title, text, picture, [icon, name, what to press or do]]. The translations are in lang/.
const GROUPS = [
  ["Windows", "Snap them into zones, keep one on top, or open a whole desk at once.", "zones", [
    ["AlwaysOnTop", "Always On Top", "Win + Ctrl + T"], ["ActiveWindow", "Active Window", "Win + Ctrl + Shift + F"], ["FancyZones", "FancyZones", "Hold Shift while dragging"], ["Workspaces", "Workspaces", "Win + Ctrl + `"],
    ["WindowHopper", "Window Hopper", "Alt + `"], ["GrabAndMove", "Grab And Move", "Hold Alt and drag"], ["CropAndLock", "Crop And Lock", "Win + Ctrl + Shift + T"], ["ReopenWindow", "Reopen Window", "Win + Ctrl + Shift + Z"]]],
  ["Tools", "Launch anything, pick a color, copy text off the screen, measure, zoom and record.", "colors", [
    ["CmdPal", "Command Palette", "Win + Alt + Space"], ["PowerToysRun", "PowerToys Run", "Alt + Space"], ["ColorPicker", "Color Picker", "Win + Shift + C"], ["TextExtractor", "Text Extractor", "Win + Shift + T"],
    ["ScreenRuler", "Screen Ruler", "Win + Ctrl + Shift + M"], ["ZoomIt", "ZoomIt", "Ctrl + 1"], ["ShortcutGuide", "Shortcut Guide", "Win + Shift + /"], ["Awake", "Awake", "From the tray icon"],
    ["LightSwitch", "Light Switch", "Win + Ctrl + Shift + D"], ["PowerDisplay", "Power Display", "Win + Ctrl + Shift + P"], ["MicMute", "Mute Microphone", "Win + Shift + A"], ["AudioSwitch", "Audio Switch", "Ctrl + Alt + F11"]]],
  ["Keyboard and mouse", "Remap keys, type accents, find the pointer, or run several PCs with one mouse.", "keys", [
    ["KeyboardManager", "Keyboard Manager", "Win + Shift + Q"], ["QuickAccent", "Quick Accent", "Hold a letter, press Space"], ["KeysOnScreen", "Keys On Screen", "Win + Shift + K"], ["AdvancedPaste", "Advanced Paste", "Win + Shift + V"],
    ["MouseWithoutBorders", "Mouse Without Borders", "One mouse, several PCs"], ["FindMyMouse", "Find My Mouse", "Press Ctrl twice"], ["MouseHighlighter", "Mouse Highlighter", "Win + Shift + H"],
    ["MouseCrosshairs", "Mouse Pointer Crosshairs", "Win + Alt + P"], ["CursorWrap", "Cursor Wrap", "Win + Alt + U"], ["MouseButtonLock", "Mouse Button Lock", "Drag without holding"],
    ["CursorHide", "Auto Hide Cursor", "Hides while you type"], ["MouseJump", "Mouse Jump", "Win + Shift + D"], ["HotCorners", "Hot Corners", "Rest in a corner"]]],
  ["Files", "Preview with one key, rename or resize in bulk, and see who has a file open.", "files", [
    ["Peek", "Peek", "Space, in Explorer"], ["PowerRename", "PowerRename", "Right-click your files"], ["ImageResizer", "Image Resizer", "Right-click your pictures"],
    ["FileLocksmith", "File Locksmith", "Right-click a file"], ["NewPlus", "New+", "Right-click a folder"], ["FileExplorerPreview", "File Explorer add-ons", "Previews and thumbnails"], ["DropShelf", "Drop Shelf", "Win + Shift + B"]]],
  ["System", "Editors for what Windows hides away.", "home-dark", [
    ["Hosts", "Hosts File Editor", "Open it from Settings"], ["EnvironmentVariables", "Environment Variables", "Open it from Settings"],
    ["RegistryPreview", "Registry Preview", "Open it from Settings"], ["CommandNotFound", "Command Not Found", "In PowerShell"]]],
];
const TOOLS = GROUPS.flatMap(g => g[3]);
// The ones PowerToys does not have
const OWN = new Set(["HotCorners", "MicMute", "AudioSwitch", "ActiveWindow", "KeysOnScreen", "ReopenWindow", "DropShelf"]);
const link = name => GUIDE + name.toLowerCase().replace(/[^a-z0-9 -]/g, "").replaceAll(" ", "-");
const still = matchMedia("(prefers-reduced-motion: reduce)");
let words = null;

/* Language: the one of the link (?lang=fr), the one chosen before, the one of the system, or English */
const picker = document.getElementById("lang"), langs = [...document.querySelectorAll("#langs button")];
async function speak(code) {
  try { words = code === "en" ? null : await (await fetch(`site/lang/${code}.json?v=13`)).json() } catch { code = "en"; words = null }
  document.documentElement.lang = code;
  for (const b of langs) {
    b.hidden = b.lang === code;
    if (b.hidden) picker.querySelector("span").textContent = b.textContent;
  }
  for (const e of document.querySelectorAll("[data-t]")) {
    e.dataset.en ??= e.innerHTML;
    e.innerHTML = words ? e.dataset.t.split(".").reduce((o, k) => o[k], words) : e.dataset.en;
  }
  for (const attribute of ["alt", "aria-label"]) {
    const key = attribute === "alt" ? "tAlt" : "tLabel";
    for (const e of document.querySelectorAll(attribute === "alt" ? "[data-t-alt]" : "[data-t-label]")) {
      e.dataset.was ??= e.getAttribute(attribute);
      e.setAttribute(attribute, words ? words[e.dataset[key]] : e.dataset.was);
    }
  }
}
{
  // "pt" and "pt-PT" are served by "pt-BR", "zh" by "zh-CN"
  const known = code => langs.find(b => b.lang === code || b.lang.split("-")[0] === code?.split("-")[0])?.lang;
  let saved = null;
  try { saved = localStorage.getItem("toysrust-lang") } catch {}
  const code = known(new URLSearchParams(location.search).get("lang")) ?? known(saved) ?? navigator.languages.map(known).find(Boolean) ?? "en";
  addEventListener("DOMContentLoaded", () => speak(code));

  const [button] = picker.children;
  const open = yes => { picker.classList.toggle("open", yes); button.setAttribute("aria-expanded", yes) };
  picker.addEventListener("pointerenter", e => e.pointerType === "mouse" && open(true));
  picker.addEventListener("pointerleave", e => e.pointerType === "mouse" && open(false));
  picker.addEventListener("focusout", e => picker.contains(e.relatedTarget) || open(false));
  picker.addEventListener("keydown", e => { if (e.key === "Escape") { open(false); button.focus() } });
  document.addEventListener("pointerdown", e => picker.contains(e.target) || open(false));
  let was = false;
  button.addEventListener("pointerdown", e => was = e.pointerType !== "mouse" && picker.classList.contains("open"));
  // With a mouse it is already open, so a click does not close it
  button.addEventListener("click", e => { open(e.detail ? !was : !picker.classList.contains("open")); was = false });
  for (const b of langs) b.addEventListener("click", () => {
    speak(b.lang);
    try { localStorage.setItem("toysrust-lang", b.lang) } catch {}
    button.focus({ preventScroll: true });
    open(false);
  });
}

/* Utilities */
const groups = document.getElementById("groups"), stage = document.getElementById("stage");
GROUPS.forEach(([title, text, picture, tools], i) => {
  const g = document.createElement("div");
  g.className = "group";
  g.innerHTML = `<h3 data-t="groups.${i}.0">${title}</h3><p data-t="groups.${i}.1">${text}</p><ul>${tools.map(([icon, name]) => `<li><a href="${link(name)}"><img src="site/icons/${icon}.png" alt="" loading="lazy">${name}${OWN.has(icon) ? ' <small class="new" data-t="new">New</small>' : ""}</a></li>`).join("")}</ul>`;
  groups.append(g);
  const im = new Image(1280, 800);
  im.loading = "lazy";
  im.alt = "";
  im.src = `readme/${picture}.webp`;
  im.classList.toggle("on", !i);
  stage.append(im);
  const show = () => [...stage.children].forEach(e => e.classList.toggle("on", e === im));
  g.addEventListener("pointerenter", show);
  g.addEventListener("focusin", show);
  new IntersectionObserver(([e]) => e.isIntersecting && innerWidth > 860 && show(), { rootMargin: "-45% 0px -50% 0px" }).observe(g);
});

/* The wall of 71 bricks: 254 MB / 3.6 MB */
const wall = document.getElementById("wall");
wall.innerHTML = Array.from({ length: 71 }, (_, i) => `<i class="b" style="--i:${i}"></i>`).join("");
new IntersectionObserver(([e], seen) => {
  if (e.isIntersecting) { wall.classList.add("drop"); seen.disconnect() }
}, { threshold: .15 }).observe(wall);


/* The logo wakes up under the pointer */
{
  const logo = new Mascot(document.getElementById("logo"), "iso"), brand = document.querySelector(".brand");
  let bye = 0;
  brand.addEventListener("pointerenter", () => { clearTimeout(bye); logo.wake() });
  brand.addEventListener("pointerleave", () => bye = setTimeout(() => logo.hide(), 900));
}

/* The field of bricks */
{
  const hero = document.querySelector(".hero"), canvas = document.getElementById("field"), tip = document.getElementById("tip"), c = canvas.getContext("2d");
  // Top, left, right, stud top, stud side
  const GROUND = ["#fb8543", "#df6120", "#b8480f", "#ff9a5e", "#e56b2a"];
  const PLATE = ["#ffffff", "#e9dcd3", "#c9b5a8"];
  const TOYS = [["#4ba3f5", "#2f86dc", "#1f66b0", "#79bcfa", "#2f86dc"], ["#45bd80", "#2a9d63", "#1c7a4a", "#74d4a3", "#2a9d63"], ["#ffcb52", "#f0ab23", "#c98607", "#ffdc88", "#eeb03a"], ["#f2696d", "#dd4247", "#ad2b30", "#f8979a", "#dd4247"], ["#a78bf6", "#8562e4", "#6343bb", "#c3aefb", "#8562e4"], ["#35cbba", "#12a797", "#0b8073", "#6fe0d3", "#12a797"]];
  const icons = TOOLS.map(([name]) => { const im = new Image(); im.src = `site/icons/${name}.png`; return im });
  const hash = (i, j, k = 0) => { const v = Math.sin(i * 127.1 + j * 311.7 + k * 74.7) * 43758.5453; return v - Math.floor(v) };
  const back = t => 1 + 2.2 * (t - 1) ** 3 + 1.2 * (t - 1) ** 2;
  let W, H, A, B, scale, cells = [], sprites, waves = [], pointer = null, over = null, frame = 0, last = 0, born = 0, seen = true;

  function sprite(colors, icon) {
    const s = document.createElement("canvas"), deep = 230, head = B * .5;
    s.width = Math.ceil((2 * A + 2) * scale);
    s.height = Math.ceil((head + 2 * B + deep) * scale);
    const g = s.getContext("2d");
    g.scale(scale, scale);
    g.translate(A + 1, head + B);
    const shape = (color, ...p) => { g.fillStyle = g.strokeStyle = color; g.beginPath(); p.forEach(([x, y]) => g.lineTo(x, y)); g.closePath(); g.fill(); g.lineWidth = .6; g.stroke() };
    shape(colors[1], [-A, 0], [0, B], [0, B + deep], [-A, deep]);
    shape(colors[2], [A, 0], [0, B], [0, B + deep], [A, deep]);
    // Seams between the bricks of a column
    g.lineWidth = 1;
    g.strokeStyle = "#0000001c";
    for (let y = B * 1.25; y < deep; y += B * 1.25) { g.beginPath(); g.moveTo(-A, y); g.lineTo(0, B + y); g.lineTo(A, y); g.stroke() }
    shape(colors[0], [0, -B], [A, 0], [0, B], [-A, 0]);
    g.strokeStyle = "#ffffff40";
    g.beginPath(); g.moveTo(-A + 1, 0); g.lineTo(0, B - .5); g.lineTo(A - 1, 0); g.stroke();
    if (icon) {
      if (icon.complete && icon.naturalWidth) {
        const n = A * .86;
        g.transform(.7071, .7071 * B / A, -.7071, .7071 * B / A, 0, 0);
        g.imageSmoothingQuality = "high";
        g.drawImage(icon, -n / 2, -n / 2, n, n);
      }
    } else {
      const rx = A * .5, ry = B * .5, h = B * .34;
      g.fillStyle = "#0000001f"; g.beginPath(); g.ellipse(2, 2, rx + 2, ry + 1, 0, 0, 7); g.fill();
      g.fillStyle = colors[4]; g.beginPath(); g.ellipse(0, 0, rx, ry, 0, 0, Math.PI); g.lineTo(-rx, -h); g.lineTo(rx, -h); g.closePath(); g.fill();
      g.fillStyle = colors[3]; g.beginPath(); g.ellipse(0, -h, rx, ry, 0, 0, 7); g.fill();
    }
    return s;
  }

  function build() {
    W = hero.clientWidth; H = hero.clientHeight;
    scale = Math.min(devicePixelRatio || 1, 2);
    canvas.width = W * scale; canvas.height = H * scale;
    const narrow = W <= 860;
    A = narrow ? 34 : Math.max(40, Math.min(58, W / 30)); B = A * .52;
    const text = document.querySelector(".pitch").getBoundingClientRect(), top = hero.getBoundingClientRect().top, under = (text.bottom - top + 46) / H;
    sprites = { ground: sprite(GROUND), toys: TOYS.map(t => sprite(t)), tools: icons.map(i => sprite(PLATE, i)) };
    cells = [];
    const n = Math.ceil(W / A / 2 + H / B / 2) + 6;
    for (let s = -2; s < 2 * n; s++) for (let d = -n; d <= n; d++) {
      if ((s + d) & 1) continue;
      const i = (s + d) / 2, j = (s - d) / 2, x = W / 2 + d * A, y = s * B;
      if (x < -A || x > W + A || y > H + 90) continue;
      const rough = hash(i, j) * .1;
      const inside = narrow ? y / H - under - .03 - rough : (x / W - .56) * 1.25 + (y / H - .5) * .62 - rough;
      if (inside < 0 || !narrow && y < 150 + hash(i, j, 6) * 50) continue;
      const base = 10 + 26 * (1 + Math.sin(i * .55) * Math.cos(j * .43)) * Math.min(1, inside * 4) + (hash(i, j, 3) > .9 ? B * 1.25 : 0);
      cells.push({ i, j, x, y, base, z: base, v: 0, hue: 0, toy: Math.floor(hash(i, j, 1) * 6), always: hash(i, j, 2) > .9, late: (narrow ? y / H : x / W + y / H) * 380 + hash(i, j, 4) * 220, tool: null });
    }
    // The utilities go on flat bricks, apart from each other
    const taken = [];
    for (const e of cells.filter(e => e.x > A * 1.5 && e.x < W - A * 1.5 && e.y > (narrow ? 0 : 110) + e.base && e.y < H - B).sort((a, b) => hash(a.i, a.j, 7) - hash(b.i, b.j, 7))) {
      if (taken.length === TOOLS.length) break;
      if (taken.some(o => Math.abs(o.i - e.i) + Math.abs(o.j - e.j) < 3)) continue;
      e.tool = taken.length;
      taken.push(e);
    }
    // Nothing taller stands in front of a utility
    for (const t of taken) for (const e of cells) {
      const di = e.i - t.i, dj = e.j - t.j;
      if (di >= 0 && dj >= 0 && di < 3 && dj < 3 && Math.abs(di - dj) < 2 && di + dj) e.base = Math.min(e.base, t.base);
    }
    // Bricks where its face can be seen: nothing taller before them
    const at = new Map(cells.map(e => [`${e.i},${e.j}`, e]));
    for (const e of cells) e.open = [[0, 1], [1, 0], [1, 1], [0, 2]].every(([i, j]) => { const o = at.get(`${e.i + i},${e.j + j}`); return !o || o.base < e.base + A * .12 });
    const middle = narrow ? [W * .5, H * (1 + under) / 2] : [W * .78, H * .52], away = e => Math.hypot(e.x - middle[0], e.y - e.base - middle[1]);
    home = cells.filter(good).sort((a, b) => away(a) - away(b))[0] ?? null;
    if (met) { Object.assign(hider.q, Mascot.REST, { camo: 1, sink: 1 }); hider.v = {}; rest() }
    wake();
  }

  /* Hide-and-seek: the brick of the logo is one of the field. It stands on another brick, which sinks under its weight
     until both are level with the rest (`sink`), and there it takes their color (`camo`). */
  const hider = new Mascot(null, "iso"), DEEP = 78 / 104, clamp01 = x => Math.max(0, Math.min(1, x));
  Object.assign(hider.q, { camo: 1, sink: 1 });
  let home = null, doing = "wait", since = 0, met = false, path = [], from = null, nap = 0, flown = 0, owed = 0, eye = [0, 0];
  const start = what => { doing = what; since = 0; clearTimeout(nap); wake() };
  const good = e => e && e.tool === null && !e.always && e.x > A * 1.6 && e.x < W - A * 1.6 && e.y - e.base > (W <= 860 ? 0 : 150) && e.y - e.base < H - B * 2.4 && e.open;
  // Its next hiding place: far from here and from the pointer
  function refuge() {
    const p = pointer ?? { x: home.x, y: home.y }, all = cells.filter(e => good(e) && e !== home && Math.hypot(e.x - home.x, (e.y - home.y) * 1.6) > Math.min(W, 900) * .22);
    const far = all.filter(e => Math.hypot(e.x - p.x, (e.y - p.y) * 1.6) > A * 5);
    const some = far.length ? far : all.length ? all : cells.filter(good);
    return some[Math.floor(Math.random() * some.length)] ?? home;
  }
  // It goes there jumping from brick to brick
  function flee() {
    const to = refuge(), n = Math.max(1, Math.round(Math.hypot(to.x - home.x, (to.y - home.y) / .52) / (A * 3.4)));
    path = [];
    for (let k = 1; k < n; k++) {
      const x = home.x + (to.x - home.x) * k / n, y = home.y + (to.y - home.y) * k / n;
      let best = null, least = 1e9;
      for (const e of cells) { const d = Math.hypot(e.x - x, (e.y - y) / .52); if (d < least && e !== home && e !== to) { least = d; best = e } }
      if (best && best !== path.at(-1)) path.push(best);
    }
    path.push(to);
    from = home; flown = 0;
    start("run");
  }
  const thump = (e, size) => { e.v -= 5 * size; e.hue = Math.max(e.hue, size > 1 ? 0 : 1); if (size > 1) waves.push({ x: e.x, y: e.y, size: .42, at: performance.now() }) };

  // What it wants at each moment; the springs of mascot.js do the moving
  hider.plan = () => {
    const t = since, q = { ...Mascot.REST, sink: 1, lids: 1, openL: 1, openR: 1 }, both = (l, u, a = 1) => ({ armL: a, armR: a, upL: l, upR: u });
    const shut = { openL: 0, openR: 0 }, look = (x, y = 0) => ({ lookX: x, lookY: y, lean: x * 3 });
    // Its eyes over the edge: one side, the other, and you
    const spy = (t, end) => t < .28 ? { ...shut, lids: 0, camo: 1, sink: .96, lean: 3 * Math.sin(t * 48), hat: 3 }
      : t < .62 ? { sink: .56, openL: 0, openR: t < .5 ? 0 : .55, ...look(-.6) }
      : t < 1.35 ? { sink: .42, ...look(-1, -.1) } : t < 1.45 ? { sink: .42, ...shut, ...look(0) }
      : t < 2.2 ? { sink: .38, ...look(1, -.1) } : t < 2.32 ? { sink: .38, ...shut, ...look(.4) } : t < end ? { sink: .34, ...look(eye[0], eye[1]) } : null;
    if (doing === "wait") return { ...q, ...shut, lids: 0, camo: 1 };
    if (doing === "peek") {
      const s = spy(t, 3); if (s) return { ...q, ...s };
      if (t < 3.12) return { ...q, sink: .26, openL: 1.12, openR: 1.12, squash: -.25 };                 // a last stretch before it ducks
      return { ...q, ...shut, sink: 1, squash: t < 3.3 ? .4 : 0, lids: t < 3.4 ? 1 : 0, camo: t < 3.4 ? 0 : 1 };
    }
    if (doing === "reveal") {
      const t = since < 1.8 ? since * 1.6 : since + 1.1;                                                // the first time it does not make you wait
      const s = spy(t, 2.9); if (s) return { ...q, ...s };
      if (t < 3.1) return { ...q, sink: .62, squash: .8, ...look(0, -.9) };                              // gathers strength
      Object.assign(q, { sink: 0, rise: 1 }, both(-48, -48));
      if (t < 3.34) return { ...q, hop: 52, squash: -.6, ...both(50, 50), openL: 1.1, openR: 1.1, talk: .7 };
      if (t < 3.48) return { ...q, squash: .55, ...both(-10, -10) };
      if (t < 5) return { ...q, upL: 28, foreL: 66 + 40 * Math.sin((t - 3.5) * 13.5), lean: 5 - 3 * Math.sin((t - 3.5) * 6.75), talk: .55 + .45 * Math.sin(t * 11), joy: t > 4 && t < 4.7 ? 1 : 0, stepR: Math.max(0, Math.sin((t - 3.5) * 6.75)) * 5 };
      if (t < 5.5) return { ...q, ...look(t < 5.25 ? -1 : 1, -.2) };                                      // is anyone watching?
      return { ...q, squash: .7, ...both(-70, -70), ...look(0, -.6) };
    }
    if (doing === "fright") {
      Object.assign(q, { sink: 0, rise: 1, openL: 1.15, openR: 1.15, lookX: eye[0], lookY: eye[1] });
      if (t < .3) return { ...q, hop: 62, squash: -.7, talk: 1, hat: 16, ...both(74, 74) };
      if (t < .42) return { ...q, squash: .6, talk: .8, ...both(20, 20) };
      if (t < .85) return { ...q, talk: .9, lean: 3.5 * Math.sin(t * 58), ...both(38 + 10 * Math.sin(t * 60), 38 - 10 * Math.sin(t * 60)) };
      return { ...q, squash: .75, ...both(-60, -60) };
    }
    if (doing === "run") {
      const u = flown, right = path[0].x > from.x, flap = 22 * Math.sin(t * 34);
      return { ...q, sink: 0, rise: 1, yaw: right ? -40 : 40, squash: u < .1 || u > .9 ? .55 : -.35, lean: right ? 7 : -7, lookX: path.length === 1 ? 0 : right ? .8 : -.8, lookY: path.length === 1 ? .8 : 0, talk: .45, ...both(48 + flap, 48 - flap), stepL: 9 * Math.max(0, Math.sin(t * 26)), stepR: 9 * Math.max(0, -Math.sin(t * 26)) };
    }
    // Lands on its new place, crushes it, makes sure that nobody has seen it, and is a brick again
    if (t < .16) return { ...q, sink: .1, rise: .5, squash: 1, ...both(30, 30) };
    if (t < .42) return { ...q, sink: .5, squash: .3, ...look(0, .3) };
    if (t < .85) return { ...q, sink: .5, ...look(-1) };
    if (t < 1.3) return { ...q, sink: .5, ...look(1) };
    return { ...q, ...shut, sink: 1, squash: t < 1.45 ? .5 : 0, lids: t < 1.6 ? 1 : 0, camo: t < 1.6 ? 0 : 1 };
  };

  const LASTS = { peek: 4.1, reveal: 4.62, fright: .98, dig: 2 };
  // Lets `dt` seconds pass. Returns whether there is something to see
  function live(dt) {
    if (!home) return false;
    if (still.matches) {
      // Without animations it is always looking over the edge
      Object.assign(hider.q, Mascot.REST, { sink: .4, lids: 1, openL: 1, openR: 1 });
      return false;
    }
    if (pointer) {
      const x = pointer.x - home.x, y = pointer.y - home.y + home.z, d = Math.max(120, Math.hypot(x, y));
      eye = [x / d, y / d];
    } else eye = [0, .15];
    // What does not make a whole step is kept for the next picture: it moves the same at 60 and at 165 Hz
    for (owed += dt * 240; owed >= 1; owed--) {
      since += 1 / 240;
      if (doing === "run") {
        const last = path.length === 1;
        flown += 1 / 240 / (last ? .5 : .33);
        if (flown >= 1) {
          flown = 0;
          from = path.shift();
          thump(from, last ? 1.6 : 1);
          if (last) { home = from; start("dig") }
        }
      } else if (since > LASTS[doing]) {
        if (doing === "reveal" || doing === "fright") flee(); else rest();
      }
      hider.step(1 / 240);
    }
    return doing !== "wait" || hider.q.sink < .995 || hider.q.camo < .99;
  }
  function rest() {
    start("wait");
    const again = () => { if (seen && !document.hidden) start("peek"); else nap = setTimeout(again, 1500) };
    nap = setTimeout(again, 700 + Math.random() * 1300);
  }
  // The middle of what it stands on, on screen
  const stand = () => {
    if (doing !== "run") return { x: home.x, y: home.y - home.z + A * DEEP * hider.q.sink };
    const to = path[0], u = flown, high = A * (path.length === 1 ? 1.7 : .95) * 4 * u * (1 - u);
    return { x: from.x + (to.x - from.x) * u, y: (from.y - from.z) * (1 - u) + (to.y - to.z) * u - high };
  };
  function hide() {
    const { x, y } = stand(), out = 1 - clamp01(hider.q.sink), s = A / 104 * (1 + .24 * out);
    c.save();
    c.translate(x, y - 34 * s * hider.q.rise);
    c.scale(s, s);
    c.translate(-128, -190);
    hider.paint(c, doing !== "run");
    c.restore();
    c.globalAlpha = 1;
  }
  const found = p => {
    if (!home || !p || doing === "run" || doing === "fright") return false;
    const { x, y } = stand(), tall = A * (DEEP + .35 + .3 * hider.q.rise);
    return Math.abs(p.x - x) < A * .95 && p.y < y + B * .5 && p.y > y - tall - B * .5 && (hider.q.sink < .9 || pick(p.x, p.y) === home);
  };

  function pick(x, y) {
    for (let k = cells.length; k--;) { const e = cells[k]; if (Math.abs(x - e.x) / A + Math.abs(y - e.y + e.z) / B <= 1) return e }
    return null;
  }

  function draw(now) {
    frame = 0;
    let busy = false;
    // In 60ths of a second, so it moves the same on every monitor
    const step = now - last < 60 ? (now - last) / 16.7 : 1;
    // A slow computer shows fewer pictures of the brick, not a slower brick
    const gone = now - last < 250 ? Math.min(.1, (now - last) / 1000) : 1 / 60;
    last = now;
    const calm = still.matches, age = now - born;
    waves = waves.filter(w => now - w.at < 1700);
    c.setTransform(scale, 0, 0, scale, 0, 0);
    c.clearRect(0, 0, W, H);
    if (live(gone)) busy = true;
    // In the air it is before the bricks it jumps between
    let row = doing === "run" && home ? Math.max(from.i + from.j, path[0].i + path[0].j) + 1 : null;
    for (const e of cells) {
      if (row !== null && e.i + e.j > row) { hide(); row = null }
      let to = e.base, near = 0;
      if (pointer) {
        const dx = e.x - pointer.x, dy = (e.y - e.base - pointer.y) / .52;
        near = Math.exp(-(dx * dx + dy * dy) / (2 * (A * 2.3) ** 2));
        to += near * A * 1.35;
      }
      let glow = near > .16 + hash(e.i, e.j, 5) * .22 ? 1 : 0;
      for (const w of waves) {
        const t = (now - w.at) / 1000, r = Math.hypot(e.x - w.x, (e.y - w.y) / .52) - t * 780, up = Math.exp(-r * r / 9000) * Math.max(0, 1 - t / 1.7) * w.size;
        to += up * A * 1.1;
        if (up > .2 + hash(e.i, e.j, 5) * .3) glow = 1;
      }
      if (calm) { e.z = to; e.hue = glow; e.v = 0 } else {
        e.v = (e.v + (to - e.z) * .11 * step) * .76 ** step;
        e.z += e.v * step;
        e.hue += (glow - e.hue) * (1 - (glow > e.hue ? .6 : .86) ** step);
        if (e.hue < .004) e.hue = 0;
        if (Math.abs(e.v) > .02 || Math.abs(to - e.z) > .05 || e.hue !== glow && Math.abs(e.hue - glow) > .004) busy = true;
      }
      let fall = 0;
      if (!calm && age < e.late + 800) {
        busy = true;
        if (age < e.late) continue;
        fall = (1 - back((age - e.late) / 800)) * H * .8;
      }
      const masked = e === home && doing !== "run" && !fall, sink = masked ? hider.q.sink : 0;
      const x = e.x - A - 1, y = e.y - e.z - B * 1.5 - fall, put = (s, a) => { c.globalAlpha = a; c.drawImage(s, x, y, s.width / scale, s.height / scale) };
      if (masked) {
        const same = clamp01((hider.q.camo - .6) / .38) * clamp01((sink - .86) / .12);
        if (same < 1) {
          c.globalAlpha = 1;
          c.drawImage(sprites.ground, x, y + A * DEEP * sink, sprites.ground.width / scale, sprites.ground.height / scale);
          hide();
        }
        if (same) { put(sprites.ground, same); if (e.hue) put(sprites.toys[e.toy], e.hue * same) }
      } else if (e.tool !== null) put(sprites.tools[e.tool], 1);
      else if (e.always) put(sprites.toys[e.toy], 1);
      else { put(sprites.ground, 1); if (e.hue) put(sprites.toys[e.toy], e.hue) }
    }
    c.globalAlpha = 1;
    if (row !== null) hide();
    if (home && !met && age > home.late + 850) { met = true; if (!calm) { start("reveal"); busy = true } }
    if (over) label();
    if (busy || waves.length) wake();
  }
  const wake = () => { frame ||= seen ? requestAnimationFrame(draw) : 0 };

  function label() {
    const w = tip.offsetWidth, h = tip.offsetHeight;
    tip.style.transform = `translate(${Math.max(8, Math.min(W - w - 8, over.x - w / 2))}px, ${Math.max(8, over.y - over.z - B - h - 12)}px)`;
  }
  function move(e) {
    const r = canvas.getBoundingClientRect();
    pointer = { x: e.clientX - r.left, y: e.clientY - r.top };
    const hit = pick(pointer.x, pointer.y), tool = hit?.tool ?? null;
    if (tool !== null && hit !== over) {
      const [, name, how] = TOOLS[tool];
      tip.children[0].textContent = name;
      tip.children[1].textContent = words?.hints[how] ?? how;
    }
    over = tool === null ? null : hit;
    tip.style.opacity = over ? 1 : 0;
    canvas.style.cursor = over || hider.q.sink < .7 && found(pointer) ? "pointer" : "";
    wake();
  }
  const leave = () => { pointer = over = null; tip.style.opacity = 0; wake() };
  const wave = (x, y, size) => { if (!still.matches) { waves.push({ x, y, size, at: performance.now() }); wake() } };
  canvas.addEventListener("pointermove", move);
  canvas.addEventListener("pointerdown", move);
  canvas.addEventListener("pointerleave", leave);
  canvas.addEventListener("pointercancel", leave);
  canvas.addEventListener("click", e => {
    // Caught: it takes fright and runs to hide somewhere else
    const r = canvas.getBoundingClientRect(), p = { x: e.clientX - r.left, y: e.clientY - r.top };
    if (found(p)) {
      if (still.matches) { home = refuge(); wake() } else { met = true; start("fright") }
      canvas.last = null;
      return;
    }
    // A finger first shows the name; a second tap on it opens the guide.
    if (over && (e.pointerType !== "touch" || over === canvas.last)) location.href = link(TOOLS[over.tool][1]);
    else if (pointer) wave(pointer.x, pointer.y, 1);
    canvas.last = over;
  });
  new IntersectionObserver(([e]) => { seen = e.isIntersecting; if (seen) wake() }).observe(hero);
  // Now and then something moves by itself; between waves nothing is drawn.
  setInterval(() => {
    if (!seen || pointer || document.hidden) return;
    const e = cells[Math.floor(Math.random() * cells.length)];
    if (e) wave(e.x, e.y, .55);
  }, 5000);
  let size = 0;
  new ResizeObserver(() => { if (hero.clientWidth !== W || Math.abs(hero.clientHeight - H) > 1) { clearTimeout(size); size = setTimeout(build, W ? 120 : 0) } }).observe(hero);
  // On a phone the bricks begin under the text, which changes with the language
  new ResizeObserver(() => { if (W && W <= 860) build() }).observe(document.querySelector(".pitch"));
  Promise.all([document.fonts.ready, ...icons.map(i => i.decode().catch(() => {}))]).then(() => { born = performance.now(); build() });
}

// The download buttons get the newest .exe for this computer straight away; without GitHub's answer they lead to its release page.
Promise.all([
  fetch("https://api.github.com/repos/iagoesteevezz/toysRust/releases/latest").then(r => r.json()),
  navigator.userAgentData?.getHighEntropyValues(["architecture"]).catch(() => {}),
]).then(([r, cpu]) => {
  const named = end => r.assets.find(a => a.name.endsWith(end));
  const exe = (cpu?.architecture === "arm" && named("-arm64.exe")) || named("-x64.exe");
  if (exe) for (const a of document.querySelectorAll("a.get")) a.href = exe.browser_download_url;
}).catch(() => {});
