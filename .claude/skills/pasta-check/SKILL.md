---
name: pasta-check
description: 'pasta_check CLIツールのリファレンス。辞書の検査（validate サブコマンド）と、検査を関門にしたゴーストリリースビルド（release サブコマンド）を含む。USE FOR: pasta_check, pasta check, ghost release, ゴーストリリース, NAR作成, release.bat, release.ps1, pasta_check release, pasta_check validate, 辞書の検査, .nar, リリースビルド, ゴースト配布, updates.txt, build ghost, deploy ghost, publish ghost, リリース手順, pasta_check test, ゴースト検証. DO NOT USE FOR: pasta DSL文法（pasta-ghost-authoringを使用）, Lua API（pasta-lua-codingを使用）, crates.ioパブリッシュ（リリース CI。pasta リポジトリのサンプルゴーストの RELEASE.md を参照）.'
argument-hint: 'サブコマンド名（release等）やゴースト名、オプションを指定'
---

# pasta_check — ゴーストリリースツール

pasta_check はゴーストの配布パッケージ（.nar）を作成し、SSP を起動せずに辞書（.pasta）と pasta.toml を検査する CLI ツール。
ゴースト名やパスに依存しない汎用ツールであり、任意のゴーストに対して使える。

## インストール

GitHub の Release から `pasta_check.zip` を落として、好きなフォルダに展開する。最新版は固定のリンク <https://github.com/ekicyou/pasta/releases/latest/download/pasta_check.zip> で落とせる。

中身は `pasta_check.exe` と `THIRD_PARTY_LICENSES.txt`。`pasta_check.exe` は 64 ビット版の Windows 向けで、署名が無いため、初めて起動するときに Windows の SmartScreen の警告が出ることがある。展開した `pasta_check.exe` はパスで指定して呼ぶ。

```powershell
C:\tools\pasta_check\pasta_check.exe validate --target ghosts\hello-pasta
```

Rust を使っている人は、crates.io から `cargo install` でも入れられる。

```bash
cargo install pasta_check
```

`cargo install` で入れたときは `pasta_check` コマンドとして使える（`~/.cargo/bin` にパスが通っている前提）。以下の例は `pasta_check` と書く。zip から入れたときは、展開した `pasta_check.exe` のパスに読み替える。

## pasta_check CLI

### 基本構文

```
pasta_check <command> [options]
pasta_check --help
pasta_check --version
```

### validate サブコマンド

ゴースト開発フォルダーの辞書と pasta.toml を SSP を起動せずに検査する。ファイルは読むだけで、作成・変更・削除しない。

```
pasta_check validate --target <path>
```

| オプション | 必須 | 説明 |
|-----------|------|------|
| `--target <path>` | ✅ | ゴースト開発フォルダー（ghost/master を含むルート。ghost/master そのものは不可） |

