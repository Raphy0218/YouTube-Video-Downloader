// YouTube Video Downloader — background (Chrome MV3 service worker / Firefox background page)
// 役割: content script / popup からの依頼を Native Messaging Host へ中継するだけ。
// ダウンロード処理・Cookie収集は一切しない。
"use strict";

const HOST_NAME = "com.rafy.youtube_video_downloader";
const api = globalThis.browser ?? globalThis.chrome;
const IS_FIREFOX = typeof globalThis.browser !== "undefined" &&
  typeof globalThis.browser.runtime?.getBrowserInfo === "function";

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

function sendNative(request) {
  return new Promise((resolve) => {
    let settled = false;
    const done = (value) => {
      if (!settled) {
        settled = true;
        resolve(value);
      }
    };
    try {
      const maybePromise = api.runtime.sendNativeMessage(
        HOST_NAME,
        request,
        (response) => {
          const err = api.runtime.lastError;
          if (err) {
            done({
              request_id: request.request_id,
              status: "app_not_running",
              message: t("bg_app_not_connected", [err.message],
                "Could not connect to the Windows app. Register the Native Messaging Host in the app's \"Browser integration\" screen and start the app. ($1)"),
              app_running: false,
            });
          } else {
            done(response);
          }
        }
      );
      // Firefox (browser.*) は Promise を返す
      if (maybePromise && typeof maybePromise.then === "function") {
        maybePromise.then(done, (err) => {
          done({
            request_id: request.request_id,
            status: "app_not_running",
            message: t("bg_app_not_connected",
              [String(err && err.message ? err.message : err)],
              "Could not connect to the Windows app. Register the Native Messaging Host in the app's \"Browser integration\" screen and start the app. ($1)"),
            app_running: false,
          });
        });
      }
    } catch (e) {
      done({
        request_id: request.request_id,
        status: "error",
        message: t("bg_native_send_failed", [String(e)],
          "Failed to send the Native Messaging request: $1"),
        app_running: false,
      });
    }
    // 念のためのタイムアウト（ホスト側の待ちは最大20秒）
    setTimeout(() => {
      done({
        request_id: request.request_id,
        status: "error",
        message: t("response_timeout", null,
          "The response timed out. Check that the app is running."),
        app_running: false,
      });
    }, 30000);
  });
}

function newRequestId() {
  if (globalThis.crypto && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return "req-" + Date.now().toString(36) + "-" +
    Math.random().toString(36).slice(2, 12);
}

const ALLOWED_OPERATIONS = new Set([
  "DOWNLOAD_VIDEO",
  "DOWNLOAD_CHANNEL",
  "REGISTER_CHANNEL",
  "DOWNLOAD_PLAYLIST",
  "REGISTER_PLAYLIST",
  "GET_APP_STATUS",
  "GET_JOB_STATUS",
]);

api.runtime.onMessage.addListener((message, _sender, sendResponse) => {
  if (!message || message.type !== "yvd-request" || !message.request) {
    return false;
  }
  const incoming = message.request;
  if (!ALLOWED_OPERATIONS.has(incoming.operation)) {
    sendResponse({
      request_id: incoming.request_id || "unknown",
      status: "error",
      message: t("bg_unknown_operation", null, "Unknown operation."),
      app_running: false,
    });
    return false;
  }
  // 拡張側でも余計なフィールドを落としてから送る（コマンド・パス等は渡さない）
  const request = {
    request_id: String(incoming.request_id || newRequestId()),
    operation: incoming.operation,
    source_browser: IS_FIREFOX ? "firefox" : "chrome",
    preset_id: "default",
    timestamp: Date.now(),
  };
  if (typeof incoming.url === "string" && incoming.url) request.url = incoming.url;
  if (typeof incoming.video_id === "string" && incoming.video_id) request.video_id = incoming.video_id;
  if (typeof incoming.channel_id === "string" && incoming.channel_id) request.channel_id = incoming.channel_id;
  if (typeof incoming.playlist_id === "string" && incoming.playlist_id) request.playlist_id = incoming.playlist_id;
  if (typeof incoming.job_id === "string" && incoming.job_id) request.job_id = incoming.job_id;

  sendNative(request).then(sendResponse);
  return true; // async sendResponse
});
