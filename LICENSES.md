# ライセンス・依存関係一覧

## 本ソフトウェア
YouTube Video Downloader 本体（Windowsアプリ / CLI / Native Messaging Host /
Chrome拡張 / Firefox拡張）は **GPL-3.0-or-later** です。

```
Copyright (C) 2026 Raphy0218
SPDX-License-Identifier: GPL-3.0-or-later
```

This program is free software: you can redistribute it and/or modify
it under the terms of the GNU General Public License as published by
the Free Software Foundation, either version 3 of the License, or
(at your option) any later version.

This program is distributed in the hope that it will be useful,
but WITHOUT ANY WARRANTY; without even the implied warranty of
MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
GNU General Public License for more details.

全文は `LICENSE` を参照してください。
下記の第三者コンポーネント（yt-dlp、FFmpeg、Rust依存クレート、
公式ブランドアイコン等）は、それぞれのライセンス・商標条件に従い、
本ソフトウェアのGPLの対象外です。

## 同梱エンジン
- **yt-dlp** `2026.12.12`（`engines\yt-dlp.exe` として初期エンジンを同梱）
  - ライセンス: Unlicense（パブリックドメイン相当）
  - 入手元: https://github.com/yt-dlp/yt-dlp/releases （公式リリース）
  - SHA-256: `4ecf269cf8d492df9a1e5c8b52658a2b531bb18cb7739045229707fa3d8c76b6`
    （公式リリースの `SHA2-256SUMS` と照合済み）
  - yt-dlpは本体とは別プログラムとして実行され、GPLの対象外です。
  エンジンは本体とは独立に更新され、更新時も公式リリースの
    `SHA2-256SUMS` でハッシュ検証を行います。

## 同梱していない外部ツール
- **FFmpeg**: 同梱しません。PCにインストール済みのもの
  （`C:\ffmpeg\bin\ffmpeg.exe` / PATH / 設定で指定したパス）を検出して使います。
  FFmpeg のライセンスはビルド構成により LGPL / GPL です。
  詳細は https://ffmpeg.org/legal.html を参照してください。

## Rust依存クレート（主なもの）
いずれも MIT または Apache-2.0 のデュアルライセンス等、商用利用可能な
許諾条件のものを使用しています。正確な一覧は `source\Cargo.lock` を参照してください。

| クレート | 用途 | ライセンス |
|---|---|---|
| egui / eframe | GUI | MIT OR Apache-2.0 |
| serde / serde_json | 設定・状態のJSON保存 | MIT OR Apache-2.0 |
| reqwest | エンジン更新の取得、サムネイル取得 | MIT OR Apache-2.0 |
| chrono | 日時処理 | MIT OR Apache-2.0 |
| sha2 | エンジン更新のハッシュ検証 | MIT OR Apache-2.0 |
| rfd | フォルダ/ファイル選択ダイアログ | MIT |
| image | サムネイル表示 | MIT OR Apache-2.0 |
| winresource | Windows実行ファイルへのアイコン埋め込み（ビルド時のみ） | MIT OR Apache-2.0 |

## フォント
フォントは同梱していません。表示にはOSのシステムフォントを使用します。

## アイコン・デザイン
アプリ/拡張機能のアイコン（遠近法のYouTubeアイコン型ボックスから女子トイレのピクトグラムがフィルム型の動画ピクトグラムを取り出す絵、外側背景は透過・白い縁取り付き）はオリジナルです。
YouTube のロゴや、参考にした他製品の素材・ブランドは使用していません。

## ソーシャルアイコン（公式ブランドアセット）
GUIナビ下部と拡張機能ポップアップ下部のリンクアイコンは、各サービスの
アプリケーション／サイト掲載用公式アセットを使用しています（手描きの
近似アイコンではありません）。いずれも各社の商標であり、本ソフトウェアの
GPLライセンスの対象外です。公式アセット自体は改変せず、リサイズと
余白（透過パディング）の追加のみを行っています。取得した公式ファイルの
原本は `windows\crates\app\assets\social\official\` に保管しています。

- **GitHub**（リンク先: https://github.com/Raphy0218/YouTube-Video-Downloader ）
  - 出典: GitHub Brand Toolkit「Logo」 https://brand.github.com/foundations/logo
    （https://github.com/logos からも同じページへ遷移）で配布される
    公式ロゴパック https://brand.github.com/GitHub_Logos.zip 内の
    `GitHub_Invertocat_White.png` / `.svg`（Invertocat）
  - 利用条件の要約: 同ページは「GitHubへのリンク」「自分のGitHub
    プロフィール／プロジェクトへリンクするソーシャルボタン」としての
    Invertocat使用を明示的に許可しています。一方、ロゴの改変
    （色・寸法の変更、他の要素との結合）、自社／自製品のロゴとしての使用、
    GitHubによる推奨・提携を示唆する使用は禁止されています。本アイコンは
    公式の白Invertocatを無改変のまま黒い円形背景の上に置いたもので、
    ダーク／ライト両テーマで視認できるようにするための背景付けです。
    GITHUB®、INVERTOCATロゴデザイン等はGitHub, Inc.の商標です。
- **Hugging Face**（リンク先: https://huggingface.co/Raphy0218/YouTube-Video-Downloader ）
  - 出典: Hugging Face公式ブランドアセット
    https://huggingface.co/datasets/huggingface/brand-assets の
    `hf-logo.png` / `hf-logo.svg`（🤗の顔ロゴ）
  - 利用条件の要約: 同データセットはHugging Face公式アカウント
    （huggingface）が公開するブランドアセット集で、ロゴファイル一式
    （通常版／タイトル付き／モノクロ等）が配布されています。データセット
    自体に個別のライセンス表記はないため、ロゴはHugging Faceの商標として
    扱い、リンク先を示す用途に限定し、改変や推奨の示唆は行いません。
- **Ko-fi**（リンク先: https://ko-fi.com/raphymain ）
  - 出典: Ko-fi公式ブランドアセット（Creator kit）
    https://more.ko-fi.com/brand-assets で配布されるロゴ／ボタン／カップ
    アセットのうち、カップ（favicon）アセット
    （`670f5a01229bf8a18f97a3c1_favion.avif`、公式ページのCDNから取得。
    一括配布zip https://storage.ko-fi.com/cdn/brandasset/v2/kofi_brandasset.zip
    は取得時に403のため、公式ページ掲載画像を使用）
  - 利用条件の要約: 同ページは「自分のページを広めるために、これらの
    ロゴ・ボタン・カップを使ってください。コンテンツガイドラインに
    従ってください」と案内しており、自分のKo-fiページへリンクする
    ボタン／ロゴとしての使用が想定されています。ロゴは引き伸ばし・
    歪曲・大幅な変更をしないことが求められます。
