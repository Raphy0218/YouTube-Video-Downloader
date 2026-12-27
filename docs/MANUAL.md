# YouTube Video Downloader ユーザーマニュアル（v1.1.0）

> **Github v1変更点**: 48言語対応とソーシャルアイコン（GitHub / Hugging Face / Ko-fi）追加。内部バージョン2.1.0。

## 1. はじめに
YouTube Video Downloader は、YouTubeの動画・音声を管理・取得するための
Windowsアプリです。Chrome / Firefox 拡張機能と連携できます。

取得は、ご自身が権利を有するコンテンツ、権利者から許可を得ているコンテンツなど、
適法に取得可能な範囲で利用してください。

### 起動
`YouTubeVideoDownloader.exe` をダブルクリックします。インストールは不要です。
初回起動時に、利用範囲の確認と、初期エンジン（yt-dlp）の配置が自動で行われます。

### FFmpegについて
動画と音声の結合に FFmpeg が必要です。同梱していないため、
`C:\ffmpeg\bin\ffmpeg.exe` に置くか、PATHを通してください。
見つからない場合は画面上部に案内が表示されます。
「設定 → 一般」または「エンジン」画面でパスを直接指定することもできます。

## 2. 画面の見方
- 上部バー: 「簡易 / 詳細」モード切り替え（いつでも切り替え可能。入力中のURLや設定は消えません）
- 左メニュー: ダウンロード / チャンネル / 定期取得 / キュー / 履歴 / エンジン / ブラウザ連携 / Settings（下部にGitHub / Hugging Face / Ko-fiのアイコン）
- 下部ステータスバー: エンジンのバージョン、FFmpegの状態、キューの件数

## 3. 動画をダウンロードする（簡易モード）
1. 「ダウンロード」画面でURLを貼ります（貼ると自動で動画情報を取得します）
2. 「動画のみ / 音声のみ」、画質、形式を選びます
3. 保存先フォルダを確認します。初期値は `downloads` で、exeと同じ場所の
   `downloads` フォルダ（無ければ自動作成）に保存されます。相対パスで
   指定した場合はexeの場所基準、絶対パスで指定した場合はその場所に
   保存されます
4. 対象（動画単体 / チャンネル単位 / チャンネル定期取得）を選び、
   「ダウンロード開始」を押します

「自動設定」スイッチをONにすると、ONにした時点の設定を基準に、
取得可能な最適な形式を自動で選びます。動画のみを選んでいれば動画のみ、
音声のみなら音声のみが選ばれます。

## 4. 詳細モード
上部の「詳細」に切り替えると、追加設定が展開されます。

- コンテナ形式（MP4 / MKV / WebM / 元のコンテナを維持）
- 動画コーデック（AV1 / VP9 / H.264 / H.265 / 自動）
- 音声コーデック（Opus / AAC / FLAC / Vorbis / 元の音声を維持）
- 解像度上限、フレームレート上限、HDRの扱い、音声品質
- 字幕取得（言語指定可）、サムネイル取得、メタデータ埋め込み
- ダウンロード並列数、フラグメント並列数
- ファイル名テンプレート（`{title}` `{channel}` `{date}` `{id}` `{resolution}` `{codec}`）
- 保存フォルダ構成（フラット / チャンネル別 / チャンネル＋年別）
- 既存ファイルの処理（スキップ / 上書き / リネーム）
- 再試行回数、一時ファイルフォルダ

コンテナとコーデックは別々に扱います。格納できない組み合わせ
（例: WebMにH.264、MP4にFLAC）は、理由が表示されて選択できません。
元のストリームを無劣化で結合できる場合はそれを優先し、不要な再エンコードはしません。

## 5. チャンネル・再生リスト単位の取得
「チャンネル」画面でチャンネルURL（`@ハンドル`、ハンドル（@なし）、`UC`で始まるチャンネルIDの直打ちも可）または再生リストURLを入力し、「動画一覧を取得」を押します。ダウンロード画面で対象をチャンネル/定期取得にした場合や、定期取得の登録でも同じ直打ち入力が使えます。
一覧から取得したい動画にチェックを入れて「選択した動画をキューに追加」を押します。
取得済みの動画は自動で除外できます（動画IDで判定）。
保存先は、チャンネルならチャンネルごとのフォルダ、再生リストなら再生リスト名の
フォルダになります。チャンネル取得では既定でショート一覧（/shorts）と
ライブ一覧（/streams、アーカイブ含む）も対象です（Settings → ダウンロードで
OFF可）。ショートURL・ライブURLの単体ダウンロードもできます。配信中ライブは
既定で最初から取得し、配信終了までダウンロードが続きます（長時間配信は
容量に注意）。ダウンロード画面の対象選択でも再生リスト／再生リスト定期取得を
選べます。

