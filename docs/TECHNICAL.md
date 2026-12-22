# YouTube Video Downloader — 開発者向け技術資料（v2）

> **v2変更点**: アイコンをフィルム型ピクトグラム（YouTube Community Downloaderのアイコンの画像ピクトグラムを動画ファイルのピクトグラムに差し替えたもの）に変更のみ。機能はv1と同一です。

## 構成
3つの独立コンポーネントで構成し、共通の通信仕様（Native Messaging）で連携します。

| コンポーネント | 実装 | 役割 |
|---|---|---|
| Windowsアプリ | Rust + egui/eframe | GUI、キュー/履歴/スケジュール/エンジン管理、ブラウザ連携 |
| CLI | Rust（core共通） | コマンドライン操作、定期取得チェック（タスクスケジューラ連携） |
| Native Messaging Host | Rust | ブラウザ拡張とアプリの中継 |
| Chrome拡張 | Manifest V3 | YouTubeページへのボタン表示、操作送信 |
| Firefox拡張 | WebExtensions (MV2) | 同上（共通JSコード） |

Windows側は Cargo ワークスペースです。

```
windows/
  crates/core/         yvd-core: 全ロジック（GUI依存なし）
  crates/app/          YouTubeVideoDownloader.exe（GUI）
  crates/cli/          YouTubeVideoDownloaderCLI.exe
  crates/native-host/  YouTubeVideoDownloaderNativeHost.exe
```

採用理由: 単一の静的実行ファイルで配布でき（crt-static、VC++ランタイム不要）、
core を GUI/CLI/Host で共有でき、エンジン分離の境界を型で守れるため。
.NET SDK が対象PCで確実に使える状態ではなかったことも理由の一つです。

## エンジン分離
取得エンジン（初期実装: yt-dlp）は本体と完全に分離しています。

- GUI/Core は `Engine` トレイト（情報取得 / 形式一覧 / 取得 / 進捗 / キャンセル /
  バージョン / ヘルスチェック）越しにのみエンジンへアクセスします。
