// YouTube Video Downloader — popup
"use strict";

const api = globalThis.browser ?? globalThis.chrome;

// i18n: ブラウザUI言語に追従する。getMessage が空/失敗なら英語フォールバック。
// messages.json の名前付きプレースホルダ ($DETAIL$ 等) は $1 に対応する。
function t(key, substitutions, fallback) {
  try {
    const msg = api.i18n && api.i18n.getMessage(key, substitutions || undefined);
    if (msg) return msg;
  } catch (_e) { /* fall through to fallback */ }
  let text = fallback || key;
  (substitutions || []).forEach((value, i) => {
    text = text.split("$" + (i + 1)).join(String(value));
  });
  return text;
}

// popup.html の data-i18n / data-i18n-title を現在のUI言語で置き換える。
function applyI18n() {
  try {
    const lang = api.i18n && api.i18n.getUILanguage && api.i18n.getUILanguage();
    if (lang) document.documentElement.lang = lang;
  } catch (_e) { /* keep default lang */ }
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    el.textContent = t(el.dataset.i18n, null, el.textContent);
  });
  document.querySelectorAll("[data-i18n-title]").forEach((el) => {
    const label = t(el.dataset.i18nTitle, null, el.title);
    el.title = label;
    el.setAttribute("aria-label", label);
  });
  document.querySelectorAll(".social-link").forEach((link) => {
    link.addEventListener("click", (event) => {
      event.preventDefault();
      try {
        const maybePromise = api.tabs.create({ url: link.href });
        if (maybePromise && typeof maybePromise.catch === "function") {
          maybePromise.catch(() => {});
        }
      } catch (_e) { /* ignore */ }
      window.close();
    });
  });
}

function sendRequest(request) {
  return new Promise((resolve) => {
    let settled = false;
    const done = (v) => {
      if (!settled) {
        settled = true;
        resolve(v);
      }
    };
    try {
      const maybePromise = api.runtime.sendMessage(
        { type: "yvd-request", request },
        (response) => {
          const err = api.runtime.lastError;
          if (err) done({ status: "error", message: err.message, app_running: false });
          else done(response || { status: "error", message: t("no_response", null, "No response was received.") });
        }
      );
      if (maybePromise && typeof maybePromise.then === "function") {
        maybePromise.then(done, (e) =>
          done({ status: "error", message: String(e && e.message ? e.message : e) })
        );
      }
    } catch (e) {
      done({ status: "error", message: String(e) });
    }
    setTimeout(() => done({ status: "error", message: t("response_timeout", null, "The response timed out. Check that the app is running.") }), 35000);
  });
}

function setStatus(kind, text) {
  const dot = document.getElementById("status-dot");
  dot.className = "dot dot-" + kind;
  document.getElementById("status-text").textContent = text;
}

function showResult(text, kind) {
  const el = document.getElementById("result");
  el.hidden = false;
  el.textContent = text;
  el.className = "result result-" + (kind || "info");
}

const CHANNEL_TAB_SUFFIXES = [
  "/videos", "/shorts", "/streams", "/live", "/playlists",
  "/community", "/channels", "/about", "/featured", "/podcasts",
];

function classifyTabUrl(rawUrl) {
  let url;
  try {
    url = new URL(rawUrl);
  } catch (_e) {
    return { kind: "other" };
  }
  const host = url.hostname;
  if (!(host === "youtube.com" || host.endsWith(".youtube.com") || host === "youtu.be")) {
    return { kind: "other" };
  }
  if (url.pathname === "/playlist") {
    const list = url.searchParams.get("list");
    if (list && /^[A-Za-z0-9_-]{2,64}$/.test(list)) {
      return { kind: "playlist", playlistId: list };
    }
  }
  if (url.pathname === "/watch" && url.searchParams.get("v")) {
    return { kind: "video", videoId: url.searchParams.get("v") };
  }
  const shorts = url.pathname.match(/^\/(?:shorts|live)\/([A-Za-z0-9_-]{6,20})/);
  if (shorts) return { kind: "video", videoId: shorts[1] };
  let path = url.pathname.replace(/\/+$/, "");
  for (const suffix of CHANNEL_TAB_SUFFIXES) {
    if (path.endsWith(suffix)) {
      path = path.slice(0, -suffix.length);
      break;
    }
  }
  if (
    /^\/@[^/]+$/.test(path) ||
    /^\/channel\/[A-Za-z0-9_-]+$/.test(path) ||
    /^\/c\/[^/]+$/.test(path) ||
    /^\/user\/[^/]+$/.test(path)
  ) {
    return { kind: "channel", channelUrl: url.origin + path };
  }
  return { kind: "youtube" };
}

