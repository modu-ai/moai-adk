import { defineCollection } from 'astro:content';
import { z } from 'astro/zod';
import { docsLoader, i18nLoader } from '@astrojs/starlight/loaders';
import { docsSchema, i18nSchema } from '@astrojs/starlight/schema';

export const collections = {
  docs: defineCollection({
    loader: docsLoader(),
    schema: docsSchema({
      extend: z.object({
        // On a translation: the git blob ID of the English source it was made from.
        // `moai docs-stamp` writes it and `moai docs-sync` compares it.
        source_blob: z.string().optional(),
      }),
    }),
  }),
  // Interface strings added to the ones Starlight ships, one file per language tag. The
  // `pagefind.*` keys give the search dialog its messages (SPEC-20261201-docs-harness-v4 D-16).
  i18n: defineCollection({ loader: i18nLoader(), schema: i18nSchema() }),
};
