import { defineConfig } from '@playwright/test';
import { normalizeBase } from './scripts/site-base.mjs';

const port = Number.parseInt(process.env.PORT ?? '4173', 10);
const base = normalizeBase(process.env.SITE_BASE_PATH ?? '/KLineGP/');
const baseURL = 'http://127.0.0.1:' + port + base;

export default defineConfig({
  testDir: './tests/browser',
  fullyParallel: false,
  workers: 1,
  retries: 0,
  outputDir: './test-results',
  use: {
    baseURL,
    headless: true,
    locale: 'en-US',
    trace: 'retain-on-failure',
    screenshot: 'only-on-failure'
  },
  projects: [
    {
      name: 'chromium',
      use: {
        browserName: 'chromium',
        channel: 'chrome',
        launchOptions: {
          args: [
            '--use-angle=swiftshader',
            '--enable-unsafe-swiftshader',
            '--ignore-gpu-blocklist'
          ]
        }
      }
    }
  ],
  webServer: {
    command: 'node tests/serve-merged.mjs',
    url: baseURL,
    reuseExistingServer: !process.env.CI,
    env: {
      ...process.env,
      PORT: String(port),
      SITE_BASE_PATH: base
    },
    timeout: 30_000
  }
});
