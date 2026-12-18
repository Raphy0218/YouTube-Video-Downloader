# YouTube Video Downloader

> A Windows desktop app for managing and downloading YouTube media you have
> the rights to, with Chrome / Firefox extensions for one-click handoff
> from the browser. 48 UI languages with automatic system-language
> detection. Licensed under GPL-3.0-or-later.
>
> 日本語の説明は以下をご覧ください。

Designer: Raphy0218, Muse AI
Creator: Muse AI

![YouTube Video Downloader](docs/screenshot.png)

YouTube専用のメディア管理・ダウンロードアプリです。
Windowsデスクトップアプリを中心に、Chrome / Firefox 拡張機能と
Native Messagingで連携して、ブラウザからワンクリックで
動画・チャンネルの取得をキューに送れます。

> **利用範囲について**
> 取得は、ご自身が権利を有するコンテンツ、権利者から許可を得ているコンテンツなど、
> 適法に取得可能な範囲で利用してください。DRMやアクセス制御の回避、
> Cookieの収集・取り込みは行いません。会員限定・非公開コンテンツへの
> 不正アクセスも行いません。

## 構成

| コンポーネント | 内容 |
|---|---|
| Windowsアプリ（GUI） | ダウンロード・キュー・履歴・エンジン・定期取得・設定の管理 |
| CLI | コマンドラインからの取得・状態確認・定期チェック |
| Native Messaging Host | ブラウザ拡張とWindowsアプリの橋渡し |
| Chrome拡張機能 | 動画・フィード・チャンネルページにダウンロードボタンを追加 |
| Firefox拡張機能 | 同上（Firefox版） |

取得エンジン（yt-dlp）は本体と分離されており、公式リリースからの
独立更新（ハッシュ検証付き、失敗時は自動ロールバック）ができます。

## 主な機能

- 簡易 / 詳細モード切り替え（常時表示、設定は保存されます）
- 自動設定スイッチ（現在の設定を基準に最適形式を自動選択）
- 動画単体 / チャンネル単位 / チャンネル定期取得
- コンテナ（MP4/MKV/WebM/元形式）とコーデック（AV1/VP9/H.264/H.265、Opus/AAC/FLAC/Vorbis）を
  分けて選択でき、不可能な組み合わせは理由付きで選択不可
- キュー管理（一時停止・再開・キャンセル・優先順位、再起動後も復元）
- 履歴管理、動画ID基準の重複検出
- エンジンの独立更新（公式リリース＋ハッシュ検証、失敗時自動ロールバック、
  安定版/実験版の分離）
- ブラウザ拡張からワンクリック連携（動画・フィード・チャンネル2ボタン）
- 48言語表示（Settings → Language。先頭は System language、次が日本語、以降は話者数の多い順。
  「Settings」と「Language」の表記はどの言語でも英語のままです）
- 左メニュー下部のアイコンから GitHub / Hugging Face / Ko-fi を開けます

対応言語（48）: 日本語 (ja_jp)、English (en_us)、简体中文 (zh_cn)、繁體中文 (zh_tw)、हिन्दी (hi_in)、Español (es_es)、العربية (ar_sa)、Français (fr_fr)、বাংলা (bn_bd)、Português (Brasil) (pt_br)、Русский (ru_ru)、اردو (ur_pk)、Bahasa Indonesia (id_id)、Deutsch (de_de)、मराठी (mr_in)、తెలుగు (te_in)、Türkçe (tr_tr)、தமிழ் (ta_in)、Tiếng Việt (vi_vn)、한국어 (ko_kr)、فارسی (fa_ir)、Hausa (ha_ng)、Kiswahili (sw_ke)、Filipino (fil_ph)、Italiano (it_it)、Basa Jawa (jv_id)、ગુજરાતી (gu_in)、ಕನ್ನಡ (kn_in)、ไทย (th_th)、አማርኛ (am_et)、پښتو (ps_af)、မြန်မာ (my_mm)、മലയാളം (ml_in)、ଓଡ଼ିଆ (or_in)、Українська (uk_ua)、Basa Sunda (su_id)、Bahasa Melayu (ms_my)、Polski (pl_pl)、Nederlands (nl_nl)、Română (ro_ro)、Ελληνικά (el_gr)、Čeština (cs_cz)、Magyar (hu_hu)、Svenska (sv_se)、עברית (he_il)、Dansk (da_dk)、Suomi (fi_fi)、Norsk bokmål (nb_no)

言語ファイルは `locales/` に `ja_jp.json` 形式で保存されており、
exe隣のファイルを編集すると表示に反映されます。

## ダウンロード

