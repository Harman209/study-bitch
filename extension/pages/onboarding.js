const TOTAL_STEPS = 5;
const QR_STEP = 3;
let step = 0;
let presets = { block_packs: [], allow_packs: [] };
let mode = "blocklist";
let qrLoaded = false;

const selectedBlockPacks = new Set(["social", "forums", "streaming", "yt_distractions"]);
const selectedAllowPacks = new Set(["study", "dev", "ai"]);
const disabledBlockItems = new Set();
const disabledAllowItems = new Set();

const stepSections = [...document.querySelectorAll(".step")];
const stepLabel = document.getElementById("step-label");
const progressBar = document.getElementById("progress-bar");
const prevBtn = document.getElementById("prev-btn");
const nextBtn = document.getElementById("next-btn");
const finishBtn = document.getElementById("finish-btn");
const blockContainer = document.getElementById("block-packs");
const allowContainer = document.getElementById("allow-packs");
const summaryEl = document.getElementById("summary");
const finalMsg = document.getElementById("final-msg");

const qrLoading = document.getElementById("qr-loading");
const qrSealed = document.getElementById("qr-sealed");
const qrOffline = document.getElementById("qr-offline");
const qrReady = document.getElementById("qr-ready");
const qrSvg = document.getElementById("qr-svg");
const qrSecret = document.getElementById("qr-secret");
const recoveryCodesEl = document.getElementById("recovery-codes");
const friendEmailInput = document.getElementById("friend-email");
const emailCodesBtn = document.getElementById("email-codes-btn");
const copyCodesBtn = document.getElementById("copy-codes-btn");
const verifyCodeInput = document.getElementById("verify-code");
let currentRecoveryCodes = [];
const verifyBtn = document.getElementById("verify-btn");
const qrMsg = document.getElementById("qr-msg");
const obSchedEnabled = document.getElementById("ob-sched-enabled");
const obSchedFields = document.getElementById("ob-sched-fields");
const obSchedStart = document.getElementById("ob-sched-start");
const obSchedEnd = document.getElementById("ob-sched-end");

function timeToMin(str) {
  const [h, m] = (str || "00:00").split(":").map(Number);
  return Math.min(1439, Math.max(0, (h || 0) * 60 + (m || 0)));
}

obSchedEnabled.addEventListener("change", () => {
  obSchedFields.hidden = !obSchedEnabled.checked;
});

function renderStep() {
  stepSections.forEach((el, idx) => {
    el.hidden = idx !== step;
  });
  stepLabel.textContent = `step ${step + 1} / ${TOTAL_STEPS}`;
  progressBar.style.width = `${((step + 1) / TOTAL_STEPS) * 100}%`;
  prevBtn.hidden = step === 0;
  nextBtn.hidden = step === TOTAL_STEPS - 1;
  finishBtn.hidden = step !== TOTAL_STEPS - 1;

  if (step === QR_STEP && !qrLoaded) {
    loadQrSetup();
  }
  if (step === TOTAL_STEPS - 1) {
    renderSummary();
  }
}

function sendDaemonAction(payload) {
  return new Promise((resolve) => {
    chrome.runtime.sendMessage({ type: "daemon_action", payload }, resolve);
  });
}

async function loadQrSetup() {
  qrLoaded = true;
  qrLoading.hidden = false;
  qrSealed.hidden = true;
  qrOffline.hidden = true;
  qrReady.hidden = true;

  const res = await sendDaemonAction({ action: "setup_begin" });
  qrLoading.hidden = true;

  if (!res) {
    qrOffline.hidden = false;
    return;
  }

  if (res.ok && res.qr_svg) {
    qrSvg.innerHTML = res.qr_svg;
    qrSecret.textContent = res.secret || "";
    recoveryCodesEl.innerHTML = "";
    currentRecoveryCodes = res.recovery_codes || [];
    for (const c of currentRecoveryCodes) {
      const span = document.createElement("span");
      span.textContent = c;
      recoveryCodesEl.appendChild(span);
    }
    qrReady.hidden = false;
    return;
  }

  if (res.error === "already sealed.") {
    qrSealed.hidden = false;
  } else {
    qrOffline.hidden = false;
    const label = qrOffline.querySelector(".cli-label");
    if (label && res.error) {
      label.textContent = `daemon error: ${res.error}`;
    }
  }
}

