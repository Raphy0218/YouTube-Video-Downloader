# テスト結果（Firefox拡張 Github v1）

## Github v1 変更点と検証
実施日: 2026-12-16（対象PC、Firefox 162、一時プロファイル使用）

- 変更点: manifest version 2.1.0。48言語対応（`_locales` 48ロケール×41キー）。
  ポップアップ下部に公式ソーシャルアイコン（GitHub / Hugging Face / Ko-fi、
  64px）のフッターを追加
- Marionette経由で一時アドオンとして読み込み、ID
  `youtube-video-downloader@rafy.local` で登録されることを確認
- ポップアップを日本語と英語で表示し、本文の言語切替と公式ソーシャル
  フッター（3リンク・画像64px読込済み）を確認。Native Messaging Host
  未登録のため接続状態は「接続できません」表示（想定通り。
  レジストリは変更していません）
- 全JSファイルの構文チェック（`node --check`）合格（開発VM）
- 未検証: 実YouTubeページへの注入とクリックE2Eはv1で確認済みのため
  再実走していません。一時アドオンはFirefox再起動で外れます

## v2 テスト結果（履歴）
### v2変更点と検証
- v2変更点: アイコンをフィルム型ピクトグラムに変更のみ。機能はv1と同一です
- manifest version 2.0.0、JSON妥当性確認。gecko ID `youtube-video-downloader@rafy.local` はv1から変更なし（Native Messaging登録と互換）
- アイコン16/32/48/128/256pxをフィルム型ピクトグラム（透過PNG）に差し替え、各サイズ・透過を確認
- 全JSファイルの構文チェック（`node --check`）合格。JS自体はv1から無変更
- 納品ファイルのSHA-256照合に含めて一致確認（Windows版テスト結果参照）
- 未検証: アイコンのみの変更のため、一時アドオン注入・クリックE2Eの再実走は行っていません。恒久インストール不可（未署名）の制限もv1と同じです

## v1 テスト結果（履歴）
実施日: 2026-12-16（対象PC、Firefox 162、一時プロファイル使用）

## 実施したテスト
- `manifest.json` のJSON妥当性、全JSファイルの構文チェック（`node --check`）: 合格
- Marionette経由で一時アドオンとしてインストールし、アドオンID
  `youtube-video-downloader@rafy.local` で読み込まれることを確認
- フィクスチャページ（YouTubeの視聴/チャンネル/フィード構造を模したローカルページ）:
  - 視聴ページ: ダウンロードボタン1個をアクション行へ挿入
  - チャンネルページ: 「チャンネルをダウンロード」「登録してダウンロード」の2ボタン挿入
  - フィード: メニューのあるカード3枚にアイコン挿入、メニューのないカードには挿入なし
- Native Messaging Hostの登録（HKCU＋Firefox用マニフェスト生成）を確認し、
  テスト後は解除して原状復帰

## 未検証
- クリック→Native Messaging→Windowsアプリ受付のE2E実走
  （Chrome版では実走確認済み。background/contentは共通コード）
- 実YouTubeページでの注入（Chrome版では確認済み。content scriptは共通コード）
- ポップアップの実操作
- 恒久インストール（未署名のため一時アドオン方式。Firefox再起動で外れます）
