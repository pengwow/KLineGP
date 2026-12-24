import test from 'node:test';
import assert from 'node:assert/strict';
import { normalizeBase, previewBase } from '../../scripts/site-base.mjs';

test('normalizes bases with one leading and trailing slash', () => {
  assert.equal(normalizeBase('KLineGP'), '/KLineGP/');
  assert.equal(normalizeBase(' /KLineGP '), '/KLineGP/');
  assert.equal(normalizeBase('/'), '/');
  assert.equal(normalizeBase(''), '/');
  assert.equal(normalizeBase('/docs/KLineGP/'), '/docs/KLineGP/');
});
test('derives the preview prefix from the same base', () => {
  assert.equal(previewBase('KLineGP'), '/KLineGP/preview-web/');
  assert.equal(previewBase('/'), '/preview-web/');
});
