import DefaultTheme from 'vitepress/theme-without-fonts';
import type { Theme } from 'vitepress';
import Layout from './Layout.vue';
import './styles/tokens.css';
import './styles/site.css';
import './styles/home.css';
import './styles/terminal.css';

declare global {
  interface Window {
    goatcounter?: {
      count?: (v: { path?: string; title?: string; event?: boolean }) => void;
    };
  }
}

export default {
  extends: DefaultTheme,
  Layout,
  enhanceApp({ router }) {
    // 首次载入由 count.js 自动上报，这里跳过，避免同一页记两次。
    // 不用已废弃的 Theme.setup：它在 VitePress 1.6 的首次 router.go() 之后才执行，
    // 会错过首次路由，导致 first 标志把第一次真实 SPA 跳转也跳过。
    let first = true;

    // 保留可能已存在的处理器，避免覆盖别处的逻辑。
    const prev = router.onAfterRouteChange;
    router.onAfterRouteChange = (to) => {
      prev?.(to);
      if (first) {
        first = false;
        return;
      }
      window.goatcounter?.count?.({
        // to 是 router 内部路径、不含 base；location.pathname 与 count.js 自动上报口径一致。
        path: location.pathname,
        title: document.title,
        event: false,
      });
    };
  },
} satisfies Theme;