## 6. チャンネル・再生リスト定期取得
「定期取得」画面で種別（チャンネル／再生リスト）を選んで登録すると、設定した間隔で新しい動画を確認し、
未取得のものだけを自動でキューに追加します。
アプリが起動している間は自動で確認します。アプリを閉じている間も確認したい場合は、
Windowsのタスクスケジューラから
`YouTubeVideoDownloaderCLI.exe check-scheduled` を定期実行してください。

## 7. キューと履歴
- キュー: 一時停止（部分ファイルを保持し、再開時は続きから取得）、再開、
  キャンセル、優先順位の上下移動ができます。アプリを再起動してもキューは復元され、
  実行中だったものは一時停止状態で戻ります。
- 履歴: タイトル、URL、チャンネル、日時、使用エンジンとバージョン、形式、
  解像度、保存先、ファイルサイズ、結果が記録されます。

## 8. ブラウザ連携
1. アプリの「ブラウザ連携」画面で「Native Messaging Hostを登録」を押します
   （現在のユーザー領域への登録のみで、管理者権限は不要です）
2. Chrome拡張 / Firefox拡張を読み込みます（各フォルダの README.md 参照）
3. YouTube上で次のボタンが使えます
   - 動画ページ: アクション行の「ダウンロード」
   - フィード: 各動画の3点リーダー付近のアイコン
   - チャンネルページ: 「チャンネルをダウンロード」と「登録してダウンロード」
4. ボタンを押すとアプリが自動起動し、既定設定でキューに追加されて開始します。
   画質などの質問は出ません。結果はブラウザ上にトースト表示されます。

拡張機能はCookieや認証情報を収集しません。送るのはURL・ID・操作種別だけです。

## 9. エンジン管理
取得エンジン（yt-dlp）はアプリ本体と分離して管理されます。
「エンジン」画面で、現行 / 直前の安定版 / 実験版のバージョン確認、
更新確認・更新、ロールバック（直前の安定版へ戻す）、実験版の昇格ができます。

更新は公式リリースのみを参照し、ハッシュ（SHA-256）検証と動作テストを
通過した場合だけ切り替えます。失敗した場合は自動で旧バージョンへ戻ります。
自動更新確認・自動更新は設定でON/OFFできます。

## 10. 設定
「設定」画面には 一般 / ログイン / ダウンロード / 画質・音声 / 保存先 /
エンジン管理 / 自動更新 / チャンネル定期取得 / ブラウザ連携 / 履歴 /
ログ・診断 のカテゴリがあります。
ログインは cookies.txt 指定か、ブラウザからCookieを読み取る方式です
（パスワードは保存しません。Cookieはパスワード同等の秘密情報として
扱ってください）。保存先カテゴリで、チャンネルフォルダ名を
「チャンネル名」か「ハンドル名（@handle）」か選べます。設定はJSONでエクスポート/インポートできます。

データは `%APPDATA%\YouTubeVideoDownloader\` に保存されます。
バックアップしたい場合はこのフォルダをコピーしてください。
ダウンロード先フォルダの初期値は `downloads`（exeと同じ場所）で、
設定で変更した場合はその指定がそのまま使われます。

## 11. CLI（コマンドライン）
```
YouTubeVideoDownloaderCLI.exe help
YouTubeVideoDownloaderCLI.exe status
YouTubeVideoDownloaderCLI.exe info <URL>
YouTubeVideoDownloaderCLI.exe download <URL> [--audio] [--height 1080] [--container mp4]
YouTubeVideoDownloaderCLI.exe channel <URL> [--limit 50] [--yes]
YouTubeVideoDownloaderCLI.exe playlist <URL> [--limit 50] [--yes]
YouTubeVideoDownloaderCLI.exe register-channel <URL> [--interval-hours 24]
YouTubeVideoDownloaderCLI.exe register-playlist <URL> [--interval-hours 24]
（ログイン: --cookies <path> / --cookies-from-browser <name> を付けると
 その実行だけSettingsのログイン設定を上書きします）
