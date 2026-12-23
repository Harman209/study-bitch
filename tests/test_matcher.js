import test from "node:test";
import assert from "node:assert/strict";
import { evaluateUrl, normalizeEntry } from "../extension/lib/matcher.js";

test("normalizeEntry strips protocol, www, trailing slash", () => {
  assert.equal(normalizeEntry("https://www.Reddit.com/"), "reddit.com");
  assert.equal(normalizeEntry("http://youtube.com/shorts/"), "youtube.com/shorts");
});

test("unlocked state allows everything", () => {
  const res = evaluateUrl("https://instagram.com/reels", {
    locked: false,
    mode: "blocklist",
    blocklist: ["instagram.com"],
    allowlist: []
  });
  assert.equal(res.blocked, false);
});

test("blocklist matches subdomains and paths", () => {
  const state = {
    locked: true,
    mode: "blocklist",
    blocklist: ["reddit.com", "youtube.com/shorts"],
    allowlist: []
  };
  assert.equal(evaluateUrl("https://old.reddit.com/r/all", state).blocked, true);
  assert.equal(evaluateUrl("https://www.youtube.com/shorts/abc123", state).blocked, true);
  assert.equal(evaluateUrl("https://www.youtube.com/watch?v=abc123", state).blocked, false);
});

test("allowlist blocks non-listed domains and still blocks explicit paths", () => {
  const state = {
    locked: true,
    mode: "allowlist",
    blocklist: ["youtube.com/shorts"],
    allowlist: ["youtube.com", "arxiv.org"]
  };
  assert.equal(evaluateUrl("https://arxiv.org/abs/2401.00001", state).blocked, false);
  assert.equal(evaluateUrl("https://www.youtube.com/watch?v=xyz", state).blocked, false);
  assert.equal(evaluateUrl("https://www.youtube.com/shorts/xyz", state).blocked, true);
  assert.equal(evaluateUrl("https://x.com/home", state).blocked, true);
});

test("internal browser urls are never blocked", () => {
  const state = {
    locked: true,
    mode: "allowlist",
    blocklist: ["*"],
    allowlist: []
  };
  assert.equal(evaluateUrl("chrome://extensions", state).blocked, false);
  assert.equal(evaluateUrl("chrome-extension://abcdef/pages/blocked.html", state).blocked, false);
});

test("keywords block matching urls and tab titles case-insensitively", () => {
  const state = {
    locked: true,
    mode: "blocklist",
    blocklist: [],
    allowlist: [],
    keywords: ["free online", "full game", "stand up comedy"]
  };
  const titleHit = evaluateUrl(
    "https://random-stream-mirror.example/ep1",
    state,
    "Watch Random Show Free Online"
  );
  assert.equal(titleHit.blocked, true);
  assert.equal(titleHit.reason, "keyword");
  assert.equal(titleHit.matched, "free online");

  const ytHit = evaluateUrl(
    "https://www.youtube.com/watch?v=abc",
    state,
    "Call of Duty - FULL GAME - YouTube"
  );
  assert.equal(ytHit.blocked, true);
  assert.equal(ytHit.matched, "full game");

  const clean = evaluateUrl(
    "https://www.youtube.com/watch?v=lec1",
    state,
    "Work Power Energy Lecture 1 - JEE"
  );
  assert.equal(clean.blocked, false);
});
