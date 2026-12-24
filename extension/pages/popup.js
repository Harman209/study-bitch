const badge = document.getElementById("status-badge");
const modeText = document.getElementById("mode-text");
const daemonText = document.getElementById("daemon-text");
const timerRow = document.getElementById("timer-row");
const timerLabel = document.getElementById("timer-label");
const timerText = document.getElementById("timer-text");
const lockedControls = document.getElementById("locked-controls");
const unlockedControls = document.getElementById("unlocked-controls");
const unlockBox = document.getElementById("unlock-box");
const switchAllowlistBtn = document.getElementById("switch-allowlist");
const lockKindEl = document.getElementById("lock-kind");
const durationWrap = document.getElementById("duration-wrap");
const untilWrap = document.getElementById("until-wrap");
const lockDurationEl = document.getElementById("lock-duration");
const lockUntilTimeEl = document.getElementById("lock-until-time");
const lockNowBtn = document.getElementById("lock-now");
const scheduleToggleEl = document.getElementById("schedule-toggle");
const codeInput = document.getElementById("code-input");
const durationSelect = document.getElementById("duration-select");
const unlockBtn = document.getElementById("unlock-btn");
const msgEl = document.getElementById("msg");

let currentState = null;

function formatCountdown(targetSecs) {
  const secs = Math.max(0, Math.floor(targetSecs - Date.now() / 1000));
  const h = Math.floor(secs / 3600);
  const m = String(Math.floor((secs % 3600) / 60)).padStart(2, "0");
  const s = String(secs % 60).padStart(2, "0");
  return h > 0 ? `${h}:${m}:${s}` : `${m}:${s}`;
}

function nextEpochForTime(hhmm) {
  const [h, m] = (hhmm || "22:00").split(":").map(Number);
  const target = new Date();
  target.setHours(h || 0, m || 0, 0, 0);
  if (target.getTime() <= Date.now()) {
    target.setDate(target.getDate() + 1);
  }
  return Math.floor(target.getTime() / 1000);
}

function syncLockInputs() {
  const kind = lockKindEl.value;
  durationWrap.hidden = kind !== "duration";
  untilWrap.hidden = kind !== "until";
}

function render(state) {
  currentState = state;
  if (!state) return;

  badge.textContent = state.locked ? "locked" : "off";
  badge.classList.toggle("unlocked", !state.locked);
  modeText.textContent = state.mode === "allowlist" ? "allowlist (strict)" : "blocklist";
  daemonText.textContent = state.daemonConnected ? "connected" : "offline";

  lockedControls.hidden = !state.locked;
  unlockedControls.hidden = state.locked;
  unlockBox.hidden = !state.locked;
  switchAllowlistBtn.hidden = state.mode === "allowlist";
  scheduleToggleEl.checked = Boolean(state.schedule && state.schedule.enabled);

  const activeTimer = state.locked ? state.sessionLockUntil : state.unlockedUntil;
  if (activeTimer) {
    timerRow.hidden = false;
    timerLabel.textContent = state.locked ? "unlocks in" : "relocks in";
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

lockKindEl.addEventListener("change", syncLockInputs);
syncLockInputs();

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
  const kind = lockKindEl.value;
  let payload = { action: "lock" };
  let confirmText = "locked until 2fa.";

  if (kind === "duration") {
    const mins = Number(lockDurationEl.value) || 120;
    payload.minutes = mins;
    confirmText = mins >= 60 ? `locked for ${mins / 60}h.` : `locked for ${mins}m.`;
  } else if (kind === "until") {
    const hhmm = lockUntilTimeEl.value || "22:00";
    payload.until_epoch = nextEpochForTime(hhmm);
    confirmText = `locked until ${hhmm}.`;
  }

  const res = await sendAction(payload);
  if (res?.ok) {
    render(res.state);
    showMsg(confirmText);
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
    showMsg(nextSchedule.enabled ? "schedule on." : "schedule off.");
  } else {
    scheduleToggleEl.checked = Boolean(currentState?.schedule?.enabled);
    showMsg(res?.error || "turn off blocker first to change schedule.");
  }
});

unlockBtn.addEventListener("click", async () => {
  const code = codeInput.value.trim();
  const minutes = Number(durationSelect.value) || 0;
  if (!code) {
    showMsg("enter the code first.");
    return;
  }
  showMsg("checking...");
  const res = await sendAction({
    action: "unlock",
    code,
    minutes,
    stay_off: minutes === 0
  });
  if (res?.ok) {
    codeInput.value = "";
    render(res.state);
    showMsg(minutes === 0 ? "turned off." : `break for ${minutes}m.`);
  } else {
    showMsg(res?.error || "wrong code.");
  }
});

codeInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") unlockBtn.click();
});
