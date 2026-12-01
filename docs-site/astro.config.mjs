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

// No `site` value until a domain is chosen, so the build writes no canonical link, no
// `hreflang` and no sitemap (SPEC-20261201-docs-harness-v4 D-2).
export default defineConfig({
  integrations: [
    starlight({
      title: 'MoAI ADK',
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
  ],
});
