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
動画・チャンネル・再生リストの取得をキューに送れます。

> **利用範囲について**
> 取得は、ご自身が権利を有するコンテンツ、権利者から許可を得ているコンテンツなど、
> 適法に取得可能な範囲で利用してください。DRMやアクセス制御の回避は行いません。ログイン機能は、ご自身の
> アカウントで見られる範囲（年齢制限・メンバー限定・自分の非公開動画など）
> の取得に使えます。権限のないコンテンツへの不正アクセスには使えません。

## 構成

| コンポーネント | 内容 |
|---|---|
| Windowsアプリ（GUI） | ダウンロード・キュー・履歴・エンジン・定期取得・設定の管理 |
| CLI | コマンドラインからの取得・状態確認・定期チェック |
| Native Messaging Host | ブラウザ拡張とWindowsアプリの橋渡し |
| Chrome拡張機能 | 動画・フィード・チャンネル・再生リストページにダウンロードボタンを追加 |
| Firefox拡張機能 | 同上（Firefox版） |

取得エンジン（yt-dlp）は本体と分離されており、公式リリースからの
独立更新（ハッシュ検証付き、失敗時は自動ロールバック）ができます。

## 主な機能

- 簡易 / 詳細モード切り替え（常時表示、設定は保存されます）
- 自動設定スイッチ（現在の設定を基準に最適形式を自動選択）
- 動画単体 / チャンネル単位 / チャンネル定期取得 / 再生リスト / 再生リスト定期取得
- ログイン（自分のアカウント）: cookies.txt指定、またはブラウザからCookie読み取り
- フォルダ分け: チャンネル一括・定期はチャンネルごとのフォルダ（フォルダ名はチャンネル名/ハンドル名を選択可）、再生リストは再生リスト名のフォルダ
- ショート動画・ライブ配信（配信中／アーカイブ／プレミア公開）にも対応
- コンテナ（MP4/MKV/WebM/元形式）とコーデック（AV1/VP9/H.264/H.265、Opus/AAC/FLAC/Vorbis）を
  分けて選択でき、不可能な組み合わせは理由付きで選択不可
- キュー管理（一時停止・再開・キャンセル・優先順位、再起動後も復元）
- 履歴管理、動画ID基準の重複検出
- エンジンの独立更新（公式リリース＋ハッシュ検証、失敗時自動ロールバック、
  安定版/実験版の分離）
- ブラウザ拡張からワンクリック連携（動画・フィード・チャンネル2ボタン・再生リスト2ボタン）
- 48言語表示（Settings → Language。先頭は System language、次が日本語、以降は話者数の多い順。
  「Settings」と「Language」の表記はどの言語でも英語のままです）
- 左メニュー下部のアイコンから GitHub / Hugging Face / Ko-fi を開けます

対応言語（48）: 日本語 (ja_jp)、English (en_us)、简体中文 (zh_cn)、繁體中文 (zh_tw)、हिन्दी (hi_in)、Español (es_es)、العربية (ar_sa)、Français (fr_fr)、বাংলা (bn_bd)、Português (Brasil) (pt_br)、Русский (ru_ru)、اردو (ur_pk)、Bahasa Indonesia (id_id)、Deutsch (de_de)、मराठी (mr_in)、తెలుగు (te_in)、Türkçe (tr_tr)、தமிழ் (ta_in)、Tiếng Việt (vi_vn)、한국어 (ko_kr)、فارسی (fa_ir)、Hausa (ha_ng)、Kiswahili (sw_ke)、Filipino (fil_ph)、Italiano (it_it)、Basa Jawa (jv_id)、ગુજરાતી (gu_in)、ಕನ್ನಡ (kn_in)、ไทย (th_th)、አማርኛ (am_et)、پښتو (ps_af)、မြန်မာ (my_mm)、മലയാളം (ml_in)、ଓଡ଼ିଆ (or_in)、Українська (uk_ua)、Basa Sunda (su_id)、Bahasa Melayu (ms_my)、Polski (pl_pl)、Nederlands (nl_nl)、Română (ro_ro)、Ελληνικά (el_gr)、Čeština (cs_cz)、Magyar (hu_hu)、Svenska (sv_se)、עברית (he_il)、Dansk (da_dk)、Suomi (fi_fi)、Norsk bokmål (nb_no)

言語ファイルは `locales/` に `ja_jp.json` 形式で保存されており、
exe隣のファイルを編集すると表示に反映されます。

## ダウンロード

