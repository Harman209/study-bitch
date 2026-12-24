import { evaluateUrl, normalizeKeywords, normalizeList } from "./lib/matcher.js";

const NATIVE_HOST = "com.study_bitch.host";
const POLL_ALARM = "study_bitch_poll";

const DEFAULT_STATE = {
  locked: false,
  mode: "blocklist",
  tabAction: "redirect",
  unlockedUntil: null,
  sessionLockUntil: null,
  schedule: {
    enabled: false,
    days: [1, 2, 3, 4, 5, 6],
    start_min: 960,
    end_min: 1320
  },
  blocklist: [],
  allowlist: [],
  keywords: [],
  unhook: {
    home: true,
    sidebar: true,
    shorts: true,
    comments: true,
    endscreens: true,
    autoplay: true,
    notifications: true,
    redirectShortsToWatch: false
  },
  daemonConnected: false
};

let state = { ...DEFAULT_STATE };

async function loadDefaults() {
  try {
    const res = await fetch(chrome.runtime.getURL("rules/default-blocklist.json"));
    const data = await res.json();
    DEFAULT_STATE.blocklist = normalizeList(data.blocklist);
    DEFAULT_STATE.allowlist = normalizeList(data.allowlist);
    DEFAULT_STATE.keywords = normalizeKeywords(data.keywords);
  } catch {
    // ignore
  }
}

async function loadCachedState() {
  const saved = await chrome.storage.local.get("sb_state");
  if (saved && saved.sb_state) {
    state = {
      ...DEFAULT_STATE,
      ...saved.sb_state,
      unhook: { ...DEFAULT_STATE.unhook, ...(saved.sb_state.unhook || {}) },
      daemonConnected: false
    };
  } else {
    state = { ...DEFAULT_STATE };
  }
}

async function saveCachedState() {
  await chrome.storage.local.set({ sb_state: state });
}

function sendNative(payload) {
  return new Promise((resolve) => {
    try {
      chrome.runtime.sendNativeMessage(NATIVE_HOST, payload, (response) => {
        if (chrome.runtime.lastError || !response) {
          resolve({ ok: false, error: chrome.runtime.lastError?.message || "daemon unreachable" });
          return;
        }
        resolve(response);
      });
    } catch (err) {
      resolve({ ok: false, error: String(err) });
    }
  });
}

function blockedPageUrl(targetUrl, reason, matched) {
  const params = new URLSearchParams();
  params.set("url", targetUrl);
  if (reason) params.set("reason", reason);
  if (matched) params.set("matched", matched);
  return chrome.runtime.getURL(`pages/blocked.html?${params.toString()}`);
}

async function syncDnrRules() {
  const existing = await chrome.declarativeNetRequest.getDynamicRules();
  const removeRuleIds = existing.map((r) => r.id);
  const addRules = [];

  if (state.locked) {
    const blocklist = normalizeList(state.blocklist);
    const allowlist = normalizeList(state.allowlist);
    let id = 1;

    if (state.mode === "allowlist") {
      // block all http(s) main frames except allowlist entries and extension pages
      addRules.push({
        id: id++,
        priority: 1,
        action: { type: "block" },
        condition: {
          urlFilter: "|http",
          resourceTypes: ["main_frame"]
        }
      });

      for (const entry of allowlist) {
        if (entry.includes("/")) continue;
        addRules.push({
          id: id++,
          priority: 2,
          action: { type: "allow" },
          condition: {
            urlFilter: `||${entry}`,
            resourceTypes: ["main_frame"]
          }
        });
      }
    }

    for (const entry of blocklist) {
      const urlFilter = entry.includes("/") ? `*://${entry}*` : `||${entry}`;
      addRules.push({
        id: id++,
        priority: 3,
        action: {
          type: "redirect",
          redirect: { extensionPath: `/pages/blocked.html?reason=blocklist&matched=${encodeURIComponent(entry)}` }
        },
        condition: {
          urlFilter,
          resourceTypes: ["main_frame"]
        }
      });
    }
  }

  await chrome.declarativeNetRequest.updateDynamicRules({ removeRuleIds, addRules });
}

async function sweepTabs() {
  if (!state.locked) return;
  const tabs = await chrome.tabs.query({});
  const selfPrefix = chrome.runtime.getURL("");

  for (const tab of tabs) {
    if (!tab.id || !tab.url) continue;
    if (tab.url.startsWith(selfPrefix)) continue;

    const verdict = evaluateUrl(tab.url, state, tab.title || "");
    if (!verdict.blocked) continue;

    if (state.tabAction === "close") {
      chrome.tabs.remove(tab.id).catch(() => {});
    } else {
      chrome.tabs.update(tab.id, {
        url: blockedPageUrl(tab.url, verdict.reason, verdict.matched)
      }).catch(() => {});
    }
  }
}

