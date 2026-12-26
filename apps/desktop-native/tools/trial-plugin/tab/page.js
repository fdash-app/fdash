// Speaks the frame protocol by itself, without the SDK: a second page next to the built-in ones.
const sheet = new CSSStyleSheet();
sheet.replaceSync(`
  body { margin: 0; padding: 16px; color: var(--fd-fg); background: var(--fd-list-bg);
    font: var(--fd-font-size) var(--fd-font-sans); }
  h1 { color: var(--fd-accent); }
  li { color: var(--fd-muted-fg); }
`);
document.adoptedStyleSheets = [sheet];

const part = (id) => document.getElementById(id);
const waiting = new Map();
let token = "";
let count = 0;

function dress(theme) {
  for (const [name, value] of Object.entries(theme)) document.documentElement.style.setProperty(name, value);
}

function call(method, params) {
  count += 1;
  const id = count;
  parent.postMessage({ type: "rpc.call", token, id, method, params }, "*");
  return new Promise((resolve, reject) => waiting.set(id, { resolve, reject }));
}

async function start(init) {
  token = init.token;
  part("note").value = init.state?.note ?? "";
  const { value = 0 } = await call("kv.get", { key: "opened" });
  await call("kv.set", { key: "opened", value: value + 1 });
  part("count").textContent = `This page was opened ${String(value + 1)} times.`;
}

window.addEventListener("message", ({ data }) => {
  const line = document.createElement("li");
  line.textContent = data.type;
  part("told").append(line);
  if (data.theme !== undefined) dress(data.theme);
  if (data.type === "init") void start(data);
  if (data.type === "rpc.result") waiting.get(data.id)?.resolve(data.result);
  if (data.type === "rpc.error") waiting.get(data.id)?.reject(new Error(data.error.message));
  if (data.type === "focus.enter") part("note").focus();
});
window.addEventListener("keydown", (event) => {
  const { code, ctrlKey: ctrl, altKey: alt, shiftKey: shift, metaKey: meta } = event;
  if (code === "Escape") parent.postMessage({ type: "focus.leave", token }, "*");
  else if (ctrl || alt || /^F\d/.test(code)) {
    event.preventDefault();
    parent.postMessage({ type: "key", token, code, ctrl, alt, shift, meta }, "*");
  }
});
part("note").addEventListener(
  "input",
  (event) => void call("state.save", { state: { note: event.target.value } }),
);
part("message").addEventListener(
  "click",
  () => void call("showMessage", { level: "info", text: "Hello from the page." }),
);
parent.postMessage({ type: "ready", protocolVersion: 2 }, "*");
