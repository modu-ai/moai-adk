// @ts-check
import { copyFileSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';
import { siteHead, siteHeadCheck } from './src/lib/site-head.mjs';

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

/*
 * The two installer scripts are served from the site root (`/install.sh`, `/install.ps1`),
 * the addresses the README gives. The source stays in `install/` at the repository root;
 * this hook copies it into the build output and then reads both copies back, so a build
 * whose copy differs from the source by one byte fails instead of publishing it.
 */
const installScripts = {
  name: 'moai-install-scripts',
  hooks: {
    'astro:build:done': ({ dir }) => {
      for (const name of ['install.sh', 'install.ps1']) {
        const source = fileURLToPath(new URL(`../install/${name}`, import.meta.url));
        const target = fileURLToPath(new URL(name, dir));
        copyFileSync(source, target);
        if (!readFileSync(source).equals(readFileSync(target))) {
          throw new Error(`${name} in the build output differs from install/${name}`);
        }
      }
    },
  },
};

// The site lives at the same domain the Go edition used; once it is deployed the old site
// comes down and this one goes up (user decision 2026-12-08, decisions log 70). With `site`
// set, the build writes the canonical links, the `hreflang` alternates and the sitemap.
const SITE = 'https://adk.mo.ai.kr';

/*
 * The analytics IDs, named here and nowhere else (user decisions 2026-12-08, decisions log 105
 * and 106): the GA4 property of mo.ai.kr, where this site is told apart by its host name, and
 * the Meta pixel of mo.ai.kr. The scripts run from the first view, with no consent banner (the
 * user's pick). An empty string leaves every script of that service out of the build.
 */
const ANALYTICS = {
  ga4Id: 'G-PCFV9RBTCZ',
  metaPixelId: '1783122789316445',
};

export default defineConfig({
  site: SITE,
  integrations: [
    starlight({
      expressiveCode: { plugins: [terminalFramesPlugin] },
      title: '🗿 MoAI-ADK',
      favicon: '/favicon.png',
      head: siteHead({ site: SITE, ...ANALYTICS }),
      // The home page of each language also gets its SoftwareApplication JSON-LD block.
      routeMiddleware: './src/routeData.ts',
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
    installScripts,
    siteHeadCheck({ site: SITE, ...ANALYTICS }),
  ],
});
