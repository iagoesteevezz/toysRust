// The brick of the logo, alive. It is a box in 3D: turned 45 degrees and asleep it is the logo; awake it faces you.
// It takes no picture, and nothing runs while it sleeps or is out of sight.
// Everything is a few flat paths moved by springs. The same drawing, line by line, is in src/settings_ui/mascot.rs.
"use strict";
{
const INK = "#2A1007", HALF = 69.3, FLOOR = 246, { sin, cos, abs, min, max, PI, floor, round, hypot } = Math, RAD = PI / 180;
const mix = (a, b, t) => a + (b - a) * t, clamp = (x, a, b) => max(a, min(b, x)), f1 = x => x.toFixed(1);
const REST = { yaw: 45, pitch: 30.7, rise: 0, lids: 0, openL: 0, openR: 0, joy: 0, talk: 0, armL: 0, armR: 0, upL: -60, upR: -60, foreL: -80, foreR: -80, lookX: 0, lookY: 0, squash: 0, lean: 0, hop: 0, stepL: 0, stepR: 0, hat: 0 };

function shapes(q) {
  const out = [], put = (d, fill, line, width) => out.push([d, fill, line, width]);
  const path = (pts, close) => "M" + pts[0].map(f1).join(" ") + pts.slice(1).map(p => (p.length === 2 ? "L" : p.length === 4 ? "Q" : "C") + p.map(f1).join(" ")).join("") + (close ? "Z" : "");
  const oval = (map, x, y, rx, ry) => { const k = .5523, m = (a, b) => map(x + a * rx, y + b * ry); return path([m(1, 0), [...m(1, k), ...m(k, 1), ...m(0, 1)], [...m(-k, 1), ...m(-1, k), ...m(-1, 0)], [...m(-1, -k), ...m(-k, -1), ...m(0, -1)], [...m(k, -1), ...m(1, -k), ...m(1, 0)]], true) };
  const cy = cos(q.yaw * RAD), sy = sin(q.yaw * RAD), sp = sin(q.pitch * RAD), cp = cos(q.pitch * RAD), seen = min(1, abs(sy) / .5), big = 1 + .24 * (1 - seen);
  const base = 243 - HALF * (cy + abs(sy)) * sp - 94.3 * cp, up = q.rise * 30, tilt = q.lean * RAD, sx = 1 + .16 * q.squash, sz = 1 - .2 * q.squash;
  // On the floor, and on the body, which also squashes, leans and stands on the legs
  const world = (x, y) => [128 + (x - 128) * big, FLOOR + (y - FLOOR - q.hop) * big];
  const body = (x, y) => { const a = (x - 128) * sx, b = (y - 243) * sz; return world(128 + a * cos(tilt) - b * sin(tilt), 243 - up + a * sin(tilt) + b * cos(tilt)) };
  const at = (x, y, z) => body(128 + (x * cy - y * sy) * (1 - (1 - seen) * .07 * (1 - y / HALF)), base + (x * sy + y * cy) * sp - z * cp);
  const side = sy < 0 ? -1 : 1, away = x => seen > .5 && x === side;
  if (q.rise > .02) {
    const w = 74 * min(1, q.rise) * (1 - min(.5, q.hop / 90)), m = (x, y) => [128 + (x - 128) * big, FLOOR + (y - FLOOR) * big];
    put(oval(m, 128, 245, w, 6), INK, 0, .16);
    for (const [x, lift] of [[-1, q.stepL], [1, q.stepR]]) {
      const c = away(x) ? "#7E280F" : "#A83A17", fx = 128 + x * 32, fy = 237 - lift;
      put(path([body(fx, 225), world(fx, fy - 4)]), 0, c, 21 * big);
      put(path([world(fx - 10, fy), world(fx + 10, fy)]), 0, c, 18 * big);
    }
  }
  const wide = HALF * (cy + abs(sy));
  for (const [x, o, u, f] of [[-1, q.armL, q.upL, q.foreL], [1, q.armR, q.upR, q.foreR]]) if (o > .03) {
    const c = away(x) ? "#7E280F" : "#C44A1E", s = body(128 + x * (wide - 4), base + 54 * cp), r = 32 * o * big, l = 38 * o * big;
    const e = [s[0] + x * cos(u * RAD) * r, s[1] - sin(u * RAD) * r], h = [e[0] + x * cos(f * RAD) * l, e[1] - sin(f * RAD) * l];
    put(path([s, [...e, ...h]]), 0, c, 15 * min(1, o * 2) * big);
    put(oval((a, b) => [a, b], ...h, 13 * min(1, o * 1.6) * big, 13 * min(1, o * 1.6) * big), c);
  }
  const top = -mix(11.8, 16.3, seen), low = -94.3, soft = 5 * (1 - seen), gap = 8.5 * seen, face = (pts, c, w) => put(path(pts, true), c, c, w * big);
  if (abs(sy) * 2 * HALF > 12) { const x = HALF * side, y = HALF - 6 / abs(sy); face([at(x, -HALF, -16.3), at(x, y, -16.3), at(x, y, low), at(x, -HALF, low)], "#A83A17", 12) }
  const a = -HALF + (side < 0 ? gap : 0) + soft, b = HALF - (side > 0 ? gap : 0) - soft;
  face([at(-HALF, -HALF, 0), at(HALF, -HALF, 0), at(HALF, HALF, 0), at(-HALF, HALF, 0)], "#FFB066", 12);
  face([at(a, HALF, top - soft), at(b, HALF, top - soft), at(b, HALF, low + soft), at(a, HALF, low + soft)], "#E8622F", 12 + 2 * soft);
  // The stud on top, a little loose: it jumps when the rest stops
  const c = base - 15.7 * sp, h = c - 30.2 * cp - q.hat, ry = 46 * sp, k = .5523, B = body;
  put(path([B(82, h), B(82, c), [...B(82, c + ry * k), ...B(128 - 46 * k, c + ry), ...B(128, c + ry)], [...B(128 + 46 * k, c + ry), ...B(174, c + ry * k), ...B(174, c)], B(174, h)], true), "#D9793C");
  put(oval(B, 128, h, 46, ry), "#FFD3A1");
  if (q.lids > .03) {
    const F = (x, y) => at((a + b) / 2 + x, HALF, top - 32 - y);
    for (const [x, o] of [[-27, q.openL], [27, q.openR]]) {
      const open = clamp(o, 0, 1.15) * (1 - q.joy);
      if (open > .14) {
        const E = (u, v) => F(x + u, -6 + v), lx = q.lookX * 6, ly = q.lookY * 6 * open;
        put(oval(E, 0, 0, 15.5 * q.lids, 18.5 * open), "#fff"); put(oval(E, lx, ly, 9.5, 12 * open), INK); put(oval(E, lx + 3.5, ly - 5 * open, 3.6, 3.6 * min(1, open)), "#fff");
      } else { const w = 12 * q.lids; put(path([F(x - w, -4), [...F(x, -4 + mix(9, -15, q.joy)), ...F(x + w, -4)]]), 0, INK, 6 * big) }
    }
    const t = q.talk, w = mix(5, 15, min(1, max(q.openL, q.openR, q.joy))) * q.lids, m = 17 + 21 * t;
    if (t > .12) { put(path([F(-w, 17), [...F(0, 20), ...F(w, 17)], [...F(w, m), ...F(0, m)], [...F(-w, m), ...F(-w, 17)]], true), INK); put(oval(F, 0, 17 + 16.5 * t, w * .5, 4 * t), "#FF8E7A") }
    else put(path([F(-w, 19), [...F(0, 30), ...F(w, 19)]]), 0, INK, 5.5 * big);
    const warm = clamp(max(q.openL, q.openR, q.joy), 0, 1); for (const x of [-51, 51]) put(oval(F, x, 15, 8 * warm, 5.5 * warm), "#FF9A6B");
  }
  return out;
}

const odd = n => { const x = sin(n * 127.1 + 11.7) * 43758.5453; return x - floor(x) };
// What it wants at each moment. Springs do the moving, so it can change its mind anywhere.
function aim(m) {
  const t = m.t, q = { ...REST, lids: 1, openL: 1, openR: 1 }, front = m.view === "front";
  if (m.mode === "hide") {
    if (t < .14 && m.q.rise > .4) return { ...q, yaw: m.q.yaw, pitch: m.q.pitch, rise: 1.1, squash: -.25, lookY: .9, armL: .8, armR: .8, upL: 30, upR: 30 };
    if (t < .36) return { ...q, squash: .5, openL: .5, openR: .5 };
    return { ...q, openL: 0, openR: 0, lids: t > .75 ? 0 : 1 };
  }
  if (t < .28) return { ...REST, lean: 5 * sin(t * 45) * (1 - t * 2.5), hat: 5 };                 // something stirs inside
  if (t < .52) return { ...q, openL: 0, openR: .7, lookX: -.9, lookY: .2 };                          // one eye first
  if (t < .74) return { ...q, openL: .75, openR: 1, lookX: .9, lean: -2 };
  if (t < .81 || t > .89 && t < .96) return { ...q, openL: 0, openR: 0 };                           // blinks twice
  if (t < .96) return q;
  if (t < 1.14) return { ...q, squash: .75, lookY: -.9, openL: 1.1, openR: 1.1 };                   // gathers strength
  Object.assign(q, { rise: 1, yaw: front ? 0 : 45, pitch: front ? 15 : 30.7, armL: 1, armR: 1, upL: -48, upR: -48 });
  if (t < 1.36) return { ...q, hop: 46, squash: -.6, upL: 45, upR: 45, openL: 1.1, openR: 1.1, joy: 0, talk: .7 };   // jumps, turning in the air
  if (t < 1.5) return { ...q, squash: .55, upL: -10, upR: -10 };                                      // lands
  // Alive while it waits: breathes, looks around, blinks, and has its little ways
  const calm = m.calm > 12, breath = calm ? 0 : sin(t * 2.7), n = floor(t / 1.45), k = floor(t / 6.2), u = t % 6.2, bt = t % 2.9, bn = floor(t / 2.9);
  q.rise += .045 * breath; q.squash += .05 * breath; q.upL += 4 * breath; q.upR += 4 * breath; q.lean += calm ? 0 : 1.2 * sin(t * 1.1);
  [q.lookX, q.lookY] = m.look || (calm || odd(n) < .5 ? [0, 0] : [odd(n + .3) * 1.8 - .9, odd(n + .6) * 1.2 - .7]);
  if (bt < .1 || odd(bn) > .6 && bt > .2 && bt < .3) q.openL = q.openR = 0;
  const p = m.p;
  if (m.pose === "point") {
    const s = m.side, A = s > 0 ? "R" : "L";
    if (p < .16) return { ...q, lean: -7 * s, squash: .3, ["arm" + A]: .45, lookX: s };
    const nudge = !calm && p % 1.7 < .22 ? 1 : 0;
    q["up" + A] = 4 + m.raise; q["arm" + A] = 1.05 + .2 * nudge; q.lean = (5 + 3 * nudge) * s; if (!m.look) [q.lookX, q.lookY] = p % 3.4 < 1.9 && !calm ? [s, .1 - m.raise / 60] : [0, 0];
  } else if (m.pose === "joy" && p < 1.75) {
    const h = p % .58; Object.assign(q, { joy: 1, talk: 1, upL: 72, upR: 72 }, h < .1 ? { squash: .7, upL: 20, upR: 20 } : h < .34 ? { hop: 44, squash: -.45 } : { squash: .35 });
    q.lean = 5 * (floor(p / .58) % 2 ? 1 : -1);
  } else if (t > 1.6 && t < 3.5) {
    const A = front ? "R" : "L", s = front ? 1 : -1;                                                 // waves from the elbow, with the whole body
    q["up" + A] = 28; q["fore" + A] = 66 + 40 * sin((t - 1.6) * 13.5); q.lean = -5 * s + 3 * sin((t - 1.6) * 6.75) * s; q.talk = .55 + .45 * sin(t * 11); if (t > 2.3 && t < 3) q.joy = 1; q[front ? "stepL" : "stepR"] = max(0, sin((t - 1.6) * 6.75)) * 5;
  } else if (u < 1 && k && !calm) {
    const way = floor(odd(k) * 3);
    if (way === 0) Object.assign(q, u < .14 ? { squash: .5 } : u < .34 ? { hop: 20, squash: -.3, upL: 20, upR: 20 } : u < .46 ? { squash: .3 } : {});
    if (way === 1) q.lean = 9, q.lookX = .7, q.lookY = -.6;                                          // wonders
    if (way === 2) q.stepR = max(0, sin(u * 19)) * 8;                                                // taps a foot
  }
  if (m.say > 0) q.talk = max(q.talk, .3 + .35 * sin(t * 17) + .25 * sin(t * 9.3));
  return q;
}
const FAST = [900, 50], SPRING = { yaw: [170, 21], pitch: [170, 21], rise: [420, 24], hop: [520, 30], squash: [620, 24], lean: [300, 17], lids: FAST, openL: [1500, 66], openR: [1500, 66], joy: FAST, talk: [700, 40], armL: [420, 27], armR: [420, 27], upL: [330, 24], upR: [330, 24], foreL: [260, 15], foreR: [260, 15], lookX: [800, 48], lookY: [800, 48], stepL: FAST, stepR: FAST, hat: [380, 15] };

const still = matchMedia("(prefers-reduced-motion: reduce)"), all = [];
class Mascot {
  constructor(svg, view = "front") {
    Object.assign(this, { svg, view, mode: "hide", pose: "", side: 1, raise: 0, t: 9, p: 0, calm: 0, say: 0, look: null, q: { ...REST }, v: {}, seen: true, last: 0 });
    svg.setAttribute("viewBox", "20 43 216 216");
    new IntersectionObserver(([e]) => { this.seen = e.isIntersecting; this.run() }).observe(svg);
    all.push(this);
    this.draw();
  }
  wake() { if (this.mode !== "wake") { this.mode = "wake"; this.t = this.q.rise > .5 ? 1.5 : 0 } this.calm = 0; this.run() }
  hide() { if (this.mode !== "hide") { this.mode = "hide"; this.pose = ""; this.t = 0 } this.run() }
  act(pose, side = 1, raise = 0) { this.wake(); Object.assign(this, { pose, side, raise, p: 0 }); if (this.t > 1.5) this.t = pose ? max(this.t, 3.6) : 1.6 }
  get asleep() { return this.mode === "hide" && this.t > 1.8 }
  step(dt) {
    const { q, v } = this; this.t += dt; this.calm += dt; this.say = max(0, this.say - dt); if (this.t > 1.5) this.p += dt;
    const a = aim(this), was = q.rise * 30 + q.hop;
    for (const s of ["L", "R"]) if (a["fore" + s] === REST["fore" + s]) a["fore" + s] = a["up" + s] - 14;   // the forearm follows the arm, late
    for (const k in q) { const [f, d] = SPRING[k]; v[k] = (v[k] || 0) + ((a[k] - q[k]) * f - (v[k] || 0) * d) * dt; q[k] += v[k] * dt }
    v.hat -= (q.rise * 30 + q.hop - was) * .55; if (q.hat < -5) q.hat = -5, v.hat = abs(v.hat) * .4; if (q.hop < 0) q.hop = 0, v.hop = 0; q.squash = clamp(q.squash, -.8, 1);
    if (this.asleep) Object.assign(q, REST);
  }
  run() {
    if (still.matches) {
      // Without animations it goes from one posture to the other.
      Object.assign(this, { t: this.mode === "wake" ? 4.4 : 9, p: 1, calm: 99, look: null });
      const a = aim(this); for (const s of ["L", "R"]) a["fore" + s] = a["up" + s] - 14;
      Object.assign(this.q, this.asleep ? REST : a); return this.draw();
    }
    if (this.frame || !this.seen || this.asleep) return;
    clearTimeout(this.nap);
    this.frame = requestAnimationFrame(now => {
      this.frame = 0;
      const gone = min(.05, (now - this.last) / 1000); this.last = now;
      for (let k = round(gone * 240); k--;) this.step(1 / 240);
      this.draw();
      // Left alone it only blinks, and in between it does not move.
      const wait = 2.9 - this.t % 2.9;
      if (this.calm > 14 && this.mode === "wake" && this.t % 2.9 > .7 && wait > .1) this.nap = setTimeout(() => { this.t += wait - .02; this.run() }, wait * 1000);
      else this.run();
    });
  }
  draw() { this.svg.innerHTML = shapes(this.q).map(([d, fill, line, w]) => `<path d="${d}" fill="${fill || "none"}"${line === 0 ? ` opacity="${w}"` : line ? ` stroke="${line}" stroke-width="${f1(w)}" stroke-linecap="round" stroke-linejoin="round"` : ""}/>`).join("") }
}
// Those that are awake and in sight look at the pointer while it moves.
let rest = 0;
addEventListener("pointermove", e => {
  for (const m of all) if (m.mode === "wake" && m.seen) {
    const r = m.svg.getBoundingClientRect(), x = e.clientX - r.left - r.width / 2, y = e.clientY - r.top - r.height / 2, d = max(140, hypot(x, y));
    m.look = [x / d, y / d]; m.calm = min(m.calm, 11); m.run();
  }
  clearTimeout(rest); rest = setTimeout(() => all.forEach(m => m.look = null), 1500);
}, { passive: true });
window.Mascot = Mascot;
}
