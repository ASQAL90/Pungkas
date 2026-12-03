import { chromium } from "playwright";
import { createServer } from "node:http";
import { createReadStream, existsSync, mkdirSync, rmSync, statSync } from "node:fs";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "../..");
const outDir = resolve(here, "../../out/shots");

const mime = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".ttf": "font/ttf",
  ".woff2": "font/woff2",
  ".ico": "image/x-icon"
};

function serve() {
  const server = createServer((req, res) => {
    const pathname = decodeURIComponent(new URL(req.url, "http://127.0.0.1").pathname);
    const relative = pathname === "/" ? "docs/mock/demo.html" : pathname.replace(/^\/+/, "");
    const file = normalize(join(root, relative));
    if (!file.startsWith(root) || !existsSync(file) || !statSync(file).isFile()) {
      res.writeHead(404, { "content-type": "text/plain; charset=utf-8" });
      res.end("not found");
      return;
    }
    res.writeHead(200, {
      "content-type": mime[extname(file)] || "application/octet-stream",
      "cache-control": "no-store"
    });
    createReadStream(file).pipe(res);
  });
  return new Promise((resolveServer) => {
    server.listen(0, "127.0.0.1", () => resolveServer(server));
  });
}

// Each scene runs inside the mock page. The page is opened directly in embed
// mode at 2x (840x1280), so the PNGs are crisp at any size on the site.
const scenes = {
  papan: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      d.setTask(1, "Balas email klien", 30);
      d.setTask(2, "Rencana minggu depan", 45);
      d.setTask(3, "Baca proposal", 30);
      d.setTask(4, "Delegasi: faktur", 30);
      d.setTask(5, "Rapikan catatan", 30);
      await new Promise(r => setTimeout(r, 400));
    })()
  `,
  timer: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      d.setTask(0, "Laporan bulanan", 30);
      document.querySelector('.row[data-i="0"] .go').click();
      await new Promise(r => setTimeout(r, 1500));
    })()
  `,
  tema: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("dark"); d.setBackground("arc");
      d.setTask(0, "Laporan bulanan", 30);
      d.setTask(1, "Balas email klien", 30);
      d.setTask(2, "Rencana minggu depan", 45);
      await new Promise(r => setTimeout(r, 500));
    })()
  `,
  konfirmasi: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      d.setTask(0, "Laporan bulanan", 30);
      document.querySelector('.row[data-i="0"] .go').click();
      await new Promise(r => setTimeout(r, 300));
      d.expireTimer();
      await new Promise(r => setTimeout(r, 400));
      const btn = document.querySelector('[data-action="confirm"]');
      if (btn) btn.click();
      await new Promise(r => setTimeout(r, 400));
    })()
  `,
  riwayat: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      const now = Date.now(), H = 3600000;
      d.setHistory([
        { title: "Rapat tim", planned: 45, focused: 45, at: now - 2 * H },
        { title: "Perbaiki bug login", planned: 60, focused: 38, at: now - 5 * H },
        { title: "Tulis dokumentasi", planned: 30, focused: 30, at: now - 26 * H },
        { title: "Review desain", planned: 45, focused: 22, at: now - 30 * H },
        { title: "Susun anggaran", planned: 60, focused: 60, at: now - 74 * H }
      ]);
      d.openHistory();
      document.querySelector('[data-hist="cal"]').click();
      await new Promise(r => setTimeout(r, 500));
    })()
  `,
  pengaturan: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      d.openSettings();
      document.querySelector('[data-set="check"]').click();
      await new Promise(r => setTimeout(r, 1700));
    })()
  `,
  bantuan: `
    (async () => {
      const d = window.__pungkasDemo;
      d.reset();
      d.setTheme("light"); d.setBackground("desk");
      document.getElementById("helpBtn").click();
      document.querySelector('[data-tab="credits"]').click();
      await new Promise(r => setTimeout(r, 500));
    })()
  `
};

rmSync(outDir, { recursive: true, force: true });
mkdirSync(outDir, { recursive: true });

const server = await serve();
const port = server.address().port;
const browser = await chromium.launch({
  headless: true,
  args: ["--font-render-hinting=none", "--disable-lcd-text"]
});

try {
  const context = await browser.newContext({
    viewport: { width: 840, height: 1280 },
    deviceScaleFactor: 1,
    colorScheme: "light"
  });
  const page = await context.newPage();
  page.on("pageerror", (error) => console.error("pageerror:", error.message));
  page.on("console", (message) => {
    if (message.type() === "error") console.error("console:", message.text());
  });

  for (const [name, scene] of Object.entries(scenes)) {
    await page.goto(`http://127.0.0.1:${port}/docs/mock/index.html?embed=1&demo=1`, {
      waitUntil: "networkidle"
    });
    await page.waitForFunction(() => window.__pungkasDemo, null, { timeout: 30000 });
    await page.evaluate(scene);
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(200);
    const path = join(outDir, `${name}.png`);
    await page.screenshot({ path });
    const size = statSync(path).size;
    console.log(`${name}.png  ${(size / 1024).toFixed(0)} KB`);
  }
} finally {
  await browser.close();
  await new Promise((resolveServer) => server.close(resolveServer));
}