ビルド済みの配布zipは [Releases](https://github.com/Raphy0218/YouTube-Video-Downloader/releases/tag/github-v1.2.1) から取得できます。

- **Windows**: `YouTube-Video-Downloader-Windows-Github-v1.2.1.zip`（アプリ本体・CLI・Native Messaging Host・同梱エンジン）
- **Chrome**: `YouTube-Video-Downloader-Chrome-Github-v1.2.1.zip`
- **Firefox**: `YouTube-Video-Downloader-Firefox-Github-v1.2.1.zip`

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

拡張機能はCookie・認証情報を収集しません。送るのは動画/チャンネル/
再生リストのURLとID、操作種別だけです。手順の詳細は各拡張フォルダの `README.md` を
参照してください。

## ログイン（自分のアカウント）

年齢制限・メンバー限定・自分の非公開動画など、アカウントで見られる
動画を取得したい場合は、Settings → ログイン で方式を選べます。

- **cookies.txtファイル**: YouTubeにログインした状態のCookieを、
  ブラウザ拡張などで Netscape 形式の `cookies.txt` として書き出し、
  そのファイルを指定します。
- **ブラウザから読み取る**: Chrome / Firefox / Edge / Brave などを選び、
  そのブラウザのプロフィールから直接読み取ります。ブラウザを閉じてから
  使うと確実です（起動中はCookie DBがロックされることがあります）。

注意:

- YouTubeのパスワード直接ログインは現在のエンジン（yt-dlp）では
  使えないため、パスワード入力・保存は行いません。Cookie方式のみです。
- Cookieはパスワードと同等の秘密情報です。他人に渡したり、
  公開フォルダに置いたりしないでください。
- このアプリはCookieを外部に送信せず、このPC内のエンジン実行にのみ
  使います。Cookieの中身を読み取って表示・記録することもありません。
- ログインしても、権限のない動画やDRM保護コンテンツは取得できません。
- Cookieの有効期限が切れると取得できなくなります。その場合は
  cookies.txtを作り直すか、ブラウザで再ログインしてください。

CLIでも `--cookies <path>` / `--cookies-from-browser <name>` が使えます
（指定時はその実行だけSettingsのログイン設定を上書きします）。

## フォルダ分け

- チャンネル一括・チャンネル定期取得: 保存先配下にチャンネルごとの
  フォルダを作って保存します。フォルダ名は Settings → 保存先 で
  「チャンネル名」か「ハンドル名（@handle）」かを選べます。
- 再生リスト・再生リスト定期取得: 再生リスト名のフォルダに保存します。
- 動画単体: 従来どおり保存先直下です（Settingsで「単体動画も
  チャンネルフォルダに入れる」をONにするとチャンネルフォルダに入ります）。
- ファイル名は従来どおり動画タイトル中心のテンプレートです。

## ショート動画・ライブ配信

- ショート（`youtube.com/shorts/<id>`）は単体ダウンロードできます。
  チャンネル一括・定期取得では、既定でチャンネルのショート一覧
  （/shortsタブ）も対象に含みます（Settings → ダウンロードでOFF可。
  通常動画と重複するものは動画IDでスキップされます）。
- ライブは、配信中・配信終了後のアーカイブ・プレミア公開に対応します。
  チャンネル一括・定期取得では既定でライブ一覧（/streamsタブ）も
  対象に含みます（OFF可）。再生リスト内のライブ/アーカイブも対象です。
  開始前のプレミア公開・配信予定は取得できないためスキップされ、
  定期取得では開始/終了後の確認で拾われます。
- 配信中ライブは既定で「最初から取得」します
  （Settings → ダウンロードでOFFにすると途中からになります）。
  配信が終わるまでダウンロードは終わりません。長時間配信では
  ファイル容量が大きくなるので注意してください。一時停止・キャンセルは
  通常動画と同じくキューから操作できます。
- メンバー限定ライブなどは、ログイン（Cookie）設定と組み合わせると
  アカウントで見られる範囲で取得できます。
- フォルダ分けはショート/ライブでもチャンネル/再生リストフォルダの
  規則に従います。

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

## Github v1.2.1 変更点

> **Github v1.2.1変更点（多言語表示の修正）**: 機能はそのままに、表示言語を
> 切り替えたときの文字崩れを修正しました。フォントの優先順を言語ごとに
> 組み直し（Segoe UI → その言語の文字体系用フォント → その他）、
> ロシア語・ウクライナ語・ギリシャ語の異常な字間、簡体中文・繁體中文の
> 字形の重なりを解消しました。アラビア語・ウルドゥー語・ペルシャ語・
> パシュトー語・ヘブライ語は表示層で右から左への並べ替えとアラビア文字の
> 字形接続（語頭・語中・語末形）に対応し、単語順と接続が正しく表示されます。
> 全48言語で設定画面とダウンロード画面のスクリーンショットを撮って目視確認
> 済みです。Chrome / Firefox拡張は版上げのみで、機能変更はありません。
>
> 制限: eguiに複雑な文字整形（OpenType shaping）がないため、インド系文字の
> 合字・母音記号の位置、タイ文字の結合記号の位置は完全ではなく、字形は
> 出ますが整形は簡易表示です。パシュトー語の一部文字はUnicodeに接続形が
> なく単独形で表示されます。RTL言語でもレイアウト自体は左寄せのままです。

## Github v1.2.0 変更点

> **Github v1.2.0変更点（GUI整備）**: 機能はそのままに、画面構成と
> デザインを整えました。左サイドバーに件数バッジ（キュー／定期取得／
> 履歴）とエンジン・ログイン状態表示を追加し、ダウンロード画面は
> 「1 URL → 2 ダウンロード設定 → 3 保存先」のカード分けに、開始ボタンは
> 下部固定のアクションバーに移しました。キュー・履歴・定期取得は
> 状態バッジ付きカード表示、設定画面はカテゴリー＋カード表示に統一。
> アクセント色はYouTubeらしい赤で、**テーマ切替（ダーク／ライト）は
> そのまま維持**し、両テーマで配色・角丸・余白を統一しました。
> キュー215件相当の合成データでアイドル時CPUは1コア換算0.21〜1.41%
> （v1.1.2の0.36%と同水準）で、軽量化は維持されています。
> Chrome / Firefox拡張は版上げのみで、機能変更はありません。

## Github v1.1.2 変更点

> **Github v1.1.2変更点（軽量化）**: キューに200件以上たまるとアプリ全体が
> 重くなる問題を修正しました。原因は主に3つで、(1) 画面の文字を引くたびに
> 翻訳テーブル全体（652キー）を複製していたこと、(2) キューの全行を
> 毎フレーム描画していたこと、(3) 何もしていないときも常時再描画して
> いたことです。修正後は、翻訳テーブルを共有して直接参照し、キュー行の
> 描画は最初50行まで（「もっと見る（残りN件）」ボタンで100行ずつ追加。
> 実行中・待機中のジョブが先頭に来る並びはそのままです）、再描画間隔は
> 実行中250ms／アイドル時1000msにしました。あわせて、yt-dlpの出力
> バッファに上限を付け、長時間ダウンロードでのメモリ増加を抑えています。
> 48言語に新規文字列1件（652キー/ロケール）を追加しました。
> Chrome / Firefox拡張は版上げのみで、機能変更はありません。
>
> 実測（対象PC i9-10900K、合成データ: キュー215件＝完了23/失敗37/
> 一時停止155、履歴72件、定期2件、アーカイブ95件、簡易モード、
> CPUは1コア換算）:
>
> | 測定 | 修正前 | 修正後 |
> |---|---|---|
> | アイドル60秒（ダウンロード画面） | 51.3% | **0.36%** |
> | ウィンドウ連続移動30秒 | 97.0%（2.6回/秒） | 55.6%（**159回/秒**） |
> | スクロール＋タブ切替30秒 | 88.4% | 58.6% |
> | メモリ（ワーキングセット） | 約282MB | 約281〜285MB |
>
> 移動・スクロール中は連続再描画のためCPUを使いますが、1回あたりの
> 描画コストは大幅に下がり、操作の追従が滑らかになっています。

## Github v1.1.1 変更点

> **Github v1.1.1変更点（バグ修正）**: ログイン（Cookie）有効時に、一部の動画で
> 「Requested format is not available」となりダウンロードに失敗する問題を修正。
> ログイン状態ではYouTube側の制限（PO Token/SABR）でダウンロード可能な形式が
> 返らない動画があり、形式セレクタのフォールバックでも取得できませんでした。
> このエラーで失敗した場合は、ログインなし（匿名）で1回だけ自動再試行します
> （画面には「ログインなしで再試行中」と表示）。メンバー限定・年齢制限など
> ログインが必須の動画は匿名では取得できないため、その場合は従来どおり
> ログイン時のエラーが表示されます。失敗済みのキューは、新しい版で
> 再試行するとこの自動フォールバックが効きます。
> フォルダ名は `Github vx.y.z` 形式に揃えました。

## v1.1.0 変更点

> **v1.1.0変更点**: ログイン（cookies.txt指定／ブラウザからCookie読み取り）、
> 再生リストのダウンロード・定期取得登録（GUI・CLI・ブラウザ拡張）、
> ショート動画・ライブ配信対応（下記）、
> チャンネル/再生リストごとのフォルダ分け（フォルダ名はチャンネル名/
> ハンドル名を選択可）。設定・キュー・履歴は従来どおり
> `%APPDATA%\YouTubeVideoDownloader\` 共通で、Github v1からそのまま
> 引き継がれます。バージョン表記はセマンティックバージョニング
> （Github v1 = v1.0.0 扱い）に揃えました。

Windows版 v1.1.0 の同梱物は Github v1 と同じ構成です
（exe 3種、`engines\yt-dlp.exe`、README/LICENSE/MANUAL/docs、
TEST_RESULTS、LICENSES、`locales\` 48件、`source\`）。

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
