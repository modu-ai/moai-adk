// What every page carries in `<head>` beyond what Starlight writes by itself, and the check of
// the built site that holds it there. The analytics IDs are not here: `astro.config.mjs` is the
// one place that names them and passes them in.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

/** Files that must lie at the root of the built site. */
const ROOT_FILES = [
  'llms.txt',
  'robots.txt',
  'sitemap-index.xml',
  'manifest.json',
  'og.jpg',
  'apple-touch-icon.png',
  'favicon-16x16.png',
  'favicon-32x32.png',
  'icon-192.png',
];

/**
 * An ID goes into inline script text, so only the shape each service issues is taken. An empty
 * string means the service is off.
 */
const checkIds = ({ ga4Id, metaPixelId }) => {
  if (ga4Id !== '' && !/^G-[A-Z0-9]+$/.test(ga4Id)) {
    throw new Error(`not a GA4 measurement ID: ${JSON.stringify(ga4Id)}`);
  }
  if (metaPixelId !== '' && !/^[0-9]+$/.test(metaPixelId)) {
    throw new Error(`not a Meta pixel ID: ${JSON.stringify(metaPixelId)}`);
  }
};

const meta = (key, name, content) => ({ tag: 'meta', attrs: { [key]: name, content } });
const link = (attrs) => ({ tag: 'link', attrs });

/** The gtag.js snippet, as Google gives it for a page that loads it directly. */
const ga4Scripts = (id) => [
  {
    tag: 'script',
    attrs: { async: true, src: `https://www.googletagmanager.com/gtag/js?id=${id}` },
  },
  {
    tag: 'script',
    content: `window.dataLayer = window.dataLayer || [];
function gtag(){dataLayer.push(arguments);}
gtag('js', new Date());
gtag('config', '${id}');`,
  },
];

/*
 * The Meta pixel base code. Its `<noscript><img>` fallback is left out: an `img` inside a head
 * `noscript` is not valid HTML, and a reader without scripts would end the head there.
 */
const metaPixelScripts = (id) => [
  {
    tag: 'script',
    content: `!function(f,b,e,v,n,t,s){if(f.fbq)return;n=f.fbq=function(){n.callMethod?
n.callMethod.apply(n,arguments):n.queue.push(arguments)};if(!f._fbq)f._fbq=n;
n.push=n;n.loaded=!0;n.version='2.0';n.queue=[];t=b.createElement(e);t.async=!0;
t.src=v;s=b.getElementsByTagName(e)[0];s.parentNode.insertBefore(t,s)}(window,
document,'script','https://connect.facebook.net/en_US/fbevents.js');
fbq('init', '${id}');
fbq('track', 'PageView');`,
  },
];

/**
 * The `head` entries of the Starlight config: the share card image, the icons, the manifest and,
 * for each analytics ID that is not empty, its scripts.
 *
 * @param {{ site: string, ga4Id: string, metaPixelId: string }} options
 */
export const siteHead = ({ site, ga4Id, metaPixelId }) => {
  checkIds({ ga4Id, metaPixelId });
  const image = new URL('/og.jpg', site).href;
  return [
    meta('property', 'og:image', image),
    meta('property', 'og:image:width', '1200'),
    meta('property', 'og:image:height', '630'),
    meta('property', 'og:image:alt', 'MoAI-ADK, Agentic Development Kit'),
    meta('name', 'twitter:image', image),
    link({ rel: 'apple-touch-icon', sizes: '180x180', href: '/apple-touch-icon.png' }),
    link({ rel: 'icon', type: 'image/png', sizes: '32x32', href: '/favicon-32x32.png' }),
    link({ rel: 'icon', type: 'image/png', sizes: '16x16', href: '/favicon-16x16.png' }),
    link({ rel: 'manifest', href: '/manifest.json' }),
    ...(ga4Id ? ga4Scripts(ga4Id) : []),
    ...(metaPixelId ? metaPixelScripts(metaPixelId) : []),
  ];
};

/** The four home pages: the root (English) and one folder for each other language. */
export const HOME_PATHS = ['/', '/ko/', '/ja/', '/zh/'];

