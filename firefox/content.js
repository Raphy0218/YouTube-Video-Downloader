// YouTube Video Downloader — content script
// YouTubeページにダウンロード用ボタンを追加し、操作をbackground経由で
// Windowsアプリへ渡す。Cookie・認証情報は一切収集しない。
// ページ構造が変わって挿入先が見つからない場合は無理に表示しない。
"use strict";

(() => {
  if (window.__yvdInjected) return;
  window.__yvdInjected = true;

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

  const DOWNLOAD_SVG =
    '<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">' +
    '<path fill="currentColor" d="M11 3h2v9.17l3.59-3.58L18 10l-6 6-6-6 1.41-1.41L11 12.17V3z"/>' +
    '<path fill="currentColor" d="M5 19h14v2H5z"/></svg>';
  const REGISTER_SVG =
    '<svg viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">' +
    '<path fill="currentColor" d="M12 22c1.1 0 2-.9 2-2h-4a2 2 0 0 0 2 2zm6-6v-5c0-3.07-1.63-5.64-4.5-6.32V4a1.5 1.5 0 0 0-3 0v.68C7.64 5.36 6 7.92 6 11v5l-2 2v1h16v-1l-2-2z"/>' +
    '<path fill="#e62117" d="M17.5 13.5h1.6v3.1l1.2-1.2.9.9-2.9 2.9-2.9-2.9.9-.9 1.2 1.2z"/></svg>';

  // ---------- ユーティリティ ----------

  function newRequestId() {
    if (globalThis.crypto && typeof crypto.randomUUID === "function") {
      return crypto.randomUUID();
    }
    return "req-" + Date.now().toString(36) + "-" +
      Math.random().toString(36).slice(2, 12);
  }

  function sendRequest(request) {
    request.request_id = newRequestId();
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
            if (err) {
              done({
                status: "error",
                message: t("content_background_error", [err.message],
                  "Could not connect to the extension background: $1"),
              });
            } else {
              done(response || { status: "error", message: t("no_response", null, "No response was received.") });
            }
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
      setTimeout(
        () => done({ status: "error", message: t("response_timeout", null, "The response timed out. Check that the app is running.") }),
        35000
      );
    });
  }

  let toastTimer = null;
  function showToast(text, kind) {
    let toast = document.getElementById("yvd-toast");
    if (!toast) {
      toast = document.createElement("div");
      toast.id = "yvd-toast";
      document.body.appendChild(toast);
    }
    toast.textContent = text;
    toast.className = "yvd-toast yvd-toast-" + (kind || "info") + " yvd-toast-show";
    if (toastTimer) clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      toast.classList.remove("yvd-toast-show");
    }, 4500);
  }

  async function runOperation(button, request, pendingText) {
    if (button.dataset.yvdBusy === "1") return;
    button.dataset.yvdBusy = "1";
    button.classList.add("yvd-busy");
    showToast(pendingText, "info");
    const response = await sendRequest(request);
    button.dataset.yvdBusy = "";
    button.classList.remove("yvd-busy");
    const okStatuses = ["queued", "started", "accepted", "ok"];
    if (okStatuses.includes(response.status)) {
      showToast(response.message || t("queued_message", null, "Added to the queue."), "ok");
    } else if (response.status === "duplicate") {
      showToast(response.message || t("content_duplicate", null, "Already registered."), "warn");
    } else {
      showToast(response.message || t("generic_error", null, "An error occurred."), "error");
    }
    return response;
  }

  function makeButton(className, svg, label, title) {
    const button = document.createElement("button");
    button.type = "button";
    button.className = className;
    button.title = title;
    button.setAttribute("aria-label", title);
    button.innerHTML = svg + (label ? '<span class="yvd-btn-label"></span>' : "");
    if (label) button.querySelector(".yvd-btn-label").textContent = label;
    return button;
  }

  // ---------- URL判定 ----------

  function currentVideoId() {
    const url = new URL(location.href);
    if (url.pathname === "/watch") return url.searchParams.get("v");
    const shorts = url.pathname.match(/^\/shorts\/([A-Za-z0-9_-]{6,20})/);
    if (shorts) return shorts[1];
    const live = url.pathname.match(/^\/live\/([A-Za-z0-9_-]{6,20})/);
    if (live) return live[1];
    return null;
  }

  const CHANNEL_TAB_SUFFIXES = [
    "/videos", "/shorts", "/streams", "/live", "/playlists",
    "/community", "/channels", "/about", "/featured", "/podcasts",
    "/releases", "/store", "/membership",
  ];

  function channelBasePath(pathname) {
    let path = pathname.replace(/\/+$/, "");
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
      return path;
    }
    return null;
  }

  function currentPlaylistId() {
    const url = new URL(location.href);
    if (url.pathname !== "/playlist") return null;
    const id = url.searchParams.get("list");
    return id && /^[A-Za-z0-9_-]{2,64}$/.test(id) ? id : null;
  }

  function currentChannelUrl() {
    const base = channelBasePath(location.pathname);
    if (!base) return null;
    return location.origin + base;
  }

  function videoIdFromHref(href) {
    if (!href) return null;
    try {
      const url = new URL(href, location.origin);
      if (url.pathname === "/watch") return url.searchParams.get("v");
      const m = url.pathname.match(/^\/(?:shorts|live)\/([A-Za-z0-9_-]{6,20})/);
      if (m) return m[1];
    } catch (_e) {
      return null;
    }
    return null;
  }

  // ---------- 動画視聴ページ ----------

  const WATCH_ANCHORS = [
    "ytd-watch-metadata #top-level-buttons-computed",
    "#actions #top-level-buttons-computed",
    "ytd-watch-metadata #actions-inner #menu",
    "#above-the-fold #top-level-buttons-computed",
    "ytd-menu-renderer #top-level-buttons-computed",
  ];

  function ensureWatchButton() {
    const videoId = currentVideoId();
    const existing = document.getElementById("yvd-watch-btn");
    if (!videoId) {
      if (existing) existing.remove();
      return;
    }
    let anchor = null;
    for (const selector of WATCH_ANCHORS) {
      anchor = document.querySelector(selector);
      if (anchor) break;
    }
    if (!anchor) return; // 挿入先がなければ無理に表示しない
    if (existing && existing.parentElement === anchor) {
      existing.dataset.videoId = videoId;
      return;
    }
    if (existing) existing.remove();
    const button = makeButton(
      "yvd-btn yvd-btn-pill",
      DOWNLOAD_SVG,
      t("content_download", null, "Download"),
      t("content_download_video_tooltip", null, "Download this video with YouTube Video Downloader")
    );
    button.id = "yvd-watch-btn";
    button.dataset.videoId = videoId;
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const id = button.dataset.videoId || currentVideoId();
      if (!id) return;
      runOperation(
        button,
        {
          operation: "DOWNLOAD_VIDEO",
          url: "https://www.youtube.com/watch?v=" + id,
          video_id: id,
        },
        t("sending_to_app", null, "Sending to the Windows app…")
      );
    });
    anchor.appendChild(button);
  }

  // ---------- ショートページ ----------

  const SHORTS_ANCHORS = [
    "ytd-reel-video-renderer[is-active] #actions",
    "ytd-reel-video-renderer #actions",
    "ytd-shorts #actions",
    "#shorts-container #actions",
  ];

  function ensureShortsButton() {
    const url = new URL(location.href);
    const m = url.pathname.match(/^\/shorts\/([A-Za-z0-9_-]{6,20})/);
    const existing = document.getElementById("yvd-shorts-btn");
    if (!m) {
      if (existing) existing.remove();
      return;
    }
    const videoId = m[1];
    let anchor = null;
    for (const selector of SHORTS_ANCHORS) {
      anchor = document.querySelector(selector);
      if (anchor) break;
    }
    if (!anchor) return; // DOMが特殊で挿入先がなければ無理に表示しない
    if (existing && existing.parentElement === anchor) {
      existing.dataset.videoId = videoId;
      return;
    }
    if (existing) existing.remove();
    const button = makeButton(
      "yvd-btn yvd-btn-pill",
      DOWNLOAD_SVG,
      t("content_download", null, "Download"),
      t("content_download_video_tooltip", null,
        "Download this video with YouTube Video Downloader")
    );
    button.id = "yvd-shorts-btn";
    button.dataset.videoId = videoId;
    button.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      const id = button.dataset.videoId;
      if (!id) return;
      runOperation(
        button,
        {
          operation: "DOWNLOAD_VIDEO",
          url: "https://www.youtube.com/shorts/" + id,
          video_id: id,
        },
        t("sending_to_app", null, "Sending to the Windows app…")
      );
    });
    anchor.appendChild(button);
  }

  // ---------- チャンネルページ ----------

  const CHANNEL_ANCHORS = [
    // Current YouTube channel header (2026): subscribe button row
    "yt-page-header-renderer yt-flexible-actions-view-model .ytFlexibleActionsViewModelActionRow",
    "yt-page-header-renderer .ytPageHeaderViewModelFlexibleActions",
    "yt-flexible-actions-view-model",
    "ytd-c4-tabbed-header-renderer #buttons",
    "#channel-header #buttons",
    "yt-page-header-renderer #buttons",
    "#inner-header-container #buttons",
    "ytd-channel-header-renderer #buttons",
    "#channel-container #buttons",
  ];

  function ensureChannelButtons() {
    const channelUrl = currentChannelUrl();
    const existingWrap = document.getElementById("yvd-channel-btns");
    if (!channelUrl) {
      if (existingWrap) existingWrap.remove();
      return;
    }
    let anchor = null;
    for (const selector of CHANNEL_ANCHORS) {
      anchor = document.querySelector(selector);
      if (anchor) break;
    }
    if (!anchor) return;
    if (existingWrap && existingWrap.parentElement === anchor) {
      existingWrap.dataset.channelUrl = channelUrl;
      return;
    }
    if (existingWrap) existingWrap.remove();

    const wrap = document.createElement("span");
    wrap.id = "yvd-channel-btns";
    wrap.className = "yvd-channel-btns";
    wrap.dataset.channelUrl = channelUrl;

    const downloadBtn = makeButton(
      "yvd-btn yvd-btn-pill yvd-btn-channel",
      DOWNLOAD_SVG,
      t("download_channel", null, "Download channel"),
      t("content_download_channel_tooltip", null, "Download this channel's videos in bulk")
    );
    downloadBtn.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      runOperation(
        downloadBtn,
        { operation: "DOWNLOAD_CHANNEL", url: wrap.dataset.channelUrl },
        t("content_sending_channel", null, "Sending the channel fetch to the Windows app…")
      );
    });

    const registerBtn = makeButton(
      "yvd-btn yvd-btn-pill yvd-btn-register",
      REGISTER_SVG,
      t("content_register", null, "Register & download"),
      t("content_register_tooltip", null, "Register for periodic fetching and start the first download")
    );
    registerBtn.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      runOperation(
        registerBtn,
        { operation: "REGISTER_CHANNEL", url: wrap.dataset.channelUrl },
        t("content_sending_register", null, "Sending the periodic-fetch registration to the Windows app…")
      );
    });

    wrap.appendChild(downloadBtn);
    wrap.appendChild(registerBtn);
    anchor.appendChild(wrap);
  }

  // ---------- 再生リストページ ----------

  const PLAYLIST_ANCHORS = [
    "ytd-playlist-header-renderer #actions",
    "ytd-playlist-header-renderer .metadata-action-bar",
    "#header ytd-playlist-header-renderer",
    "ytd-browse[page-subtype='playlist'] #header",
    "yt-page-header-renderer",
  ];

  function ensurePlaylistButtons() {
    const playlistId = currentPlaylistId();
    const existingWrap = document.getElementById("yvd-playlist-btns");
    if (!playlistId) {
      if (existingWrap) existingWrap.remove();
      return;
    }
    let anchor = null;
    for (const selector of PLAYLIST_ANCHORS) {
      anchor = document.querySelector(selector);
      if (anchor) break;
    }
    if (!anchor) return;
    if (existingWrap && existingWrap.parentElement === anchor) {
      existingWrap.dataset.playlistId = playlistId;
      return;
    }
    if (existingWrap) existingWrap.remove();

    const wrap = document.createElement("span");
    wrap.id = "yvd-playlist-btns";
    wrap.className = "yvd-channel-btns";
    wrap.dataset.playlistId = playlistId;
    const playlistUrl = () =>
      "https://www.youtube.com/playlist?list=" + wrap.dataset.playlistId;

    const downloadBtn = makeButton(
      "yvd-btn yvd-btn-pill yvd-btn-channel",
      DOWNLOAD_SVG,
      t("download_playlist", null, "Download playlist"),
      t("content_download_playlist_tooltip", null, "Download this playlist in bulk")
    );
    downloadBtn.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      runOperation(
        downloadBtn,
        {
          operation: "DOWNLOAD_PLAYLIST",
          url: playlistUrl(),
          playlist_id: wrap.dataset.playlistId,
        },
        t("content_sending_playlist", null, "Sending the playlist fetch to the Windows app…")
      );
    });

    const registerBtn = makeButton(
      "yvd-btn yvd-btn-pill yvd-btn-register",
      REGISTER_SVG,
      t("content_register", null, "Register & download"),
      t("content_register_playlist_tooltip", null,
        "Register for periodic fetching and start the first download")
    );
    registerBtn.addEventListener("click", (event) => {
      event.preventDefault();
      event.stopPropagation();
      runOperation(
        registerBtn,
        {
          operation: "REGISTER_PLAYLIST",
          url: playlistUrl(),
          playlist_id: wrap.dataset.playlistId,
        },
        t("content_sending_register", null,
          "Sending the periodic-fetch registration to the Windows app…")
      );
    });

    wrap.appendChild(downloadBtn);
    wrap.appendChild(registerBtn);
    anchor.appendChild(wrap);
  }

  // ---------- 動画フィード ----------

  const CARD_SELECTORS = [
    "ytd-rich-item-renderer",
    "ytd-video-renderer",
    "ytd-grid-video-renderer",
    "ytd-compact-video-renderer",
    "ytd-playlist-video-renderer",
    "yt-lockup-view-model",
  ].join(",");

  function ensureFeedButtons() {
    const cards = document.querySelectorAll(CARD_SELECTORS);
    for (const card of cards) {
      const link = card.querySelector(
        'a[href*="/watch?v="], a[href*="/shorts/"], a[href*="/live/"]'
      );
      const videoId = link ? videoIdFromHref(link.getAttribute("href")) : null;
      if (!videoId) continue;

      let button = card.querySelector(":scope .yvd-feed-btn");
      if (button) {
        // カードが再利用されて別動画になったら付け替える
        button.dataset.videoId = videoId;
        continue;
      }
      // 3点リーダー（メニュー）付近を探す。見つからなければ表示しない。
      const menu =
        card.querySelector("ytd-menu-renderer") ||
        card.querySelector("#menu") ||
        card.querySelector(".yt-lockup-metadata-view-model__menu-button") ||
        card.querySelector('button[aria-label*="操作"]')?.parentElement ||
        card.querySelector('button[aria-label*="More actions"]')?.parentElement;
      if (!menu) continue;

      button = makeButton(
        "yvd-btn yvd-btn-icon yvd-feed-btn",
        DOWNLOAD_SVG,
        "",
        t("content_feed_tooltip", null, "Download with YouTube Video Downloader")
      );
      button.dataset.videoId = videoId;
      button.addEventListener("click", (event) => {
        event.preventDefault();
        event.stopPropagation();
        const id = button.dataset.videoId;
        if (!id) return;
        runOperation(
          button,
          {
            operation: "DOWNLOAD_VIDEO",
            url: "https://www.youtube.com/watch?v=" + id,
            video_id: id,
          },
          t("sending_to_app", null, "Sending to the Windows app…")
        );
      });
      menu.parentElement.insertBefore(button, menu);
    }
  }

  // ---------- 監視・SPA遷移 ----------

  let scanScheduled = false;
  function scan() {
    scanScheduled = false;
    try {
      ensureWatchButton();
      ensureShortsButton();
      ensureChannelButtons();
      ensurePlaylistButtons();
      ensureFeedButtons();
    } catch (_e) {
      // YouTube側のDOM変更で失敗してもページ動作を妨げない
    }
  }
  function scheduleScan() {
    if (scanScheduled) return;
    scanScheduled = true;
    setTimeout(scan, 250);
  }

  const observer = new MutationObserver(scheduleScan);
  observer.observe(document.documentElement, { childList: true, subtree: true });

  let lastUrl = location.href;
  setInterval(() => {
    if (location.href !== lastUrl) {
      lastUrl = location.href;
      scheduleScan();
    }
  }, 800);
  window.addEventListener("yt-navigate-finish", scheduleScan);
  window.addEventListener("popstate", scheduleScan);

  scan();
})();
