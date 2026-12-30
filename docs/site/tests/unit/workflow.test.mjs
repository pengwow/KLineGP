import test from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const TEST_DIR = dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = resolve(TEST_DIR, '../../../..');
const WORKFLOW_DIR = join(REPO_ROOT, '.github', 'workflows');
const PAGES_FILE = join(WORKFLOW_DIR, 'pages.yml');
const OLD_PREVIEW_FILE = join(WORKFLOW_DIR, 'preview-web.yml');

const DEPLOY_CONDITION =
  "github.ref == 'refs/heads/main' && (github.event_name == 'push' || github.event_name == 'workflow_dispatch')";

const REQUIRED_PATHS = [
  'docs/site/**',
  'demo/preview-web/**',
  'demo/preview-tui-web/**',
  'demo/preview-data/**',
  'crates/klinegp-core/**',
  'crates/klinegp-gpui/**',
  'crates/klinegp-tui/**',
  'crates/klinegp-cli/**',
  'crates/klinegp/**',
  '.github/workflows/pages.yml'
];

function readPages() {
  assert.ok(existsSync(PAGES_FILE), '.github/workflows/pages.yml must exist');
  return readFileSync(PAGES_FILE, 'utf8');
}

function escapeRegExp(value) {
  return value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function unquote(value) {
  const trimmed = String(value ?? '').trim();
  if (trimmed.length >= 2) {
    const first = trimmed[0];
    const last = trimmed[trimmed.length - 1];
    if ((first === "'" && last === "'") || (first === '"' && last === '"')) {
      return trimmed.slice(1, -1);
    }
  }
  return trimmed;
}

function linesOf(text) {
  return String(text).replace(/\r\n?/g, '\n').split('\n');
}

function indentOf(line) {
  return line.length - line.trimStart().length;
}

// Returns the block rooted at the 'key:' header at the given indentation,
// including its children but never the next sibling. Background: the workflow
// uses block-style YAML, so scoping by indentation is enough for these checks.
function childBlock(block, key, indent) {
  const lines = linesOf(block);
  const header = new RegExp('^' + escapeRegExp(' '.repeat(indent) + key) + ':[ \\t]*(.*)$');
  const index = lines.findIndex((line) => header.test(line));
  if (index === -1) return null;
  const collected = [lines[index]];
  for (let i = index + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '' || line.trim().startsWith('#')) {
      collected.push(line);
      continue;
    }
    if (indentOf(line) <= indent) break;
    collected.push(line);
  }
  return collected.join('\n').replace(/\s+$/, '');
}

function topLevelBlock(text, key) {
  return childBlock(text, key, 0);
}

// Reads a scalar or a sequence value (inline [a, b] or block '- a' items).
function listValues(block, key, indent) {
  const lines = linesOf(block);
  const header = new RegExp('^' + escapeRegExp(' '.repeat(indent) + key) + ':[ \\t]*(.*)$');
  const index = lines.findIndex((line) => header.test(line));
  if (index === -1) return [];
  const rest = lines[index].match(header)[1].trim();
  if (rest.startsWith('[')) {
    return rest.slice(1, -1).split(',').map((item) => unquote(item)).filter(Boolean);
  }
  if (rest !== '') return [unquote(rest)];
  const items = [];
  for (let i = index + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '' || line.trim().startsWith('#')) continue;
    if (indentOf(line) <= indent) break;
    const match = line.match(/^\s*-\s*(.+?)\s*$/);
    if (match) items.push(unquote(match[1]));
  }
  return items;
}

// Direct children of a block mapping: keys at indent + 2 with scalar values.
function childMapping(block, indent) {
  const map = {};
  if (!block) return map;
  for (const line of linesOf(block).slice(1)) {
    if (line.trim() === '' || line.trim().startsWith('#')) continue;
    if (indentOf(line) <= indent) break;
    if (indentOf(line) !== indent + 2) continue;
    const match = line.trimStart().match(/^([A-Za-z0-9_-]+):[ \t]*(.*)$/);
    if (match) map[match[1]] = unquote(match[2]);
  }
  return map;
}

function mappingKeys(block, indent) {
  const keys = [];
  if (!block) return keys;
  for (const line of linesOf(block).slice(1)) {
    if (line.trim() === '' || line.trim().startsWith('#')) continue;
    if (indentOf(line) <= indent) break;
    if (indentOf(line) !== indent + 2) continue;
    const match = line.trimStart().match(/^([A-Za-z0-9_-]+):/);
    if (match) keys.push(match[1]);
  }
  return keys;
}

