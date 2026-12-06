// @ts-check
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

/**
 * One sidebar group that lists every page of one folder.
 *
 * @param {string} directory The folder below `src/content/docs/`, the same in every language.
 * @param {string} label The English group label.
 * @param {{ ko: string, ja: string, 'zh-CN': string }} translations The label by language tag.
 */
const group = (directory, label, translations) => ({
  label,
  translations,
  items: [{ autogenerate: { directory } }],
});

/*
 * Every code block renders as a macOS terminal window (SPEC-20261201-docs-content-v4
 * D-2). The Expressive Code `frames` plugin decides the frame in its own
 * `preprocessMetadata` hook, and user plugins run after the core ones
 * (`this.plugins = [...corePlugins, ...config.plugins]` in @expressive-code/core), so
 * appending `frame="terminal"` to the meta here would come too late for the frames
 * plugin; setting the same `props.frame` it sets is the hook-stage-safe form.
 * Mermaid fences are skipped: the pele script replaces them with diagrams.
 */
const terminalFramesPlugin = {
  name: 'moai-terminal-frames',
  hooks: {
    preprocessMetadata: ({ codeBlock }) => {
      if (codeBlock.language === 'mermaid') return;
      // Same read the frames plugin makes, so an explicit `frame=` in a fence meta wins.
      if (codeBlock.metaOptions.getString('frame') !== undefined) return;
      codeBlock.props.frame = 'terminal';
    },
  },
};

/*
 * Draw Mermaid fences with pele in the browser (D-1, user choice: no build-time SVG).
 * A `page` script loads on every page; the script itself listens for `astro:page-load`,
 * which also fires after each Starlight view-transition navigation.
 */
const peleDiagrams = {
  name: 'moai-pele-diagrams',
  hooks: {
    'astro:config:setup': ({ injectScript }) => {
      injectScript('page', 'import "/src/scripts/pele-diagrams.js";');
    },
  },
};

// No `site` value until a domain is chosen, so the build writes no canonical link, no
// `hreflang` and no sitemap (SPEC-20261201-docs-harness-v4 D-2).
export default defineConfig({
  integrations: [
    starlight({
      expressiveCode: { plugins: [terminalFramesPlugin] },
      title: '🗿 MoAI-ADK',
      favicon: '/favicon.png',
      social: [{ icon: 'github', label: 'GitHub', href: 'https://github.com/modu-ai/moai-adk' }],
      customCss: ['./src/styles/moai.css'],
      components: {
        Footer: './src/components/Footer.astro',
        SiteTitle: './src/components/SiteTitle.astro',
        SocialIcons: './src/components/SocialIcons.astro',
        TableOfContents: './src/components/TableOfContents.astro',
      },
      // `src/pages/404.astro` is the not-found page: one file that answers in all four languages.
      disable404Route: true,
      // English lies at the root; `moai docs-sync` expects exactly these translation folders.
      defaultLocale: 'root',
      locales: {
        root: { label: 'English', lang: 'en' },
        ko: { label: '한국어', lang: 'ko' },
        ja: { label: '日本語', lang: 'ja' },
        zh: { label: '简体中文', lang: 'zh-CN' },
      },
      sidebar: [
        group('start', 'Start', { ko: '시작하기', ja: 'はじめに', 'zh-CN': '入门' }),
        group('concepts', 'Concepts', { ko: '개념', ja: 'コンセプト', 'zh-CN': '概念' }),
        group('workflow', 'Workflow', { ko: '작업 흐름', ja: 'ワークフロー', 'zh-CN': '工作流' }),
        group('setup', 'Setup', { ko: '설정', ja: 'セットアップ', 'zh-CN': '设置' }),
        group('help', 'Help', { ko: '문제 해결', ja: 'ヘルプ', 'zh-CN': '帮助' }),
        group('reference', 'Reference', { ko: '레퍼런스', ja: 'リファレンス', 'zh-CN': '参考' }),
      ],
    }),
    peleDiagrams,
  ],
});
