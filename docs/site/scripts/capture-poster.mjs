import { mkdir, readFile } from 'node:fs/promises';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { chromium } from '@playwright/test';

// Capture the real chart-only embed page as the homepage poster.
// The merged static site must already be served (for example `node tests/serve-merged.mjs`
// from docs/site, or any static server mapping the base prefix to _site).
//
// Usage: node scripts/capture-poster.mjs [--url URL] [--out PATH]
// No Rust/WASM rebuild happens here: this only takes a real browser screenshot.

const here = dirname(fileURLToPath(import.meta.url));
const DEFAULT_URL = 'http://127.0.0.1:4173/KLineGP/preview-web/?embed=1&lang=en&backend=webgl';
const DEFAULT_OUT = resolve(here, '../public/deep-tape-poster.png');
const WIDTH = 1280;
const HEIGHT = 596;

function option(name, fallback) {
  const index = process.argv.indexOf('--' + name);
  if (index === -1) return fallback;
  const value = process.argv[index + 1];
  if (!value || value.startsWith('--')) throw new Error('Missing value for --' + name);
  return value;
}

const url = option('url', DEFAULT_URL);
const out = option('out', DEFAULT_OUT);

function pngSize(bytes) {
  const signature = '89504e470d0a1a0a';
  if (bytes.subarray(0, 8).toString('hex') !== signature) throw new Error('Not a PNG file: ' + out);
  return { width: bytes.readUInt32BE(16), height: bytes.readUInt32BE(20) };
}

const browser = await chromium.launch({
  channel: 'chrome',
  headless: true,
  // Same software WebGL switch as playwright.config.mjs (ruling R6: system Chrome).
  args: ['--use-angle=swiftshader', '--enable-unsafe-swiftshader', '--ignore-gpu-blocklist']
});
try {
  const context = await browser.newContext({
    viewport: { width: WIDTH, height: HEIGHT },
    deviceScaleFactor: 1
  });
  const page = await context.newPage();
  await page.goto(url, { waitUntil: 'domcontentloaded' });
  await page.waitForSelector('html[data-klinegp-embed="en"]', { timeout: 60_000 });
  await page.waitForSelector('canvas', { timeout: 60_000 });
  await page.waitForFunction(() => !document.querySelector('#boot'), null, { timeout: 60_000 });
  await page.evaluate(async () => {
    await new Promise((resolve) => requestAnimationFrame(resolve));
    await new Promise((resolve) => requestAnimationFrame(resolve));
  });
  await page.waitForTimeout(900);
  await mkdir(dirname(out), { recursive: true });
  await page.screenshot({ path: out });
  const size = pngSize(await readFile(out));
  if (size.width !== WIDTH || size.height !== HEIGHT) {
    throw new Error(`Poster must be ${WIDTH}x${HEIGHT}, got ${size.width}x${size.height}`);
  }
  process.stdout.write(`Captured ${out} (${size.width}x${size.height}) from ${page.url()}\n`);
} finally {
  await browser.close();
}