function jobNames(text) {
  const jobs = topLevelBlock(text, 'jobs');
  if (!jobs) return [];
  const names = [];
  for (const line of linesOf(jobs).slice(1)) {
    if (line.trim() === '' || line.trim().startsWith('#')) continue;
    if (indentOf(line) === 0) break;
    const match = line.match(/^  ([A-Za-z0-9_-]+):\s*$/);
    if (match) names.push(match[1]);
  }
  return names;
}

function jobBlock(text, name) {
  const jobs = topLevelBlock(text, 'jobs');
  if (!jobs) return null;
  return childBlock(jobs, name, 2);
}

function jobField(job, field) {
  const match = job.match(new RegExp('^    ' + escapeRegExp(field) + ':[ \\t]*(.*)$', 'm'));
  return match ? match[1].trim() : null;
}

function jobNeeds(job) {
  return listValues(job, 'needs', 4);
}

function jobPermissions(job) {
  return childMapping(childBlock(job, 'permissions', 4), 4);
}

// A step is normalised so that every step-level key sits at 8 spaces and a
// block scalar body is indented beyond it.
function stepBlocks(job) {
  if (!job) return [];
  const lines = linesOf(job);
  const start = lines.findIndex((line) => /^    steps:\s*$/.test(line));
  if (start === -1) return [];
  const steps = [];
  let current = null;
  for (let i = start + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '') {
      if (current) current.push('');
      continue;
    }
    if (indentOf(line) <= 4) break;
    if (indentOf(line) === 6 && line.trimStart().startsWith('-')) {
      if (current) steps.push(current.join('\n').replace(/\s+$/, ''));
      current = ['        ' + line.trimStart().slice(1).trimStart()];
    } else if (current) {
      current.push(line);
    }
  }
  if (current) steps.push(current.join('\n').replace(/\s+$/, ''));
  return steps;
}

function stepsByUses(job, action) {
  return stepBlocks(job).filter((step) => stepUses(step) === action);
}

function stepField(step, field) {
  const match = step.match(new RegExp('^        ' + escapeRegExp(field) + ':[ \\t]*(.*)$', 'm'));
  return match ? match[1].trim() : null;
}

function stepUses(step) {
  return unquote(stepField(step, 'uses') ?? '');
}

function stepId(step) {
  return unquote(stepField(step, 'id') ?? '');
}

function stepIf(step) {
  const value = stepField(step, 'if');
  return value === null ? null : unquote(value);
}

function stepRun(step) {
  const lines = linesOf(step);
  const index = lines.findIndex((line) => /^        run:/.test(line));
  if (index === -1) return '';
  const inline = lines[index].replace(/^        run:[ \t]?/, '').trim();
  if (!/^[|>][-+]?$/.test(inline)) return unquote(inline);
  const body = [];
  let contentIndent = null;
  for (let i = index + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '') {
      body.push('');
      continue;
    }
    if (indentOf(line) <= 8) break;
    if (contentIndent === null) contentIndent = indentOf(line);
    body.push(line.slice(contentIndent));
  }
  return body.join('\n').trim();
}

function withField(step, key) {
  const lines = linesOf(step);
  const index = lines.findIndex((line) => /^        with:\s*$/.test(line));
  if (index === -1) return null;
  for (let i = index + 1; i < lines.length; i += 1) {
    const line = lines[i];
    if (line.trim() === '') continue;
    if (indentOf(line) <= 8) break;
    if (indentOf(line) !== 10) continue;
    const match = line.trimStart().match(/^([A-Za-z0-9_-]+):[ \t]*(.*)$/);
    if (match && match[1] === key) return unquote(match[2]);
  }
  return null;
}

test('preview-web.yml is removed and pages.yml is the sole Pages workflow', () => {
  assert.equal(existsSync(OLD_PREVIEW_FILE), false, '.github/workflows/preview-web.yml must be deleted');
  assert.equal(existsSync(PAGES_FILE), true, '.github/workflows/pages.yml must exist');
  for (const file of readdirSync(WORKFLOW_DIR).filter((name) => /\.ya?ml$/.test(name) && name !== 'pages.yml')) {
    const other = readFileSync(join(WORKFLOW_DIR, file), 'utf8');
    assert.ok(!other.includes('upload-pages-artifact@'), file + ' must not upload a Pages artifact');
    assert.ok(!other.includes('deploy-pages@'), file + ' must not deploy GitHub Pages');
  }
});