- エンジン実体は `%APPDATA%\YouTubeVideoDownloader\engines\` 配下で
  `current` / `previous` / `experimental` の3スロット管理です。
  バージョンフォルダ（`Windows\v2` 等）は書き換えません。
- 初回起動時に同梱の初期エンジン（`engines\yt-dlp.exe`）を current へコピーします。
  PATH 上の yt-dlp はフォールバックとして検出します。
- 更新: 公式 GitHub リリース（安定版 `yt-dlp/yt-dlp`、実験版
  `yt-dlp/yt-dlp-nightly-builds`）のみを参照し、`SHA2-256SUMS` で
  SHA-256 を検証 → 一時領域へ取得 → `--version` ヘルスチェック →
  スロット切り替え（current→previous へ退避）を行います。
  失敗時は自動で旧エンジンへロールバックします。更新途中で電源が落ちても
  旧エンジンが壊れないよう、切り替えは検証完了後のリネームのみです。
- エラーは通信/サーバー/対応形式なし/エンジン不適合/認証・権限/保存先/
  ディスク容量/依存ファイル/キャンセル に分類し、無限再試行はしません。
  再試行は設定回数まで、再試行可能な分類のみです。
- FFmpeg は同梱せず、設定パス → `C:\ffmpeg\bin\ffmpeg.exe` → PATH の順で検出します。
  結合はストリームコピー優先で、不要な再エンコードは行いません
  （音声コーデックを明示指定した場合の変換のみ例外）。

## データ保存
すべて `%APPDATA%\YouTubeVideoDownloader\` 配下（環境変数 `YVD_DATA_DIR` で上書き可）。

- `settings.json` / `queue.json` / `history.json` / `channels.json` /
  `archive.json`（取得済み動画ID）/ `processed.json`（処理済みリクエストID）
  — いずれも一時ファイル＋リネームのアトミック書き込み。破損時は `.bak` へ退避して初期化。
- `engines/` エンジンスロット、`inbox/`・`responses/` ブラウザ連携、
  `logs/` ログ（秘密情報は記録しない）、`temp/` ジョブ一時ファイル。
- キューは再起動後も復元され、実行中だったジョブは一時停止状態で戻ります
  （部分ファイルは保持され、再開時に続きから取得します）。

## ブラウザ連携プロトコル
- Host名: `com.rafy.youtube_video_downloader`
- Chrome拡張IDはマニフェスト `key` で固定、Firefoxは gecko ID 固定。
  登録はアプリの「ブラウザ連携」画面（または CLI `--register-native-host` 相当の
  `register-native-host` コマンド）から、HKCU レジストリと
  `%APPDATA%\YouTubeVideoDownloader\native-host\` 配下のマニフェストで行います。
  管理者権限は不要です。
- メッセージ: リクエストID / 操作種別（DOWNLOAD_VIDEO, DOWNLOAD_CHANNEL,
  REGISTER_CHANNEL, DOWNLOAD_PLAYLIST, REGISTER_PLAYLIST,
  GET_APP_STATUS, GET_JOB_STATUS）/ URL / 動画・チャンネル・再生リストID /
  送信元ブラウザ / プリセットID / タイムスタンプ。
  ホストとアプリの両方で入力検証を行い、YouTubeドメイン以外のURL、
  不正なID、未知の操作は拒否します。拡張機能からコマンドやファイルパスを
  指定することはできません。
- Host→アプリ間は `inbox\` へのアトミックなファイル投入＋ `responses\` の
  ポーリング（最大20秒）です。アプリ未起動時は Host がアプリを起動します
  （GET_APP_STATUS のみ起動しません）。アプリは単一インスタンスで、
  ハートビートファイルで生存判定します。処理済みリクエストIDを記録し、
  再送による二重登録を防ぎます。

## ダウンロード処理
- 形式選択: コンテナ（MP4/MKV/WebM/元形式）と動画・音声コーデックを分けて扱い、
  格納不可能な組み合わせは理由付きで選択不可にします。
  自動設定は、ONにした時点の設定を基準スナップショットとして保存し、
  その範囲で最適形式を選びます（動画のみ/音声のみ等のユーザー選択を尊重）。
- ジョブごとに一時フォルダへ取得し、完了＋検証後に正式な保存先へ移動します。
  ファイル名テンプレート: `{title} {channel} {date} {id} {resolution} {codec}`。
  既存ファイルは スキップ/上書き/リネーム から選択できます。
  重複判定は動画ID基準（archive）です。
- チャンネル単位: フラットプレイリスト列挙（上限付き）→ プレビュー選択 →
  取得済み除外 → 一括キュー登録。大量動画でもメモリが急増しないよう
  軽量なエントリのみ保持し、一覧は仮想化表示します。
- 定期取得: アプリ起動中のスケジューラ（60秒tick）と
  CLI `check-scheduled`（タスクスケジューラから実行可能）の両対応。
  確認間隔はチャンネルごとに設定でき、アクセスは逐次・間隔を空けて行います。

## セキュリティ / コンプライアンス
- 取得は権利を有する・許可を得ているコンテンツなど適法な範囲を想定し、
  アプリ内とREADMEに明示しています。
- DRM・アクセス制御の回避機能はありません。ログインはユーザーのCookie
  （cookies.txt指定／ブラウザから読み取り）のみで、PC内でのみ使います。
  非公開/会員限定コンテンツへの無許可アクセス手段は提供しません。
- エンジン更新は公式リリース＋ハッシュ検証のみ。エンジンを管理者権限で実行しません。
- Native Messaging の送信元は拡張ID固定で制限し、入力検証を必須としています。

## ビルド手順
Windows PC（Rust stable、MSVCツールチェーン）で:

```powershell
cd windows
$env:CARGO_TARGET_DIR = "D:\build\yvd-target"   # C: を圧迫しないため
cargo build --release
cargo test -p yvd-core
```

生成物: `YouTubeVideoDownloader.exe` / `YouTubeVideoDownloaderCLI.exe` /
`YouTubeVideoDownloaderNativeHost.exe`。
リリースプロファイルは fat LTO / codegen-units=1 / strip / crt-static です。

拡張機能はビルド不要で、`Chrome\v2` / `Firefox\v2` のフォルダをそのまま読み込みます。
Chrome/Firefoxで共通のJSコードを使い、マニフェストのみ分離しています。
