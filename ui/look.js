// Looks: background picture, colours and a light animation behind the cards.
const LOOKS = [
  ["chrome", "Chrome", "Grey glass"], ["winter", "Christmas", "Snow, garland and a sleigh"], ["rain", "Rain", "Rainy window at night"],
  ["forest", "Forest", "Fog over the pines"], ["custom", "Your picture", "Any picture from your PC"],
];
let ownPic = null; // the copy of your picture in the app folder
const look = { name: null, fx: true, parts: [], raf: 0, last: 0 };

function setLook(name, fx) {
  if (!LOOKS.some((l) => l[0] === name)) name = "chrome";
  if (look.name === name && look.fx === fx) return;
  look.name = name; look.fx = fx;
  const root = document.documentElement;
  root.dataset.look = name;
  root.classList.toggle("nofx", !fx);
  document.querySelectorAll("#look-grid .look").forEach((b) => b.classList.toggle("on", b.dataset.look === name));
  const own = document.querySelector("#lk-own"); if (own) own.hidden = name !== "custom";
  if (name === "winter" && fx) garland(); else document.querySelector("#lights").innerHTML = "";
  measureBright();
  look.parts = spawn();
  sleigh.t = -5;
  cancelAnimationFrame(look.raf);
  draw.ctx.clearRect(0, 0, 1180, 760);
  if (look.parts.length) look.raf = requestAnimationFrame(draw);
}

/* Christmas: a fir garland with glowing bulbs and a few baubles along the top edge */
function garland() {
  const w = 1180, swags = 5, y = (x) => 1 + 12 * Math.sin(((x / w) * swags % 1) * Math.PI);
  // always the same needles, so it doesn't jump when you change the look
  let seed = 7; const r = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const green = ["#12301f", "#1d4a2e", "#2f6b43", "#4c8a5c"], needles = green.map(() => "");
  for (let x = 0; x < w; x += 1.6) {
    const k = Math.min(3, Math.floor(r() * 4.2)), a = r() * Math.PI * 2, l = 4 + r() * 6, yy = y(x) + (r() - 0.5) * 3;
    needles[k] += `M${x.toFixed(1)},${yy.toFixed(1)}l${(Math.cos(a) * l).toFixed(1)},${(Math.sin(a) * l * 0.8).toFixed(1)}`;
  }
  let s = `<svg viewBox="0 0 ${w} 46" preserveAspectRatio="xMidYMin slice">` + needles.map((d, i) => `<path d="${d}" stroke="${green[i]}"/>`).join("");
  const cols = ["#ff4d42", "#ffc85a", "#5fd08a", "#ffe9c2"], n = 40;
  for (let i = 0; i < n; i++) {
    const x = ((i + 0.5) / n) * w, yy = y(x) + 4 + (i % 3) * 1.5, col = cols[i % 4];
    s += `<g class="bulb" style="color:${col};animation-delay:${((i * 0.61) % 3.2).toFixed(2)}s"><circle cx="${x.toFixed(1)}" cy="${yy.toFixed(1)}" r="7" fill="${col}" opacity=".22"/><circle cx="${x.toFixed(1)}" cy="${yy.toFixed(1)}" r="2.7" fill="${col}"/><circle cx="${(x - 0.8).toFixed(1)}" cy="${(yy - 0.9).toFixed(1)}" r=".9" fill="#fff"/></g>`;
  }
  for (let i = 1; i < swags; i++) {
    const x = (i / swags) * w, gold = i % 2 === 0;
    s += `<g class="bauble" style="transform-origin:${x}px 3px;animation-delay:${-i * 1.3}s"><line x1="${x}" y1="3" x2="${x}" y2="13" stroke="#d9b469" stroke-width=".9"/><rect x="${x - 2}" y="12" width="4" height="3" rx="1" fill="#e9c885"/>
      <circle cx="${x}" cy="22" r="7.6" fill="url(#${gold ? "bGold" : "bRed"})"/><ellipse cx="${x - 2.6}" cy="19" rx="2" ry="1.4" fill="#fff" opacity=".65"/></g>`;
  }
  s += `<defs><radialGradient id="bRed" cx=".36" cy=".3" r=".8"><stop offset="0" stop-color="#ff7d6e"/><stop offset=".45" stop-color="#cf2730"/><stop offset="1" stop-color="#5d0a16"/></radialGradient>
    <radialGradient id="bGold" cx=".36" cy=".3" r=".8"><stop offset="0" stop-color="#fff0c0"/><stop offset=".45" stop-color="#e2ab45"/><stop offset="1" stop-color="#7a4b10"/></radialGradient></defs>`;
  document.querySelector("#lights").innerHTML = s + "</svg>";
}

