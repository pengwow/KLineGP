import { expect } from '@playwright/test';

export async function openLanguageMenu(page) {
  const switcher = page.locator('.dt-lang-switch');
  await expect(switcher).toBeVisible();
  const isOpen = await switcher.evaluate((element) => element.hasAttribute('open'));
  if (!isOpen) await switcher.locator('summary').click();
  await expect(switcher).toHaveAttribute('open', '');
  return switcher;
}

export async function switchLanguage(page, code) {
  const switcher = await openLanguageMenu(page);
  await switcher.locator('a[data-locale="' + code + '"]').click();
}
