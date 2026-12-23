// activates youtube unhook css flags, redirects /shorts/*, and kills autoplay.

const DEFAULT_UNHOOK = {
  home: true,
  sidebar: true,
  shorts: true,
  comments: true,
  endscreens: true,
  autoplay: true,
  notifications: true,
  redirectShortsToWatch: false
};

let currentLocked = true;
let currentUnhook = { ...DEFAULT_UNHOOK };

function applyFlags() {
  const root = document.documentElement;
  if (!root) return;

  if (!currentLocked) {
    root.removeAttribute("data-sb-unhook");
    return;
  }

  root.setAttribute("data-sb-unhook", "on");
  root.setAttribute("data-sb-hide-home", currentUnhook.home ? "1" : "0");
  root.setAttribute("data-sb-hide-sidebar", currentUnhook.sidebar ? "1" : "0");
  root.setAttribute("data-sb-hide-shorts", currentUnhook.shorts ? "1" : "0");
  root.setAttribute("data-sb-hide-comments", currentUnhook.comments ? "1" : "0");
  root.setAttribute("data-sb-hide-endscreens", currentUnhook.endscreens ? "1" : "0");
  root.setAttribute("data-sb-hide-autoplay", currentUnhook.autoplay ? "1" : "0");
  root.setAttribute("data-sb-hide-notifications", currentUnhook.notifications ? "1" : "0");
}

function handleShortsRedirect() {
  if (!currentLocked || !currentUnhook.shorts) return;
  const match = location.pathname.match(/^\/shorts\/([a-zA-Z0-9_-]+)/);
  if (!match) return;

  if (currentUnhook.redirectShortsToWatch) {
    location.replace(`https://www.youtube.com/watch?v=${match[1]}`);
  } else {
    const blockedUrl = chrome.runtime.getURL(
      `pages/blocked.html?url=${encodeURIComponent(location.href)}&reason=shorts`
    );
    location.replace(blockedUrl);
  }
}

function disableAutoplay() {
  if (!currentLocked || !currentUnhook.autoplay) return;
  const btn = document.querySelector('.ytp-autonav-toggle-button[aria-checked="true"]');
  if (btn) btn.click();
}

function syncFromBackground() {
  chrome.runtime.sendMessage({ type: "get_state" }, (res) => {
    if (chrome.runtime.lastError || !res) return;
    currentLocked = Boolean(res.locked);
    currentUnhook = { ...DEFAULT_UNHOOK, ...(res.unhook || {}) };
    applyFlags();
    handleShortsRedirect();
    disableAutoplay();
  });
}

// fail-closed defaults immediately at document_start to avoid feed flicker
applyFlags();
handleShortsRedirect();

syncFromBackground();

chrome.runtime.onMessage.addListener((msg) => {
  if (msg && msg.type === "state_updated" && msg.state) {
    currentLocked = Boolean(msg.state.locked);
    currentUnhook = { ...DEFAULT_UNHOOK, ...(msg.state.unhook || {}) };
    applyFlags();
    handleShortsRedirect();
    disableAutoplay();
  }
});

// handle youtube spa navigation
window.addEventListener("yt-navigate-finish", () => {
  applyFlags();
  handleShortsRedirect();
  disableAutoplay();
});
window.addEventListener("popstate", () => {
  handleShortsRedirect();
});

const observer = new MutationObserver(() => {
  if (currentLocked && currentUnhook.autoplay) {
    disableAutoplay();
  }
});
document.addEventListener("DOMContentLoaded", () => {
  applyFlags();
  handleShortsRedirect();
  disableAutoplay();
  if (document.body) {
    observer.observe(document.body, { childList: true, subtree: true });
  }
});