/* a sleigh that crosses the sky now and then */
const sleigh = { t: -5 };
function drawSleigh(c, dt) {
  sleigh.t += dt;
  if (sleigh.t < 0) return;
  const p = sleigh.t / 17;
  if (p > 1) { sleigh.t = -45; return; }
  const at = (q) => [-190 + q * 1580, 150 - Math.sin(Math.max(0, q) ** 2.2 * Math.PI) * 92 + Math.sin(q * 22) * 3];
  const [x, y] = at(p), [x2, y2] = at(p + 0.01), gallop = sleigh.t * 9;
  // golden dust behind it
  for (let i = 1; i < 34; i++) {
    const [dx, dy] = at(p - i * 0.0045);
    c.globalAlpha = (1 - i / 34) * (0.35 + 0.4 * Math.abs(Math.sin(i * 7.3 + sleigh.t * 6)));
    c.fillStyle = i % 3 ? "#ffd98a" : "#fff6dc";
    c.beginPath(); c.arc(dx - 22, dy + 6 + Math.sin(i * 5.1) * (2 + i * 0.28), 0.6 + (i % 4) * 0.35, 0, 7); c.fill();
  }
  c.save(); c.globalAlpha = 0.95; c.translate(x, y); c.rotate(Math.atan2(y2 - y, x2 - x));
  c.fillStyle = c.strokeStyle = "#0d0a1c"; c.lineCap = c.lineJoin = "round";
  // reins
  c.lineWidth = 0.8; c.beginPath(); c.moveTo(10, -6); c.quadraticCurveTo(60, 3, 142, -7); c.stroke();
  // sleigh, runner, sack, driver
  c.beginPath(); c.moveTo(-20, -11); c.quadraticCurveTo(-17, 4, -8, 5); c.lineTo(10, 5); c.quadraticCurveTo(20, 4, 19, -7); c.quadraticCurveTo(13, -2, 7, -3); c.lineTo(-7, -3); c.quadraticCurveTo(-13, -4, -20, -11); c.fill();
  c.lineWidth = 1.5; c.beginPath(); c.moveTo(-18, 10); c.lineTo(17, 10); c.quadraticCurveTo(25, 9, 23, 3); c.moveTo(-7, 5); c.lineTo(-8, 10); c.moveTo(9, 5); c.lineTo(10, 10); c.stroke();
  c.beginPath(); c.ellipse(-8, -9, 8, 8, 0.2, 0, 7); c.fill();
  c.beginPath(); c.ellipse(5, -8, 5, 7, 0, 0, 7); c.fill();
  c.beginPath(); c.arc(6, -17, 3.6, 0, 7); c.fill();
  c.beginPath(); c.moveTo(3, -19); c.lineTo(9, -19.5); c.lineTo(-1, -25); c.fill();
  c.lineWidth = 2; c.beginPath(); c.moveTo(6, -10); c.lineTo(13, -8); c.stroke();
  // four reindeer
  for (let i = 0; i < 4; i++) {
    const rx = 48 + i * 30, ry = Math.sin(gallop * 0.6 + i) * 1.6, k = Math.sin(gallop + i * 1.4) * 4;
    c.beginPath(); c.ellipse(rx, ry - 3, 8.5, 3.8, -0.08, 0, 7); c.fill();
    c.lineWidth = 3; c.beginPath(); c.moveTo(rx + 6, ry - 4); c.lineTo(rx + 11, ry - 11); c.stroke();
    c.beginPath(); c.ellipse(rx + 13.5, ry - 12, 3.8, 2, 0.35, 0, 7); c.fill();
    c.lineWidth = 1.3; c.beginPath();
    c.moveTo(rx + 5, ry - 1); c.lineTo(rx + 10 + k * 0.6, ry + 4); c.lineTo(rx + 8 + k, ry + 9);
    c.moveTo(rx + 4, ry - 1); c.lineTo(rx + 6 - k * 0.6, ry + 5); c.lineTo(rx + 3 - k, ry + 9);
    c.moveTo(rx - 6, ry - 1); c.lineTo(rx - 8 - k * 0.6, ry + 4); c.lineTo(rx - 11 - k, ry + 8);
    c.moveTo(rx - 5, ry - 1); c.lineTo(rx - 4 + k * 0.6, ry + 5); c.lineTo(rx - 8 + k, ry + 9);
    c.moveTo(rx - 8, ry - 5); c.lineTo(rx - 11, ry - 7); c.stroke();
    c.lineWidth = 0.9; c.beginPath();
    c.moveTo(rx + 11, ry - 13); c.lineTo(rx + 8, ry - 19); c.lineTo(rx + 9, ry - 23); c.moveTo(rx + 8, ry - 19); c.lineTo(rx + 4, ry - 21);
    c.moveTo(rx + 12, ry - 13); c.lineTo(rx + 12, ry - 20); c.lineTo(rx + 15, ry - 23); c.moveTo(rx + 12, ry - 18); c.lineTo(rx + 16, ry - 19); c.stroke();
  }
  // the red nose leads the way
  const g = c.createRadialGradient(155, -11, 0, 155, -11, 9);
  g.addColorStop(0, "rgba(255,70,60,.95)"); g.addColorStop(0.25, "rgba(255,60,50,.6)"); g.addColorStop(1, "rgba(255,60,50,0)");
  c.fillStyle = g; c.fillRect(145, -21, 20, 20);
  c.restore();
}
/* lamps of the cabin in the picture: they flicker a little; stars above the mountains */
const LAMPS = [[738, 455, 150], [602, 562, 120], [842, 500, 60], [840, 604, 60]];
const STARS = Array.from({ length: 34 }, (_, i) => [(i * 397) % 1180, 34 + ((i * 211) % 150), 0.5 + (i % 4) * 0.25, i * 1.7]);
function drawNight(c, now) {
  const t = now / 1000;
  c.globalCompositeOperation = "lighter";
  LAMPS.forEach(([x, y, r], i) => {
    const a = 0.2 + 0.05 * Math.sin(t * 2.1 + i * 2) + 0.035 * Math.sin(t * 7.3 + i);
    const g = c.createRadialGradient(x, y, 0, x, y, r);
    g.addColorStop(0, `rgba(255,170,70,${a})`); g.addColorStop(1, "rgba(255,140,40,0)");
    c.globalAlpha = 1; c.fillStyle = g; c.fillRect(x - r, y - r, r * 2, r * 2);
  });
  c.fillStyle = "#fff";
  for (const [x, y, r, k] of STARS) { c.globalAlpha = 0.15 + 0.5 * Math.pow(Math.abs(Math.sin(t * 0.5 + k)), 3); c.beginPath(); c.arc(x, y, r, 0, 7); c.fill(); }
  c.globalCompositeOperation = "source-over";
}
/* one soft flake and one crystal, drawn once and then only copied */
const flake = (() => {
  const mk = (n, f) => { const e = document.createElement("canvas"); e.width = e.height = n; f(e.getContext("2d"), n / 2); return e; };
  return {
    soft: mk(32, (c, m) => { const g = c.createRadialGradient(m, m, 0, m, m, m); g.addColorStop(0, "#fff"); g.addColorStop(0.35, "rgba(255,255,255,.75)"); g.addColorStop(1, "rgba(255,255,255,0)"); c.fillStyle = g; c.fillRect(0, 0, 32, 32); }),
    star: mk(48, (c, m) => {
      c.translate(m, m); c.strokeStyle = "#fff"; c.lineWidth = 2.4; c.lineCap = "round";
      for (let i = 0; i < 6; i++) { c.rotate(Math.PI / 3); c.beginPath(); c.moveTo(0, 0); c.lineTo(0, -20); c.moveTo(0, -10); c.lineTo(5, -15); c.moveTo(0, -10); c.lineTo(-5, -15); c.stroke(); }
    }),
  };
})();

