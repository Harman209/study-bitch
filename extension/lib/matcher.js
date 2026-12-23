// pure url/domain matcher shared by background worker and tests.

export function normalizeEntry(raw) {
  if (!raw || typeof raw !== "string") return "";
  let s = raw.trim().toLowerCase();
  if (!s) return "";
  s = s.replace(/^https?:\/\//, "");
  s = s.replace(/^www\./, "");
  s = s.replace(/\/+$/, "");
  return s;
}

export function normalizeList(list) {
  if (!Array.isArray(list)) return [];
  const seen = new Set();
  const out = [];
  for (const item of list) {
    const clean = normalizeEntry(item);
    if (clean && !seen.has(clean)) {
      seen.add(clean);
      out.push(clean);
    }
  }
  return out;
}

function parseTarget(rawUrl) {
  try {
    const url = new URL(rawUrl);
    if (url.protocol !== "http:" && url.protocol !== "https:") {
      return { internal: true, host: "", path: "", full: "" };
    }
    const host = url.hostname.toLowerCase().replace(/^www\./, "");
    const path = url.pathname.toLowerCase().replace(/\/+$/, "") || "";
    return {
      internal: false,
      host,
      path,
      full: host + path
    };
  } catch {
    return { internal: true, host: "", path: "", full: "" };
  }
}

export function entryMatches(target, rawEntry) {
  const entry = normalizeEntry(rawEntry);
  if (!entry || target.internal) return false;

  if (entry.includes("/")) {
    const [entryHost, ...rest] = entry.split("/");
    const entryPath = "/" + rest.join("/");
    const hostMatch = target.host === entryHost || target.host.endsWith("." + entryHost);
    const pathMatch = target.path === entryPath || target.path.startsWith(entryPath + "/");
    return hostMatch && pathMatch;
  }

  return target.host === entry || target.host.endsWith("." + entry);
}

/**
 * evaluates whether a url should be blocked given the current state.
 * returns { blocked: boolean, reason: string | null, matched: string | null }
 */
export function evaluateUrl(rawUrl, state) {
  if (!state || !state.locked) {
    return { blocked: false, reason: null, matched: null };
  }

  const target = parseTarget(rawUrl);
  if (target.internal) {
    return { blocked: false, reason: null, matched: null };
  }

  const mode = state.mode === "allowlist" ? "allowlist" : "blocklist";
  const blocklist = normalizeList(state.blocklist);
  const allowlist = normalizeList(state.allowlist);

  // explicit path/domain blocks always win (e.g. youtube.com/shorts while youtube.com is allowed)
  for (const entry of blocklist) {
    if (entry.includes("/") && entryMatches(target, entry)) {
      return { blocked: true, reason: "blocklist", matched: entry };
    }
  }

  if (mode === "allowlist") {
    for (const entry of allowlist) {
      if (entryMatches(target, entry)) {
        return { blocked: false, reason: null, matched: entry };
      }
    }
    return { blocked: true, reason: "allowlist", matched: null };
  }

  for (const entry of blocklist) {
    if (entryMatches(target, entry)) {
      return { blocked: true, reason: "blocklist", matched: entry };
    }
  }

  return { blocked: false, reason: null, matched: null };
}
