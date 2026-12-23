const params = new URLSearchParams(location.search);
const url = params.get("url") || "";
const reason = params.get("reason") || "blocklist";
const matched = params.get("matched") || "";

const headline = document.getElementById("headline");
const detail = document.getElementById("detail");
const urlEl = document.getElementById("blocked-url");

if (reason === "shorts") {
  headline.textContent = "no shorts right now.";
  detail.textContent = "youtube unhook is on while locked.";
} else if (reason === "keyword") {
  headline.textContent = "caught a keyword.";
  detail.textContent = matched ? `matched keyword: "${matched}"` : "url or tab title hit a blocked keyword.";
} else if (reason === "allowlist") {
  headline.textContent = "not on your study list.";
  detail.textContent = "strict allowlist mode is on.";
} else {
  headline.textContent = "nope. go study.";
  detail.textContent = matched ? `matched block rule: ${matched}` : "site is blocked while locked.";
}

urlEl.textContent = url || "(blocked url)";

document.getElementById("go-back").addEventListener("click", () => {
  if (history.length > 1) {
    history.back();
  } else {
    window.close();
  }
});

document.getElementById("close-tab").addEventListener("click", () => {
  window.close();
});
