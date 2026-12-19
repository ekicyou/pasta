# pasta_sample_ghost

Pasta サンプルゴースト「hello-pasta」と見本のノベル「hello-novel」の実装クレート。

## 概要

このクレートは、pasta システムの入門者向けサンプルゴーストを提供します。
SHIORI/3.0 プロトコルで動作するミニマルなゴーストとして、インストール直後から動作可能な状態を実現します。

## 2 つ目の見本「hello-novel」

`ghosts/hello-novel/` は、短いノベルを遊べる 2 つ目のサンプルゴーストです。女の子・男の子・メニューの 3 人のアクターを持ち、`pasta.toml` で `[scene] match = "exact"` を選びます。hello-pasta とは別のファイルを持ち、互いに共有しません。

## 特徴

- **立ち絵はコミットした素材**: 画像生成で作成・Unlicense・記録は `art/README.md`
- **教育的設計**: pasta.toml に詳細なコメントを付与
- **ukadoc 準拠**: SSP 標準の設定ファイル群を完備
- **pasta DSL のみ**: イベントハンドラを pasta DSL のみで実装

## キャラクター

| キャラ | 一人称 | 口調 | 見た目 |
|--------|--------|------|--------|
| **女の子** (sakura) | わたし | 標準語、丁寧めでかわいい | 赤いエプロンドレスの給仕見習い（栗色のおさげ・トマト色のリボン） |
| **男の子** (kero) | ぼく | 標準語、少し生意気 | 青いネッカチーフに白いコック服の見習い料理人（短い黒髪・白いコック帽） |

## ディレクトリ構成

サンプルゴーストの実体は `ghosts/hello-pasta/` に**完全なゴースト一式として直接配置**されており、これが配布物の Single Source of Truth（SSOT）です。テキスト系ファイル（`descript.txt` / `pasta.toml` / `dic/*.pasta` / `calendar.csv` / `install.txt` / `surfaces.txt`）は手書きの正本、立ち絵（`surface*.png`）はコミットした素材です。DLL などの生成物も同じツリー内に置かれますが、コミットしません。

```
crates/pasta_sample_ghost/
├── art/                    # 立ち絵の生成の記録と設定画像（配布物には入らない）
│   ├── README.md           # 生成の記録（モデル・指示文・後処理・ライセンス）
│   ├── reference-girl.png  # 女の子の設定画像
│   └── reference-boy.png   # 男の子の設定画像
├── src/
│   ├── lib.rs              # クレートの説明と mod scripts; だけ
│   └── scripts.rs          # ghosts/hello-pasta の辞書(.pasta)を読む検証テスト
├── ghosts/                 # サンプルゴースト本体（SSOT・配布物）
│   ├── hello-pasta/        # ゴーストID
│   │   ├── install.txt
│   │   ├── ghost/master/   # descript.txt, pasta.toml, dic/*.pasta, calendar.csv（手書きSSOT）＋ pasta.dll, THIRD_PARTY_LICENSES.txt, scripts/（生成物・コミットしない）
│   │   └── shell/master/   # descript.txt, surfaces.txt（手書きSSOT）＋ surface*.png（コミットした素材）
│   └── hello-novel/        # 見本のノベル（配布物。`hello-novel.nar`）
├── release.ps1             # ビルド＋セットアップ＋pasta_check.zip・.nar・pasta.dll.zip・pasta-skills.zip 作成（動作確認用）
└── tests/
    ├── common/mod.rs                 # テストヘルパー
    ├── integration_test.rs           # 統合テスト
    ├── self_deploy_integration_test.rs # 実 .pasta を PastaLoader で parse/transpile 検証
    ├── shell_assets_test.rs          # 立ち絵と surfaces.txt の機械検証
    └── tutorial_stages_test.rs       # 段階表（STAGES.md）と配布辞書の対応の検証
```