async function activeTab() {
  const tabs = await new Promise((resolve) => {
    const maybePromise = api.tabs.query({ active: true, currentWindow: true }, resolve);
    if (maybePromise && typeof maybePromise.then === "function") {
      maybePromise.then(resolve, () => resolve([]));
    }
  });
  return tabs && tabs[0] ? tabs[0] : null;
}

function addAction(label, request, primary) {
  const button = document.createElement("button");
  button.type = "button";
  button.textContent = label;
  button.className = "action" + (primary ? " action-primary" : "");
  button.addEventListener("click", async () => {
    button.disabled = true;
    showResult(t("sending_to_app", null, "Sending to the Windows app…"), "info");
    const response = await sendRequest(request);
    button.disabled = false;
    const ok = ["queued", "started", "accepted", "ok"].includes(response.status);
    showResult(
      response.message || (ok ? t("queued_message", null, "Added to the queue.") : t("generic_error", null, "An error occurred.")),
      ok ? "ok" : response.status === "duplicate" ? "warn" : "error"
    );
    refreshStatus();
  });
  document.getElementById("actions").appendChild(button);
}

async function refreshStatus() {
  const response = await sendRequest({ operation: "GET_APP_STATUS" });
  if (response.status === "ok" && response.app_running) {
    const queue =
      typeof response.queue_active === "number"
        ? t("popup_queue_active", [String(response.queue_active)],
            " ($1 active/queued)")
        : "";
    setStatus("ok", t("popup_status_connected", [queue],
      "Connected to the Windows app$1"));
  } else if (response.status === "ok") {
    setStatus("warn", t("popup_status_not_running", null,
      "The app is not running (it starts automatically on download)"));
  } else {
    setStatus("error", t("popup_status_cannot_connect", null,
      "Cannot connect to the app (the Host may not be registered)"));
  }
}

(async () => {
  applyI18n();
  refreshStatus();
  const tab = await activeTab();
  const info = classifyTabUrl(tab && tab.url ? tab.url : "");
  const pageInfo = document.getElementById("page-info");
  if (info.kind === "video") {
    pageInfo.textContent = t("popup_page_video", null, "This tab is a video page.");
    addAction(
      t("popup_download_video", null, "Download this video"),
      {
        operation: "DOWNLOAD_VIDEO",
        url: "https://www.youtube.com/watch?v=" + info.videoId,
        video_id: info.videoId,
      },
      true
    );
  } else if (info.kind === "channel") {
    pageInfo.textContent = t("popup_page_channel", null, "This tab is a channel page.");
    addAction(
      t("download_channel", null, "Download channel"),
      { operation: "DOWNLOAD_CHANNEL", url: info.channelUrl },
      true
    );
    addAction(
      t("popup_register_channel", null, "Register & download (periodic fetching)"),
      { operation: "REGISTER_CHANNEL", url: info.channelUrl },
      false
    );
  } else if (info.kind === "playlist") {
    pageInfo.textContent = t("popup_page_youtube", null,
      "Use the download buttons on YouTube video/channel pages or in the feed.");
    addAction(
      t("popup_download_playlist", null, "Download playlist"),
      {
        operation: "DOWNLOAD_PLAYLIST",
        url: "https://www.youtube.com/playlist?list=" + info.playlistId,
        playlist_id: info.playlistId,
      },
      true
    );
    addAction(
      t("popup_register_playlist", null, "Register & download"),
      {
        operation: "REGISTER_PLAYLIST",
        url: "https://www.youtube.com/playlist?list=" + info.playlistId,
        playlist_id: info.playlistId,
      },
      false
    );
  } else if (info.kind === "youtube") {
    pageInfo.textContent = t("popup_page_youtube", null,
      "Use the download buttons on YouTube video/channel pages or in the feed.");
  } else {
    pageInfo.textContent = t("popup_page_other", null,
      "Open a YouTube page to operate from here.");
  }
})();
