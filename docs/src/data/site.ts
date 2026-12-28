export const base = import.meta.env.BASE_URL;

export const asset = (path: string) =>
  `${base}${path.replace(/^\/+/, '')}`;

export const product = {
  name: 'Aura',
  version: '2.3',
  license: 'GNU GPL-3.0',
  description:
    'A free, open-source live wallpaper engine for Linux desktops running Wayland.',
} as const;

export const links = {
  repository: 'https://github.com/antwny/aura',
  releases: 'https://github.com/antwny/aura/releases/latest',
  appImage:
    'https://github.com/antwny/aura/releases/download/v2.3.0/Aura-v2.3.0-x86_64.AppImage',
  appImageChecksum:
    'https://github.com/antwny/aura/releases/download/v2.3.0/Aura-v2.3.0-x86_64.AppImage.sha256',
  issues: 'https://github.com/antwny/aura/issues',
  installScript:
    'https://raw.githubusercontent.com/antwny/aura/main/install.sh',
  youtube: 'https://www.youtube.com/@antwny',
  donate:
    'https://www.paypal.com/donate/?business=antwnyab@gmail.com&no_recurring=0&currency_code=USD',
} as const;

export const installCommand =
  'curl -fsSL https://raw.githubusercontent.com/antwny/aura/main/install.sh | bash';

export const downloadInfo = {
  architecture: 'x86_64',
  archive: '.tar.gz',
  requiredSession: 'Wayland',
} as const;

export const featureCopy = {
  wallpapers: {
    lead: 'Choose a still image or a video wallpaper. Aura keeps both in the same library.',
    items: [
      'Filter by live, static or downloaded wallpapers.',
      'Save favorites and rotate them on a schedule.',
    ],
  },
  library: {
    description: 'Browse local wallpapers or open integrated online sources in Explore.',
    sources: 'Wallhaven, Bing Daily, Minimalist and other available catalogues.',
  },
  effects: {
    audio:
      'Aura can use CAVA for audio-reactive wallpapers. The visualizer is optional and depends on the active integration.',
    depth:
      'Depth-map wallpapers shift with pointer movement, including on GNOME 51 with Aura’s Shell component.',
    lyrics:
      'Synced lyrics from LRCLIB follow the track playing in the active MPRIS player and are drawn over the wallpaper on GNOME 51 and on Wayland compositors that support layer-shell (COSMIC, KDE Plasma, Niri and more).',
  },
  colors:
    'Aura reads colors from the active wallpaper and can apply the resulting accent to COSMIC.',
  displays:
    'Choose a wallpaper for each connected display or apply one background across the setup.',
  playback:
    'Fullscreen games, covered desktops and battery behavior can pause playback. The available controls vary by backend.',
} as const;

export const compatibility = [
  { desktop: 'COSMIC', images: 'Supported', videos: 'Supported', backend: 'mpvpaper' },
  { desktop: 'KDE Plasma 6', images: 'Supported', videos: 'Supported', backend: 'Aura Plasma component' },
  { desktop: 'GNOME Shell 51 (Wayland)', images: 'Supported', videos: 'Supported', backend: 'Aura GNOME Shell component' },
  { desktop: 'Niri', images: 'Supported', videos: 'Supported', backend: 'mpvpaper' },
  { desktop: 'Hyprland', images: 'Supported', videos: 'Supported', backend: 'mpvpaper' },
  { desktop: 'Sway', images: 'Supported', videos: 'Supported', backend: 'mpvpaper' },
] as const;

export const compatibilityNotes = [
  'GNOME 51 video playback uses host GJS, GTK 4, GStreamer and compatible codecs.',
  'KDE Plasma 6 video playback uses the system Qt Multimedia and compatible FFmpeg plugins.',
  'Other compatible Wayland layer-shell compositors may use mpvpaper; support is not guaranteed.',
] as const;

export const commands = [
  { command: 'aura switcher', description: 'Open the wallpaper switcher.' },
  { command: 'aura next', description: 'Apply the next wallpaper.' },
  { command: 'aura prev', description: 'Apply the previous wallpaper.' },
  { command: 'aura toggle-pause', description: 'Pause or resume playback.' },
  { command: 'aura apply /path/to/wallpaper.mp4', description: 'Apply a local wallpaper.' },
  { command: 'aura stop', description: 'Stop wallpaper playback.' },
  { command: 'aura status', description: 'Show Aura playback status.' },
  { command: 'aura check-update', description: 'Check for an available update.' },
  { command: 'aura update', description: 'Install an available update.' },
  { command: 'aura uninstall', description: 'Remove Aura; --purge also deletes settings and cache.' },
  { command: 'aura --help', description: 'List available commands.' },
] as const;