/** The file of a home page in the build output: `/` is `index.html`, `/ko/` is `ko/index.html`. */
const homeFile = (path) => (path === '/' ? 'index.html' : `${path.slice(1)}index.html`);

/** The words the title and description of each home page carry, for a search. */
const HOME_TERMS = ['Claude Code', 'Agentic Development Kit', 'Rust'];

/** The `hreflang` values every home page lists: each language and the default. */
const HOME_ALTERNATES = ['en', 'ko', 'ja', 'zh-CN', 'x-default'];

const RELEASES_URL = 'https://github.com/modu-ai/moai-adk/releases';

/**
 * The `SoftwareApplication` data of a home page (schema.org), the facts a search result can
 * show. `version` is the newest published release's version as `repoInfo()` reads it
 * (`v4.2650.0`) or `null` when it could not be read; the `softwareVersion` line is then left
 * out, never guessed.
 *
 * @param {{ site: string, path: string, lang: string, description: string, version: string | null, releaseHref: string | null }} page
 */
export const softwareApplication = ({ site, path, lang, description, version, releaseHref }) => ({
  '@context': 'https://schema.org',
  '@type': 'SoftwareApplication',
  name: 'MoAI-ADK',
  description,
  applicationCategory: 'DeveloperApplication',
  operatingSystem: 'macOS, Linux, Windows',
  url: new URL(path, site).href,
  downloadUrl: releaseHref ?? RELEASES_URL,
  inLanguage: lang,
  ...(version ? { softwareVersion: version.replace(/^v/, '') } : {}),
});

/**
 * The head entry that carries `data` as JSON-LD. A `<` in the text is written as `<`, so no
 * value can end the script element early.
 */
export const jsonLdHead = (data) => ({
  tag: 'script',
  attrs: { type: 'application/ld+json' },
  content: JSON.stringify(data).replaceAll('<', '\\u003c'),
});

/** Every `.html` file below `folder`, as paths relative to it. */
const htmlFiles = (folder) =>
  readdirSync(folder, { recursive: true, encoding: 'utf8' }).filter((path) =>
    path.endsWith('.html'),
  );

/**
 * What each home page of the built site must hold for a search engine: the search terms in its
 * title and description, one `SoftwareApplication` JSON-LD block that names the page's own
 * address, and an `hreflang` alternate for every language and the default.
 *
 * @param {string} folder The build output folder.
 * @param {string} site The site's address.
 */
const homeProblems = (folder, site) => {
  const problems = [];
  for (const path of HOME_PATHS) {
    const file = homeFile(path);
    if (!existsSync(`${folder}/${file}`)) {
      problems.push(`${file} is not in the build output`);
      continue;
    }
    const html = readFileSync(`${folder}/${file}`, 'utf8');
    const title = /<title>([^<]*)<\/title>/.exec(html)?.[1] ?? '';
    const description = /<meta name="description" content="([^"]*)"/.exec(html)?.[1] ?? '';
    const words = `${title} ${description}`.toLowerCase();
    for (const term of HOME_TERMS) {
      if (!words.includes(term.toLowerCase())) {
        problems.push(`${file} has no "${term}" in its title or description`);
      }
    }
    for (const hreflang of HOME_ALTERNATES) {
      if (!html.includes(`hreflang="${hreflang}"`)) {
        problems.push(`${file} has no hreflang="${hreflang}" alternate`);
      }
    }
    const blocks = [
      ...html.matchAll(/<script type="application\/ld\+json">([\s\S]*?)<\/script>/g),
    ];
    if (blocks.length !== 1) {
      problems.push(`${file} has ${blocks.length} JSON-LD blocks, not one`);
      continue;
    }
    let data;
    try {
      data = JSON.parse(blocks[0][1]);
    } catch {
      problems.push(`${file} has a JSON-LD block that is not JSON`);
      continue;
    }
    const expected = {
      '@context': 'https://schema.org',
      '@type': 'SoftwareApplication',
      name: 'MoAI-ADK',
      applicationCategory: 'DeveloperApplication',
      operatingSystem: 'macOS, Linux, Windows',
      url: new URL(path, site).href,
    };
    for (const [key, want] of Object.entries(expected)) {
      if (data[key] !== want) {
        problems.push(`${file} JSON-LD ${key} is ${JSON.stringify(data[key])}, not ${JSON.stringify(want)}`);
      }
    }
    if (typeof data.description !== 'string' || data.description.length === 0) {
      problems.push(`${file} JSON-LD has no description`);
    }
    if (typeof data.downloadUrl !== 'string' || !data.downloadUrl.startsWith('https://github.com/modu-ai/moai-adk')) {
      problems.push(`${file} JSON-LD downloadUrl is ${JSON.stringify(data.downloadUrl)}`);
    }
    if ('softwareVersion' in data && !/^\d+\.\d{4}\.\d+$/.test(String(data.softwareVersion))) {
      problems.push(`${file} JSON-LD softwareVersion is ${JSON.stringify(data.softwareVersion)}`);
    }
  }
  return problems;
};

