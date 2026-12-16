# YouTube Video Downloader — ブラウザ連携プロトコル v1

## Native Messaging
- Host name: `com.rafy.youtube_video_downloader`
- Transport: Chrome/Firefox Native Messaging (4-byte little-endian length-prefixed UTF-8 JSON on stdin/stdout)
- Chrome extension ID (fixed via manifest `key`): `hkjaellboaemdohlfoiefimopbmgemnf`
  - allowed_origins: `chrome-extension://hkjaellboaemdohlfoiefimopbmgemnf/`
- Firefox extension ID: `youtube-video-downloader@rafy.local`
  - allowed_extensions: `["youtube-video-downloader@rafy.local"]`

## Request (extension -> host)
```json
{
  "request_id": "uuid-or-unique-string (8..128 chars, [A-Za-z0-9_-])",
  "operation": "DOWNLOAD_VIDEO | DOWNLOAD_CHANNEL | REGISTER_CHANNEL | GET_APP_STATUS | GET_JOB_STATUS",
  "url": "https://www.youtube.com/watch?v=... (required except GET_APP_STATUS; for GET_JOB_STATUS optional)",
  "video_id": "optional, [A-Za-z0-9_-]{6,20}",
  "channel_id": "optional, [A-Za-z0-9_-]{6,64}",
  "job_id": "optional, only for GET_JOB_STATUS",
  "source_browser": "chrome | firefox",
  "preset_id": "default",
  "timestamp": 1734300000000
}
```
Rules:
- URL must be https and host in {youtube.com, www.youtube.com, m.youtube.com, music.youtube.com, youtu.be} (subdomains of youtube.com allowed). Anything else is rejected.
- Unknown fields are ignored. The extension can never specify commands, file paths, engine args, or output locations.
- `preset_id` other than `"default"` is treated as `"default"` in v1 (reserved).

## Response (host -> extension)
```json
{
  "request_id": "echoed",
  "status": "accepted | queued | started | duplicate | app_not_running | error | ok",
  "message": "Japanese human-readable message",
  "job_id": "optional",
  "app_running": true,
  "app_version": "2.0.0",
  "queue_active": 0,
  "queue_total": 0
}
```
Status meanings:
- `queued`: job added to queue (will auto-start per concurrency settings). Used for DOWNLOAD_VIDEO / DOWNLOAD_CHANNEL.
- `started`: REGISTER_CHANNEL accepted and initial fetch queued/started.
- `duplicate`: same video already queued/downloading or already downloaded (archive), or same channel already registered with no new work.
- `app_not_running`: host could not launch/reach the app within the bounded wait.
- `error`: validation or internal error; `message` explains in Japanese.
- `ok`: GET_APP_STATUS / GET_JOB_STATUS success.
- `accepted`: generic acceptance (reserved).

## Host -> App transport (internal)
- Data dir: `%APPDATA%\YouTubeVideoDownloader\` (override: env `YVD_DATA_DIR`).
- Host writes `inbox\<request_id>.json` atomically (tmp + rename), launches
  `YouTubeVideoDownloader.exe` (sibling of host exe) if the app heartbeat
  (`app-heartbeat.json`, updated every ~2s by GUI) is stale/absent,
  then polls `responses\<request_id>.json` for up to 20 seconds.
- App processes inbox files, writes response atomically, removes inbox file.
- App must be single-instance (heartbeat + lock file); a second launch exits
  after touching `show.request` if another instance is alive.
- If no response within timeout, host replies `app_not_running` (if it could
  not start the app) or `error` with a timeout message. The inbox file is left
  in place so the app can still process it on next start; duplicate request_id
  processing is prevented by the app recording processed request ids.