> **注**: かつてテキスト配布ファイルは `dist-src/` に分離し `release.ps1` の robocopy で配布先へコピーする方式でしたが、現在は廃止済みです。テキストファイルは `ghosts/hello-pasta/` に直接置く SSOT 方式に統一されています。

## 使用方法

### セットアップ／リリース（`release.ps1`）

```powershell
# crates/pasta_sample_ghost/ フォルダで PowerShell から実行
# （ビルド＋セットアップ＋リリースパッケージ作成）
.\release.ps1

# DLL ビルドをスキップする場合（既にビルド済みの場合）
.\release.ps1 -SkipDllBuild

# セットアップをスキップしてリリースのみ実行する場合
.\release.ps1 -SkipSetup
```

このスクリプトは以下の 8 ステップを実行します:

1. `pasta_shiori` DLL（32bit Windows）をビルド
2. `pasta.dll`・第三者ライセンス表示（`THIRD_PARTY_LICENSES.txt`）・`scripts/`（利用者向けの説明 1 枚）を `ghosts/hello-pasta/ghost/master/` に配置
3. `release/pasta_check.zip` を作成して中身を検査（64 ビット版の `pasta_check.exe` と、その依存の `THIRD_PARTY_LICENSES.txt`）
4. 手順 3 の `pasta_check.exe` で `pasta_check release` を実行（updates.txt / `release/hello-pasta.nar` 作成）。続けて、入門の出発点 `release/pasta-starter.nar`（`my-ghost`）を同じ `pasta_check release` で作る。`starter/` の 3 ファイル（`install.txt`・`ghost/master/descript.txt`・`ghost/master/pasta.toml`）に、hello-pasta の `dic/01-boot.pasta`・`shell/`・`pasta.dll`・`THIRD_PARTY_LICENSES.txt` を足して `release/pasta-starter-src/` に組み、ネットワーク更新をしないので `updates.txt` を nar から除き、中身がちょうど組んだファイルだけかを検査する。最後に `release/hello-novel.nar` を作る。重ね書きのフォルダ `release/hello-novel-overlay` に hello-pasta の `ghost/master` から `pasta.dll` と `THIRD_PARTY_LICENSES.txt` を写し、`pasta_check release --copy` に渡す。`updates.txt` は残し、ネットワーク更新に使う
5. `release/pasta.dll.zip` を作成（`pasta.dll` と `THIRD_PARTY_LICENSES.txt`）
6. `release/pasta-skills.zip` を作成して中身を検査（pasta のスキル 3 つと `LICENSE`）
7. バージョン整合チェック
8. `hello-pasta.nar` と `hello-novel.nar` の大きさを確認（どちらも 7 MB を超えたらエラーで停止）し、リリース手順を表示

`-SkipSetup` は手順 1〜2 を、`-SkipDllBuild` は手順 1 だけを飛ばします。手順 3〜8 はどちらの指定でも毎回走ります。

**注**: テキスト系配布ファイル（`descript.txt` / `pasta.toml` / `dic/*.pasta` / `calendar.csv` / `install.txt`）と、シェルの立ち絵（`surface*.png`）・`surfaces.txt` は `ghosts/hello-pasta/` にコミット済みのため、コピー工程も生成工程もありません。`release.ps1` は `shell/master/` を書き換えず、生成物（DLL・ライセンス表示）と `scripts/` の配置とパッケージングのみを担います。

**注**: `release.ps1` の成果物は手元の動作確認用で、コミットの対象ではありません。手順 2 で `ghost/master/` に置く `pasta.dll`・`THIRD_PARTY_LICENSES.txt`・`scripts/` と、出力先の `release/` は `.gitignore` で無視されます（シェルの立ち絵 `surface*.png`・`surfaces.txt` は素材として追跡します）。配布物の公開は、リリースタグ `vX.Y.Z` の push を契機にリリース CI（`.github/workflows/release.yml`）がソースから作り直して行います。手順は [RELEASE.md](RELEASE.md) を参照してください。

### 配布物の確認