verifyBtn.addEventListener("click", async () => {
  const code = verifyCodeInput.value.trim();
  if (!code) {
    qrMsg.textContent = "enter the 6-digit code from their app first.";
    return;
  }
  qrMsg.textContent = "checking...";
  const res = await sendDaemonAction({ action: "setup_confirm", code });
  if (res?.ok) {
    qrReady.hidden = true;
    qrSealed.hidden = false;
    qrMsg.textContent = "sealed.";
  } else {
    qrMsg.textContent = res?.error || "wrong code.";
  }
});

verifyCodeInput.addEventListener("keydown", (e) => {
  if (e.key === "Enter") verifyBtn.click();
});

emailCodesBtn.addEventListener("click", () => {
  if (!currentRecoveryCodes.length) return;
  const to = encodeURIComponent(friendEmailInput.value.trim());
  const subject = encodeURIComponent("study, bitch recovery codes (one-time use)");
  const body = encodeURIComponent(
    "keep these somewhere safe. each code unlocks or uninstalls study, bitch once.\n\n" +
      currentRecoveryCodes.join("\n") +
      "\n\n(delete from sent folder after sending.)"
  );
  window.open(`mailto:${to}?subject=${subject}&body=${body}`, "_blank");
  qrMsg.textContent = "opened mail client. delete it from your sent folder after sending.";
});

copyCodesBtn.addEventListener("click", async () => {
  if (!currentRecoveryCodes.length) return;
  try {
    await navigator.clipboard.writeText(currentRecoveryCodes.join("\n"));
    qrMsg.textContent = "copied recovery codes.";
  } catch {
    qrMsg.textContent = "couldn't copy — select them manually.";
  }
});

function renderPacks(container, packs, selectedSet, disabledSet, isBlock) {
  container.innerHTML = "";
  for (const pack of packs) {
    const isSel = selectedSet.has(pack.id);
    const card = document.createElement("div");
    card.className = `pack${isSel ? " selected" : ""}`;

    const head = document.createElement("div");
    head.className = "pack-head";

    const label = document.createElement("label");
    const cb = document.createElement("input");
    cb.type = "checkbox";
    cb.checked = isSel;
    cb.addEventListener("change", () => {
      if (cb.checked) selectedSet.add(pack.id);
      else selectedSet.delete(pack.id);
      card.classList.toggle("selected", cb.checked);
    });

    const meta = document.createElement("div");
    meta.className = "pack-meta";
    const name = document.createElement("span");
    name.className = "pack-name";
    name.textContent = pack.name;
    const desc = document.createElement("span");
    desc.className = "pack-desc";
    const countText = isBlock && pack.keywords?.length
      ? `${pack.domains.length} sites · ${pack.keywords.length} keywords`
      : `${pack.domains.length} sites`;
    desc.textContent = `${pack.desc} (${countText})`;
    meta.append(name, desc);
    label.append(cb, meta);

    const toggle = document.createElement("button");
    toggle.type = "button";
    toggle.className = "pack-toggle";
    toggle.textContent = "view";

    const itemsWrap = document.createElement("div");
    itemsWrap.className = "pack-items";
    itemsWrap.hidden = true;

    const addChip = (value, isKw) => {
      const key = `${pack.id}::${isKw ? "kw:" : ""}${value}`;
      const chip = document.createElement("button");
      chip.type = "button";
      chip.className = `chip${isKw ? " kw" : ""}${disabledSet.has(key) ? " off" : ""}`;
      chip.textContent = isKw ? `kw: ${value}` : value;
      chip.addEventListener("click", () => {
        if (disabledSet.has(key)) disabledSet.delete(key);
        else disabledSet.add(key);
        chip.classList.toggle("off");
      });
      itemsWrap.appendChild(chip);
    };

    for (const d of pack.domains || []) addChip(d, false);
    if (isBlock) {
      for (const kw of pack.keywords || []) addChip(kw, true);
    }

    toggle.addEventListener("click", () => {
      itemsWrap.hidden = !itemsWrap.hidden;
      toggle.textContent = itemsWrap.hidden ? "view" : "hide";
    });

    head.append(label, toggle);
    card.append(head, itemsWrap);
    container.appendChild(card);
  }
}

