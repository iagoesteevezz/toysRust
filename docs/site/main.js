"use strict";
const GUIDE = "https://github.com/iagoesteevezz/toysRust/blob/main/docs/utilities.md#";
// [title, text, [icon, name, what to press or do]]. The translations are in lang/.
const GROUPS = [
  ["Windows", "Snap them into zones, keep one on top, or open a whole desk at once.", [
    ["AlwaysOnTop", "Always On Top", "Win + Ctrl + T"], ["FancyZones", "FancyZones", "Hold Shift while dragging"], ["Workspaces", "Workspaces", "Win + Ctrl + `"],
    ["WindowHopper", "Window Hopper", "Alt + `"], ["GrabAndMove", "Grab And Move", "Hold Alt and drag"], ["CropAndLock", "Crop And Lock", "Win + Ctrl + Shift + T"]]],
  ["Tools", "Launch anything, pick a color, copy text off the screen, measure, zoom and record.", [
    ["CmdPal", "Command Palette", "Win + Alt + Space"], ["PowerToysRun", "PowerToys Run", "Alt + Space"], ["ColorPicker", "Color Picker", "Win + Shift + C"], ["TextExtractor", "Text Extractor", "Win + Shift + T"],
    ["ScreenRuler", "Screen Ruler", "Win + Ctrl + Shift + M"], ["ZoomIt", "ZoomIt", "Ctrl + 1"], ["ShortcutGuide", "Shortcut Guide", "Win + Shift + /"], ["Awake", "Awake", "From the tray icon"],
    ["LightSwitch", "Light Switch", "Win + Ctrl + Shift + D"], ["PowerDisplay", "Power Display", "Win + Ctrl + Shift + P"]]],
  ["Keyboard and mouse", "Remap keys, type accents, find the pointer, or run several PCs with one mouse.", [
    ["KeyboardManager", "Keyboard Manager", "Win + Shift + Q"], ["QuickAccent", "Quick Accent", "Hold a letter, press Space"], ["AdvancedPaste", "Advanced Paste", "Win + Shift + V"],
    ["MouseWithoutBorders", "Mouse Without Borders", "One mouse, several PCs"], ["FindMyMouse", "Find My Mouse", "Press Ctrl twice"], ["MouseHighlighter", "Mouse Highlighter", "Win + Shift + H"],
    ["MouseCrosshairs", "Mouse Pointer Crosshairs", "Win + Alt + P"], ["CursorWrap", "Cursor Wrap", "Win + Alt + U"], ["MouseButtonLock", "Mouse Button Lock", "Drag without holding"],
    ["CursorHide", "Auto Hide Cursor", "Hides while you type"], ["MouseJump", "Mouse Jump", "Win + Shift + D"]]],
  ["Files", "Preview with one key, rename or resize in bulk, and see who has a file open.", [
    ["Peek", "Peek", "Space, in Explorer"], ["PowerRename", "PowerRename", "Right-click your files"], ["ImageResizer", "Image Resizer", "Right-click your pictures"],
    ["FileLocksmith", "File Locksmith", "Right-click a file"], ["NewPlus", "New+", "Right-click a folder"], ["FileExplorerPreview", "File Explorer add-ons", "Previews and thumbnails"]]],
  ["System", "Editors for what Windows hides away.", [
    ["Hosts", "Hosts File Editor", "Open it from Settings"], ["EnvironmentVariables", "Environment Variables", "Open it from Settings"],
    ["RegistryPreview", "Registry Preview", "Open it from Settings"], ["CommandNotFound", "Command Not Found", "In PowerShell"]]],
];
const TOOLS = GROUPS.flatMap(g => g[2]);
const link = name => GUIDE + name.toLowerCase().replace(/[^a-z0-9 -]/g, "").replaceAll(" ", "-");
const still = matchMedia("(prefers-reduced-motion: reduce)");
let words = null;

