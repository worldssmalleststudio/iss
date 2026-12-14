#!/usr/bin/env node
/**
 * Single-session headless Chromium CDP batch screenshotter for ISS MDN Visual Fuzzer.
 *
 * Launches ONE headless Chromium process, screenshots all scenes in the JSON manifest
 * sequentially at exact 1x viewport dimensions after `document.fonts.ready` + 2 rAFs,
 * and tears down Chromium immediately on completion or error.
 *
 * Usage:
 *   node tools/mdn_batch_shot.mjs <manifest.json>
 *
 * Manifest schema:
 *   {
 *     "browser": "/path/to/chrome",
 *     "profileDir": "/tmp/.../profile",
 *     "scenes": [
 *       { "id": "...", "htmlPath": "...", "outPngPath": "...", "width": 520, "height": 360 }
 *     ]
 *   }
 */

import fs from "node:fs";
import path from "node:path";
import { spawn } from "node:child_process";
import { pathToFileURL } from "node:url";

const manifestPath = process.argv[2];
if (!manifestPath) {
  console.error("Usage: node tools/mdn_batch_shot.mjs <manifest.json>");
  process.exit(2);
}

const manifest = JSON.parse(fs.readFileSync(manifestPath, "utf8"));
const { browser, profileDir, scenes } = manifest;
if (!browser || !Array.isArray(scenes) || scenes.length === 0) {
  console.error("Invalid manifest: expected browser and non-empty scenes array");
  process.exit(2);
}

fs.mkdirSync(profileDir, { recursive: true });

function waitForWsEndpoint(proc, timeoutMs = 15000) {
  return new Promise((resolve, reject) => {
    let stderrBuf = "";
    const timer = setTimeout(() => {
      reject(new Error(`Timed out waiting for DevTools WebSocket. stderr:\n${stderrBuf}`));
    }, timeoutMs);

    proc.stderr.on("data", (chunk) => {
      const text = chunk.toString("utf8");
      stderrBuf += text;
      const match = stderrBuf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (match) {
        clearTimeout(timer);
        resolve(match[1]);
      }
    });

    proc.once("exit", (code, sig) => {
      clearTimeout(timer);
      reject(new Error(`Chromium exited early (code=${code}, sig=${sig}). stderr:\n${stderrBuf}`));
    });
  });
}

class CdpClient {
  constructor(ws) {
    this.ws = ws;
    this.nextId = 1;
    this.pending = new Map();
    this.eventWaiters = [];

    ws.addEventListener("message", (ev) => {
      const msg = JSON.parse(typeof ev.data === "string" ? ev.data : ev.data.toString("utf8"));
      if (msg.id && this.pending.has(msg.id)) {
        const { resolve, reject } = this.pending.get(msg.id);
        this.pending.delete(msg.id);
        if (msg.error) {
          reject(new Error(`CDP error ${msg.error.code}: ${msg.error.message}`));
        } else {
          resolve(msg.result);
        }
      } else if (msg.method) {
        for (let i = this.eventWaiters.length - 1; i >= 0; i--) {
          const w = this.eventWaiters[i];
          if (w.method === msg.method && (!w.sessionId || w.sessionId === msg.sessionId)) {
            this.eventWaiters.splice(i, 1);
            clearTimeout(w.timer);
            w.resolve(msg.params);
          }
        }
      }
    });
  }

  send(method, params = {}, sessionId = undefined) {
    const id = this.nextId++;
    const payload = sessionId ? { id, method, params, sessionId } : { id, method, params };
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`CDP timeout waiting for ${method}`));
      }, 15000);
      this.pending.set(id, {
        resolve: (res) => {
          clearTimeout(timer);
          resolve(res);
        },
        reject: (err) => {
          clearTimeout(timer);
          reject(err);
        },
      });
      this.ws.send(JSON.stringify(payload));
    });
  }

  waitForEvent(method, sessionId = undefined, timeoutMs = 15000) {
    return new Promise((resolve, reject) => {
      const waiter = {
        method,
        sessionId,
        resolve,
        timer: setTimeout(() => {
          const idx = this.eventWaiters.indexOf(waiter);
          if (idx >= 0) this.eventWaiters.splice(idx, 1);
          reject(new Error(`Timed out waiting for CDP event ${method}`));
        }, timeoutMs),
      };
      this.eventWaiters.push(waiter);
    });
  }
}

function openWebSocket(url) {
  return new Promise((resolve, reject) => {
    const ws = new WebSocket(url);
    const timer = setTimeout(() => reject(new Error("WebSocket open timeout")), 10000);
    ws.addEventListener("open", () => {
      clearTimeout(timer);
      resolve(ws);
    });
    ws.addEventListener("error", (err) => {
      clearTimeout(timer);
      reject(new Error(`WebSocket error: ${err?.message || "unknown"}`));
    });
  });
}

const chromeArgs = [
  "--headless=new",
  "--disable-gpu",
  "--no-sandbox",
  "--disable-dev-shm-usage",
  "--hide-scrollbars",
  "--force-device-scale-factor=1",
  "--remote-debugging-port=0",
  `--user-data-dir=${profileDir}`,
  "about:blank",
];

const child = spawn(browser, chromeArgs, {
  stdio: ["ignore", "pipe", "pipe"],
});

async function shutdownBrowser() {
  if (child.exitCode === null && !child.killed) {
    try {
      child.kill("SIGTERM");
    } catch {}
    await new Promise((r) => setTimeout(r, 300));
    if (child.exitCode === null) {
      try {
        child.kill("SIGKILL");
      } catch {}
    }
  }
}

try {
  const wsUrl = await waitForWsEndpoint(child);
  const ws = await openWebSocket(wsUrl);
  const cdp = new CdpClient(ws);

  const { targetId } = await cdp.send("Target.createTarget", { url: "about:blank" });
  const { sessionId } = await cdp.send("Target.attachToTarget", {
    targetId,
    flatten: true,
  });

  await cdp.send("Page.enable", {}, sessionId);
  await cdp.send("Runtime.enable", {}, sessionId);

  for (const scene of scenes) {
    const { id, htmlPath, outPngPath, width, height } = scene;
    fs.mkdirSync(path.dirname(outPngPath), { recursive: true });

    await cdp.send(
      "Emulation.setDeviceMetricsOverride",
      {
        width,
        height,
        deviceScaleFactor: 1,
        mobile: false,
      },
      sessionId
    );

    const loadPromise = cdp.waitForEvent("Page.loadEventFired", sessionId, 15000);
    const fileUrl = pathToFileURL(htmlPath).href;
    await cdp.send("Page.navigate", { url: fileUrl }, sessionId);
    await loadPromise;

    await cdp.send(
      "Runtime.evaluate",
      {
        expression: `
          (async () => {
            if (document.fonts && document.fonts.ready) {
              await document.fonts.ready;
            }
            await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
            return true;
          })()
        `,
        awaitPromise: true,
        returnByValue: true,
      },
      sessionId
    );

    const shot = await cdp.send(
      "Page.captureScreenshot",
      {
        format: "png",
        clip: { x: 0, y: 0, width, height, scale: 1 },
      },
      sessionId
    );

    fs.writeFileSync(outPngPath, Buffer.from(shot.data, "base64"));
    console.log(`[mdn_batch_shot] captured ${id} (${width}x${height}) -> ${outPngPath}`);
  }

  try {
    await cdp.send("Browser.close");
  } catch {}
  ws.close();
} finally {
  await shutdownBrowser();
}
