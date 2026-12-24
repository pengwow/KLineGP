import { createReadStream, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { dirname, extname, isAbsolute, relative, resolve, sep } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { normalizeBase } from '../scripts/site-base.mjs';

const SCRIPT_DIR = dirname(fileURLToPath(import.meta.url));

export const FIXTURES_DIR = resolve(SCRIPT_DIR, 'fixtures');
export const DEFAULT_SITE_ROOT = resolve(SCRIPT_DIR, '../../../_site');

const MIME_TYPES = {
  '.html': 'text/html; charset=utf-8',
  '.htm': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.mjs': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.json': 'application/json; charset=utf-8',
  '.wasm': 'application/wasm',
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.jpeg': 'image/jpeg',
  '.webp': 'image/webp',
  '.ico': 'image/x-icon',
  '.woff': 'font/woff',
  '.woff2': 'font/woff2',
  '.txt': 'text/plain; charset=utf-8',
  '.map': 'application/json; charset=utf-8'
};

function statOrNull(filePath) {
  try {
    return statSync(filePath);
  } catch {
    return null;
  }
}

function isFile(filePath) {
  const stat = statOrNull(filePath);
  return Boolean(stat && stat.isFile());
}

function isDirectory(filePath) {
  const stat = statOrNull(filePath);
  return Boolean(stat && stat.isDirectory());
}

function isWithin(root, candidate) {
  const rel = relative(root, candidate);
  return rel === '' || (rel !== '..' && !rel.startsWith('..' + sep) && !isAbsolute(rel));
}

export function createMergedServer(options = {}) {
  const root = resolve(options.rootDir ?? process.env.SITE_ROOT ?? DEFAULT_SITE_ROOT);
  const base = normalizeBase(options.base ?? process.env.SITE_BASE_PATH ?? '/KLineGP/');
  const fixtures = resolve(options.fixturesDir ?? FIXTURES_DIR);

  return createServer((req, res) => {
    const method = req.method ?? 'GET';

    const sendText = (statusCode, message, extraHeaders = {}) => {
      if (res.headersSent) {
        res.end();
        return;
      }
      const body = Buffer.from(message, 'utf8');
      res.writeHead(statusCode, {
        'Content-Type': 'text/plain; charset=utf-8',
        'Content-Length': body.length,
        'Cache-Control': 'no-store',
        ...extraHeaders
      });
      res.end(method === 'HEAD' ? undefined : body);
    };

    try {
      if (method !== 'GET' && method !== 'HEAD') {
        sendText(405, 'Method Not Allowed\n', { Allow: 'GET, HEAD' });
        return;
      }

      const rawUrl = req.url ?? '/';
      const rawPath = rawUrl.split(/[?#]/, 1)[0];
      if (!rawPath.startsWith('/')) {
        sendText(400, 'Bad Request\n');
        return;
      }
      if (!rawPath.startsWith(base)) {
        sendText(404, 'Not Found\n');
        return;
      }

      let relativePath;
      try {
        relativePath = decodeURIComponent(rawPath.slice(base.length));
      } catch {
        sendText(400, 'Bad Request\n');
        return;
      }
      if (relativePath.includes('\0')) {
        sendText(400, 'Bad Request\n');
        return;
      }

      let selectedRoot = root;
      if (relativePath === '__test__' || relativePath.startsWith('__test__/')) {
        selectedRoot = fixtures;
        relativePath = relativePath.slice('__test__'.length).replace(/^\/+/, '');
      }

      let candidate = relativePath;
      if (candidate === '' || candidate.endsWith('/')) candidate += 'index.html';

      let candidatePath = resolve(selectedRoot, candidate);
      if (!isWithin(selectedRoot, candidatePath)) {
        sendText(403, 'Forbidden\n');
        return;
      }

      let filePath = isFile(candidatePath) ? candidatePath : null;

      if (!filePath && isDirectory(candidatePath)) {
        const indexCandidate = resolve(candidatePath, 'index.html');
        if (!isWithin(selectedRoot, indexCandidate)) {
          sendText(403, 'Forbidden\n');
          return;
        }
        if (isFile(indexCandidate)) filePath = indexCandidate;
      }

      if (!filePath) {
        let cleanRelative = relativePath;
        if (cleanRelative.endsWith('/')) cleanRelative = cleanRelative.slice(0, -1);
        if (cleanRelative !== '') {
          const htmlCandidate = resolve(selectedRoot, cleanRelative + '.html');
          if (!isWithin(selectedRoot, htmlCandidate)) {
            sendText(403, 'Forbidden\n');
            return;
          }
          if (isFile(htmlCandidate)) filePath = htmlCandidate;
        }
      }

      if (!filePath) {
        sendText(404, 'Not Found\n');
        return;
      }

      const stat = statSync(filePath);
      const contentType =
        MIME_TYPES[extname(filePath).toLowerCase()] ?? 'application/octet-stream';
      res.writeHead(200, {
        'Content-Type': contentType,
        'Content-Length': stat.size,
        'Cache-Control': 'no-store',
        'X-Content-Type-Options': 'nosniff'
      });
      if (method === 'HEAD') {
        res.end();
        return;
      }
      const stream = createReadStream(filePath);
      stream.on('error', () => {
        res.destroy();
      });
      stream.pipe(res);
    } catch {
      sendText(500, 'Internal Server Error\n');
    }
  });
}

export function startMergedServer() {
  const port = Number.parseInt(process.env.PORT ?? '4173', 10);
  const base = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
  const root = resolve(process.env.SITE_ROOT ?? DEFAULT_SITE_ROOT);
  const server = createMergedServer({ rootDir: root, base });
  server.listen(port, '127.0.0.1', () => {
    const address = server.address();
    const listeningPort = address && typeof address === 'object' ? address.port : port;
    process.stdout.write(
      'Serving ' + root + ' at http://127.0.0.1:' + listeningPort + base + '\n'
    );
  });
  return server;
}

const isEntrypoint =
  Boolean(process.argv[1]) &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href;

if (isEntrypoint) {
  startMergedServer();
}
