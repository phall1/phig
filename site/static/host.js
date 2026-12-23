// Browsers cannot load WebAssembly without a little JavaScript. This is all of it: it hands keys,
// clicks and recorded files to phig (src/demo.blood) and puts the rows phig draws on the page.
const el = document.getElementById("screen");
const codes = { Enter: 13, Escape: 27, Backspace: 127, Delete: 57349, ArrowLeft: 57350, ArrowRight: 57351, ArrowUp: 57352, ArrowDown: 57353, PageUp: 57354, PageDown: 57355, Home: 57356, End: 57357 };
const OUT = 1 << 20;

const copy = document.getElementById("copy");
copy.onclick = async () => {
  await navigator.clipboard.writeText(document.getElementById("cmd").textContent);
  copy.textContent = "Copied";
  setTimeout(() => (copy.textContent = "Copy"), 1500);
};

const [facts, wasm] = await Promise.all([
  fetch("/data/repo").then((r) => r.arrayBuffer()),
  WebAssembly.instantiateStreaming(fetch("/phig.wasm"), {}),
]);
const x = wasm.instance.exports;
x.__wasm_call_ctors?.();
const memory = () => new Uint8Array(x.memory.buffer);
const out = x.blood_alloc(OUT, 16) >>> 0;
const text = (n) => new TextDecoder().decode(memory().subarray(out, out + (n >>> 0)));

function lend(bytes, use) {
  const at = x.blood_alloc(Math.max(bytes.length, 1), 16) >>> 0;
  memory().set(bytes, at);
  const answer = use(at, bytes.length);
  x.blood_free(at, Math.max(bytes.length, 1));
  return answer;
}

function size() {
  const probe = document.createElement("span");
  probe.textContent = "0".repeat(100);
  el.append(probe);
  const cell = probe.getBoundingClientRect().width / 100;
  probe.remove();
  const style = getComputedStyle(el);
  const width = el.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
  return { cell, line: parseFloat(style.lineHeight), left: parseFloat(style.paddingLeft), top: parseFloat(style.paddingTop), cols: Math.max(30, Math.floor(width / cell)), rows: innerWidth < 700 ? 26 : 30 };
}

await document.fonts.ready;
let metrics = size();
const phig = lend(new Uint8Array(facts), (at, n) => x.phig_site_open(at, n, Math.floor(Date.now() / 1000), metrics.cols, metrics.rows));

let shown = [];
function draw() {
  const rows = text(x.phig_site_frame(phig, out, OUT)).split("\n");
  while (el.children.length < rows.length) el.append(document.createElement("div"));
  while (el.children.length > rows.length) el.lastChild.remove();
  rows.forEach((row, i) => { if (row !== shown[i]) el.children[i].innerHTML = row; });
  shown = rows;
}

let running = false;
async function settle() {
  if (running) return;
  running = true;
  for (let want; (want = text(x.phig_site_wants(phig, out, OUT))); ) {
    const [slot, ticket, name] = want.split(" ");
    let bytes = new Uint8Array(), found = 0;
    try {
      const got = await fetch(`/data/${name}`);
      if (got.ok) { bytes = new Uint8Array(await got.arrayBuffer()); found = 1; }
    } catch { /* offline: phig says the record is missing */ }
    lend(bytes, (at, n) => x.phig_site_answer(phig, +slot, +ticket, found, at, n));
    draw();
  }
  running = false;
}

function after() {
  const copied = text(x.phig_site_copied(phig, out, OUT));
  if (copied) navigator.clipboard?.writeText(copied).catch(() => {});
  draw();
  settle();
}

function press(key, mods = 0) {
  const code = codes[key] ?? (key.length === 1 ? key.codePointAt(0) : 0);
  if (!code) return false;
  x.phig_site_key(phig, code, mods);
  after();
  return true;
}

function mouse(kind, event) {
  const box = el.getBoundingClientRect();
  const col = Math.floor((event.clientX - box.left - metrics.left) / metrics.cell);
  const row = Math.floor((event.clientY - box.top - metrics.top) / metrics.line);
  if (col < 0 || row < 0 || col >= metrics.cols || row >= metrics.rows) return;
  x.phig_site_mouse(phig, kind, col, row);
  after();
}

el.addEventListener("keydown", (e) => {
  // Tab stays the browser's, so nobody is trapped in here; so do its own shortcuts.
  if (e.key === "Tab" || e.metaKey || e.altKey || (e.ctrlKey && !"dufbpl".includes(e.key))) return;
  if (press(e.key, e.ctrlKey ? 1 : 0)) e.preventDefault();
});
el.addEventListener("click", (e) => mouse(0, e));
el.addEventListener("wheel", (e) => {
  if (document.activeElement !== el || !e.deltaY) return;
  e.preventDefault();
  mouse(e.deltaY < 0 ? 1 : 2, e);
}, { passive: false });
document.getElementById("pads").addEventListener("click", (e) => {
  const key = e.target.closest("[data-key]")?.dataset.key;
  if (key) press(key);
});
new ResizeObserver(() => {
  const next = size();
  if (next.cols === metrics.cols && next.rows === metrics.rows) return;
  metrics = next;
  x.phig_site_resize(phig, metrics.cols, metrics.rows);
  draw();
}).observe(el);

draw();
settle();
