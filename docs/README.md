# Aura website

The official site is a static Astro project. It deploys to
`https://antwny.github.io/aura/` through the dedicated GitHub Actions workflow.
In repository settings, set **Pages → Build and deployment → Source** to
**GitHub Actions**.

## Local development

```bash
cd docs
npm install
npm run dev
```

Check the production build locally with:

```bash
npm run build
npm run preview
```

Astro writes the static site to `docs/dist/`. Keep the `base: '/aura/'`
configuration in `astro.config.mjs` so media and links resolve on GitHub Pages.