const rnd = (a, b) => a + Math.random() * (b - a);
function spawn() {
  if (!look.fx) return [];
  const many = { winter: 150, rain: 70, forest: 7 }[look.name] || 0;
  return Array.from({ length: many }, () => {
    const p = { x: rnd(0, 1180), y: rnd(0, 760), t: rnd(0, 7), k: rnd(0.3, 1), v: 0, wait: rnd(0, 6) };
    if (look.name === "forest") { p.y = rnd(260, 760); p.r = rnd(240, 440); }
    return p;
  });
}
const draw = (now) => {
  look.raf = requestAnimationFrame(draw);
  // 30 pictures a second are plenty, and none while you are in another window
  if (now - look.last < 32 || !document.hasFocus()) return;
  const dt = Math.min(0.06, (now - look.last) / 1000); look.last = now;
  const c = draw.ctx; c.clearRect(0, 0, 1180, 760);
  if (look.name === "winter") { drawNight(c, now); drawSleigh(c, dt); }
  for (const p of look.parts) {
    p.t += dt;
    if (look.name === "winter") {
      // three depths: fine snow far away, flakes, and a few crystals close by; the wind comes and goes
      if (!p.r) { const d = Math.random(); p.kind = d < 0.72 ? 0 : d < 0.95 ? 1 : 2; p.r = [rnd(1, 2.4), rnd(3, 5), rnd(6, 9)][p.kind]; p.v = [rnd(16, 34), rnd(38, 62), rnd(30, 44)][p.kind]; }
      p.y += dt * p.v; p.x += dt * (Math.sin(p.t * 0.8 + p.k * 9) * 14 + (9 + 9 * Math.sin(now / 5200)) * (p.kind + 1));
      if (p.y > 772) { p.y = -12; p.x = rnd(-60, 1180); }
      if (p.x > 1192) p.x = -10;
      c.globalAlpha = [0.35 + p.k * 0.4, 0.5 + p.k * 0.35, 0.55][p.kind];
      if (p.kind < 2) c.drawImage(flake.soft, p.x - p.r, p.y - p.r, p.r * 2, p.r * 2);
      else { c.save(); c.translate(p.x, p.y); c.rotate(p.t * 0.5 * (p.k - 0.6)); c.drawImage(flake.star, -p.r, -p.r, p.r * 2, p.r * 2); c.restore(); }
    } else if (look.name === "rain") {
      // drops on the glass: they sit still, then suddenly run down and leave a thin trail
      if (p.v === 0) { p.wait -= dt; if (p.wait < 0) p.v = rnd(40, 140); }
      else { p.y += dt * p.v; p.x += dt * Math.sin(p.t * 3 + p.k * 9) * 6; p.v *= 1 - dt * 0.6; if (p.v < 18) { p.v = 0; p.wait = rnd(1, 7); } }
      if (p.y > 770) { p.y = rnd(-10, 300); p.x = rnd(0, 1180); p.v = 0; p.wait = rnd(0, 4); }
      const r = 1.4 + p.k * 2.8;
      if (p.v > 0) { c.globalAlpha = 0.16; c.strokeStyle = "#ffe9c9"; c.lineWidth = r * 0.5; c.beginPath(); c.moveTo(p.x, p.y - r - Math.min(60, p.v * 0.5)); c.lineTo(p.x, p.y); c.stroke(); }
      c.globalAlpha = 0.22 + p.k * 0.2; c.fillStyle = "#2a2116"; c.strokeStyle = "#ffe2b8"; c.lineWidth = 0.8;
      c.beginPath(); c.ellipse(p.x, p.y, r, r * 1.15, 0, 0, 7); c.fill(); c.stroke();
      c.globalAlpha = 0.55; c.fillStyle = "#fff4e2";
      c.beginPath(); c.arc(p.x - r * 0.35, p.y - r * 0.4, r * 0.28, 0, 7); c.fill();
    } else if (look.name === "forest") {
      // slow banks of fog drifting through the trees
      p.x += dt * (6 + p.k * 10);
      if (p.x - p.r > 1180) { p.x = -p.r; p.y = rnd(260, 760); }
      const g = c.createRadialGradient(p.x, p.y, 0, p.x, p.y, p.r);
      const a = 0.05 + 0.05 * Math.abs(Math.sin(p.t * 0.15 + p.k * 5));
      g.addColorStop(0, `rgba(222,236,228,${a})`); g.addColorStop(1, "rgba(222,236,228,0)");
      c.globalAlpha = 1; c.fillStyle = g;
      c.fillRect(p.x - p.r, p.y - p.r, p.r * 2, p.r * 2);
    }
  }
  c.globalAlpha = 1;
};
draw.ctx = document.querySelector("#fx").getContext("2d");
function lookTiles() {
  document.querySelector("#look-grid").innerHTML = LOOKS.map(([id, name, desc]) => {
    const pic = id === "chrome" ? "" : id === "custom" ? (ownPic ? `url('${ownPic}')` : "") : `url(bg/${id}.jpg)`;
    return `<button class="look${id === look.name ? " on" : ""}" data-look="${id}"><span class="lk-pic${id === "custom" && !ownPic ? " lk-add" : ""}"${pic ? ` style="background-image:${pic}"` : ""}></span><b>${name}</b><span class="lk-d">${desc}</span></button>`;
  }).join("");
}
function setOwnPic(path) {
  ownPic = path ? window.__TAURI__.core.convertFileSrc(path) : null;
  document.documentElement.style.setProperty("--own", ownPic ? `url('${ownPic}')` : "none");
  lookTiles();
  measureBright();
}
// how bright the picture is behind the cards; a bright one gets darker glass (class "bright")
function measureBright() {
  const root = document.documentElement;
  const src = look.name === "custom" ? ownPic : look.name === "chrome" ? null : `bg/${look.name}.jpg`;
  root.classList.remove("bright");
  measureBright.src = src;
  if (!src) return;
  const img = new Image();
  img.crossOrigin = "anonymous";
  img.onload = () => {
    if (measureBright.src !== src) return;               // the look changed meanwhile
    const c = document.createElement("canvas"); c.width = c.height = 16;
    const x = c.getContext("2d", { willReadFrequently: true }); x.drawImage(img, 0, 0, 16, 16);
    const px = x.getImageData(0, 0, 16, 16).data;
    let lum = 0;
    for (let i = 0; i < px.length; i += 4) lum += 0.2126 * px[i] + 0.7152 * px[i + 1] + 0.0722 * px[i + 2];
    root.classList.toggle("bright", lum / (px.length / 4) / 255 > 0.42);
  };
  img.src = src;
}
lookTiles();