/**
 * Reads the built site back and returns one line for each thing that is missing or should not be
 * there. An empty list means the site is right.
 *
 * @param {string} folder The build output folder.
 * @param {{ site: string, ga4Id: string, metaPixelId: string }} options
 */
const problemsIn = (folder, { site, ga4Id, metaPixelId }) => {
  const problems = ROOT_FILES.filter((name) => !existsSync(`${folder}/${name}`)).map(
    (name) => `${name} is not in the build output`,
  );
  const wanted = [
    'property="og:image"',
    'name="twitter:image"',
    'rel="apple-touch-icon"',
    'rel="manifest"',
    'href="/favicon-32x32.png"',
    'href="/favicon-16x16.png"',
  ];
  // For each service: what a page must hold when its ID is set, and what no page may hold when
  // the ID is empty.
  const services = [
    {
      name: 'GA4',
      id: ga4Id,
      present: [`googletagmanager.com/gtag/js?id=${ga4Id}`, `gtag('config', '${ga4Id}')`],
      absent: ['googletagmanager.com', "gtag('"],
    },
    {
      name: 'Meta pixel',
      id: metaPixelId,
      present: ['connect.facebook.net/en_US/fbevents.js', `fbq('init', '${metaPixelId}')`],
      absent: ['connect.facebook.net', "fbq('"],
    },
  ];
  const pages = htmlFiles(folder);
  if (pages.length === 0) problems.push('the build output has no HTML page');
  for (const page of pages) {
    const html = readFileSync(`${folder}/${page}`, 'utf8');
    for (const text of wanted) {
      if (!html.includes(text)) problems.push(`${page} has no ${text}`);
    }
    for (const { name, id, present, absent } of services) {
      if (id) {
        for (const text of present) {
          if (!html.includes(text)) problems.push(`${page} has no ${name} script (${text})`);
        }
      } else {
        for (const text of absent) {
          if (html.includes(text)) problems.push(`${page} loads ${name} with no ID (${text})`);
        }
      }
    }
  }
  problems.push(...homeProblems(folder, site));
  // `llms.txt` is written by hand, so a link in it to a page that is gone fails the build.
  if (existsSync(`${folder}/llms.txt`)) {
    const text = readFileSync(`${folder}/llms.txt`, 'utf8');
    for (const [, url] of text.matchAll(/\]\((https:\/\/[^)\s]+)\)/g)) {
      if (!url.startsWith(`${site}/`)) continue;
      const path = new URL(url).pathname.replace(/\/$/, '');
      if (!existsSync(`${folder}${path}/index.html`)) {
        problems.push(`llms.txt links to ${url}, which is not a built page`);
      }
    }
  }
  return problems;
};

/**
 * Fails the build when the built site does not carry what [`siteHead`] and `public/` promise.
 *
 * @param {{ site: string, ga4Id: string, metaPixelId: string }} options
 */
export const siteHeadCheck = (options) => ({
  name: 'moai-site-head-check',
  hooks: {
    'astro:build:done': ({ dir, logger }) => {
      const problems = problemsIn(fileURLToPath(dir).replace(/[/\\]$/, ''), options);
      if (problems.length > 0) {
        const shown = problems.slice(0, 20).join('\n  ');
        throw new Error(`the built site fails ${problems.length} head checks:\n  ${shown}`);
      }
      logger.info('head tags, root files and analytics scripts checked');
    },
  },
});
