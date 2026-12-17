/* PC Dashboard: to-dos and calendar (with the Apple Calendar through iCloud) */
Object.assign(PAGES, {
  todos: ["To-dos", () => "What you want to get done"],
  calendar: ["Calendar", () => "Your events, also from the Apple Calendar"],
});

let pl = null;
const PLOC = LANG === "de" ? "de-DE" : "en-GB";
const COLORS = { silver: "#d3d6db", sky: "#7fb6f0", mint: "#7fd8a0", amber: "#e3c06a", rose: "#f08aa0", violet: "#b39af0" };
const REMIND = [[-1, "No reminder"], [0, "At the start"], [5, "5 min before"], [10, "10 min before"], [15, "15 min before"], [30, "30 min before"], [60, "1 hour before"], [120, "2 hours before"], [1440, "1 day before"]];
const pad2 = (n) => String(n).padStart(2, "0");
const dstr = (d) => `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`;
const dparse = (s) => { const [y, m, d] = s.split("-").map(Number); return new Date(y, m - 1, d); };
const addDays = (s, n) => { const d = dparse(s); d.setDate(d.getDate() + n); return dstr(d); };
const todayS = () => dstr(new Date());
const svgI = (id) => `<svg><use href="#${id}"/></svg>`;
const newId = (p) => p + Date.now().toString(36) + Math.random().toString(36).slice(2, 6);

