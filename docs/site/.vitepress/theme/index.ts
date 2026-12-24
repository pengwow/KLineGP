import DefaultTheme from 'vitepress/theme-without-fonts';
import Layout from './Layout.vue';
import './styles/tokens.css';
import './styles/site.css';
import './styles/home.css';
import './styles/terminal.css';

export default {
  ...DefaultTheme,
  Layout,
};
