// 文档中心页面清单：分组、顺序与 slug 的唯一事实源。
// 新增页面时在这里加入 slug，并在各 locale 的 i18n UI 中补齐标题与分组标签。
export const SECTIONS = [
  {
    id: 'start',
    slugs: ['getting-started', 'embedding', 'data-integration', 'examples', 'environment']
  },
  {
    id: 'ai',
    slugs: ['ai-assistants']
  },
  {
    id: 'features',
    slugs: [
      'capabilities', 'charts', 'indicators', 'custom-indicators', 'overlays',
      'axes-and-formatting', 'events', 'markers', 'theming', 'interaction', 'terminal',
      'aggregation'
    ]
  },
  {
    id: 'reference',
    slugs: ['api-view', 'api-config', 'api-types', 'errors']
  },
  {
    id: 'project',
    slugs: ['performance', 'web-demo', 'faq', 'migration', 'local-development']
  }
];

/** 全部页面 slug，按侧栏、上一页/下一页与校验顺序展开。 */
export function allSlugs() {
  return SECTIONS.flatMap((section) => section.slugs);
}
