// Looks: background picture, colours and a light animation behind the cards.
const LOOKS = [
  ["chrome", "Chrome", "Grey glass"], ["winter", "Winter", "Snow and fairy lights"], ["rain", "Rain", "Rainy window at night"],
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
  if (name === "winter" && fx) lights(); else document.querySelector("#lights").innerHTML = "";
  look.parts = spawn();
  cancelAnimationFrame(look.raf);
  draw.ctx.clearRect(0, 0, 1180, 760);
  if (look.parts.length) look.raf = requestAnimationFrame(draw);
}

/* a string of fairy lights along the top edge */
function lights() {
  const n = 23, w = 1180, y = (x) => 6 + 9 * Math.abs(Math.sin((x / w) * Math.PI * 6));
  let path = "";
  for (let x = 0; x <= w; x += 8) path += (x ? "L" : "M") + x + "," + y(x).toFixed(1);
  const cols = ["#ff5a4f", "#ffd166", "#58d68d", "#5fb8ff", "#ff8ad1"];
  let s = `<svg viewBox="0 0 ${w} 40" preserveAspectRatio="none"><path d="${path}"/>`;
  for (let i = 0; i < n; i++) {
    const x = ((i + 0.5) / n) * w;
    s += `<ellipse cx="${x.toFixed(1)}" cy="${(y(x) + 7).toFixed(1)}" rx="3.6" ry="5" fill="${cols[i % 5]}" style="color:${cols[i % 5]};animation-delay:${-(i * 0.37) % 2.4}s"/>`;
  }
  document.querySelector("#lights").innerHTML = s + "</svg>";
}

const rnd = (a, b) => a + Math.random() * (b - a);
function spawn() {
  if (!look.fx) return [];
  const many = { winter: 90, rain: 70, forest: 7 }[look.name] || 0;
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
  for (const p of look.parts) {
    p.t += dt;
    if (look.name === "winter") {
      p.y += dt * (18 + p.k * 46); p.x += dt * Math.sin(p.t * 0.8 + p.k * 9) * 14;
      if (p.y > 766) { p.y = -6; p.x = rnd(0, 1180); }
      c.globalAlpha = 0.25 + p.k * 0.55; c.fillStyle = "#fff";
      c.beginPath(); c.arc(p.x, p.y, 0.8 + p.k * 1.9, 0, 7); c.fill();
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
}
lookTiles();
