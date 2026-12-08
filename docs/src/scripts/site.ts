function setupNavigation() {
  const nav = document.querySelector<HTMLElement>('[data-site-nav]');
  const menuButton = document.querySelector<HTMLButtonElement>('[data-menu-toggle]');
  const menu = document.querySelector<HTMLElement>('[data-menu]');

  const closeMenu = () => {
    if (!menuButton || !menu) return;
    menuButton.setAttribute('aria-expanded', 'false');
    menuButton.setAttribute('aria-label', 'Open navigation');
    menu.removeAttribute('data-open');
    document.body.removeAttribute('data-menu-open');
  };

  menuButton?.addEventListener('click', () => {
    if (!menuButton || !menu) return;
    const isOpen = menuButton.getAttribute('aria-expanded') === 'true';
    menuButton.setAttribute('aria-expanded', String(!isOpen));
    menuButton.setAttribute('aria-label', isOpen ? 'Open navigation' : 'Close navigation');
    menu.toggleAttribute('data-open', !isOpen);
    document.body.toggleAttribute('data-menu-open', !isOpen);
  });

  menu?.querySelectorAll('a').forEach((link) => link.addEventListener('click', closeMenu));
  window.addEventListener('resize', () => {
    if (window.innerWidth > 767) closeMenu();
  });
  document.addEventListener('keydown', (event) => {
    if (event.key === 'Escape' && menuButton?.getAttribute('aria-expanded') === 'true') {
      closeMenu();
      menuButton.focus();
    }
  });

  const updateNav = () => nav?.toggleAttribute('data-scrolled', window.scrollY > 12);
  updateNav();
  window.addEventListener('scroll', updateNav, { passive: true });
}

function setupHud() {
  const video = document.querySelector<HTMLVideoElement>('[data-hud-video]');
  const modes = Array.from(document.querySelectorAll<HTMLButtonElement>('[data-hud-mode]'));
  const status = document.querySelector<HTMLElement>('[data-hud-status]');
  if (!video || modes.length === 0) return;

  let metadataReady = video.readyState >= HTMLMediaElement.HAVE_METADATA;
  let pendingSeek: number | null = null;

  const playPreview = () => {
    void video.play().then(
      () => {
        if (status) status.textContent = '';
      },
      () => {
        if (status) status.textContent = 'The preview is ready. Press Play to start it.';
      },
    );
  };

  video.addEventListener('loadedmetadata', () => {
    metadataReady = true;
    if (pendingSeek === null) return;
    video.currentTime = pendingSeek;
    pendingSeek = null;
    playPreview();
  });
  video.addEventListener('error', () => {
    if (status) status.textContent = 'The recording could not be loaded.';
  });

  modes.forEach((button) => {
    button.addEventListener('click', () => {
      const start = Number(button.dataset.hudMode);
      if (!Number.isFinite(start)) return;

      modes.forEach((mode) => {
        const isCurrent = mode === button;
        mode.classList.toggle('is-active', isCurrent);
        mode.setAttribute('aria-pressed', String(isCurrent));
      });

      if (!metadataReady) {
        pendingSeek = start;
        video.load();
        return;
      }
      video.currentTime = start;
      playPreview();
    });
  });
}

function setupCopyButtons() {
  const copyText = async (text: string, status: HTMLElement | null) => {
    if (!status) return;
    try {
      await navigator.clipboard.writeText(text);
      status.textContent = 'Copied to clipboard.';
    } catch {
      status.textContent = 'Clipboard access is unavailable. Select the command and copy it manually.';
    }
  };

  document.querySelectorAll<HTMLButtonElement>('[data-copy]').forEach((button) => {
    button.addEventListener('click', () => {
      const container = button.closest('.install__primary');
      const text = container?.querySelector('[data-copy-text]')?.textContent?.trim() ?? '';
      const status = container?.querySelector<HTMLElement>('[data-copy-status]') ?? null;
      void copyText(text, status);
    });
  });

  document.querySelectorAll<HTMLButtonElement>('[data-copy-command]').forEach((button) => {
    button.addEventListener('click', () => {
      const status = document.querySelector<HTMLElement>('[data-command-status]');
      void copyText(button.dataset.copyCommand ?? '', status);
    });
  });
}

function pauseOffscreenVideos() {
  const videos = document.querySelectorAll<HTMLVideoElement>('video');
  if (!('IntersectionObserver' in window)) return;

  const observer = new IntersectionObserver((entries) => {
    entries.forEach((entry) => {
      if (!entry.isIntersecting) (entry.target as HTMLVideoElement).pause();
    });
  });
  videos.forEach((video) => observer.observe(video));

  document.addEventListener('visibilitychange', () => {
    if (document.hidden) videos.forEach((video) => video.pause());
  });
}

setupNavigation();
setupHud();
setupCopyButtons();
pauseOffscreenVideos();