function dueLabel(s) {
  const t = todayS();
  if (s === t) return tr("Today");
  if (s === addDays(t, 1)) return tr("Tomorrow");
  if (s === addDays(t, -1)) return tr("Yesterday");
  const d = dparse(s);
  return d.toLocaleDateString(PLOC, { weekday: "short", day: "numeric", month: "short", ...(d.getFullYear() === new Date().getFullYear() ? {} : { year: "numeric" }) });
}
function evColor(e) {
  if (e.cal) { const c = pl?.apple.cals.find((x) => x.href === e.cal); if (c && /^#[0-9a-f]{6}$/i.test(c.color)) return c.color; }
  return COLORS[e.color] || COLORS.silver;
}
const evSort = (a, b) => (a.time ? 1 : 0) - (b.time ? 1 : 0) || a.time.localeCompare(b.time) || a.title.localeCompare(b.title);

async function plLoad() { try { plShow(await invoke("plan_get")); } catch (e) { console.error(e); } }
function plShow(v) {
  pl = v;
  if (!document.activeElement?.classList.contains("td-edit")) tdRender();
  calRender();
  csRender();
  navCount();
}
T.event.listen("plan", () => plLoad());
addEventListener("resize", () => { if (pl && current === "calendar") calRender(); });

/* ================= TO-DOS ================= */
let tdDue = "";
let tdDoneOpen = false;

async function tdSave(list) {
  pl.todos = list;
  tdRender(); calRender(); navCount();
  try { pl = await invoke("todos_save", { todos: list }); } catch (e) { toast(String(e), true); plLoad(); }
}
const tdSet = (id, patch) => tdSave(pl.todos.map((t) => (t.id === id ? { ...t, ...patch } : t)));

function tdQuick() {
  const t = todayS();
  $("#td-quick").querySelectorAll("button").forEach((b) => b.classList.toggle("on", tdDue !== "" && tdDue === addDays(t, +b.dataset.d)));
  const custom = tdDue && tdDue !== t && tdDue !== addDays(t, 1);
  $(".td-pick").classList.toggle("on", !!custom);
  $("#td-pick-l").textContent = custom ? dueLabel(tdDue) : "";
  $("#td-due").value = tdDue;
}
$("#td-quick").querySelectorAll("button").forEach((b) => (b.onclick = () => {
  const d = addDays(todayS(), +b.dataset.d);
  tdDue = tdDue === d ? "" : d;
  tdQuick();
  $("#td-text").focus();
}));
$("#td-due").onchange = (e) => { tdDue = e.target.value || ""; tdQuick(); $("#td-text").focus(); };
$("#td-add").onsubmit = (e) => {
  e.preventDefault();
  const text = $("#td-text").value.trim();
  if (!text || !pl) return;
  $("#td-text").value = "";
  tdSave([...pl.todos, { id: newId("t"), text, done: false, due: tdDue, time: "", remind: !!tdDue, created: Date.now(), done_at: 0 }]);
};

function tdRow(t) {
  const t0 = todayS();
  const late = t.due && t.due < t0 && !t.done;
  const due = t.due ? `<span class="td-due${late ? " late" : t.due === t0 ? " today" : ""}">${esc(dueLabel(t.due))}${t.time ? " · " + t.time : ""}</span>` : "";
  return `<div class="td-row${t.done ? " done" : ""}" data-id="${esc(t.id)}">
    <button class="td-check" title="${esc(tr(t.done ? "Not done" : "Done"))}">${svgI("i-check")}</button>
    <span class="td-text raw">${esc(t.text)}</span>${due}
    <div class="td-act">
      ${t.due && !t.done ? `<button class="icon-btn bell${t.remind ? " on" : ""}" title="${esc(tr(t.remind ? "Reminder on" : "Reminder off"))}">${svgI("i-bell")}</button>` : ""}
      ${t.done ? "" : `<label class="icon-btn" title="${esc(tr("Pick a day"))}">${svgI("i-cal")}<input type="date" value="${esc(t.due)}"></label>`}
      <button class="icon-btn del" title="${esc(tr("Delete"))}">${svgI("i-trash")}</button>
    </div></div>`;
}

function tdRender() {
  if (!pl) return;
  const t0 = todayS(), t1 = addDays(t0, 1), t7 = addDays(t0, 7);
  const open = pl.todos.filter((t) => !t.done).sort((a, b) => (a.due || "9") .localeCompare(b.due || "9") || a.created - b.created);
  const done = pl.todos.filter((t) => t.done).sort((a, b) => b.done_at - a.done_at);
  const groups = [
    ["late", "Overdue", (t) => t.due && t.due < t0],
    ["today", "Today", (t) => t.due === t0],
    ["", "Tomorrow", (t) => t.due === t1],
    ["", "Next 7 days", (t) => t.due > t1 && t.due <= t7],
    ["", "Later", (t) => t.due > t7],
    ["", "No date", (t) => !t.due],
  ];
  // one list; the group titles stick to the top while you scroll
  const html = groups.map(([cls, name, f]) => {
    const list = open.filter(f);
    if (!list.length) return "";
    return `<section class="td-sec"><div class="td-gh ${cls}"><i></i>${esc(tr(name))}<em>${list.length}</em></div><div class="td-rows">${list.map(tdRow).join("")}</div></section>`;
  }).join("");
  $("#td-list").innerHTML = html ? `<div class="card td-group">${html}</div>` : `<div class="card td-empty"><div class="big">${svgI("i-todo")}</div><b>${esc(tr(done.length ? "All done" : "Nothing to do yet"))}</b><span>${esc(tr(done.length ? "Enjoy the free time." : "Type a to-do above and press Enter."))}</span></div>`;
  // summary
  const todayAll = pl.todos.filter((t) => t.due === t0 || (t.done && t.done_at && dstr(new Date(t.done_at)) === t0));
  const todayDone = todayAll.filter((t) => t.done).length;
  const p = todayAll.length ? todayDone / todayAll.length : 0;
  const late = open.filter((t) => t.due && t.due < t0).length;
  const c = 2 * Math.PI * 14;
  $("#td-sum").innerHTML = `
    <div><svg class="ring" viewBox="0 0 34 34"><circle class="bg" cx="17" cy="17" r="14"/><circle class="fg" cx="17" cy="17" r="14" stroke-dasharray="${(p * c).toFixed(1)} ${c.toFixed(1)}"/></svg><span>${esc(tr(`${todayDone} of ${todayAll.length} done today`))}</span></div>
    <div><b>${open.length}</b><span>${esc(tr("open"))}</span></div>
    <div class="${late ? "late" : ""}"><b>${late}</b><span>${esc(tr("overdue"))}</span></div>`;
  $("#td-sum").hidden = !pl.todos.length;
  // done
  $("#td-donecard").hidden = !done.length;
  $("#td-donen").textContent = done.length;
  $("#td-toggle").classList.toggle("open", tdDoneOpen);
  $("#td-done").hidden = !tdDoneOpen;
  $("#td-done").innerHTML = tdDoneOpen ? done.map(tdRow).join("") : "";
  tdQuick();
}

function tdWire(root) {
  root.addEventListener("click", (e) => {
    const row = e.target.closest(".td-row");
    if (!row) return;
    const id = row.dataset.id, t = pl.todos.find((x) => x.id === id);
    if (!t) return;
    if (e.target.closest(".td-check")) {
      // the tick draws itself and the text gets struck through, then the row slides away
      row.classList.toggle("done", !t.done);
      setTimeout(() => row.classList.add("leaving"), 380);
      setTimeout(() => tdSet(id, { done: !t.done, done_at: t.done ? 0 : Date.now() }), 640);
    } else if (e.target.closest(".bell")) tdSet(id, { remind: !t.remind });
    else if (e.target.closest(".del")) {
      row.classList.add("leaving");
      setTimeout(() => tdSave(pl.todos.filter((x) => x.id !== id)), 220);
    } else if (e.target.closest(".td-text") && !t.done) {
      const span = e.target.closest(".td-text");
      const inp = document.createElement("input");
      inp.className = "td-edit"; inp.value = t.text; inp.maxLength = 300; inp.spellcheck = false;
      span.replaceWith(inp); inp.focus(); inp.select();
      let gone = false;
      const end = (keep) => { if (gone) return; gone = true; const v = inp.value.trim(); if (keep && v && v !== t.text) tdSet(id, { text: v }); else tdRender(); };
      inp.onkeydown = (k) => { if (k.key === "Enter") end(true); if (k.key === "Escape") end(false); };
      inp.onblur = () => end(true);
    }
  });
  root.addEventListener("change", (e) => {
    if (e.target.type !== "date") return;
    const id = e.target.closest(".td-row")?.dataset.id;
    const t = pl.todos.find((x) => x.id === id);
    if (t) tdSet(id, { due: e.target.value || "", remind: e.target.value ? (t.due ? t.remind : true) : false });
  });
}
tdWire($("#td-list"));
tdWire($("#td-done"));
$("#td-toggle").onclick = () => { tdDoneOpen = !tdDoneOpen; tdRender(); };
$("#td-clear").onclick = async () => {
  const done = pl.todos.filter((t) => t.done);
  if (!(await confirmBox("Delete done to-dos?", "They are gone for good, to-dos are not kept in the Recycle Bin.", done.slice(0, 6).map((t) => [t.text, tr("Done")])))) return;
  tdSave(pl.todos.filter((t) => !t.done));
};

function navCount() {
  if (!pl) return;
  const t0 = todayS();
  const open = pl.todos.filter((t) => !t.done && t.due && t.due <= t0);
  const n = $("#nav-td");
  n.textContent = open.length || "";
  n.className = "nav-count" + (open.length ? " on" : "") + (open.some((t) => t.due < t0) ? " late" : "");
}

/* ================= CALENDAR ================= */
// Day, week, month and year like the Apple Calendar; on the right the chosen day, an event, or the form
const VIEWS = ["day", "week", "month", "year"];
let calView = (() => { try { const v = localStorage.getItem("cal-view"); return VIEWS.includes(v) ? v : "month"; } catch { return "month"; } })();
let calMonth = (() => { const d = new Date(); return new Date(d.getFullYear(), d.getMonth(), 1); })();
let calSel = todayS();
let calEdit = null; // event being edited, or a new one
let calInfo = null; // id of the event shown on the right
let tgAuto = true;  // scroll the time grid to the morning / now once
const HOUR = 48;
const WD = Array.from({ length: 7 }, (_, i) => new Date(2024, 0, 1 + i).toLocaleDateString(PLOC, { weekday: "short" }).replace(".", ""));
$("#cal-wd").innerHTML = WD.map((w) => `<span>${w}</span>`).join("");
const toMin = (t) => { const [h, m] = t.split(":").map(Number); return h * 60 + m; };
const monday = (s) => addDays(s, -((dparse(s).getDay() + 6) % 7));
const calName = (e) => (e.cal ? pl.apple.cals.find((c) => c.href === e.cal)?.name || "iCloud" : tr("Only in the dashboard"));
const isoWeek = (s) => { const d = dparse(addDays(monday(s), 3)); const j = new Date(d.getFullYear(), 0, 4); return 1 + Math.round((d - dparse(monday(dstr(j)))) / 6048e5); };
const longDate = (s) => dparse(s).toLocaleDateString(PLOC, { weekday: "long", day: "numeric", month: "long", year: "numeric" });

function dayItems(s) {
  const evs = pl.events.filter((e) => e.date === s).sort(evSort);
  const tds = pl.todos.filter((t) => t.due === s);
  return { evs, tds };
}

function calRender() {
  if (!pl) return;
  document.querySelectorAll("#cal-seg button").forEach((b) => b.classList.toggle("on", b.dataset.v === calView));
  $("#cal-wd").hidden = $("#cal-grid").hidden = calView !== "month";
  $("#cal-tg").hidden = calView !== "week" && calView !== "day";
  $("#cal-yr").hidden = calView !== "year";
  if (calView !== "month") { const d = dparse(calSel); calMonth = new Date(d.getFullYear(), d.getMonth(), 1); }
  const sel = dparse(calSel);
  let big, small;
  if (calView === "month") { big = calMonth.toLocaleDateString(PLOC, { month: "long" }); small = calMonth.getFullYear(); }
  else if (calView === "year") { big = sel.getFullYear(); small = ""; }
  else if (calView === "week") { const th = dparse(addDays(monday(calSel), 3)); big = th.toLocaleDateString(PLOC, { month: "long" }); small = `${th.getFullYear()} · ${tr(`Week ${isoWeek(calSel)}`)}`; }
  else { big = sel.toLocaleDateString(PLOC, { day: "numeric", month: "long" }); small = `${sel.getFullYear()} · ${sel.toLocaleDateString(PLOC, { weekday: "long" })}`; }
  $("#cal-month").textContent = big;
  $("#cal-year").textContent = small;
  if (calView === "month") monthRender();
  else if (calView === "year") yearRender();
  else tgRender();
  // sync state in the header
  const a = pl.apple, sy = $("#cal-sync");
  sy.hidden = !a.connected;
  sy.className = "cal-sync" + (a.syncing ? " busy" : a.error ? " bad" : "");
  sy.querySelector("span").textContent = a.syncing ? tr("Syncing …") : a.error ? tr("iCloud: problem") : "iCloud";
  sy.title = a.error || "";
  sideRender();
}

/* ---------- month ---------- */
function monthRender() {
  const first = new Date(calMonth);
  const start = new Date(first); start.setDate(1 - ((first.getDay() + 6) % 7));
  const t0 = todayS();
  // as many entries as fit into one cell
  const g = $("#cal-grid");
  const ch = (g.clientHeight - 20) / 6;
  const fit = ch > 0 ? Math.max(1, Math.floor((ch - 31) / 21)) : 3;
  const wide = g.clientWidth / 7 > 128;
  let html = "";
  for (let i = 0; i < 42; i++) {
    const d = new Date(start); d.setDate(start.getDate() + i);
    const s = dstr(d);
    const { evs, tds } = dayItems(s);
    const items = [
      ...evs.map((e) => e.time
        ? `<div class="cal-pill tm${e.id === calInfo ? " on" : ""}" data-ev="${esc(e.id)}" style="--ec:${evColor(e)}" title="${esc(e.time + " " + e.title)}"><i></i><b class="raw">${esc(e.title)}</b>${wide ? `<span>${e.time}</span>` : ""}</div>`
        : `<div class="cal-pill ad${e.id === calInfo ? " on" : ""}" data-ev="${esc(e.id)}" style="--ec:${evColor(e)}" title="${esc(e.title)}"><b class="raw">${esc(e.title)}</b></div>`),
      ...tds.map((t) => `<div class="cal-pill todo${t.done ? " done" : ""}"><i></i><b class="raw">${esc(t.text)}</b></div>`),
    ];
    const shown = items.length > fit ? Math.max(0, fit - 1) : items.length;
    const more = items.length > shown ? `<div class="cal-more">+${items.length - shown} ${esc(tr("more"))}</div>` : "";
    const cls = ["cal-cell", d.getMonth() !== calMonth.getMonth() && "out", s === t0 && "today", s === calSel && "pick", (d.getDay() % 6 === 0) && "we"].filter(Boolean).join(" ");
    html += `<button class="${cls}" data-d="${s}"><span class="cal-n">${d.getDate()}</span>${items.slice(0, shown).join("")}${more}</button>`;
  }
  g.innerHTML = html;
}
$("#cal-grid").addEventListener("click", (e) => {
  const p = e.target.closest("[data-ev]");
  const c = e.target.closest(".cal-cell");
  if (!c) return;
  calSel = c.dataset.d;
  if (dparse(calSel).getMonth() !== calMonth.getMonth()) calMonth = new Date(dparse(calSel).getFullYear(), dparse(calSel).getMonth(), 1);
  if (p) evShow(p.dataset.ev);
  else if (calEdit && !calEdit.id) { $("#ce-date").value = calSel; dateLabel(); }
  else calInfo = null;
  calRender();
});
$("#cal-grid").addEventListener("dblclick", (e) => { const c = e.target.closest(".cal-cell"); if (c && !e.target.closest("[data-ev]")) { calSel = c.dataset.d; evOpen(null); } });

/* ---------- week + day: the hours ---------- */
function lay(evs) {
  // side by side when they overlap, like on the iPhone
  const items = evs.map((e) => { const s = toMin(e.time); let en = e.end ? toMin(e.end) : s + 60; if (en <= s) en = s + 60; return { e, s, en: Math.min(en, 1440), vis: Math.max(Math.min(en, 1440), s + 22) }; })
    .sort((a, b) => a.s - b.s || b.en - a.en);
  let cluster = [], cols = [], end = -1;
  const flush = () => { cluster.forEach((it) => (it.n = cols.length)); cluster = []; cols = []; };
  for (const it of items) {
    if (it.s >= end) { flush(); end = -1; }
    let c = cols.findIndex((last) => last <= it.s);
    if (c < 0) { c = cols.length; cols.push(it.vis); } else cols[c] = it.vis;
    it.c = c; cluster.push(it); end = Math.max(end, it.vis);
  }
  flush();
  return items;
}
function tgRender() {
  const days = calView === "day" ? [calSel] : Array.from({ length: 7 }, (_, i) => addDays(monday(calSel), i));
  const t0 = todayS(), now = new Date(), nowM = now.getHours() * 60 + now.getMinutes();
  const box = $("#cal-tg");
  const old = box.querySelector(".tg-scroll")?.scrollTop;
  box.style.setProperty("--n", days.length);
  box.classList.toggle("one", days.length === 1);
  const head = days.map((s) => { const d = dparse(s); return `<button class="tg-dh${s === t0 ? " today" : ""}${s === calSel ? " pick" : ""}" data-d="${s}"><span>${WD[(d.getDay() + 6) % 7]}</span><b>${d.getDate()}</b></button>`; }).join("");
  const all = days.map((s) => {
    const { evs, tds } = dayItems(s);
    const p = [
      ...evs.filter((e) => !e.time).map((e) => `<div class="cal-pill ad${e.id === calInfo ? " on" : ""}" data-ev="${esc(e.id)}" style="--ec:${evColor(e)}"><b class="raw">${esc(e.title)}</b></div>`),
      ...tds.map((t) => `<div class="cal-pill todo${t.done ? " done" : ""}"><i></i><b class="raw">${esc(t.text)}</b></div>`),
    ];
    return `<div class="tg-ac" data-d="${s}">${p.join("")}</div>`;
  }).join("");
  const hours = Array.from({ length: 23 }, (_, i) => `<span style="top:${(i + 1) * HOUR}px">${pad2(i + 1)}:00</span>`).join("")
    + (days.includes(t0) ? `<span class="tg-nowl" style="top:${(nowM / 60) * HOUR}px">${pad2(now.getHours())}:${pad2(now.getMinutes())}</span>` : "");
  const cols = days.map((s) => {
    const evs = lay(pl.events.filter((e) => e.date === s && e.time));
    const blocks = evs.map(({ e, s: a, en, c, n }) => {
      const h = Math.max(en - a, 22) / 60 * HOUR - 2;
      const short = en - a < 45;
      const sub = short ? `<span>${e.time}</span>` : `<span>${e.time}${e.end ? " – " + e.end : ""}</span>${e.location ? `<span class="raw">${esc(e.location)}</span>` : ""}`;
      return `<button class="tg-ev${short ? " short" : ""}${e.id === calInfo ? " on" : ""}" data-ev="${esc(e.id)}" style="--ec:${evColor(e)};top:${(a / 60) * HOUR}px;height:${h}px;left:calc(${(c / n) * 100}% + 2px);width:calc(${100 / n}% - 4px)"><b class="raw">${esc(e.title)}</b>${sub}</button>`;
    }).join("");
    return `<div class="tg-col${s === t0 ? " today" : ""}" data-d="${s}">${blocks}${s === t0 ? `<div class="tg-now" style="top:${(nowM / 60) * HOUR}px"></div>` : ""}</div>`;
  }).join("");
  box.innerHTML = `<div class="tg-head"><div class="tg-gut"></div>${head}</div>
    <div class="tg-all"><div class="tg-gut">${esc(tr("all-day"))}</div>${all}</div>
    <div class="tg-scroll"><div class="tg-body"><div class="tg-gut tg-hours">${hours}</div>${cols}</div></div>`;
  const sc = box.querySelector(".tg-scroll");
  if (tgAuto && sc.clientHeight > 0) {
    tgAuto = false;
    const first = Math.min(...days.flatMap((s) => pl.events.filter((e) => e.date === s && e.time).map((e) => toMin(e.time))), 24 * 60);
    const at = days.includes(t0) ? nowM - 90 : Math.min(first - 30, 8 * 60);
    sc.scrollTop = Math.max(0, (at / 60) * HOUR);
  } else if (old != null) sc.scrollTop = old;
}
$("#cal-tg").addEventListener("click", (e) => {
  const ev = e.target.closest("[data-ev]");
  if (ev) { calSel = ev.closest("[data-d]").dataset.d; evShow(ev.dataset.ev); calRender(); return; }
  const h = e.target.closest(".tg-dh");
  if (h) { calSel = h.dataset.d; calView = "day"; saveView(); calRender(); return; }
  const col = e.target.closest(".tg-col, .tg-ac");
  if (col) { calSel = col.dataset.d; if (!calEdit) calInfo = null; else if (!calEdit.id) { $("#ce-date").value = calSel; dateLabel(); } calRender(); }
});
$("#cal-tg").addEventListener("dblclick", (e) => {
  if (e.target.closest("[data-ev]")) return;
  const col = e.target.closest(".tg-col"), ac = e.target.closest(".tg-ac");
  if (col) {
    const m = Math.min(23 * 60, Math.floor(((e.clientY - col.getBoundingClientRect().top) / HOUR) * 2) * 30);
    calSel = col.dataset.d;
    evOpen(null, { time: `${pad2(Math.floor(m / 60))}:${pad2(m % 60)}`, end: `${pad2(Math.floor((m + 60) / 60) % 24)}:${pad2(m % 60)}` });
  } else if (ac) { calSel = ac.dataset.d; evOpen(null, { time: "", end: "" }); }
});

/* ---------- year ---------- */
function yearRender() {
  const y = dparse(calSel).getFullYear(), t0 = todayS();
  const busy = new Set([...pl.events.map((e) => e.date), ...pl.todos.filter((t) => !t.done).map((t) => t.due)]);
  const cur = new Date();
  let html = "";
  for (let m = 0; m < 12; m++) {
    const first = new Date(y, m, 1), lead = (first.getDay() + 6) % 7, len = new Date(y, m + 1, 0).getDate();
    let days = "<i></i>".repeat(lead);
    for (let d = 1; d <= len; d++) {
      const s = `${y}-${pad2(m + 1)}-${pad2(d)}`, wd = (lead + d - 1) % 7;
      days += `<button class="yr-d${s === t0 ? " today" : ""}${s === calSel ? " pick" : ""}${busy.has(s) ? " has" : ""}${wd > 4 ? " we" : ""}" data-d="${s}">${d}</button>`;
    }
    const nowM = y === cur.getFullYear() && m === cur.getMonth();
    html += `<div class="yr-m"><button class="yr-name${nowM ? " cur" : ""}" data-m="${m}">${first.toLocaleDateString(PLOC, { month: "long" })}</button>
      <div class="yr-g">${WD.map((w) => `<span>${w.slice(0, LANG === "de" ? 2 : 1)}</span>`).join("")}${days}</div></div>`;
  }
  $("#cal-yr").innerHTML = html;
}
$("#cal-yr").addEventListener("click", (e) => {
  const d = e.target.closest("[data-d]"), m = e.target.closest("[data-m]");
  if (d) { calSel = d.dataset.d; calInfo = null; calView = "day"; }
  else if (m) { calMonth = new Date(dparse(calSel).getFullYear(), +m.dataset.m, 1); calSel = dstr(calMonth); calView = "month"; }
  else return;
  saveView(); tgAuto = true; calRender();
});

/* ---------- switching ---------- */
const saveView = () => { try { localStorage.setItem("cal-view", calView); } catch {} };
$("#cal-seg").onclick = (e) => {
  const b = e.target.closest("[data-v]");
  if (!b || b.dataset.v === calView) return;
  // leaving a month you paged to: keep that month in view
  if (calView === "month" && dstr(calMonth).slice(0, 7) !== calSel.slice(0, 7)) calSel = todayS().slice(0, 7) === dstr(calMonth).slice(0, 7) ? todayS() : dstr(calMonth);
  calView = b.dataset.v; saveView(); tgAuto = true; calRender();
};
function calStep(n) {
  if (calView === "month") calMonth = new Date(calMonth.getFullYear(), calMonth.getMonth() + n, 1);
  else if (calView === "year") { const d = dparse(calSel); d.setFullYear(d.getFullYear() + n); calSel = dstr(d); }
  else { calSel = addDays(calSel, n * (calView === "week" ? 7 : 1)); tgAuto = true; }
  calRender();
}
$("#cal-prev").onclick = () => calStep(-1);
$("#cal-next").onclick = () => calStep(1);
$("#cal-today").onclick = () => { const d = new Date(); calMonth = new Date(d.getFullYear(), d.getMonth(), 1); calSel = todayS(); tgAuto = true; calRender(); };
addEventListener("keydown", (e) => {
  if (current !== "calendar" || e.target.closest("input, textarea, select") || document.querySelector(".modal:not([hidden])")) return;
  if (e.key === "Escape" && (calEdit || calInfo)) { if (calEdit) evCancel(); else { calInfo = null; calRender(); } }
  else if (e.key === "ArrowLeft") calStep(-1);
  else if (e.key === "ArrowRight") calStep(1);
});

/* ---------- right side: the day, an event, or the form ---------- */
function sideRender() {
  const ev = calInfo && pl.events.find((x) => x.id === calInfo);
  if (calInfo && !ev) calInfo = null;
  const mode = calEdit ? "form" : ev ? "info" : "day";
  $("#cd-dayv").hidden = mode !== "day";
  $("#cd-info").hidden = mode !== "info";
  $("#cd-form").hidden = mode !== "form";
  if (mode === "day") dayRender();
  if (mode === "info") infoRender(ev);
}
function dayRender() {
  const d = dparse(calSel), t0 = todayS();
  $("#cd-wd").textContent = d.toLocaleDateString(PLOC, { weekday: "long" }) + (calSel === t0 ? " · " + tr("Today") : "");
  $("#cd-day").textContent = d.toLocaleDateString(PLOC, { day: "numeric", month: "long", ...(d.getFullYear() === new Date().getFullYear() ? {} : { year: "numeric" }) });
  const { evs, tds } = dayItems(calSel);
  const rows = [
    ...evs.map((e) => `<button class="cd-ev" style="--ec:${evColor(e)}" data-ev="${esc(e.id)}"><i></i><div class="m"><b class="raw">${esc(e.title)}</b>${e.location ? `<em class="raw">${esc(e.location)}</em>` : ""}<small>${e.time ? e.time + (e.end ? " – " + e.end : "") : esc(tr("All day"))}${e.remind >= 0 ? svgI("i-bell") : ""}${e.notes ? svgI("i-note") : ""}${e.cal ? svgI("i-cloud") : ""}${e.recur ? svgI("i-repeat") : ""}</small></div></button>`),
    ...tds.map((t) => `<button class="cd-ev todo${t.done ? " done" : ""}" data-td="${esc(t.id)}"><i></i><div class="m"><b class="raw">${esc(t.text)}</b><small>${esc(tr("To-do"))}${t.remind && !t.done ? svgI("i-bell") : ""}</small></div></button>`),
  ];
  $("#cd-list").innerHTML = rows.join("") || `<div class="cd-empty">${esc(tr("Nothing planned"))}</div>`;
}
$("#cd-list").addEventListener("click", (e) => {
  const ev = e.target.closest("[data-ev]"), td = e.target.closest("[data-td]");
  if (ev) { evShow(ev.dataset.ev); calRender(); }
  if (td) { const t = pl.todos.find((x) => x.id === td.dataset.td); if (t) tdSet(t.id, { done: !t.done, done_at: t.done ? 0 : Date.now() }); }
});
$("#cd-new").onclick = () => evOpen(null);
$("#cal-add").onclick = () => evOpen(null);

/* ---------- one event, to look at ---------- */
const linkify = (s) => esc(s).replace(/https?:\/\/[^\s<>"]+[^\s<>".,;:!?)]/g, (u) => `<a data-url="${u}">${u}</a>`);
function notesHtml(t) {
  // keeps the lines as typed on the iPad; "- " and "• " lines become a list
  let out = "", list = false;
  for (const line of t.split("\n")) {
    const b = line.match(/^\s*[-•*–▪◦]\s+(.*)$/);
    if (b) { if (!list) { out += "<ul>"; list = true; } out += `<li>${linkify(b[1])}</li>`; continue; }
    if (list) { out += "</ul>"; list = false; }
    out += line.trim() ? `<p>${linkify(line)}</p>` : `<p class="gap"></p>`;
  }
  return out + (list ? "</ul>" : "");
}
function evShow(id) { calInfo = id; calEdit = null; }
function infoRender(e) {
  const rem = REMIND.find(([v]) => v === e.remind);
  const when = e.time ? `${e.time}${e.end ? " – " + e.end : ""}` : tr("all-day");
  $("#cd-info").innerHTML = `
    <button class="ci-back" id="ci-back"><svg><use href="#i-left"/></svg><span>${esc(dparse(e.date).toLocaleDateString(PLOC, { weekday: "long", day: "numeric", month: "short" }))}</span></button>
    <div class="ci-head" style="--ec:${evColor(e)}"><i></i><div><h2 class="raw">${esc(e.title)}</h2>${e.location ? `<button class="ci-loc raw" data-map="${esc(e.location)}">${svgI("i-pin")}<span>${esc(e.location)}</span></button>` : ""}</div></div>
    <div class="ci-when"><b>${esc(longDate(e.date))}</b><span>${esc(when)}</span></div>
    <div class="ci-meta">
      ${e.recur ? `<div class="ci-row">${svgI("i-repeat")}<span>${esc(tr("Repeats"))}</span></div>` : ""}
      <div class="ci-row"><i class="dot" style="--ec:${evColor(e)}"></i><span class="raw">${esc(calName(e))}</span></div>
      <div class="ci-row">${svgI("i-bell")}<span>${esc(tr(rem ? rem[1] : `${e.remind} min before`))}</span></div>
    </div>
    ${e.url ? `<div class="ci-sec"><small>${esc(tr("URL"))}</small><a class="ci-link raw" data-url="${esc(e.url)}">${esc(e.url.replace(/^https?:\/\//, ""))}</a></div>` : ""}
    <div class="ci-sec"><small>${esc(tr("Notes"))}</small>${e.notes ? `<div class="ci-notes raw">${notesHtml(e.notes)}</div>` : `<div class="ci-none">${esc(tr(e.recur ? "No notes" : "No notes yet. Click Edit to add some."))}</div>`}</div>
    ${e.recur ? `<p class="cd-note">${esc(tr("This event repeats. Change it on your iPhone."))}</p>` : ""}
    <div class="ci-btns">${e.recur ? "" : `<button class="icon-btn" id="ci-del" title="${esc(tr("Delete"))}"><svg><use href="#i-trash"/></svg></button><button class="btn chrome" id="ci-edit">${esc(tr("Edit"))}</button>`}</div>`;
}
$("#cd-info").addEventListener("click", async (ev) => {
  const e = pl.events.find((x) => x.id === calInfo);
  if (!e) return;
  const t = ev.target;
  if (t.closest("#ci-back")) { calInfo = null; calRender(); }
  else if (t.closest("#ci-edit")) evOpen(e);
  else if (t.closest("#ci-del")) evDelete(e);
  else if (t.closest("[data-url]")) openLink(t.closest("[data-url]").dataset.url);
  else if (t.closest("[data-map]")) openLink("https://maps.apple.com/?q=" + encodeURIComponent(t.closest("[data-map]").dataset.map));
});
$("#cd-info").addEventListener("dblclick", (ev) => { const e = pl.events.find((x) => x.id === calInfo); if (e && !e.recur && ev.target.closest(".ci-notes, .ci-none")) evOpen(e); });
const openLink = (url) => invoke("open_link", { url }).catch((e) => toast(String(e), true));

/* ---------- event form ---------- */
const TIMES = Array.from({ length: 96 }, (_, i) => `${pad2(Math.floor(i / 4))}:${pad2((i % 4) * 15)}`);
const timeOpts = (sel, v, none) => {
  const list = [...TIMES];
  if (v && !list.includes(v)) { list.push(v); list.sort(); }
  sel.innerHTML = (none ? `<option value="">${esc(tr("No end"))}</option>` : "") + list.map((t) => `<option>${t}</option>`).join("");
  sel.value = v || "";
};
const dateLabel = () => { const v = $("#ce-date").value; $("#ce-date-l").textContent = v ? dparse(v).toLocaleDateString(PLOC, { weekday: "short", day: "numeric", month: "short", ...(v.slice(0, 4) == new Date().getFullYear() ? {} : { year: "numeric" }) }) : ""; };
$("#ce-date").onchange = dateLabel;
$("#ce-remind").innerHTML = REMIND.map(([v, n]) => `<option value="${v}">${esc(tr(n))}</option>`).join("");
$("#cs-def").innerHTML = $("#ce-remind").innerHTML;
$("#ce-colors").innerHTML = Object.entries(COLORS).map(([k, c]) => `<button type="button" data-c="${k}" style="--ec:${c}" title="${k}"></button>`).join("");
$("#ce-colors").onclick = (e) => { const b = e.target.closest("button"); if (b && calEdit) { calEdit.color = b.dataset.c; evColors(); } };
const evColors = () => $("#ce-colors").querySelectorAll("button").forEach((b) => b.classList.toggle("on", b.dataset.c === calEdit?.color));
function evAllDay(on) { $("#ce-allday").classList.toggle("on", on); $("#ce-times").hidden = on; }
$("#ce-allday").onclick = () => evAllDay(!$("#ce-allday").classList.contains("on"));
$("#ce-time").onchange = () => {
  const [h, m] = $("#ce-time").value.split(":").map(Number);
  if (!isNaN(h) && (!$("#ce-end").value || $("#ce-end").value <= $("#ce-time").value)) timeOpts($("#ce-end"), h >= 23 ? "23:45" : `${pad2(h + 1)}:${pad2(m)}`, true);
};
$("#ce-cal").onchange = () => { $("#ce-colors").hidden = !!$("#ce-cal").value; };
const growNotes = () => { const n = $("#ce-notes"); n.style.height = "auto"; n.style.height = Math.min(360, Math.max(96, n.scrollHeight + 2)) + "px"; };
$("#ce-notes").addEventListener("input", growNotes);

function evOpen(ev, at) {
  if (ev?.recur) { evShow(ev.id); calRender(); return; }
  const a = pl.apple;
  const writable = a.cals.filter((c) => c.write && c.show);
  if (!ev) {
    const now = new Date();
    const h = calSel === todayS() ? Math.min(22, now.getHours() + 1) : 9;
    ev = { id: "", title: "", date: calSel, time: `${pad2(h)}:00`, end: `${pad2(h + 1)}:00`, color: "silver", remind: pl.settings.remind_default, cal: a.connected && writable.some((c) => c.href === a.target) ? a.target : "", recur: false, location: "", notes: "", url: "", ...(at || {}) };
  }
  calEdit = { ...ev };
  sideRender();
  $("#ce-head").textContent = tr(ev.id ? "Edit event" : "New event");
  $("#ce-title").value = ev.title;
  $("#ce-loc").value = ev.location || "";
  $("#ce-url").value = ev.url || "";
  $("#ce-notes").value = ev.notes || "";
  $("#ce-date").value = ev.date;
  dateLabel();
  timeOpts($("#ce-time"), ev.time || "09:00", false);
  timeOpts($("#ce-end"), ev.end || "", true);
  evAllDay(!ev.time);
  $("#ce-remind").value = String(REMIND.some(([v]) => v === ev.remind) ? ev.remind : -1);
  const opts = [["", tr("Only in the dashboard")], ...writable.map((c) => [c.href, "iCloud · " + c.name])];
  if (ev.cal && !opts.some((o) => o[0] === ev.cal)) opts.push([ev.cal, "iCloud · " + (a.cals.find((c) => c.href === ev.cal)?.name || "")]);
  $("#ce-cal").innerHTML = opts.map(([v, n]) => `<option value="${esc(v)}">${esc(n)}</option>`).join("");
  $("#ce-cal").value = ev.cal;
  $("#ce-calrow").hidden = !a.connected;
  $("#ce-colors").hidden = !!ev.cal;
  evColors();
  $("#ce-del").hidden = !ev.id;
  requestAnimationFrame(growNotes);
  setTimeout(() => $("#ce-title").focus(), 30);
}
function evCancel() { const id = calEdit?.id; calEdit = null; calInfo = id || null; calRender(); }
$("#ce-cancel").onclick = evCancel;
$("#cd-form").onsubmit = async (e) => {
  e.preventDefault();
  if (!calEdit || calEdit.recur) return;
  const all = $("#ce-allday").classList.contains("on");
  const ev = { ...calEdit, title: $("#ce-title").value.trim(), location: $("#ce-loc").value.trim(), url: $("#ce-url").value.trim(), notes: $("#ce-notes").value.replace(/\s+$/, ""),
    date: $("#ce-date").value, time: all ? "" : $("#ce-time").value, end: all ? "" : $("#ce-end").value, remind: +$("#ce-remind").value, cal: $("#ce-cal").value };
  if (!ev.title) { $("#ce-title").focus(); return; }
  $("#ce-save").disabled = true;
  const before = new Set(pl.events.map((x) => x.id));
  try {
    const v = await invoke("event_save", { ev });
    const saved = v.events.find((x) => x.id === ev.id) || v.events.find((x) => !before.has(x.id) && x.title === ev.title && x.date === ev.date);
    calEdit = null;
    calInfo = saved?.id || null;
    calSel = ev.date;
    const d = dparse(ev.date); calMonth = new Date(d.getFullYear(), d.getMonth(), 1);
    plShow(v);
  } catch (err) { toast(String(err), true); }
  $("#ce-save").disabled = false;
};
async function evDelete(e) {
  if (e.cal && !(await confirmBox("Delete this event?", "It is also deleted on your iPhone and in iCloud.", [[e.title, dueLabel(e.date)]]))) return;
  try { calInfo = null; calEdit = null; plShow(await invoke("event_delete", { id: e.id })); } catch (err) { toast(String(err), true); }
}
$("#ce-del").onclick = () => { const e = calEdit?.id && pl.events.find((x) => x.id === calEdit.id); if (e) evDelete(e); };

/* ---------- reminders + Apple settings ---------- */
function syncAgo(ms) {
  if (!ms) return tr("Not synced yet");
  const m = Math.round((Date.now() - ms) / 60000);
  return m < 1 ? tr("Synced just now") : m < 60 ? tr(`Synced ${m} min ago`) : tr(`Synced at ${new Date(ms).toLocaleTimeString(PLOC, { hour: "2-digit", minute: "2-digit" })}`);
}
function csRender() {
  if (!pl) return;
  $("#cs-rem").classList.toggle("on", pl.settings.reminders);
  if (document.activeElement !== $("#cs-def")) $("#cs-def").value = String(pl.settings.remind_default);
  const a = pl.apple;
  $("#ca-off").hidden = a.connected;
  $("#ca-on").hidden = !a.connected;
  const chip = $("#ca-chip");
  chip.hidden = !a.connected;
  chip.className = "chip" + (a.error ? " warn" : a.syncing ? " on busy" : " on");
  chip.querySelector("span").textContent = a.error ? tr("Problem") : a.syncing ? tr("Syncing …") : tr("Connected");
  if (!a.connected) return;
  $("#ca-cals").innerHTML = a.cals.map((c) => `<div class="ca-cal" style="--ec:${/^#[0-9a-f]{6}$/i.test(c.color) ? c.color : COLORS.silver}"><i></i><div class="main"><b class="raw">${esc(c.name)}</b>${c.write ? "" : ` <small>${esc(tr("read only"))}</small>`}</div><button class="sw${c.show ? " on" : ""}" data-cal="${esc(c.href)}" aria-label="show/hide"></button></div>`).join("");
  const w = a.cals.filter((c) => c.write && c.show);
  $("#ca-target").innerHTML = w.map((c) => `<option value="${esc(c.href)}">${esc(c.name)}</option>`).join("") || `<option value="">–</option>`;
  $("#ca-target").value = a.target;
  $("#ca-user-l").textContent = a.user;
  $("#ca-last").textContent = a.error || (a.syncing ? tr("Syncing …") : syncAgo(a.last));
  $("#ca-last").classList.toggle("bad", !!a.error);
  $("#ca-sync").disabled = a.syncing;
}
const plSet = async (cmd, args) => { try { plShow(await invoke(cmd, args)); } catch (e) { toast(String(e), true); plLoad(); } };
$("#cs-rem").onclick = () => pl && plSet("plan_settings", { reminders: !pl.settings.reminders });
$("#cs-def").onchange = () => plSet("plan_settings", { remindDefault: +$("#cs-def").value });
$("#ca-link").onclick = () => invoke("open_url", { url: "https://account.apple.com/account/manage" }).catch((e) => toast(String(e), true));
$("#ca-form").onsubmit = async (e) => {
  e.preventDefault();
  const user = $("#ca-user").value.trim(), pass = $("#ca-pass").value;
  if (!user || !pass) return;
  const b = $("#ca-go");
  b.disabled = true; b.textContent = tr("Connecting …");
  try { plShow(await invoke("apple_connect", { user, pass })); $("#ca-pass").value = ""; toast(tr("Apple Calendar connected")); }
  catch (err) { toast(String(err), true); }
  b.disabled = false; b.textContent = tr("Connect");
};
$("#ca-cals").addEventListener("click", (e) => { const s = e.target.closest("[data-cal]"); if (s) plSet("apple_cal", { href: s.dataset.cal, show: !s.classList.contains("on") }); });
$("#ca-target").onchange = () => plSet("apple_cal", { href: $("#ca-target").value, target: true });
$("#ca-sync").onclick = () => plSet("apple_sync");
$("#ca-off-btn").onclick = async () => {
  if (!(await confirmBox("Disconnect the Apple Calendar?", "Your events stay on your iPhone and in iCloud. Here they are removed, and the password is deleted.", [[pl.apple.user, "iCloud"]]))) return;
  plSet("apple_disconnect");
};

// a new day, and "synced 3 min ago"
let plDay = todayS();
setInterval(() => {
  if (!pl) return;
  if (todayS() !== plDay) { plDay = todayS(); tdRender(); calRender(); navCount(); }
  else if (pl.apple.connected) $("#ca-last").textContent = pl.apple.error || (pl.apple.syncing ? tr("Syncing …") : syncAgo(pl.apple.last));
}, 30000);

// opening a tab shows the current state
const _goPlan = go;
go = function (page) { _goPlan(page); if (page === "todos" || page === "calendar") plLoad(); };
document.querySelectorAll(".nav").forEach((b) => (b.onclick = () => go(b.dataset.page)));

plLoad();
