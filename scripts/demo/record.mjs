import { chromium } from "playwright";
import { createServer } from "node:http";
import { createReadStream, existsSync, mkdirSync, readdirSync, renameSync, rmSync, statSync } from "node:fs";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { spawnSync } from "node:child_process";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "../..");
const out = resolve(here, "../../out");
const raw = join(out, "raw");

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

function run(command, args) {
  const result = spawnSync(command, args, { stdio: "inherit" });
  if (result.status !== 0) throw new Error(`${command} exited with ${result.status}`);
}

function duration(file) {
  const result = spawnSync("ffprobe", [
    "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", file
  ], { encoding: "utf8" });
  return Number.parseFloat((result.stdout || "0").trim());
}

rmSync(out, { recursive: true, force: true });
mkdirSync(raw, { recursive: true });

const server = await serve();
const port = server.address().port;
const browser = await chromium.launch({
  headless: true,
  args: ["--font-render-hinting=none", "--disable-lcd-text"]
});

try {
  const context = await browser.newContext({
    viewport: { width: 1280, height: 720 },
    deviceScaleFactor: 1,
    colorScheme: "light",
    recordVideo: { dir: raw, size: { width: 1280, height: 720 } }
  });
  const page = await context.newPage();
  page.on("pageerror", (error) => console.error("pageerror:", error.message));
  page.on("console", (message) => {
    if (message.type() === "error") console.error("console:", message.text());
  });

  await page.goto(`http://127.0.0.1:${port}/docs/mock/demo.html`, { waitUntil: "networkidle" });
  await page.waitForFunction(() => window.__demoReady === true, null, { timeout: 30000 });
  await page.waitForTimeout(900);
  await page.evaluate(() => { window.__demoStart(); });
  await page.waitForFunction(() => window.__demoDone === true, null, { timeout: 120000 });

  const error = await page.evaluate(() => window.__demoError || "");
  if (error) throw new Error(error);

  await page.waitForTimeout(900);
  await context.close();

  const video = readdirSync(raw).find((name) => name.endsWith(".webm"));
  if (!video) throw new Error("Playwright did not write a video");
  renameSync(join(raw, video), join(out, "raw.webm"));
} finally {
  await browser.close();
  await new Promise((resolveServer) => server.close(resolveServer));
}

const source = join(out, "raw.webm");
const mp4 = join(out, "pungkas-0.1.0-demo.mp4");
const poster = join(out, "pungkas-0.1.0-demo-poster.jpg");
const gif = join(out, "pungkas-0.1.0-demo-preview.gif");

run("ffmpeg", [
  "-y", "-ss", "1.2", "-i", source,
  "-t", "60",
  "-vf", "fps=30,format=yuv420p",
  "-c:v", "libx264", "-preset", "slow", "-crf", "20",
  "-movflags", "+faststart", mp4
]);
run("ffmpeg", ["-y", "-ss", "2.5", "-i", mp4, "-frames:v", "1", "-q:v", "2", poster]);
run("ffmpeg", [
  "-y", "-ss", "2.5", "-t", "12", "-i", mp4,
  "-vf", "fps=12,scale=800:-1:flags=lanczos,split[s0][s1];[s0]palettegen=max_colors=128[p];[s1][p]paletteuse=dither=bayer:bayer_scale=5",
  gif
]);
run("ffmpeg", [
  "-y", "-i", mp4,
  "-vf", "fps=1/5,scale=480:-1:flags=lanczos,tile=4x3:padding=4:margin=4",
  "-frames:v", "1", "-q:v", "3", join(out, "contact-sheet.jpg")
]);

for (const file of [mp4, poster, gif, join(out, "contact-sheet.jpg")]) {
  const size = statSync(file).size;
  console.log(`${file}  ${(size / 1024 / 1024).toFixed(2)} MB`);
}
console.log(`duration ${duration(mp4).toFixed(1)}s`);
