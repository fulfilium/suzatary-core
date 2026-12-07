### Changed

- The browser side of the page framework is the directory `web/src/prosopon/` (the painter, the host, the handlers of the effects that need nothing of the application), which imports only itself and the generated `prosopon.ts` and `viewtree.ts`; `prosopon.ts` is generated from `app/prosopon` with the application's types as parameters, and `pages.ts` instantiates them.
