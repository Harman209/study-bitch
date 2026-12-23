const badge = document.getElementById("status-badge");
const lockNote = document.getElementById("lock-note");
const modeEl = document.getElementById("mode");
const tabActionEl = document.getElementById("tab-action");
const blocklistEl = document.getElementById("blocklist");
const allowlistEl = document.getElementById("allowlist");
const keywordsEl = document.getElementById("keywords");
const blockPackChips = document.getElementById("block-pack-chips");
const allowPackChips = document.getElementById("allow-pack-chips");
const schedEnabledEl = document.getElementById("sched-enabled");
const schedStartEl = document.getElementById("sched-start");
const schedEndEl = document.getElementById("sched-end");
const schedLockNoteEl = document.getElementById("sched-lock-note");
const schedDayBoxes = [...document.querySelectorAll('#sched-days input[type="checkbox"]')];
const saveBtn = document.getElementById("save-btn");

function minToTime(mins) {
  const h = String(Math.floor(mins / 60)).padStart(2, "0");
  const m = String(mins % 60).padStart(2, "0");
  return `${h}:${m}`;
}

function timeToMin(str) {
  const [h, m] = (str || "00:00").split(":").map(Number);
  return Math.min(1439, Math.max(0, (h || 0) * 60 + (m || 0)));
}
const msgEl = document.getElementById("msg");
const unhookBoxes = [...document.querySelectorAll("input[data-unhook]")];

function parseLines(text) {
  return text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
}

function render(state) {
  if (!state) return;
  badge.textContent = state.locked ? "locked" : "unlocked";
  badge.classList.toggle("unlocked", !state.locked);
  lockNote.textContent = state.locked
    ? "locked: you can tighten rules (add blocks, turn on unhook). loosening needs a 2fa code."
    : "unlocked: full edit mode until timer relocks.";

  modeEl.value = state.mode === "allowlist" ? "allowlist" : "blocklist";
  tabActionEl.value = state.tabAction === "close" ? "close" : "redirect";
  blocklistEl.value = (state.blocklist || []).join("\n");
  allowlistEl.value = (state.allowlist || []).join("\n");
  keywordsEl.value = (state.keywords || []).join("\n");

  for (const box of unhookBoxes) {
    const key = box.getAttribute("data-unhook");
    box.checked = Boolean(state.unhook && state.unhook[key]);
  }

  const sched = state.schedule || { enabled: false, days: [1, 2, 3, 4, 5, 6], start_min: 960, end_min: 1320 };
  schedEnabledEl.checked = Boolean(sched.enabled);
  schedStartEl.value = minToTime(sched.start_min ?? 960);
  schedEndEl.value = minToTime(sched.end_min ?? 1320);
  const daySet = new Set(sched.days || []);
  for (const box of schedDayBoxes) {
    box.checked = daySet.has(Number(box.value));
    box.disabled = Boolean(state.locked);
  }
  schedEnabledEl.disabled = Boolean(state.locked);
  schedStartEl.disabled = Boolean(state.locked);
  schedEndEl.disabled = Boolean(state.locked);
  schedLockNoteEl.textContent = state.locked
    ? "locked: unlock to edit schedule"
    : sched.enabled ? "schedule active" : "off by default";
}

function sendAction(payload) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage({ type: "daemon_action", payload }, resolve);
  });
}

function mergeLines(textarea, items) {
  const existing = parseLines(textarea.value);
  const seen = new Set(existing.map((s) => s.toLowerCase()));
  let added = 0;
  for (const item of items || []) {
    const k = item.trim().toLowerCase();
    if (k && !seen.has(k)) {
      existing.push(k);
      seen.add(k);
      added++;
    }
  }
  textarea.value = existing.join("\n");
  return added;
}

async function loadPresetChips() {
  try {
    const res = await fetch(chrome.runtime.getURL("rules/presets.json"));
    const data = await res.json();

    for (const pack of data.block_packs || []) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "chip-btn";
      btn.textContent = `+ ${pack.name} (${pack.domains.length})`;
      btn.addEventListener("click", () => {
        const dAdded = mergeLines(blocklistEl, pack.domains);
        const kAdded = mergeLines(keywordsEl, pack.keywords || []);
        msgEl.textContent = `added ${dAdded} sites, ${kAdded} keywords from "${pack.name}". hit save changes.`;
      });
      blockPackChips.appendChild(btn);
    }

    for (const pack of data.allow_packs || []) {
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "chip-btn";
      btn.textContent = `+ ${pack.name} (${pack.domains.length})`;
      btn.addEventListener("click", () => {
        const added = mergeLines(allowlistEl, pack.domains);
        msgEl.textContent = `added ${added} sites from "${pack.name}". hit save changes.`;
      });
      allowPackChips.appendChild(btn);
    }
  } catch {
    // ignore
  }
}

loadPresetChips();

chrome.runtime.sendMessage({ type: "sync" }, (res) => {
  if (res && res.state) render(res.state);
});

saveBtn.addEventListener("click", async () => {
  const unhook = {};
  for (const box of unhookBoxes) {
    unhook[box.getAttribute("data-unhook")] = box.checked;
  }

  const schedule = {
    enabled: schedEnabledEl.checked,
    start_min: timeToMin(schedStartEl.value),
    end_min: timeToMin(schedEndEl.value),
    days: schedDayBoxes.filter((b) => b.checked).map((b) => Number(b.value))
  };

  msgEl.textContent = "saving...";
  const res = await sendAction({
    action: "update_rules",
    mode: modeEl.value,
    tab_action: tabActionEl.value,
    blocklist: parseLines(blocklistEl.value),
    allowlist: parseLines(allowlistEl.value),
    keywords: parseLines(keywordsEl.value),
    unhook,
    schedule
  });

  if (res?.ok) {
    render(res.state);
    msgEl.textContent = "saved.";
  } else {
    msgEl.textContent = res?.error || "save rejected (probably locked).";
  }
});
