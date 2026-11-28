// Brawzer – blocage des pubs YouTube.
// Injecté au début du chargement de chaque page YouTube, puis à chaque changement d'URL
// (YouTube est une application à page unique). Le script est idempotent.
(() => {
  'use strict';
  if (window.__brawzerYouTube) return;
  window.__brawzerYouTube = true;

  // 1. Retirer les pubs des réponses du lecteur avant que YouTube ne les lise.
  const AD_KEYS = ['adPlacements', 'adSlots', 'playerAds', 'adBreakHeartbeatParams'];
  const prune = (obj) => {
    if (!obj || typeof obj !== 'object') return obj;
    for (const key of AD_KEYS) if (key in obj) delete obj[key];
    const pr = obj.playerResponse;
    if (pr && typeof pr === 'object') for (const key of AD_KEYS) if (key in pr) delete pr[key];
    // Fenêtre « les bloqueurs de pubs ne sont pas autorisés ».
    const aux = obj.auxiliaryUi && obj.auxiliaryUi.messageRenderers;
    if (aux && aux.enforcementMessageViewModel) delete aux.enforcementMessageViewModel;
    if (Array.isArray(obj)) obj.forEach(prune);
    return obj;
  };

  const parse = JSON.parse;
  JSON.parse = function (...args) { return prune(parse.apply(this, args)); };

  // Requêtes du lecteur faites après l'injection (changement de vidéo sans rechargement) : on les nettoie aussi.
  const nativeFetch = window.fetch;
  window.fetch = async function (...args) {
    const response = await nativeFetch.apply(this, args);
    try {
      const url = String((args[0] && args[0].url) || args[0]);
      if (url.includes('/youtubei/v1/player') || url.includes('/youtubei/v1/next') || url.includes('/get_watch')) {
        const data = prune(await response.clone().json());
        return new Response(JSON.stringify(data), { status: response.status, statusText: response.statusText, headers: response.headers });
      }
    } catch (_) { /* pas du JSON : on rend la réponse telle quelle */ }
    return response;
  };

  const json = Response.prototype.json;
  Response.prototype.json = function (...args) { return json.apply(this, args).then(prune); };

  for (const name of ['ytInitialPlayerResponse', 'ytInitialData']) {
    let value = prune(window[name]);
    try {
      Object.defineProperty(window, name, {
        configurable: true,
        get: () => value,
        set: (v) => { value = prune(v); },
      });
    } catch (_) { /* déjà verrouillé par la page */ }
  }

  // 2. Masquer les emplacements publicitaires du site.
  const css = `
    ytd-ad-slot-renderer, ytd-in-feed-ad-layout-renderer, ytd-promoted-sparkles-web-renderer,
    ytd-promoted-video-renderer, ytd-display-ad-renderer, ytd-banner-promo-renderer,
    ytd-statement-banner-renderer, ytd-player-legacy-desktop-watch-ads-renderer,
    ytd-enforcement-message-view-model, #player-ads, #masthead-ad, .ytd-merch-shelf-renderer,
    ytm-promoted-sparkles-web-renderer, ytm-companion-ad-renderer, ad-slot-renderer,
    .ytp-ad-overlay-container, .ytp-ad-message-container { display: none !important; }`;
  const addStyle = () => {
    if (document.getElementById('brawzer-yt-style')) return;
    const style = document.createElement('style');
    style.id = 'brawzer-yt-style';
    style.textContent = css;
    (document.head || document.documentElement).appendChild(style);
  };
  addStyle();
  document.addEventListener('DOMContentLoaded', addStyle);

  // 3. Filet de sécurité : si une pub passe quand même, la sauter.
  const skip = () => {
    const player = document.querySelector('#movie_player, .html5-video-player');
    if (!player || !player.classList.contains('ad-showing')) return;
    const video = player.querySelector('video');
    if (video && Number.isFinite(video.duration)) {
      video.muted = true;
      video.playbackRate = 16;
      video.currentTime = video.duration;
      video.play && video.play().catch(() => {});
    }
    for (const b of document.querySelectorAll('.ytp-ad-skip-button, .ytp-ad-skip-button-modern, .ytp-skip-ad-button, .ytp-ad-skip-button-container button')) b.click();
    document.querySelectorAll('.ytp-ad-overlay-close-button, .ytp-ad-text-overlay').forEach((e) => e.remove());
  };
  new MutationObserver(skip).observe(document.documentElement, { subtree: true, attributes: true, attributeFilter: ['class'] });
  setInterval(skip, 150);
})();
