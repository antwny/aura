import { defineConfig } from 'astro/config';
import starlight from '@astrojs/starlight';

export default defineConfig({
  site: 'https://antwny.github.io',
  base: '/aura/',
  output: 'static',
  integrations: [
    starlight({
      title: 'Aura',
      description: 'Guía de Aura, el motor de fondos animados para escritorios Linux Wayland.',
      defaultLocale: 'root',
      locales: {
        root: { label: 'Español', lang: 'es' },
        en: { label: 'English', lang: 'en' },
        fr: { label: 'Français', lang: 'fr' },
        'pt-br': { label: 'Português (Brasil)', lang: 'pt-BR' },
      },
      logo: {
        light: './public/assets/img/logo.svg',
        dark: './public/assets/img/logo.svg',
        alt: 'Aura',
      },
      favicon: '/favicon.svg',
      social: [
        { icon: 'external', label: 'Sitio oficial de Aura', href: '/aura/' },
        { icon: 'github', label: 'GitHub', href: 'https://github.com/antwny/aura' },
      ],
      customCss: ['./src/styles/starlight.css'],
      sidebar: [
        { label: 'Empieza aquí', translations: { en: 'Get started', fr: 'Pour commencer', 'pt-BR': 'Primeiros passos' }, items: ['docs/getting-started', 'docs/installation', 'docs/compatibility'] },
        { label: 'Uso diario', translations: { en: 'Daily use', fr: 'Utilisation', 'pt-BR': 'Uso diário' }, items: ['docs/library', 'docs/explore', 'docs/wallpapers', 'docs/displays'] },
        { label: 'Personalización', translations: { en: 'Customization', fr: 'Personnalisation', 'pt-BR': 'Personalização' }, items: ['docs/settings', 'docs/effects'] },
        { label: 'Referencia', translations: { en: 'Reference', fr: 'Référence', 'pt-BR': 'Referência' }, items: ['docs/commands', 'docs/troubleshooting', 'docs/development'] },
      ],
      editLink: {
        baseUrl: 'https://github.com/antwny/aura/edit/main/docs/',
      },
      lastUpdated: true,
      tableOfContents: { minHeadingLevel: 2, maxHeadingLevel: 3 },
    }),
  ],
});