YouTubeVideoDownloaderCLI.exe check-scheduled
YouTubeVideoDownloaderCLI.exe queue
YouTubeVideoDownloaderCLI.exe history
YouTubeVideoDownloaderCLI.exe engine version|check-update|update|rollback|promote-experimental
YouTubeVideoDownloaderCLI.exe register-native-host
YouTubeVideoDownloaderCLI.exe unregister-native-host
```

`download` の `--save-dir <フォルダ>` で保存先を指定できます。省略時は
設定の保存先（初期値はexeと同じ場所の `downloads`）が使われ、相対パスは
exeの場所基準で解決されます。

## 12. トラブルシューティング
- **「FFmpegが見つかりません」**: FFmpegを `C:\ffmpeg\bin\ffmpeg.exe` に置くか、
  設定でパスを指定してください。音声のみ・単一形式の取得はFFmpeg無しでも動く場合があります。
- **ブラウザから接続できない**: アプリの「ブラウザ連携」で登録済みか確認し、
  拡張機能を読み込み直してください。ポップアップの接続状態表示も確認できます。
- **形式が見つからない**: 指定した解像度/コーデックの組み合わせが存在しない場合があります。
  自動設定ON、またはコーデック「自動」でお試しください。
- **エンジン更新に失敗した**: 自動で旧バージョンへ戻っています。
  ネットワークを確認して再試行してください。
- **ログ**: `%APPDATA%\YouTubeVideoDownloader\logs\` に記録されます
  （設定 → ログ・診断 からフォルダを開けます）。秘密情報は記録されません。

## 言語（Language）
Settings 画面の「Language」で表示言語を選べます。並びは先頭が
「System language」（Windowsの表示言語に自動で合わせます）、次が日本語、
その下はおおむね総話者数の多い順です。選ぶと即時に切り替わり、次回起動時も保持されます。
「Settings」と「Language」の表記だけは、どの言語でも英語のまま表示されます。

対応言語（48）: 日本語 (ja_jp)、English (en_us)、简体中文 (zh_cn)、繁體中文 (zh_tw)、हिन्दी (hi_in)、Español (es_es)、العربية (ar_sa)、Français (fr_fr)、বাংলা (bn_bd)、Português (Brasil) (pt_br)、Русский (ru_ru)、اردو (ur_pk)、Bahasa Indonesia (id_id)、Deutsch (de_de)、मराठी (mr_in)、తెలుగు (te_in)、Türkçe (tr_tr)、தமிழ் (ta_in)、Tiếng Việt (vi_vn)、한국어 (ko_kr)、فارسی (fa_ir)、Hausa (ha_ng)、Kiswahili (sw_ke)、Filipino (fil_ph)、Italiano (it_it)、Basa Jawa (jv_id)、ગુજરાતી (gu_in)、ಕನ್ನಡ (kn_in)、ไทย (th_th)、አማርኛ (am_et)、پښتو (ps_af)、မြန်မာ (my_mm)、മലയാളം (ml_in)、ଓଡ଼ିଆ (or_in)、Українська (uk_ua)、Basa Sunda (su_id)、Bahasa Melayu (ms_my)、Polski (pl_pl)、Nederlands (nl_nl)、Română (ro_ro)、Ελληνικά (el_gr)、Čeština (cs_cz)、Magyar (hu_hu)、Svenska (sv_se)、עברית (he_il)、Dansk (da_dk)、Suomi (fi_fi)、Norsk bokmål (nb_no)

言語ファイルは exe 隣の `locales\<言語コード>.json`（例: `locales\ja_jp.json`）です。
編集すると次回起動時（または言語の再選択時）に反映されます。キーが欠けた場合は
英語にフォールバックします。CLI では `--lang ja_jp` のように指定できます
（`--lang system` でOSの表示言語、未指定時はアプリの設定に従います）。

右から左に書く言語（アラビア語・ウルドゥー語・ペルシア語・ヘブライ語・パシュトゥー語）や
複雑な文字整形が必要な言語は、表示エンジン（egui）の制限で文字の並びや結合が
完全ではない場合があります。

## ソーシャルリンク
左メニュー下部のアイコンから次を開けます。
- GitHub: https://github.com/Raphy0218/YouTube-Video-Downloader
- Hugging Face: https://huggingface.co/Raphy0218/YouTube-Video-Downloader
- Ko-fi（サポート）: https://ko-fi.com/raphymain