function collectSelections() {
  const blocklist = new Set();
  const keywords = new Set();
  const allowlist = new Set();

  for (const pack of presets.block_packs) {
    if (!selectedBlockPacks.has(pack.id)) continue;
    for (const d of pack.domains || []) {
      if (!disabledBlockItems.has(`${pack.id}::${d}`)) blocklist.add(d);
    }
    for (const kw of pack.keywords || []) {
      if (!disabledBlockItems.has(`${pack.id}::kw:${kw}`)) keywords.add(kw);
    }
  }

  for (const pack of presets.allow_packs) {
    if (!selectedAllowPacks.has(pack.id)) continue;
    for (const d of pack.domains || []) {
      if (!disabledAllowItems.has(`${pack.id}::${d}`)) allowlist.add(d);
    }
  }

  const unhook = {};
  for (const box of document.querySelectorAll('#unhook-checks input[data-unhook]')) {
    unhook[box.getAttribute("data-unhook")] = box.checked;
  }

  const schedule = {
    enabled: obSchedEnabled.checked,
    days: [1, 2, 3, 4, 5, 6],
    start_min: timeToMin(obSchedStart.value),
    end_min: timeToMin(obSchedEnd.value)
  };

  return {
    mode,
    blocklist: [...blocklist],
    keywords: [...keywords],
    allowlist: [...allowlist],
    unhook,
    schedule
  };
}

function renderSummary() {
  const sel = collectSelections();
  summaryEl.innerHTML = `
    <div class="stat"><span class="k">mode</span><span class="v">${sel.mode}</span></div>
    <div class="stat"><span class="k">blocked sites</span><span class="v">${sel.blocklist.length}</span></div>
    <div class="stat"><span class="k">keywords</span><span class="v">${sel.keywords.length}</span></div>
    <div class="stat"><span class="k">allowlisted sites</span><span class="v">${sel.allowlist.length}</span></div>
  `;
}

document.querySelectorAll(".mode-grid .card").forEach((btn) => {
  btn.addEventListener("click", () => {
    mode = btn.getAttribute("data-mode");
    document.querySelectorAll(".mode-grid .card").forEach((b) => b.classList.remove("active"));
    btn.classList.add("active");
  });
});

prevBtn.addEventListener("click", () => {
  if (step > 0) {
    step--;
    renderStep();
  }
});

nextBtn.addEventListener("click", () => {
  if (step < TOTAL_STEPS - 1) {
    step++;
    renderStep();
  }
});

finishBtn.addEventListener("click", async () => {
  const sel = collectSelections();
  finalMsg.textContent = "saving...";
  await chrome.storage.local.set({ sb_onboarded: true });

  chrome.runtime.sendMessage(
    {
      type: "save_onboarding",
      payload: {
        action: "update_rules",
        mode: sel.mode,
        tab_action: "redirect",
        blocklist: sel.blocklist,
        allowlist: sel.allowlist,
        keywords: sel.keywords,
        unhook: sel.unhook,
        schedule: sel.schedule
      }
    },
    (res) => {
      if (res?.daemonConnected) {
        finalMsg.textContent = "saved to daemon. you're locked in.";
      } else {
        finalMsg.textContent = "saved locally. install the daemon to seal the 2fa lock.";
      }
      setTimeout(() => {
        location.href = chrome.runtime.getURL("pages/options.html");
      }, 900);
    }
  );
});

async function init() {
  const res = await fetch(chrome.runtime.getURL("rules/presets.json"));
  presets = await res.json();
  renderPacks(blockContainer, presets.block_packs, selectedBlockPacks, disabledBlockItems, true);
  renderPacks(allowContainer, presets.allow_packs, selectedAllowPacks, disabledAllowItems, false);
  renderStep();
}

init();