async function broadcastToYoutube() {
  const tabs = await chrome.tabs.query({ url: ["*://*.youtube.com/*", "*://youtube.com/*"] });
  for (const tab of tabs) {
    if (!tab.id) continue;
    chrome.tabs.sendMessage(tab.id, { type: "state_updated", state }).catch(() => {});
  }
}

async function applyRemoteState(remote) {
  state = {
    ...state,
    locked: Boolean(remote.locked),
    mode: remote.mode === "allowlist" ? "allowlist" : "blocklist",
    tabAction: remote.tab_action === "close" ? "close" : "redirect",
    unlockedUntil: remote.unlocked_until ?? null,
    sessionLockUntil: remote.session_lock_until ?? null,
    schedule: remote.schedule ? { ...DEFAULT_STATE.schedule, ...remote.schedule } : state.schedule,
    blocklist: Array.isArray(remote.blocklist) ? normalizeList(remote.blocklist) : state.blocklist,
    allowlist: Array.isArray(remote.allowlist) ? normalizeList(remote.allowlist) : state.allowlist,
    keywords: Array.isArray(remote.keywords) ? normalizeKeywords(remote.keywords) : state.keywords,
    unhook: remote.unhook ? { ...DEFAULT_STATE.unhook, ...remote.unhook } : state.unhook,
    sealed: remote.sealed ?? state.sealed,
    daemonConnected: true
  };
  await saveCachedState();
  await syncDnrRules();
  await sweepTabs();
  await broadcastToYoutube();
}

async function syncWithDaemon() {
  const res = await sendNative({ action: "get_status" });
  if (res.ok && res.state) {
    await applyRemoteState(res.state);
  } else {
    state.daemonConnected = false;
    await syncDnrRules();
    await sweepTabs();
  }
  return state;
}

async function init() {
  await loadDefaults();
  await loadCachedState();
  await syncDnrRules();
  await syncWithDaemon();
  chrome.alarms.create(POLL_ALARM, { periodInMinutes: 0.25 });
}

chrome.runtime.onInstalled.addListener(async (details) => {
  await init();
  if (details.reason === "install") {
    const saved = await chrome.storage.local.get("sb_onboarded");
    if (!saved || !saved.sb_onboarded) {
      chrome.tabs.create({ url: chrome.runtime.getURL("pages/onboarding.html") }).catch(() => {});
    }
  }
});

chrome.runtime.onStartup.addListener(() => {
  init();
});

chrome.alarms.onAlarm.addListener((alarm) => {
  if (alarm.name === POLL_ALARM) {
    syncWithDaemon();
  }
});

chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (!state.locked) return;
  const url = changeInfo.url || tab.url;
  const title = changeInfo.title || tab.title || "";
  if (!url || url.startsWith(chrome.runtime.getURL(""))) return;

  const verdict = evaluateUrl(url, state, title);
  if (!verdict.blocked) return;

  if (state.tabAction === "close") {
    chrome.tabs.remove(tabId).catch(() => {});
  } else {
    chrome.tabs.update(tabId, {
      url: blockedPageUrl(url, verdict.reason, verdict.matched)
    }).catch(() => {});
  }
});

chrome.runtime.onMessage.addListener((msg, _sender, sendResponse) => {
  (async () => {
    if (!msg || !msg.type) {
      sendResponse({ ok: false, error: "bad message" });
      return;
    }

    if (msg.type === "get_state") {
      sendResponse(state);
      return;
    }

    if (msg.type === "sync") {
      const updated = await syncWithDaemon();
      sendResponse({ ok: true, state: updated });
      return;
    }

    if (msg.type === "save_onboarding") {
      const p = msg.payload || {};
      const nativeRes = await sendNative(p);
      if (nativeRes.ok && nativeRes.state) {
        await applyRemoteState(nativeRes.state);
        sendResponse({ ok: true, daemonConnected: true, state });
        return;
      }
      // offline/preview fallback: persist locally so the user sees their picks immediately
      state = {
        ...state,
        mode: p.mode === "allowlist" ? "allowlist" : "blocklist",
        blocklist: Array.isArray(p.blocklist) ? normalizeList(p.blocklist) : state.blocklist,
        allowlist: Array.isArray(p.allowlist) ? normalizeList(p.allowlist) : state.allowlist,
        keywords: Array.isArray(p.keywords) ? normalizeKeywords(p.keywords) : state.keywords,
        unhook: p.unhook ? { ...DEFAULT_STATE.unhook, ...p.unhook } : state.unhook,
        daemonConnected: false
      };
      await saveCachedState();
      await syncDnrRules();
      await broadcastToYoutube();
      sendResponse({ ok: true, daemonConnected: false, state });
      return;
    }

    if (msg.type === "daemon_action") {
      const res = await sendNative(msg.payload || {});
      if (res.ok && res.state) {
        await applyRemoteState(res.state);
      }
      sendResponse({ ...res, state });
      return;
    }

    sendResponse({ ok: false, error: "unknown message type" });
  })();
  return true;
});

init();