```powershell
# テストを実行（辞書検証・素材の検証等）
cargo test -p pasta_sample_ghost

# 配布物の場所（このフォルダをそのまま SSP にインストール可能）
crates/pasta_sample_ghost/ghosts/hello-pasta/
```

### 手動ビルド手順

```powershell
# 1. pasta_shiori DLL をビルド
cargo build --release --target i686-pc-windows-msvc -p pasta_shiori

# 2. ゴースト一式をコピー
$dist = "dist/hello-pasta"
Copy-Item -Recurse "crates/pasta_sample_ghost/ghosts/hello-pasta" $dist

# 3. DLL をコピー
Copy-Item "target/i686-pc-windows-msvc/release/pasta.dll" "$dist/ghost/master/pasta.dll"
```

Lua ランタイムは `pasta.dll` の中にあるので、コピーは要りません。

### テスト実行

```powershell
cargo test -p pasta_sample_ghost
```

## 配布物の構成

`ghosts/hello-pasta/` の構成（凡例: **[SSOT]** = コミットした正本（手書きのテキストと立ち絵） / **[gen]** = 生成物）:

```
hello-pasta/
├── install.txt                 # [SSOT]
├── ghost/
│   └── master/
│       ├── descript.txt        # [SSOT]
│       ├── pasta.toml          # [SSOT]
│       ├── dic/                # pasta DSL 辞書 [SSOT]（段階ごとに 1 ファイル。STAGES.md 参照）
│       │   ├── 01-boot.pasta     # 1 段: 起動の一言（OnBoot）
│       │   ├── 02-talk.pasta     # 2 段: 2 人の掛け合い（＊会話 ＝ ランダムトーク）
│       │   ├── 03-face.pasta     # 3 段: アクター辞書と表情
│       │   ├── 04-variety.pasta  # 4 段: 同名シーン・単独 ＊ で毎回ちがう話
│       │   ├── 05-words.pasta    # 5 段: 単語の定義と参照
│       │   ├── 06-hour.pasta     # 6 段: 時報
│       │   ├── 07-greeting.pasta # 7 段: 挨拶（OnGhostChanged/Changing・OnFirstBoot・OnClose・OnUpdate*）
│       │   ├── 08-touch.pasta    # 8 段: つつき・撫での反応（ショートカットのシーン）
│       │   ├── 09-choice.pasta   # 9 段: 選択肢
│       │   ├── 10-save.pasta     # 10 段: 保存される変数（＄＊回数）
│       │   ├── 11-jump.pasta     # 11 段: Call・前方一致・ローカルシーン・チェイントーク
│       │   ├── 12-lua.pasta      # 12 段: Lua ブロックの関数を呼ぶ
│       │   └── 13-calendar.pasta # 13 段: 行事の表で話を変える（＞「行事_」＆＄行事）
│       ├── calendar.csv        # [SSOT] 行事の表（13 段で足す。＄行事 の元）
│       ├── pasta.dll           # [gen] SHIORI DLL（cargo build・コミットしない）
│       ├── THIRD_PARTY_LICENSES.txt # [gen] 第三者ライセンス表示（cargo about・コミットしない）
│       └── scripts/            # [gen] 利用者向けの説明 1 枚（README.md）だけ。ランタイムは pasta.dll の中にある（pasta_lua/scripts/ の写し・コミットしない）
└── shell/
    └── master/
        ├── descript.txt        # [SSOT]
        ├── surfaces.txt        # [SSOT]
        └── surface*.png        # [SSOT] 立ち絵 18 枚（画像生成で作成・Unlicense）
```

段階表（各段で教える表現・追加するファイル・検証するイベント）は [`STAGES.md`](STAGES.md) にあります。段階 N の辞書は `01`〜`NN` のファイルの集まりで、13 段目（全ファイル）が配布版の辞書です。13 段目では行事の表 `calendar.csv` も足します。

## ライセンス

MIT（絵は Unlicense。`art/README.md`）
