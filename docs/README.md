# Aura website

The official site and Aura documentation are a static Astro project using
Starlight. The site deploys to `https://antwny.github.io/aura/`; documentation
lives at `https://antwny.github.io/aura/docs/`. Both deploy through the
dedicated GitHub Actions workflow.
In repository settings, set **Pages → Build and deployment → Source** to
**GitHub Actions**.

## Local development

```bash
cd docs
npm install
npm run dev
```

Starlight pages live in `src/content/docs/`. Keep `base: '/aura/'` in
`astro.config.mjs`; local links and assets depend on that GitHub Pages prefix.

Check the production build locally with:

```bash
npm run build
npm run preview
```

Astro writes the static site to `docs/dist/`. Keep the `base: '/aura/'`
configuration in `astro.config.mjs` so media and links resolve on GitHub Pages.
