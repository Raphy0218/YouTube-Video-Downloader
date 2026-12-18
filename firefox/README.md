# YouTube Video Downloader — Firefox拡張機能 Github v1

Designer: Raphy0218, Muse AI
Creator: Muse AI

> **Github v1変更点**: 48言語対応（ブラウザの表示言語に追随）と、ポップアップ下部へのソーシャルアイコン（GitHub / Hugging Face / Ko-fi）追加。内部バージョン2.1.0。拡張機能IDは従来と同一です。

YouTubeの動画・チャンネル・フィードから、Windowsアプリ「YouTube Video Downloader」へ
ワンクリックでダウンロード操作を送る拡張機能です。ダウンロード処理自体はWindowsアプリが行います。

## インストール（一時的なアドオンとして読み込む）
1. 先にWindowsアプリを起動し、「ブラウザ連携」画面で「Native Messaging Hostを登録」を押す
2. Firefoxで `about:debugging#/runtime/this-firefox` を開く
3. 「一時的なアドオンを読み込む」で、このフォルダ（`Firefox\Github v1`）の `manifest.json` を選ぶ
4. YouTubeを開くと、動画ページのアクション行・フィードの各動画・チャンネルページに
   ダウンロードボタンが表示されます

注意: 一時的なアドオンはFirefoxを再起動すると外れます。恒久インストールには
Mozillaの署名（AMO）が必要です（Github v1でも未署名配布のため一時読み込み方式です）。

## できること
- 動画視聴ページ: 高評価・共有などが並ぶアクション行の「ダウンロード」ボタン
- 動画フィード（ホーム/登録チャンネル/チャンネル内一覧/検索結果など）: 各動画の3点リーダー付近のアイコン
- チャンネルページ: 「チャンネルをダウンロード」と「登録してダウンロード（定期取得）」の2ボタン
- ツールバーのポップアップ: アプリ接続状態の確認と、現在のタブに対する操作（下部にGitHub / Hugging Face / Ko-fiのアイコン）
- 表示言語: ブラウザの表示言語に合わせて48言語で表示します（未対応言語は英語）

操作するとWindowsアプリが自動起動し、既定設定でキューに追加されて自動開始します。
画質などの質問は出ません（アプリ側の既定設定が使われます）。

## プライバシー・権限
- Cookie・認証情報は収集しません。送るのは動画/チャンネルのURLとID、操作種別だけです
- 権限: `nativeMessaging`（Windowsアプリ連携）、`tabs`（ポップアップで現在のタブ判定）、
  YouTubeドメインへのホスト権限（ボタン表示のため）
- 取得は、権利を有する・許可を得ているコンテンツなど、適法に取得可能な範囲で利用してください

## ファイル構成
- `manifest.json` — WebExtensions（Manifest V2、gecko ID固定）
- `background.js` — Native Messaging中継（Chrome版と共通コード）
- `content.js` / `content.css` — YouTubeページへのボタン挿入（MutationObserver・SPA遷移対応）
- `popup.html` / `popup.js` / `popup.css` — 接続状態と操作
- `icons/` — アイコン一式（アプリ/拡張アイコンはオリジナル。GitHub / Hugging Face / Ko-fiのソーシャルアイコンは各社の公式ブランドアセットで、出典・利用条件はWindows版の `LICENSES.md` を参照）
- `_locales/` — 言語ファイル48件

## ライセンス
この拡張機能は YouTube Video Downloader 本体と同様に
**GPL-3.0-or-later**（Copyright (C) 2026 Raphy0218）です。
全文は同梱の `LICENSE` を参照してください。
GitHub / Hugging Face / Ko-fi のソーシャルアイコンは各社の商標で、
GPLの対象外です（出典・利用条件はWindows版の `LICENSES.md` を参照）。