- 問題を 1 件 1 行（`パス:行:列: 誤り|注意: 理由`）で標準出力に出し、最後にまとめの行（辞書ファイルの数・誤りと注意の件数）を出す。
- 誤り＝pasta.dll が読み込みに失敗する・知らせずに辞書の内容を失うもの。注意＝読み込めるが意図とずれやすいもの（名前の重なり・飛び先の無い Call や選択肢やリンク・`descript.txt` の `homeurl` が hello-pasta または hello-novel の更新の置き場所（`https://ekicyou.github.io/pasta/hello-novel/` など）を指している派生ゴースト）。
- 終了コード: 誤りが 1 件以上で 1、無ければ 0（注意だけなら 0）。使い方の誤り・`--target` のフォルダの誤り（無い・フォルダでない・ghost/master を含まない）も 1（`Error: ` で始まる理由を標準エラー出力へ）。
- 同じ検査を VSCode 拡張が保存のたびにエディタの診断として出す（source は `pasta validate`）。`descript.txt` の検査だけはコマンド（`validate`・`release`）にしか無い。
- 検査の項目・各報告の意味と直し方・読むだけでは決まらない範囲は、マニュアルの [辞書を検査する（pasta_check validate）](https://ekicyou.github.io/pasta/debug/validate.html) を参照。

### release サブコマンド

ゴースト開発フォルダーからリリースパッケージを作成する。辞書の検査（validate と同じ規則）を関門にしている。

```
pasta_check release --target <path> --release <path> --nar <path> [--copy <path>]...
```

| オプション | 必須 | 説明 |
|-----------|------|------|
| `--target <path>` | ✅ | ゴースト開発フォルダー（ghost/master 等を含むルート） |
| `--release <path>` | ✅ | リリース出力先フォルダー（毎回クリーンされる） |
| `--nar <path>` | ✅ | 出力 NAR ファイルパス |
| `--copy <path>` | | 上書きコピー元フォルダー（複数指定可、後勝ち） |

段 1 の前に引数の関係を確かめ、次の組み合わせは何にも触れずに断る（段の表示も出さない）。

| 組み合わせ | 断る関係 |
|-----------|---------|
| `--target`・各 `--copy` | 無い・フォルダでない（最初に調べる） |
| `--release` と `--target`・各 `--copy` | 同じ・`--release` が含む・`--release` が中にある |
| `--nar` と `--release`・`--target`・各 `--copy` | 同じ・`--nar` が中にある |

- パスは絶対の形にし、在る部分を正規化して部品ごとに比べる（相対パス・`..`・大文字と小文字・8.3 の短い名前でも同じ場所なら断る）。`release\hello` と `release\hello.nar` のような隣は断らない
- 断ったときは配布フォルダの中身・前回の nar・開発フォルダのファイルが全部そのまま残る

#### release の実行フロー（6ステップ）

```
[1/6] Preparing release folder   ← --release を削除して新規作成、--nar の位置の前回の nar を削除
[2/6] Copying target files       ← --target → --release に再帰コピー
[3/6] Applying overlay copies    ← --copy（指定があれば）上書きコピー
[4/6] Validating dictionaries    ← --copy 上書き後の --release/ghost/master の辞書を validate と同じ規則で検査（関門）
[5/6] Generating update files    ← 同梱バルーンを判定し、ゴースト用・バルーン用の updates.txt を自動生成
[6/6] Creating NAR archive       ← --release を ZIP 圧縮して --nar に出力
```

- 段 1 の前の引数の確かめ（上の表）で止まったときは何も消さない。前回の nar も残る。
- 段 1 で配布フォルダを準備した後に前回の nar を消し、段 6 で失敗したときは作りかけの nar も消すため、削除した後の段でエラーになったときは nar が残らない（古い nar を最新と誤って配らない）。
- 段 1〜3・5・6 の I/O の誤りは `cannot read <パス>: <OS の文言>` のように、操作とパスを添えて出す。段 5 で読めない項目（同梱バルーンのフォルダの中も含む）があれば段 5 で止まり、updates.txt と nar を作らない。
- 段 4（関門）は validate と同じ形で問題とまとめの行を出す。誤りが 1 件でもあると `Error: dictionary validation found N error(s); update files and NAR were not created` で終了コード 1 になり、updates.txt と nar を作らない。配布フォルダに ghost/master が無いときも段 4 でエラー。注意だけなら注意を出して段 5 へ進む。検査を省くオプションは無い。
- 段 5 は `--copy` 上書き後の配布フォルダ直下の `install.txt` を読む。`install.txt` があるときは、UTF-8 で 1 行目が `charset,UTF-8` でなければならない（同梱バルーンの有無にかかわらず必須）。`install.txt` が無ければ同梱バルーンは無いものとする。
- `install.txt` のバルーン指定（`balloon[N].source.directory`・`balloon[N].directory`）が指すフォルダを同梱バルーンとし、そのフォルダ配下はゴースト用 `updates.txt` から除き、フォルダ直下にバルーン用 `updates.txt`（パスはバルーンのフォルダが基準）を生成する。
- 判定方法・エラー・警告の詳細は [updates.txt の仕様](./references/updates-txt-spec.md#同梱バルーン) を参照。

#### 使用例

```powershell
# 最小構成
pasta_check release `
  --target path/to/ghost `
  --release release/my-ghost `
  --nar release/my-ghost.nar

# オーバーレイ付き（ビルド成果物を上書き）
pasta_check release `
  --target path/to/ghost `
  --release release/my-ghost `
  --nar release/my-ghost.nar `
  --copy path/to/build-output `
  --copy path/to/extra-files
```

## リリースワークフロー

ゴーストのフルリリースは 2 フェーズ構成。

```
[Setup Phase]                      [Release Phase]
  1. SHIORI DLL ビルド               3. pasta_check.zip の作成と検査（hello-pasta 固有）
  2. DLL/スクリプトを開発フォルダーへ  4. pasta_check release
                                     5. 追加の配布物の作成（hello-pasta は pasta.dll.zip）
                                     6. pasta-skills.zip の作成と検査（hello-pasta 固有）
                                     7. バージョン確認
                                     8. 大きさの検査とリリース案内表示
```

- 段 4 は pasta_check が汎用的に処理する
- それ以外（Setup Phase と段 3・段 5〜8）はゴースト固有の手順（release.ps1 等で実装）
- 段 3 は x64 の `pasta_check.exe` と `THIRD_PARTY_LICENSES.txt` を `release/pasta_check.zip` に詰めて検査し、段 4 はその `pasta_check.exe` で走る
- 段の番号は hello-pasta の `release.ps1` のもの。立ち絵などの素材はコミットしたものをそのまま詰めるので、成果物を生成する段は無い

### ディレクトリ構成例

> 以下はサンプルゴースト (hello-pasta) の例。実際のパスはゴーストごとに異なる。

```
workspace/                               # ワークスペースルート
├── release/                             # 生成物の出力先（.gitignore で無視・コミットしない）
│   ├── {ghost-name}/                    # --release 出力先
│   │   ├── ghost/master/                # ゴースト本体
│   │   ├── shell/master/                # シェル（画像等）
│   │   ├── balloon/{balloon-name}/      # 同梱バルーンの置き場所の例（install.txt のバルーン指定が指す任意のフォルダ。hello-pasta には無い）
│   │   │   ├── descript.txt
│   │   │   └── updates.txt              # 自動生成（バルーン用）
│   │   ├── install.txt                  # UTF-8・1 行目は charset,UTF-8
│   │   └── updates.txt                  # 自動生成（ゴースト用）
│   ├── {ghost-name}.nar                 # --nar 出力
│   ├── pasta_check.zip                  # pasta_check.exe と THIRD_PARTY_LICENSES.txt（hello-pasta 固有・release.ps1 の段 3）
│   ├── pasta-skills.zip                 # pasta のスキル 3 つと LICENSE（hello-pasta 固有・release.ps1 の段 6）
│   └── pasta.dll.zip                    # 追加の配布物（hello-pasta 固有・release.ps1 の段 5）
└── pasta_sample_ghost/                  # hello-pasta のプロジェクト（pasta リポジトリのクレート）
    ├── release.bat                      # release.ps1 を呼ぶラッパースクリプト（任意・ダブルクリック用）
    ├── release.ps1                      # Setup + Release を統合したスクリプト
    └── ghosts/{ghost-name}/             # --target ゴースト開発フォルダー
```

## 技術仕様

SSP 仕様および NAR フォーマットの詳細:

- [updates.txt の仕様](./references/updates-txt-spec.md) — SSP ネットワーク更新ファイル仕様
- [NAR の仕様](./references/nar-spec.md) — NAR (ZIP) パッケージ仕様

## リリース後の手順

`pasta_check release` が作った `.nar` をどう配布するかは、ゴーストごとに決める（各ゴーストの RELEASE.md 等を参照）。

### pasta リポジトリ（hello-pasta）の場合

- 手元で `release.bat`・`release.ps1`（中で `pasta_check release` を呼ぶ）を実行して `release/` にできる成果物は、動作確認用である。コミットしない（`release/` は `.gitignore` で無視）。
- 配布物（`pasta.dll.zip`・`pasta_check.zip`・`pasta-skills.zip`・`pasta-recipe.x64.zip`・`pasta-recipe.arm64.zip`・`hello-pasta.nar`・`hello-novel.nar`・`pasta-starter.nar`・VSIX）の公開は、リリースタグ `vX.Y.Z` の push を契機にリリース CI（`.github/workflows/release.yml`）が行う。CI はタグのソースから配布物を作り直し、GitHub Release（題名 `pasta vX.Y.Z`。本文は `doc/release-notes/vX.Y.Z.md` の見どころ）を作って、配布物と詳しいリリースノート（`release-notes-vX.Y.Z.md`）を添付する。
- 手元で `gh release create` を実行しない。手順と失敗したときの回復は、pasta リポジトリのサンプルゴースト（`pasta_sample_ghost`）の `RELEASE.md` を参照。

## トラブルシューティング

| 問題 | 原因 | 対処 |
|------|------|------|
| `pasta_shiori build failed` | 32bit ターゲット未インストール | `rustup target add i686-pc-windows-msvc` |
| `pasta.dll not found` | DLL ビルドをスキップしたが未ビルド | DLL ビルドを先に実行 |
| `pasta_check release failed` | パス不正 or ディスク容量 | エラーメッセージの詳細を確認 |
| `Error: --target (<パス>) does not exist`／`... is not a directory`（`--copy` も同じ形） | 開発フォルダか上書きフォルダが無い、またはファイルを指している | 在るフォルダを渡す（何も消さずに止まっている） |
| `Error: --release (<パス>) must not be the same as / contain / be inside --target (<パス>)`（`--copy` も同じ形） | 配布フォルダが開発フォルダ・上書きフォルダと同じ・親・中にある | 開発フォルダの外の別のフォルダ（例: `release\<ゴースト名>`）を渡す（何も消さずに止まっている） |
| `Error: --nar (<パス>) must not be the same as / be inside --release (<パス>)`（`--target`・`--copy` も同じ形） | nar の置き場が配布フォルダ・開発フォルダ・上書きフォルダと同じか中にある | 配布フォルダの隣（例: `release\<ゴースト名>.nar`）に置く |
| `Error: cannot read <パス>: ...`（`create`・`write`・`copy … to`・`pack`・`remove` も同じ形） | そのパスの読み書きに失敗した（使用中・権限など。後ろは OS の文言） | 示されたパスを開いているプログラムを閉じる・権限を確かめる |
| `Error: dictionary validation found N error(s); update files and NAR were not created` | 段 4 の辞書の検査で誤りが見つかった（直前に問題の行が出る） | 問題の行の誤りを直す（`pasta_check validate --target <ゴースト開発フォルダー>` で手元で確かめられる） |
| `Warning: bundled balloon "<フォルダ>": descript.txt has no homeurl` | 同梱バルーンの `descript.txt` に `homeurl` が無いか値が空（nar は作成される） | バルーンをネットワーク更新させるなら `descript.txt` に `homeurl` を書く |
| `Error: install.txt is not UTF-8: ...` | `install.txt` が UTF-8 でない、または 1 行目が `charset,UTF-8` でない | `install.txt` を UTF-8 で保存し、1 行目を `charset,UTF-8` にする |
| `Error: <フォルダ>/descript.txt is not UTF-8: ...` | 同梱バルーンの `descript.txt` が同上 | `descript.txt` を UTF-8 で保存し、1 行目を `charset,UTF-8` にする |
| `Error: install.txt: invalid value for <キー>: ...` | バルーン指定の値が不正（括弧内が理由: 空・`directory` に区切り・絶対パス・`..`・`profile`/`var`） | 配布フォルダからの相対パスで指定する（階層付きの値は `source.directory` だけに書ける） |
| `Error: install.txt: duplicate key ...`／`... is never read by the baseware ...` | バルーン指定のキーの重複・番号の先頭の 0・欠番の後ろの番号 | キーを 1 行ずつ、番号は `balloon0` から欠番なく書く |
| `Error: install.txt: bundled balloon folder "<フォルダ>" (<キー>) does not exist in the release folder` | 指定したフォルダが `--copy` 上書き後の配布フォルダに無い（同名のファイル・シンボリックリンクも不可） | フォルダを配布物に含めるか、指定を実在のフォルダに合わせる |
| `Error: bundled balloon "<フォルダ>": descript.txt not found` | 同梱バルーンのフォルダ直下に `descript.txt` が無い | バルーンのフォルダ直下に `descript.txt` を置く |
| `Error: file name is not valid Unicode: <パス>` | 配布フォルダ内のファイル・フォルダ名が Unicode として正しくない（名前を化けさせて封入しないため止める） | そのファイル・フォルダの名前を正しい名前に付け直す |
| `Error: install.txt: bundled balloon folder "<フォルダ>" (<キー>) overlaps with ...` | 指定したフォルダが `ghost/master` や別の同梱バルーンと同じ・上位・配下 | 互いに入れ子にならないフォルダを指定する |
| updates.txt が仕様（UTF-8・1 行目 `charset,UTF-8`）と違う | pasta_check のバグ | [updates.txt 仕様](./references/updates-txt-spec.md)と照合 |

`Error:` で始まるものは終了コード 1 で終了し、nar を作成しない。メッセージと不正な値の理由の一覧は [updates.txt 仕様のエラー](./references/updates-txt-spec.md#エラー) を参照。
