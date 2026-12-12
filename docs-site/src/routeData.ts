// Starlight route middleware: the home page of each language carries one `SoftwareApplication`
// JSON-LD block in its `<head>`, so a search engine can name MoAI-ADK, its category, systems and
// download. The version is the newest published `moai-adk-v` release the build can read
// (`repoInfo`, the same read the site header uses); when GitHub does not answer, the block has no
// `softwareVersion` and points at the releases page.
import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { repoInfo } from './lib/repo-info';
import { HOME_PATHS, jsonLdHead, softwareApplication } from './lib/site-head.mjs';

export const onRequest = defineRouteMiddleware(async (context) => {
  const route = context.locals.starlightRoute;
  const path = context.url.pathname;
  if (!HOME_PATHS.includes(path)) return;
  const info = await repoInfo();
  route.head.push(
    jsonLdHead(
      softwareApplication({
        site: String(context.site),
        path,
        lang: route.lang,
        description: route.entry.data.description ?? '',
        version: info.tag,
        releaseHref: info.tag ? info.releaseHref : null,
      }),
    ),
  );
});
