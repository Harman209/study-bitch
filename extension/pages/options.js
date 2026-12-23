const badge = document.getElementById("status-badge");
const lockNote = document.getElementById("lock-note");
const modeEl = document.getElementById("mode");
const tabActionEl = document.getElementById("tab-action");
const blocklistEl = document.getElementById("blocklist");
const allowlistEl = document.getElementById("allowlist");
const keywordsEl = document.getElementById("keywords");
const saveBtn = document.getElementById("save-btn");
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
}

function sendAction(payload) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage({ type: "daemon_action", payload }, resolve);
  });
}

chrome.runtime.sendMessage({ type: "sync" }, (res) => {
  if (res && res.state) render(res.state);
});

saveBtn.addEventListener("click", async () => {
  const unhook = {};
  for (const box of unhookBoxes) {
    unhook[box.getAttribute("data-unhook")] = box.checked;
  }

  msgEl.textContent = "saving...";
  const res = await sendAction({
    action: "update_rules",
    mode: modeEl.value,
    tab_action: tabActionEl.value,
    blocklist: parseLines(blocklistEl.value),
    allowlist: parseLines(allowlistEl.value),
    keywords: parseLines(keywordsEl.value),
    unhook
  });

  if (res?.ok) {
    render(res.state);
    msgEl.textContent = "saved.";
  } else {
    msgEl.textContent = res?.error || "save rejected (probably locked).";
  }
});