test('pages.yml has the expected name and triggers with the full path list', () => {
  const text = readPages();
  const nameMatch = text.match(/^name:[ \t]*(.+)$/m);
  assert.ok(nameMatch, 'workflow must have a top-level name');
  assert.equal(unquote(nameMatch[1]), 'Docs & Preview Web');

  const on = topLevelBlock(text, 'on');
  assert.ok(on, 'workflow must define on:');
  assert.deepEqual(mappingKeys(on, 0).sort(), ['pull_request', 'push', 'workflow_dispatch']);

  const push = childBlock(on, 'push', 2);
  const pullRequest = childBlock(on, 'pull_request', 2);
  assert.ok(push, 'on.push must exist');
  assert.ok(pullRequest, 'on.pull_request must exist');
  assert.match(on, /^  workflow_dispatch:\s*$/m, 'on.workflow_dispatch must exist');
  assert.deepEqual(listValues(push, 'branches', 4), ['main'], 'push branches must be exactly main');

  for (const [label, block] of [['push', push], ['pull_request', pullRequest]]) {
    assert.deepEqual(
      [...listValues(block, 'paths', 4)].sort(),
      [...REQUIRED_PATHS].sort(),
      label + ' path filters must include the required patterns'
    );
  }
});

test('workflow-level permissions, concurrency and single SITE_BASE_PATH definition', () => {
  const text = readPages();
  assert.deepEqual(childMapping(topLevelBlock(text, 'permissions'), 0), { contents: 'read' });
  assert.deepEqual(childMapping(topLevelBlock(text, 'concurrency'), 0), {
    group: 'pages',
    'cancel-in-progress': 'false'
  });
  assert.deepEqual(childMapping(topLevelBlock(text, 'env'), 0), {
    SITE_BASE_PATH: "${{ vars.SITE_BASE_PATH || '/KLineGP/' }}"
  });
  assert.equal((text.match(/^  SITE_BASE_PATH:/gm) ?? []).length, 1, 'exactly one top-level SITE_BASE_PATH');
  assert.equal((text.match(/vars\.SITE_BASE_PATH/g) ?? []).length, 1, 'no second base expression');
  assert.equal((text.match(/\/KLineGP\//g) ?? []).length, 1, 'the default base literal lives only in the top-level env');
  assert.ok(!text.includes('PREVIEW_PUBLIC_URL'), 'PREVIEW_PUBLIC_URL must not appear anywhere');
});

test('jobs form base -> parallel builds -> bundle -> deploy', () => {
  const text = readPages();
  assert.deepEqual(jobNames(text).sort(), ['base', 'build-docs', 'build-preview-tui', 'build-preview-web', 'bundle', 'deploy']);

  const expected = {
    base: [],
    'build-docs': ['base'],
    'build-preview-web': ['base'],
    'build-preview-tui': ['base'],
    bundle: ['base', 'build-docs', 'build-preview-web', 'build-preview-tui'],
    deploy: ['bundle']
  };
  for (const [name, needs] of Object.entries(expected)) {
    const job = jobBlock(text, name);
    assert.ok(job, 'job ' + name + ' must exist');
    assert.equal(jobField(job, 'runs-on'), 'ubuntu-latest', name + ' runs-on ubuntu-latest');
    assert.deepEqual([...jobNeeds(job)].sort(), [...needs].sort(), name + ' needs');
  }
});

test('base normalizes SITE_BASE_PATH once and exposes the site output', () => {
  const text = readPages();
  const base = jobBlock(text, 'base');
  assert.ok(base, 'base job must exist');

  assert.equal(stepsByUses(base, 'actions/checkout@v4').length, 1, 'base checks out the repository');
  const nodeSteps = stepsByUses(base, 'actions/setup-node@v4');
  assert.equal(nodeSteps.length, 1, 'base sets up Node');
  assert.equal(withField(nodeSteps[0], 'node-version'), '22');

  const scriptStep = stepBlocks(base).find((step) => stepRun(step).includes('site-base.mjs'));
  assert.ok(scriptStep, 'base must run docs/site/scripts/site-base.mjs');
  const run = stepRun(scriptStep);
  assert.match(run, /node docs\/site\/scripts\/site-base\.mjs "\$SITE_BASE_PATH"/);
  assert.match(run, /\bsite=/);
  assert.match(run, /\$GITHUB_OUTPUT/);

  const id = stepId(scriptStep);
  assert.ok(id, 'the site-base step must have an id');
  const outputs = childMapping(childBlock(base, 'outputs', 4), 4);
  assert.equal(outputs.site, '${{ steps.' + id + '.outputs.site }}');

  for (const name of ['build-docs', 'build-preview-web', 'build-preview-tui', 'bundle']) {
    const job = jobBlock(text, name);
    assert.ok(
      job.includes('${{ needs.base.outputs.site }}'),
      name + ' must consume needs.base.outputs.site'
    );
  }
});

test('build-docs builds VitePress with the base output and uploads docs-dist', () => {
  const text = readPages();
  const job = jobBlock(text, 'build-docs');
  assert.ok(job);

  assert.equal(stepsByUses(job, 'actions/checkout@v4').length, 1);
  const nodeSteps = stepsByUses(job, 'actions/setup-node@v4');
  assert.equal(nodeSteps.length, 1);
  assert.equal(withField(nodeSteps[0], 'node-version'), '22');
  assert.equal(withField(nodeSteps[0], 'cache'), 'npm');
  assert.equal(withField(nodeSteps[0], 'cache-dependency-path'), 'docs/site/package-lock.json');

  const npmCi = stepBlocks(job).filter((step) => stepRun(step) === 'npm ci');
  assert.equal(npmCi.length, 1, 'build-docs must run npm ci');
  assert.equal(stepField(npmCi[0], 'working-directory'), 'docs/site');

  const build = stepBlocks(job).filter((step) => stepRun(step) === 'npm run docs:build');
  assert.equal(build.length, 1, 'build-docs must run npm run docs:build');
  assert.equal(stepField(build[0], 'working-directory'), 'docs/site');
  assert.deepEqual(childMapping(childBlock(build[0], 'env', 8), 8), {
    SITE_BASE_PATH: '${{ needs.base.outputs.site }}'
  });

  const uploads = stepsByUses(job, 'actions/upload-artifact@v4');
  assert.equal(uploads.length, 1, 'build-docs uploads one artifact');
  assert.equal(withField(uploads[0], 'name'), 'docs-dist');
  assert.equal(withField(uploads[0], 'path'), 'docs/site/.vitepress/dist');
  assert.equal(withField(uploads[0], 'if-no-files-found'), 'error');

  assert.ok(!job.includes('upload-pages-artifact'), 'build-docs must not upload a Pages artifact');
  assert.ok(!job.includes('deploy-pages'), 'build-docs must not deploy');
  assert.ok(!/^\s+pages:\s*write/m.test(job), 'build-docs must not request pages: write');
  assert.ok(!/^\s+id-token:\s*write/m.test(job), 'build-docs must not request id-token: write');
});

test('build-preview-web builds the pinned Trunk bundle and uploads preview-web-dist', () => {
  const text = readPages();
  const job = jobBlock(text, 'build-preview-web');
  assert.ok(job);

  assert.equal(stepsByUses(job, 'actions/checkout@v4').length, 1);

  const rust = stepsByUses(job, 'dtolnay/rust-toolchain@master');
  assert.equal(rust.length, 1, 'build-preview-web installs the Rust toolchain');
  assert.equal(withField(rust[0], 'toolchain'), '1.101.0');
  assert.equal(withField(rust[0], 'targets'), 'wasm32-unknown-unknown');

  const cache = stepsByUses(job, 'Swatinem/rust-cache@v2');
  assert.equal(cache.length, 1, 'build-preview-web caches the Rust build');
  assert.equal(withField(cache[0], 'workspaces'), 'demo/preview-web');

  const install = stepBlocks(job).find((step) => stepRun(step).includes('trunk-rs/trunk/releases'));
  assert.ok(install, 'build-preview-web installs the pinned Trunk and wasm-bindgen-cli');
  const installRun = stepRun(install);
  assert.ok(
    installRun.includes(
      'https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz'
    ),
    'pinned Trunk v0.22.2 release URL'
  );
  assert.ok(
    installRun.includes(
      'https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.130/wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz'
    ),
    'pinned wasm-bindgen 0.2.130 release URL'
  );
  assert.match(installRun, /--strip-components=1/);
  assert.match(installRun, /install -m 755 \/tmp\/wasm-bindgen\/wasm-bindgen "\$HOME\/\.local\/bin\/wasm-bindgen"/);
  assert.match(installRun, /echo "\$HOME\/\.local\/bin" >> "\$GITHUB_PATH"/);
  assert.match(installRun, /"\$HOME\/\.local\/bin\/trunk" --version/);
  assert.match(installRun, /"\$HOME\/\.local\/bin\/wasm-bindgen" --version/);

  const build = stepBlocks(job).filter((step) => stepRun(step).startsWith('trunk build'));
  assert.equal(build.length, 1, 'build-preview-web runs trunk build');
  assert.equal(stepField(build[0], 'working-directory'), 'demo/preview-web');
  assert.equal(
    stepRun(build[0]),
    'trunk build --release --public-url "${{ needs.base.outputs.site }}preview-web/"'
  );

  const uploads = stepsByUses(job, 'actions/upload-artifact@v4');
  assert.equal(uploads.length, 1, 'build-preview-web uploads one artifact');
  assert.equal(withField(uploads[0], 'name'), 'preview-web-dist');
  assert.equal(withField(uploads[0], 'path'), 'demo/preview-web/dist');
  assert.equal(withField(uploads[0], 'if-no-files-found'), 'error');

  assert.ok(!job.includes('upload-pages-artifact'), 'build-preview-web must not upload a Pages artifact');
  assert.ok(!job.includes('deploy-pages'), 'build-preview-web must not deploy');
  assert.ok(!/^\s+pages:\s*write/m.test(job), 'build-preview-web must not request pages: write');
  assert.ok(!/^\s+id-token:\s*write/m.test(job), 'build-preview-web must not request id-token: write');
});

test('build-preview-tui builds the pinned Trunk TUI bundle and uploads preview-tui-dist', () => {
  const text = readPages();
  const job = jobBlock(text, 'build-preview-tui');
  assert.ok(job);

  assert.equal(stepsByUses(job, 'actions/checkout@v4').length, 1);

  const rust = stepsByUses(job, 'dtolnay/rust-toolchain@master');
  assert.equal(rust.length, 1, 'build-preview-tui installs the Rust toolchain');
  assert.equal(withField(rust[0], 'toolchain'), '1.101.0');
  assert.equal(withField(rust[0], 'targets'), 'wasm32-unknown-unknown');

  const cache = stepsByUses(job, 'Swatinem/rust-cache@v2');
  assert.equal(cache.length, 1, 'build-preview-tui caches the Rust build');
  assert.equal(withField(cache[0], 'workspaces'), 'demo/preview-tui-web');

  const install = stepBlocks(job).find((step) => stepRun(step).includes('trunk-rs/trunk/releases'));
  assert.ok(install, 'build-preview-tui installs the pinned Trunk and wasm-bindgen-cli');
  const installRun = stepRun(install);
  assert.ok(
    installRun.includes(
      'https://github.com/trunk-rs/trunk/releases/download/v0.22.2/trunk-x86_64-unknown-linux-gnu.tar.gz'
    ),
    'pinned Trunk v0.22.2 release URL'
  );
  assert.ok(
    installRun.includes(
      'https://github.com/wasm-bindgen/wasm-bindgen/releases/download/0.2.130/wasm-bindgen-0.2.130-x86_64-unknown-linux-musl.tar.gz'
    ),
    'pinned wasm-bindgen 0.2.130 release URL'
  );

  const build = stepBlocks(job).filter((step) => stepRun(step).startsWith('trunk build'));
  assert.equal(build.length, 1, 'build-preview-tui runs trunk build');
  assert.equal(stepField(build[0], 'working-directory'), 'demo/preview-tui-web');
  assert.equal(
    stepRun(build[0]),
    'trunk build --release --public-url "${{ needs.base.outputs.site }}preview-tui/"'
  );

  const uploads = stepsByUses(job, 'actions/upload-artifact@v4');
  assert.equal(uploads.length, 1, 'build-preview-tui uploads one artifact');
  assert.equal(withField(uploads[0], 'name'), 'preview-tui-dist');
  assert.equal(withField(uploads[0], 'path'), 'demo/preview-tui-web/dist');
  assert.equal(withField(uploads[0], 'if-no-files-found'), 'error');

  assert.ok(!job.includes('upload-pages-artifact'), 'build-preview-tui must not upload a Pages artifact');
  assert.ok(!job.includes('deploy-pages'), 'build-preview-tui must not deploy');
  assert.ok(!/^\s+pages:\s*write/m.test(job), 'build-preview-tui must not request pages: write');
  assert.ok(!/^\s+id-token:\s*write/m.test(job), 'build-preview-tui must not request id-token: write');
});

test('bundle downloads all artifacts, validates _site and conditionally uploads Pages', () => {
  const text = readPages();
  const job = jobBlock(text, 'bundle');
  assert.ok(job);

  assert.deepEqual(jobPermissions(job), { contents: 'read', actions: 'read' });
  assert.equal(stepsByUses(job, 'actions/checkout@v4').length, 1, 'bundle checks out the scripts');
  const nodeSteps = stepsByUses(job, 'actions/setup-node@v4');
  assert.equal(nodeSteps.length, 1, 'bundle sets up Node');
  assert.equal(withField(nodeSteps[0], 'node-version'), '22');

  const downloads = stepsByUses(job, 'actions/download-artifact@v4');
  assert.equal(downloads.length, 3, 'bundle downloads exactly three artifacts');
  assert.deepEqual(
    Object.fromEntries(downloads.map((step) => [withField(step, 'name'), withField(step, 'path')])),
    {
      'docs-dist': '_staging/docs',
      'preview-web-dist': '_staging/preview',
      'preview-tui-dist': '_staging/preview-tui'
    }
  );

  const assemble = stepBlocks(job).filter((step) => stepRun(step).includes('docs/site/scripts/assemble-site.mjs'));
  assert.equal(assemble.length, 1, 'bundle calls assemble-site.mjs once');
  assert.equal(
    stepRun(assemble[0]),
    'node docs/site/scripts/assemble-site.mjs --docs _staging/docs --preview _staging/preview --preview-tui _staging/preview-tui --out _site --base "${{ needs.base.outputs.site }}"'
  );

  const check = stepBlocks(job).filter((step) => stepRun(step).includes('docs/site/scripts/check-site.mjs'));
  assert.equal(check.length, 1, 'bundle calls check-site.mjs once');
  assert.equal(
    stepRun(check[0]),
    'node docs/site/scripts/check-site.mjs _site --base "${{ needs.base.outputs.site }}"'
  );

  assert.ok(!text.includes('continue-on-error'), 'assemble/check errors must fail the job');
  for (const step of [...assemble, ...check]) {
    assert.ok(!stepRun(step).includes('|| true'), 'validation errors must not be swallowed');
  }

  assert.equal(jobField(job, 'if'), null, 'the deploy condition belongs on the upload step, not on bundle');
  const pagesUploads = stepsByUses(job, 'actions/upload-pages-artifact@v3');
  assert.equal(pagesUploads.length, 1, 'bundle uploads exactly one Pages artifact');
  assert.equal(withField(pagesUploads[0], 'path'), '_site');
  assert.equal(stepIf(pagesUploads[0]), DEPLOY_CONDITION);
  assert.equal(
    (text.match(/actions\/upload-pages-artifact@v3/g) ?? []).length,
    1,
    'exactly one upload-pages-artifact occurrence in the workflow'
  );
});

test('deploy is the only deploy-pages occurrence, gated and permissioned for Pages', () => {
  const text = readPages();
  const job = jobBlock(text, 'deploy');
  assert.ok(job);

  assert.equal(jobField(job, 'if'), DEPLOY_CONDITION);
  assert.deepEqual(jobPermissions(job), { pages: 'write', 'id-token': 'write' });

  const environment = childBlock(job, 'environment', 4);
  assert.ok(environment, 'deploy targets the github-pages environment');
  assert.deepEqual(childMapping(environment, 4), {
    name: 'github-pages',
    url: '${{ steps.deployment.outputs.page_url }}'
  });

  const steps = stepBlocks(job);
  assert.equal(steps.length, 1, 'deploy only deploys (no build or checkout steps)');
  assert.equal(stepUses(steps[0]), 'actions/deploy-pages@v4');
  assert.equal(stepId(steps[0]), 'deployment');
  assert.ok(!/\brun:/.test(job), 'deploy must not run build commands');

  assert.equal(
    (text.match(/actions\/deploy-pages@v4/g) ?? []).length,
    1,
    'exactly one deploy-pages occurrence in the workflow'
  );

  for (const name of jobNames(text)) {
    if (name === 'bundle' || name === 'deploy') continue;
    const other = jobBlock(text, name);
    assert.ok(!other.includes('upload-pages-artifact'), name + ' must not upload Pages');
    assert.ok(!other.includes('deploy-pages'), name + ' must not deploy Pages');
  }
  assert.ok(!text.includes('workflow_run'), 'no alternate deployment trigger');
});