ビルド済みの配布zipは [Releases](https://github.com/Raphy0218/YouTube-Video-Downloader/releases/tag/github-v1) から取得できます。

- **Windows**: `YouTube-Video-Downloader-Windows-Github-v1.zip`（アプリ本体・CLI・Native Messaging Host・同梱エンジン）
- **Chrome**: `YouTube-Video-Downloader-Chrome-Github-v1.zip`
- **Firefox**: `YouTube-Video-Downloader-Firefox-Github-v1.zip`

zipを展開して、Windowsアプリを起動してください（インストール不要）。
ブラウザ連携を使う場合は、展開したChrome / Firefox拡張フォルダを
下記の手順で読み込んでください。

## インストールと使い方

必要なもの:

- Windows 10 / 11（64bit）
- FFmpeg（動画と音声の結合に使用。同梱していません）
  PATHが通っていれば自動検出します。無い場合はアプリ内に案内が
  表示されます。設定画面でパス指定もできます。
- インターネット接続（動画情報取得・エンジン更新確認）

クイックスタート:

1. `YouTubeVideoDownloader.exe` を起動する（インストール不要）
2. 初回起動時に同梱エンジンが自動で配置されます
3. URLを貼って「ダウンロード開始」を押すだけです（簡易モード）

詳しい使い方は `MANUAL.md` を参照してください。

## ブラウザ連携

1. Windowsアプリの「ブラウザ連携」画面で
   「Native Messaging Hostを登録」を押す
2. Chrome: `chrome://extensions` でデベロッパーモードをONにし、
   「パッケージ化されていない拡張機能を読み込む」でChrome拡張フォルダを選ぶ
3. Firefox: `about:debugging#/runtime/this-firefox` で
   「一時的なアドオンを読み込む」からFirefox拡張の `manifest.json` を選ぶ
   （未署名のため、Firefox再起動で外れます）

拡張機能はCookie・認証情報を収集しません。送るのは動画/チャンネルの
URLとID、操作種別だけです。手順の詳細は各拡張フォルダの `README.md` を
参照してください。

## データの保存場所

ダウンロードしたファイルの保存先フォルダの初期値は `downloads` です。
画面にはそのまま `downloads` と表示され、実際にはexeと同じ場所の
`downloads` フォルダ（無ければ自動作成）に保存されます。相対パスで
指定した場合はexeの場所基準、絶対パスで指定した場合はその場所に
保存されます。保存先は画面でいつでも変更できます。

設定・キュー・履歴・エンジンは `%APPDATA%\YouTubeVideoDownloader\` に
保存されます。アプリのフォルダ自体は、初期保存先の `downloads`
フォルダ作成以外は書き換えません。新しいバージョンは別フォルダに
並べて置けます（設定は引き継がれます）。

## ビルド

WindowsアプリはRust製（egui/eframe）です。

```powershell
cd windows
cargo build --release
```

成果物は `target\release\` に
`YouTubeVideoDownloader.exe` / `YouTubeVideoDownloaderCLI.exe` /
`YouTubeVideoDownloaderNativeHost.exe` として出力されます。
取得エンジン（yt-dlp）は同梱せず、初回起動時に配置するか、
アプリのエンジン画面から公式リリースを取得してください。
アイコン画像（PNG/ICO）が無い環境でもビルドは通ります
（その場合はプレースホルダ画像が使われます）。

Chrome / Firefox 拡張機能はビルド不要で、フォルダをそのまま
読み込めます。ただしリポジトリにはバイナリのアイコン画像
（`icons/*.png`）を含めていないため、リポジトリから読み込む場合は
アイコン画像を別途配置してください（配布フォルダには同梱されています）。

## ライセンス

YouTube Video Downloader 本体（Windowsアプリ / CLI /
Native Messaging Host / Chrome拡張 / Firefox拡張）は
**GPL-3.0-or-later** です。

```
Copyright (C) 2026 Raphy0218
SPDX-License-Identifier: GPL-3.0-or-later
```

全文は `LICENSE` を参照してください。同梱エンジン yt-dlp
（Unlicense、別プログラム）、FFmpeg（同梱なし）、Rust依存クレート、
GitHub / Hugging Face / Ko-fi の公式ブランドアイコン（各社の商標）は
それぞれのライセンス・条件に従います。詳細は `LICENSES.md` を
参照してください。

## リンク

- GitHub: https://github.com/Raphy0218/YouTube-Video-Downloader
- Hugging Face: https://huggingface.co/Raphy0218/YouTube-Video-Downloader
- Ko-fi（ドネート）: https://ko-fi.com/raphymain

---

## Github v1 同梱物・変更点

> **Github v1変更点**: 48言語対応（System language＋日本語＋話者数の多い順に46言語）と、
> 左メニュー下部へのソーシャルアイコン（GitHub / Hugging Face / Ko-fi）追加、
> 初期保存先フォルダの相対指定 `downloads` 化、GPL-3.0-or-later化。
> 内部バージョンは2.1.0です。フォルダ名は今後 `Github v1`、`Github v2`… と付けます。

Windows版 Github v1 の同梱物:

- `YouTubeVideoDownloader.exe` — メインアプリ（GUI）
- `YouTubeVideoDownloaderCLI.exe` — コマンドライン版
- `YouTubeVideoDownloaderNativeHost.exe` — ブラウザ連携用ホスト
- `engines\yt-dlp.exe` — 初期取得エンジン（公式 yt-dlp、Unlicense）
- `README.md` — このファイル
- `LICENSE` — GPL-3.0-or-later 全文
- `MANUAL.md` — ユーザーマニュアル
- `docs\TECHNICAL.md` — 開発者向け技術資料
- `TEST_RESULTS.md` — テスト結果
- `LICENSES.md` — ライセンス・依存関係
- `locales\` — 言語ファイル48件（`ja_jp.json` 形式。編集すると表示に反映されます）
- `source\` — ソースコード一式