/* Language: the one of the link (?lang=fr), the one chosen before, the one of the system, or English */
const picker = document.getElementById("lang"), langs = [...document.querySelectorAll("#langs button")];
async function speak(code) {
  try { words = code === "en" ? null : await (await fetch(`site/lang/${code}.json?v=5`)).json() } catch { code = "en"; words = null }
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

/* Utilities: each is a flat brick with its icon printed on it, as those of the cover */
document.getElementById("groups").innerHTML = GROUPS.map(([title, , tools], i) => `<div class="group"><div><h3 data-t="groups.${i}.0">${title}</h3><p data-t="groups.${i}.1">${GROUPS[i][1]}</p></div><ul>${tools.map(([icon, name, how]) =>
  `<li><a href="${link(name)}"><svg viewBox="0 0 96 70" aria-hidden="true"><ellipse cx="48" cy="60" rx="42" ry="9"/><g><use href="#tile"/><image href="site/icons/${icon}.png" width="36" height="36" transform="matrix(.98 .512 -.98 .512 48 12.6)"/></g></svg><b>${name}</b><span${/ \+ |^Win/.test(how) ? "" : ` data-t="hints.${how}"`}>${how}</span></a></li>`).join("")}</ul></div>`).join("");

/* The wall of 71 bricks: 255 MB / 3.6 MB. Twelve long and six high, less the last one */
const wall = document.getElementById("wall");
wall.innerHTML = Array.from({ length: 72 }, (_, n) => [Math.floor(n / 6), n % 6]).filter(([x, y]) => x < 11 || y < 5).map(([x, y]) => `<g transform="translate(${x * 108} ${x * 55 - y * 84})"><use href="#grey" style="--i:${y * 12 + x}"/></g>`).join("");
new IntersectionObserver(([e], seen) => {
  if (e.isIntersecting) { wall.classList.add("drop"); seen.disconnect() }
}, { threshold: .15 }).observe(wall);

/* The brick of the logo: in the title it wakes up under the pointer, on the window it shows it, and at the end it waits for you */
const brick = (id, view) => new Mascot(document.getElementById(id), view);
{
  const logo = brick("logo", "iso"), brand = document.querySelector(".brand");
  let bye = 0;
  brand.addEventListener("pointerenter", () => { clearTimeout(bye); logo.wake() });
  brand.addEventListener("pointerleave", () => bye = setTimeout(() => logo.hide(), 900));
  const guide = brick("guide"), host = brick("host");
  new IntersectionObserver(([e]) => e.isIntersecting ? guide.act("point", -1, -34) : guide.hide(), { threshold: .9 }).observe(guide.svg);
  new IntersectionObserver(([e]) => e.isIntersecting ? host.wake() : host.hide(), { threshold: .6 }).observe(host.svg);
  const get = document.querySelector(".install .get");
  get.addEventListener("pointerenter", () => host.act("joy"));
  get.addEventListener("focus", () => host.act("joy"));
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
  const stowaway = brick("stowaway", "iso");
  let home = null, met = 0, W, H, A, B, scale, cells = [], sprites, waves = [], pointer = null, over = null, frame = 0, last = 0, born = 0, seen = true;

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
    // One of the bricks is not just a brick: it stands on another in the middle of the field
    const middle = narrow ? [W / 2, H * (1 + under) / 2] : [W * .8, H * .5], far = e => Math.hypot(e.x - middle[0], e.y - e.base - middle[1]);
    home = cells.filter(e => e.tool === null).sort((a, b) => far(a) - far(b))[0] ?? null;
    if (home) {
      taken.push(home);
      home.always = false;
      stowaway.svg.style.width = stowaway.svg.style.height = `${A * 216 / 98 * 1.25}px`;
    }
    // Nothing taller stands in front of a utility
    for (const t of taken) for (const e of cells) {
      const di = e.i - t.i, dj = e.j - t.j;
      if (di >= 0 && dj >= 0 && di < 3 && dj < 3 && Math.abs(di - dj) < 2 && di + dj) e.base = Math.min(e.base, t.base);
    }
    wake();
  }

  function pick(x, y) {
    for (let k = cells.length; k--;) { const e = cells[k]; if (Math.abs(x - e.x) / A + Math.abs(y - e.y + e.z) / B <= 1) return e }
    return null;
  }

  function draw(now) {
    frame = 0;
    let busy = false;
    // In 60ths of a second, so it moves the same on every monitor
    const step = now - last < 60 ? (now - last) / 16.7 : 1;
    last = now;
    const calm = still.matches, age = now - born;
    waves = waves.filter(w => now - w.at < 1700);
    c.setTransform(scale, 0, 0, scale, 0, 0);
    c.clearRect(0, 0, W, H);
    for (const e of cells) {
      let to = e.base, near = 0;
      if (pointer) {
        const dx = e.x - pointer.x, dy = (e.y - e.base - pointer.y) / .52;
        near = Math.exp(-(dx * dx + dy * dy) / (2 * (A * 2.3) ** 2));
        to += near * A * 1.35;
      }
      let glow = near > .16 + hash(e.i, e.j, 5) * .22 && e !== home ? 1 : 0;
      for (const w of waves) {
        const t = (now - w.at) / 1000, r = Math.hypot(e.x - w.x, (e.y - w.y) / .52) - t * 780, up = Math.exp(-r * r / 9000) * Math.max(0, 1 - t / 1.7) * w.size;
        to += up * A * 1.1;
        if (up > .2 + hash(e.i, e.j, 5) * .3 && e !== home) glow = 1;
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
      const x = e.x - A - 1, y = e.y - e.z - B * 1.5 - fall, put = (s, a) => { c.globalAlpha = a; c.drawImage(s, x, y, s.width / scale, s.height / scale) };
      if (e.tool !== null) put(sprites.tools[e.tool], 1);
      else if (e.always) put(sprites.toys[e.toy], 1);
      else { put(sprites.ground, 1); if (e.hue) put(sprites.toys[e.toy], e.hue) }
    }
    c.globalAlpha = 1;
    if (home) {
      const size = A * 216 / 98 * 1.25, landed = calm || age > home.late + 800;
      stowaway.svg.style.transform = `translate(${home.x - size / 2}px, ${home.y - home.z - size * .875}px)`;
      stowaway.svg.style.opacity = landed ? 1 : 0;
      // It says hello once, and again whenever the pointer comes near
      const close = pointer && Math.hypot(pointer.x - home.x, pointer.y - home.y + home.z + size / 2) < size * 1.5;
      if (landed && !met) met = setTimeout(() => { stowaway.wake(); met = setTimeout(() => stowaway.look || stowaway.hide(), 6500) }, 500);
      if (close) { clearTimeout(met); stowaway.wake() } else if (pointer && stowaway.mode === "wake" && stowaway.t > 4) stowaway.hide();
    }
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
    canvas.style.cursor = over ? "pointer" : "";
    wake();
  }
  const leave = () => { pointer = over = null; tip.style.opacity = 0; wake() };
  const wave = (x, y, size) => { if (!still.matches) { waves.push({ x, y, size, at: performance.now() }); wake() } };
  canvas.addEventListener("pointermove", move);
  canvas.addEventListener("pointerdown", move);
  canvas.addEventListener("pointerleave", leave);
  canvas.addEventListener("pointercancel", leave);
  canvas.addEventListener("click", e => {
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

// The download buttons get the newest .exe straight away; without GitHub's answer they lead to its release page.
fetch("https://api.github.com/repos/iagoesteevezz/toysRust/releases/latest").then(r => r.json()).then(r => {
  const exe = r.assets.find(a => a.name.endsWith("-x64.exe"));
  if (exe) for (const a of document.querySelectorAll("a.get")) a.href = exe.browser_download_url;
}).catch(() => {});
