// Starlight's route middleware: every page's title and share picture (lib/head.mjs).
import { defineRouteMiddleware } from '@astrojs/starlight/route-data';
import { pageHead } from '../lib/head.mjs';

export const onRequest = defineRouteMiddleware((context) => {
  const route = context.locals.starlightRoute;
  route.head = pageHead(route.head, {
    title: route.entry.data.title,
    home: route.id === '' || route.id === 'index',
    site: context.site?.href,
    base: import.meta.env.BASE_URL,
    version: import.meta.env.VESPER_DOCS_VERSION,
  }) as typeof route.head;
});
