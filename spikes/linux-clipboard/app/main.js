// The owner of the clipboard in the trial: an Electron main process driven over HTTP on localhost.
const { app, clipboard, ClipboardItem, BrowserWindow } = require("electron");
const http = require("node:http");

const os = (format) => `electron application/osclipboard;format="${format}"`;

async function write({ formats, plain }) {
  const item = {};
  for (const [format, value] of Object.entries(formats)) {
    item[plain ? format : os(format)] = new Blob([value]);
  }
  await clipboard.write([new ClipboardItem(item)]);
  return "written";
}

async function read({ formats }) {
  const items = await clipboard.read();
  const out = { types: items.flatMap((item) => item.types), data: {} };
  for (const format of formats) {
    for (const key of [os(format), format]) {
      try {
        const value = await items[0].getType(key);
        out.data[format] = await value.text();
        break;
      } catch (error) {
        out.data[format] = `error: ${error.message}`;
      }
    }
  }
  return out;
}

// The owner of the clipboard stays when its window is gone.
app.on("window-all-closed", () => undefined);
app.whenReady().then(() => {
  let window;
  const show = async () => {
    window = new BrowserWindow({ width: 300, height: 200, title: "trial" });
    await window.loadURL("data:text/html,<body>trial</body>");
    window.webContents.on("before-input-event", (_event, input) => {
      console.log(`key ${input.type} ${input.key} ${input.control}`);
      if (input.type === "keyDown" && input.key.toLowerCase() === "c" && input.control && pending) {
        const wanted = pending;
        setTimeout(() => write(wanted).then(console.log, console.log), Number(process.env.DELAY ?? 0));
      }
    });
    return "shown";
  };
  let pending;
  const readmore = async () => ({
    uriText: await (async () => {
      try {
        return await (await (await clipboard.read())[0].getType("text/uri-list")).text();
      } catch (error) {
        return String(error);
      }
    })(),
    plain: await clipboard.readText(),
  });
  const routes = {
    write,
    read,
    readmore,
    show,
    arm: (body) => {
      pending = body;
      return "armed";
    },
  };
  http
    .createServer((request, response) => {
      let body = "";
      request.on("data", (chunk) => (body += chunk));
      request.on("end", async () => {
        try {
          response.end(JSON.stringify(await routes[request.url.slice(1)](JSON.parse(body || "{}"))));
        } catch (error) {
          response.end(JSON.stringify({ error: String(error.stack ?? error) }));
        }
      });
    })
    .listen(Number(process.env.PORT ?? 8123), "127.0.0.1", () => console.log("ready"));
});
