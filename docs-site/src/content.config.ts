import { defineCollection } from 'astro:content';
import { z } from 'astro/zod';
import { docsLoader } from '@astrojs/starlight/loaders';
import { docsSchema } from '@astrojs/starlight/schema';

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
};
