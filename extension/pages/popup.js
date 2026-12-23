const badge = document.getElementById("status-badge");
const modeText = document.getElementById("mode-text");
const daemonText = document.getElementById("daemon-text");
const timerRow = document.getElementById("timer-row");
const timerText = document.getElementById("timer-text");
const lockedControls = document.getElementById("locked-controls");
const unlockedControls = document.getElementById("unlocked-controls");
const unlockBox = document.getElementById("unlock-box");
const switchAllowlistBtn = document.getElementById("switch-allowlist");
const lockNowBtn = document.getElementById("lock-now");
const lockDurationEl = document.getElementById("lock-duration");
const scheduleToggleEl = document.getElementById("schedule-toggle");
const codeInput = document.getElementById("code-input");
const durationSelect = document.getElementById("duration-select");
const unlockBtn = document.getElementById("unlock-btn");
const msgEl = document.getElementById("msg");

let currentState = null;

function formatCountdown(unlockedUntil) {
  const secs = Math.max(0, Math.floor(unlockedUntil - Date.now() / 1000));
  const m = String(Math.floor(secs / 60)).padStart(2, "0");
  const s = String(secs % 60).padStart(2, "0");
  return `${m}:${s}`;
}

function render(state) {
  currentState = state;
  if (!state) return;

  badge.textContent = state.locked ? "locked" : "unlocked";
  badge.classList.toggle("unlocked", !state.locked);
  modeText.textContent = state.mode === "allowlist" ? "allowlist (strict)" : "blocklist";
  daemonText.textContent = state.daemonConnected ? "connected" : "offline (fail-closed)";

  lockedControls.hidden = !state.locked;
  unlockedControls.hidden = state.locked;
  unlockBox.hidden = !state.locked;
  switchAllowlistBtn.hidden = state.mode === "allowlist";
  scheduleToggleEl.checked = Boolean(state.schedule && state.schedule.enabled);

  const activeTimer = state.locked ? state.sessionLockUntil : state.unlockedUntil;
  if (activeTimer) {
    timerRow.hidden = false;
    timerRow.querySelector(".label").textContent = state.locked ? "session ends" : "relocks in";
    timerText.textContent = formatCountdown(activeTimer);
  } else {
    timerRow.hidden = true;
  }
}

function showMsg(text) {
  msgEl.textContent = text;
}

function sendAction(payload) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage({ type: "daemon_action", payload }, resolve);
  });
}

chrome.runtime.sendMessage({ type: "sync" }, (res) => {
  if (res && res.state) render(res.state);
});

setInterval(() => {
  if (!currentState) return;
  const activeTimer = currentState.locked ? currentState.sessionLockUntil : currentState.unlockedUntil;
  if (activeTimer) {
    timerText.textContent = formatCountdown(activeTimer);
  }
}, 1000);

switchAllowlistBtn.addEventListener("click", async () => {
  const res = await sendAction({ action: "set_mode", mode: "allowlist" });
  if (res?.ok) {
    render(res.state);
    showMsg("strict allowlist on.");
  } else {
    showMsg(res?.error || "couldn't switch mode.");
  }
});

lockNowBtn.addEventListener("click", async () => {
  const mins = Number(lockDurationEl.value) || 0;
  const res = await sendAction({ action: "lock", minutes: mins });
  if (res?.ok) {
    render(res.state);
    showMsg(mins > 0 ? `locked for ${mins / 60}h.` : "locked.");
  } else {
    showMsg(res?.error || "couldn't lock.");
  }
});

scheduleToggleEl.addEventListener("change", async () => {
  const nextSchedule = {
    ...(currentState?.schedule || { days: [1, 2, 3, 4, 5, 6], start_min: 960, end_min: 1320 }),
    enabled: scheduleToggleEl.checked
  };
  const res = await sendAction({ action: "set_schedule", schedule: nextSchedule });
  if (res?.ok) {
    render(res.state);
    showMsg(nextSchedule.enabled ? "schedule enabled." : "schedule off.");
  } else {
    scheduleToggleEl.checked = Boolean(currentState?.schedule?.enabled);
    showMsg(res?.error || "unlock first to change schedule.");
  }
});

unlockBtn.addEventListener("click", async () => {
  const code = codeInput.value.trim();
  const minutes = Number(durationSelect.value) || 30;
  if (!code) {
    showMsg("enter the code first.");
    return;
  }
  showMsg("checking...");
  const res = await sendAction({ action: "unlock", code, minutes });
  if (res?.ok) {
    codeInput.value = "";
    render(res.state);
    showMsg(`unlocked for ${minutes}m.`);
  } else {
    showMsg(res?.error || "wrong code.");
  }
});

codeInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") unlockBtn.click();
});
