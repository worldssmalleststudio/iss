#!/usr/bin/env node
/**
 * Local static preview server for built ISS Starlight docs (`../docs` mounted at `/iss`).
 *
 * Mirrors GitHub Pages (`trailingSlash: 'ignore'`, `/iss/*` base path, Pagefind chunks, WASM/fonts)
 * while also answering root `/favicon.ico` (200) and redirecting `/` -> `/iss/` (302) so local
 * browser favicon/root probes never log spurious 404s.
 */

import http from 'node:http';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DOCS_DIR = path.resolve(__dirname, '../../docs');
const BASE = '/iss';

const MIME = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.svg': 'image/svg+xml',
  '.ico': 'image/x-icon',
  '.png': 'image/png',
  '.webp': 'image/webp',
  '.wasm': 'application/wasm',
  '.otf': 'font/otf',
  '.ttf': 'font/ttf',
  '.woff2': 'font/woff2',
  '.xml': 'application/xml; charset=utf-8',
  '.txt': 'text/plain; charset=utf-8',
  '.pf_fragment': 'application/octet-stream',
  '.pf_index': 'application/octet-stream',
  '.pf_meta': 'application/octet-stream',
  '.pagefind': 'application/octet-stream',
};

function parseArgs(argv) {
  let host = '127.0.0.1';
  let port = 4321;
  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if ((arg === '--host' || arg === '-h') && argv[i + 1]) {
      host = argv[++i];
    } else if (arg.startsWith('--host=')) {
      host = arg.slice('--host='.length);
    } else if ((arg === '--port' || arg === '-p') && argv[i + 1]) {
      port = Number(argv[++i]) || port;
    } else if (arg.startsWith('--port=')) {
      port = Number(arg.slice('--port='.length)) || port;
    }
  }
  return { host, port };
}

function sendFile(res, filePath, statusCode, isHead) {
  const ext = path.extname(filePath).toLowerCase();
  const contentType = MIME[ext] || 'application/octet-stream';
  const body = fs.readFileSync(filePath);
  res.writeHead(statusCode, {
    'Content-Type': contentType,
    'Content-Length': body.byteLength,
    'Cache-Control': 'no-cache',
  });
  if (isHead) {
    res.end();
    return;
  }
  res.end(body);
}

function resolveDocFile(relPath) {
  const cleanRel = relPath.replace(/^\/+/, '');
  const resolved = path.resolve(DOCS_DIR, cleanRel);
  if (resolved !== DOCS_DIR && !resolved.startsWith(DOCS_DIR + path.sep)) {
    return null;
  }
  if (fs.existsSync(resolved)) {
    const st = fs.statSync(resolved);
    if (st.isFile()) return resolved;
    if (st.isDirectory()) {
      const idx = path.join(resolved, 'index.html');
      if (fs.existsSync(idx) && fs.statSync(idx).isFile()) return idx;
    }
  }
  const htmlCand = `${resolved}.html`;
  if (fs.existsSync(htmlCand) && fs.statSync(htmlCand).isFile()) {
    return htmlCand;
  }
  return null;
}

const { host, port } = parseArgs(process.argv.slice(2));

const server = http.createServer((req, res) => {
  const method = req.method || 'GET';
  if (method !== 'GET' && method !== 'HEAD') {
    res.writeHead(405, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('Method Not Allowed');
    return;
  }
  const isHead = method === 'HEAD';

  let pathname;
  try {
    pathname = decodeURIComponent(new URL(req.url || '/', 'http://127.0.0.1').pathname);
  } catch {
    res.writeHead(400, { 'Content-Type': 'text/plain; charset=utf-8' });
    res.end('Bad Request');
    return;
  }

  // Root convenience: redirect `/` -> `/iss/` and serve root `/favicon.ico` & `/favicon.svg`
  if (pathname === '/') {
    res.writeHead(302, { Location: `${BASE}/` });
    res.end();
    return;
  }
  if (pathname === '/favicon.ico' || pathname === '/favicon.svg') {
    const iconPath = path.join(DOCS_DIR, pathname.slice(1));
    if (fs.existsSync(iconPath)) {
      sendFile(res, iconPath, 200, isHead);
      return;
    }
  }

  if (pathname === BASE || pathname.startsWith(`${BASE}/`)) {
    const rel = pathname.slice(BASE.length) || '/';
    const filePath = resolveDocFile(rel);
    if (filePath) {
      sendFile(res, filePath, 200, isHead);
      return;
    }
  }

  const notFound = path.join(DOCS_DIR, '404.html');
  if (fs.existsSync(notFound)) {
    sendFile(res, notFound, 404, isHead);
    return;
  }
  res.writeHead(404, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end('404 Not Found');
});

server.listen(port, host, () => {
  console.log(`ISS docs preview running at http://${host}:${port}${BASE}/`);
});
