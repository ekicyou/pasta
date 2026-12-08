# ギャップ分析: pasta-dll-multiarch

> **範囲の変更（2026-12-08 の要件の話し合い）**: 開発者は配布を変えないと決めた。この spec は、main の CI（`build.yml`）のビルドの並びに arm64 の行を x64 と同じ形で足し、arm64 の `pasta_shiori` のビルドを見張るところまでになった（テストは走らせない）。下の分析のうち、配布物・`release.ps1`・`release.yml`・.nar の大きさ・マニュアル・arm64 のランナーでの試験に関わる所は、今の要件には効かない。いつか配ると決めたときの資料として残す。今の要件に効くのは、4.1（LuaJIT の `msvcbuild.bat` が見る変数）と 6.1（arm64 のビルドの環境の作り方。環境を arm64 の行だけに閉じること）である。

- 調べた日: 2026-12-08（worktree のブランチ `claude/kiro-start-pasta-dll-multiarch-873491`、`bdfd60f4`）
- 入力: `requirements.md`（要件 1〜7）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`）
- 方法: Grep・Read でリポジトリを読み、依存クレート（`luajit-src 210.7.4`・`find-msvc-tools 0.1.15`）のソースを cargo の registry で読んだ。DLL の圧縮後の大きさは、手元で作り済みの x64・arm64 の `pasta.dll` を zip にして測った。クロスのビルドは走らせ直していない（2026-12-08 に controller が確かめた事実を使う）。

## 1. まとめ

- **作り方の穴は 1 つに絞れる**: x64 の機械で arm64 の `pasta_shiori` を作ると、LuaJIT の `msvcbuild.bat` が arm64 のコンパイラでホストの道具（`minilua.exe`・`buildvm.exe`）を作って起こせずに落ちる。原因は、`msvcbuild.bat` が `VSCMD_ARG_HOST_ARCH`・`VSCMD_ARG_TGT_ARCH`・`VSINSTALLDIR`（vcvarsall が置く変数）で「x64 → arm64」を見分ける作りで、`luajit-src` が渡すのは `cc` の `find_tool` の `LIB`・`PATH`・`INCLUDE` だけだからである。pasta-recipe の arm64 版は LuaJIT を含まない（`editors/recipe/src-tauri/Cargo.lock` に `luajit` が 0 件）ので、この穴に当たっていない。あちらの「`--target` を arch ごとに回す」形と検査の部品は使えるが、環境の作り方は新しく要る。
- **その環境は arm64 の作成だけに閉じる必要がある**: `VSCMD_ARG_TGT_ARCH=arm64` が i686・x64 の作成に漏れると、`msvcbuild.bat` が `vm_arm64.dasc` を選び、`:SETHOSTVARS` も x64 の道具へ切り替える。1 つのシェルで vcvarsall を当ててから 3 つを続けて作る形は、i686・x64 を壊す。
- **arm64 のランナーでの作成も同じ変数が要る見込み**: `msvcbuild.bat` は、64 ビットのホストで `VSCMD_ARG_TGT_ARCH` が `arm64` でなければ `vm_x64.dasc` を選ぶ。`windows-11-arm` で開発者の環境に入らずに `cargo test` を走らせると、LuaJIT の作成が壊れる見込みが高い（要件 6.5。未検証）。加えて、FFI のテストの `dll_fixture.rs` は aarch64 の分岐を持たず、arm64 のテストの中で x64 の DLL を作ってしまう。
- **.nar の上限 7 MB は足りない（実測）**: x64・arm64 の DLL は圧縮後に 1,998,359 + 2,103,366 = 4,101,725 バイト。v0.6.6 の `hello-pasta.nar`（3,677,748 バイト）に足すと約 7,779,473 バイトで、7 MB（7,340,032）を約 0.44 MB 超える。要件 3.5 の 12 MB なら約 4.8 MB の余裕が残る。
- **添付の名前と数は変わらない**（要件 4.4）ので、「配布物を変えるときに合わせる 5 か所」のうち `github-release.ps1`・`release-state.ps1`（と `link-check.mjs` の添付名の照合）は触らずに済む。触るのは `release.ps1`（+`release.bat`）・`release.yml`・`build.yml`・文書。規模は M、危険は中〜高（arm64 のランナーのネイティブの作成が未知）。

## 2. 現状の調査

### 2.1 ビルドと配置（`crates/pasta_sample_ghost/release.ps1` 475 行）

| 段 | 行 | いまの中身 | この spec での穴 |
|---|---|---|---|
| 1 | 68〜92 | `cargo build --release --target i686-pc-windows-msvc -p pasta_shiori --quiet`。失敗時に `rustup target add` を案内 | x64・arm64 の作成が無い。arm64 は環境を作らないと落ちる |
| 2 | 95〜136 | `target\i686-…\release\pasta.dll` を `ghost/master/pasta.dll` へ。`cargo about generate --output-file … about.hbs`（`--target` なし＝`about.toml` の `targets` を使う） | `pasta.x64.dll`・`pasta.arm64.dll` の写しが無い。`-SkipDllBuild` は i686 の 1 つしか見ない |
| 3 | 172〜234 | x64 の `pasta_check.exe` を作り zip。**同じ `target/x86_64-pc-windows-msvc/release` を使う** | x64 の `pasta_shiori` とは別のクレートなので衝突しない |
| 4 | 236〜312 | `pasta_check release` で `hello-pasta.nar`。スターターは `pasta.dll`・ライセンス表示を hello-pasta から写す（265 行）。中身は組んだ木と完全一致を自己検査（294〜310） | スターターに 2 つの DLL を写す 1 行が要る。自己検査は組んだ木と比べるので、写せば自動で合う |
| 5 | 314〜339 | `pasta.dll.zip` に `pasta.dll`・`THIRD_PARTY_LICENSES.txt`。中身 2 つを自己検査 | 4 つに変える |
| 8 | 442〜453 | `$NarMaxBytes = 7MB` で止まる | 12 MB へ（要件 3.5） |

- `release.bat`（32 行）は `powershell.exe -ExecutionPolicy Bypass -File release.ps1`（Windows PowerShell 5.1）で呼ぶ。リリース CI は `pwsh` で呼ぶ。**新しく足す処理は 5.1 と 7 の両方で動く必要がある**（`release.ps1` は今も両方で動く書き方。`#Requires -Version 7.4` の `package.ps1` の書き方はそのまま持ち込めない）。
- `pasta_check release` は DLL を名前でも arch でも選ばず、`ghost/master` を（最上位の `profile/` だけ除いて）そのまま詰める（`crates/pasta_check/src/ghost_files.rs` 82 行）。3 つの DLL はそのまま .nar と `updates.txt` に入る。手を入れる必要は無い。

### 2.2 静的 CRT・版・ライセンス表示

- `.cargo/config.toml` は i686・x86_64・aarch64 の 3 つに `+crt-static` を持つ（aarch64 は pasta-recipe-multiarch が入れた）。**足し直さない**。ただし冒頭のコメント「arm64（aarch64。pasta-recipe の arm64 版）」と `book/src/internals/shiori.md` 697 行の「aarch64 の段は pasta-recipe の arm64 版のため」は、pasta.dll にも効くと書き直す対象。
- 版: 2026-12-08 に作った x64・arm64 の DLL は、どちらも FileVersion・ProductVersion が `0.6.6`（`embed-resource` の VERSIONINFO が arm64 でも効く）。要件 1.2 は作りとしては満ちている。リリース CI に、DLL の版の検査は今は無い（`pasta_check.exe` の `--version` だけ）。
- ライセンス表示: `about.toml` 17 行の `targets` は `i686`・`x86_64`・`wasm32` で aarch64 が無い。`cargo tree -p pasta_shiori -e normal` を 3 つの target で比べると、aarch64 にしか無いクレートは **0**（x86 系にだけ `cpufeatures` がある）。aarch64 を足しても今の表示は変わらない見込みだが、要件 3.3 を「作りで」満たすには足すのが素直。同じ `about.toml` を `editors/vscode/scripts/build-wasm.ps1` 118 行（VSIX の WASM の表示）も使う点に注意（こちらも差は出ない見込み）。

### 2.3 リリース CI（`.github/workflows/release.yml` 683 行）

- build の job は `windows-latest` 1 つ・`timeout-minutes: 60`。rust の `targets:` に aarch64 は入り済み、rust-cache の key も `i686-x86_64-aarch64-pc-windows-msvc`（73〜78 行）。
- **MSVC の環境は用意していない**。`msvc-dev-cmd` などの action も vcvarsall の呼び出しも無く、`cc`／`find-msvc-tools` がレジストリと vswhere から道具を探す。pasta-recipe の arm64 の exe はこれで作れている（LuaJIT が無いため）。
- 「Verify release assets」（116〜223 行）は直書きの検査＋`verify-recipe-zips.ps1` の呼び出し。pasta.dll に関わる所:
  - 126〜130: `pasta.dll.zip` の中身が 2 つ
  - 161〜168: `hello-pasta.nar` の必須に `ghost/master/pasta.dll`
  - 170〜191: `pasta-starter.nar` の中身の完全一致（`$starterExpected` に `pasta.dll`）、辞書とシェルのハッシュの一致
  - PE の機械の種類・VC++ ランタイム・DLL の版・zip と nar の DLL の一致の検査は **無い**（要件 1.2・4.3・5.5・5.6 は新規）
  - 問題を全部集めてから失敗する形（`$errors` と `$recipeExit`）は、要件 5.7 にそのまま合う。
- `Check Cargo.lock is unchanged`（230 行）は残る（要件 5.9）。
- `release.yml` に試す口（`workflow_dispatch`）は無い。関門 `gate` は `build.yml` を `workflow_call` で呼ぶので、`build.yml` に足した job は自動で関門に入る（要件 6.7）。

### 2.4 main の CI（`.github/workflows/build.yml` 411 行）

- job `build`: `windows-latest` で i686・x64 の matrix。`cargo build -p pasta_shiori`・`cargo test --all`・LongPaths のテスト・clippy（x64）・`shiori4-testhost` の版 3 の 1 往復（x64 のみ）・`pasta-dll-x86`／`x64` の artifact。aarch64 の行は無い。
- job `recipe`: `windows-latest` で `package.ps1`（x64・arm64 のクロス）→ `verify-recipe-zips.ps1`。リリース CI と**同じスクリプト**で作って検査する形（要件 6.2 の手本）。
- **arm64 のランナーは既に使っている**: `recipe-arm64-test`（`windows-11-arm` で pasta-recipe の `cargo test`）と `recipe-arm64-smoke`（`recipe` の artifact を `download-artifact@v8` で受けて arm64 の exe を起動）。要件 6.4 の「x64 で作った arm64 の DLL を arm64 のランナーで読む」は、smoke の形をそのまま使える。
- `workflow_dispatch` を持つので、`gh workflow run build.yml --ref <branch>` でタグ無しに回せる（要件 6.3・6.8。既存の運用）。
- 注意: `build.yml` の action は SHA 固定でない（`dtolnay/rust-toolchain@stable` など）。SHA 固定の決まりは `release.yml` のもの。

### 2.5 検査スクリプトの再利用（`.github/scripts/release/verify-recipe-zips.ps1` 108 行）

- 使える部品: `Get-PeMachine`（MZ → `e_lfanew` → `PE\0\0` → Machine の 2 バイト）、vswhere で `Hostx64/x64/dumpbin.exe` を探す所、VC++ ランタイムの正規表現 `^(vcruntime|msvcp|vccorlib|concrt|msvcr\d)`（UCRT は数えない）、`-DumpbinCommand` で偽の道具を渡す口、`::error::` を全部出してから `exit 1`。
- そのまま使えない所: zip の名前・中身 2 つ・`tauri`／`monaco-editor` の名前・30 MB・exe の版。recipe 専用の作り。
- `release-scripts-test.ps1`（522 行・ubuntu で走る）は項目 15〜17 で、偽の exe（MZ＋PE＋Machine だけ）と偽の dumpbin でこのスクリプトを試している。pasta.dll の検査を足すなら、同じ作りの項目を足せる。
- dumpbin は Hostx64 の x64 版で arm64 の PE も読める（2026-12-08 の controller の確かめで、arm64 の DLL の import は kernel32・bcryptprimitives・api-ms-win-core-synch-l1-2-0・ntdll だけ）。検査を arm64 のランナーで走らせるなら、`Hostx64` 決め打ちの探し方は見直しが要る（`Hostarm64`）。

### 2.6 見本ゴーストのテスト（`crates/pasta_sample_ghost/tests/`）

- `common/mod.rs` 37 行: `master_copy()` は `profile/` と **`pasta.dll` だけ**を除いて一時フォルダへ写す。`pasta.x64.dll`・`pasta.arm64.dll` が置かれると、それも写す（各テストで約 8.7 MB 余計に写す）。結果は変わらない見込み（要件 2.8）だが、遅くなる。`self_deploy_integration_test.rs`（3 か所）・`touch_shortcuts_test.rs`・`tutorial_stages_test.rs`（段ごと）がこれを呼ぶ。このファイルは `hello-novel-sample`（ウェーブ 3 の見込み）も触る。
- `integration_test.rs` 135 行・`starter_test.rs` 64 行: descript.txt の `shiori,pasta.dll` を見る。要件 3.4 で変えないので、そのまま通る。
- `starter_test.rs` は `starter/` の 3 ファイルだけを見る。DLL を足しても影響しない。

### 2.7 その他

- `.gitignore` 40 行は `ghost/master/pasta.dll` だけ。2 つの名前を足す（要件 2.7）。
- ネットワーク更新: `book/tools/ghost-site/ghost-site.mjs` は `updates.txt` と nar の中身を名前を問わず照合する。DLL を足しても手を入れずに載る（要件 3.6）。ただし SSP の利用者は、リリースのたびに 3 つの DLL（展開後で合わせて約 13 MB）を落とすことになる（x64・arm64 は SSP では使わない）。Pages の置き場所も同じだけ増える。
- `pasta_lua/tests/ffi/dll_fixture.rs` 78〜84 行: `target_triple()` は x86 なら i686、それ以外は x86_64。arm64 のテスト（要件 6.5）では x64 の DLL を作って読めずに落ちる。`novel-talk-flow` の触らない範囲（Lua・`code_gen/`・`sakura_script/`・`loader/config/`・`validate/`）の外。
- `cfg(target_pointer_width)` で期待を分けたテストは、arm64（64 ビット）では x64 と同じ期待になる。そのまま通る見込み。

### 2.8 文書

| 文書 | 今の記述 | 要る直し |
|---|---|---|
| `book/src/download.md` 7・18〜19・26〜27・33 行 | 表の行「自分のゴーストの `pasta.dll` を差し替える」、`pasta.dll.zip` は `pasta.dll` とライセンス表示 | 3 つの DLL とホストの対応（要件 7.1）。見出しを変えると `getting-started/` の 2 章のアンカーが壊れる（要件 7.4） |
| `book/src/reference/startup.md` 249 行 | 「DLL は pasta.dll と同じ 32 ビット・64 ビットの別で作る」 | 要件 7.3 の芽はある。arm64 と「ホストが選んだ pasta.dll の arch」に広げる |
| `book/src/reference/pasta-toml.md` 993〜1001 行（`#### ffi`） | arch の注意は無い | 7.3 をどちらに書くか（startup.md へのリンクで足りるか） |
| 自分のゴーストへの同梱（要件 7.2） | どの章にも無い | 新しい節が要る（置き場所は設計で決める） |
| `book/src/internals/shiori.md` 697 行 | aarch64 は pasta-recipe のため | pasta.dll にも効くと書く |
| `crates/pasta_sample_ghost/README.md` 66〜82 行・`RELEASE.md` 147 行付近 | 段 1 は 32bit、段 5 は 2 つ、段 8 は 7 MB | 段の中身と上限 |
| `crates/pasta_sample_ghost/art/README.md` 601〜602 行 | `.nar` の上限 7 MB の実測表 | 上限を変えるなら表の扱いを決める（過去の記録として残すか） |
| `.kiro/steering/tech.md` 208・212・221 行、`structure.md` 212・298 行 | build.yml は x86＋x64、`pasta.dll.zip` は 2 つ | 要件 7.5 |
| `.claude/skills/pasta-check/SKILL.md` 120〜160 行 | 段 1 は「SHIORI DLL ビルド」、`pasta.dll.zip` は段 5 | 要件 7.5。編集が分類器に拒まれうる（要件の「作業の制約」） |

## 3. 要件と資産の対応

| 要件 | 既存の資産 | 穴 | 種類 |
|---|---|---|---|
| 1.1 3 つの arch を同じソースから | `release.ps1` 段 1（i686 だけ）、`package.ps1` の arch の回し方 | x64・arm64 の作成、arm64 の環境 | Missing・Constraint（LuaJIT） |
| 1.2 版をそろえる | `embed-resource` の VERSIONINFO（arm64 でも 0.6.6 を確認） | 検査が無い | Missing（検査） |
| 1.3 名前と機械の種類 | `verify-recipe-zips.ps1` の `Get-PeMachine` | pasta.dll 用の検査 | Missing |
| 1.4 VC++ ランタイムを読まない | `.cargo/config.toml` の 3 つの `crt-static`、recipe の dumpbin 検査 | pasta.dll 用の検査 | Missing |
| 1.5 i686 を今のまま | 段 1 | 変えない（環境が漏れないことが条件） | Constraint |
| 1.6 arch ごとに 1 種類 | 既にそう | なし | — |
| 2.1 開発者のプロンプト無しで 3 つ | なし | vswhere → vcvarsall（か変数）を arm64 の作成だけに当てる処理 | Missing・Unknown（方式） |
| 2.2 CI と同じ一式 | `release.ps1` を CI も呼ぶ | なし（`release.ps1` を直せば両方に効く） | — |
| 2.3 道具の欠けを示して止まる | i686 の `rustup target add` の案内だけ | rustup の target と VS の ARM64 の構成要素（`Microsoft.VisualStudio.Component.VC.Tools.ARM64`）の確かめ | Missing |
| 2.4 失敗した arch を示して止まる | 1 つの作成の失敗だけ | arch ごとの失敗表示 | Missing |
| 2.5 `-SkipDllBuild` で 3 つを確かめる | i686 の 1 つだけ（107〜112 行） | 3 つ | Missing |
| 2.6 段の見出し・`release.bat`・文書 | `[n/8]`、`release.bat` 7〜10 行、README・RELEASE.md・SKILL.md | 段を増やすか中身を広げるかで直す量が変わる | Missing |
| 2.7 追跡から外す | `.gitignore` 40 行 | 2 行 | Missing |
| 2.8 既存のテストが通る | `common/mod.rs` | 除外を広げるかは任意（通りはする） | Constraint |
| 3.1〜3.2 2 つの .nar | 段 2 の写し・265 行のスターターの写し | 2 つの DLL の写し | Missing |
| 3.3 表示が 3 つの部品を含む | `about.toml` の targets | aarch64 を足す（今は差 0） | Missing（小） |
| 3.4 descript.txt はそのまま | 既にそう | なし | — |
| 3.5 上限 12 MB | 段 8 の 7 MB | 数字・文言・文書 | Missing |
| 3.6 ネットワーク更新 | `ghost-site.mjs` は名前を問わない | なし（`ghost-site-test.mjs` で確かめる） | — |
| 4.1〜4.3 `pasta.dll.zip` の 4 つ・表示・同じ DLL | 段 5 | 4 つ、nar と zip の DLL の一致の検査 | Missing |
| 4.4 添付の名前と数を変えない | `github-release.ps1` 72 行・`release-state.ps1` 84 行・`link-check.mjs` | 触らない | — |
| 5.1〜5.8 リリース CI の検査 | 「Verify release assets」の全部集める形 | 4 つの中身・nar の 3 つ・スターターの並び・機械の種類・VC++・版・一致 | Missing |
| 5.9 `Cargo.lock` の不変 | 230 行 | なし | — |
| 6.1・6.2 main の CI でリリース CI と同じ作成 | `recipe` の job の「同じスクリプトを呼ぶ」形 | 共通の作成・検査の入口 | Missing・Unknown（置き場所） |
| 6.3 手動の起動 | `workflow_dispatch` | なし | — |
| 6.4 arm64 のランナーで 1 往復 | `recipe-arm64-smoke` の artifact の受け渡し、x64 の `shiori4-testhost` の段 | arm64 の job | Missing |
| 6.5 arm64 のランナーで Rust のテスト | `recipe-arm64-test` の形 | LuaJIT のネイティブの作成（変数）、`dll_fixture.rs` の aarch64 | Missing・Unknown（High） |
| 6.6 今の作成・テストを続ける | job `build` | 変えない | Constraint |
| 6.7 関門に含める | `gate` は `build.yml` 全体を呼ぶ | 自動で入る | — |
| 6.8 実行の URL を残す | `gh run` の運用 | なし | — |
| 7.1〜7.5 文書 | 2.8 の表 | 2.8 の表 | Missing |

## 4. 外部依存の調べ（設計で使う事実）

### 4.1 `luajit-src 210.7.4+c6ffc14` の Windows の作成

- `src/lib.rs` 273〜290 行: `msvcbuild.bat static [lua52compat]` を起こし、`cc::windows_registry::find_tool(target, "cl.exe")` の `env()`（`LIB`・`PATH`・`INCLUDE`）だけを渡す。`VSCMD_ARG_*`・`VSINSTALLDIR` は渡さない（親の環境にあればそのまま継ぐ）。
- `luajit2/src/msvcbuild.bat`:
  - `INCLUDE` が無ければ失敗（14 行）。
  - `minilua.exe` と `buildvm.exe` は、作る前に `:SETHOSTVARS` を呼ぶ（38・79 行）。`:SETHOSTVARS`（158〜162 行）は、`%VSCMD_ARG_HOST_ARCH%_%VSCMD_ARG_TGT_ARCH%` が `x64_arm64` のときだけ `"%VSINSTALLDIR%Common7\Tools\VsDevCmd.bat" -arch=x64` でホストの道具に切り替える。
  - `minilua` が 64 ビットなら、`VSCMD_ARG_TGT_ARCH` が `arm64` のときだけ `vm_arm64.dasc`、そうでなければ `vm_x64.dasc`（57〜66 行）。
- ここから言えること:
  1. x64 → arm64 のクロスは、`VSCMD_ARG_HOST_ARCH=x64`・`VSCMD_ARG_TGT_ARCH=arm64`・`VSINSTALLDIR` の 3 つが要る（vcvarsall `x64_arm64` が置く）。controller の確かめ（vcvarsall の中では通る）と合う。
  2. この 3 つが i686・x64 の作成に漏れると、`:SETHOSTVARS` が x64 の道具に切り替え（i686 でも `minilua` が 64 ビットになり）、arm64 の dasc を選ぶ。**arm64 の作成だけに閉じる必要がある**。
  3. arm64 のホストでのネイティブの作成は、`VSCMD_ARG_TGT_ARCH=arm64` が無いと x64 の dasc を選ぶ。`windows-11-arm` で素の `cargo test` は LuaJIT で壊れる見込み（未検証）。
- `find-msvc-tools 0.1.15`（`cc 1.11.2` が使う）: `VCINSTALLDIR` が無ければ環境の変数を使わず、レジストリ・vswhere で探す（523〜531 行）。`VCINSTALLDIR` があり `VSCMD_ARG_TGT_ARCH` が目的の arch と違えば `VSINSTALLDIR` から探し直す（535〜538 行）。vcvarsall の中で i686・x64 を作っても `cc` 自体は正しい道具を探せるが、`luajit-src` の `msvcbuild.bat` が上の 2 のとおり壊れる。

### 4.2 開発機と CI の道具

- 開発機: Visual Studio 18（`C:\Program Files\Microsoft Visual Studio\18\Community`、18.12）。vswhere の `-requires Microsoft.VisualStudio.Component.VC.Tools.ARM64` で見つかる。rustup の target は `aarch64-pc-windows-msvc`・`i686-…`・`x86_64-…` が入っている。
- CI の `windows-latest`: pasta-recipe の arm64 のクロスが通っているので、ARM64 の MSVC の構成要素はある。
- `windows-11-arm`: pasta-recipe の Rust のテストが通っている。LuaJIT を含む pasta のワークスペースは、まだ一度も走らせていない。

## 5. 実測: 配布物の大きさ

| 対象 | 大きさ（バイト） | 出どころ |
|---|---|---|
| arm64 の `pasta.dll`（展開） | 4,231,680 | 2026-12-08 の作成 |
| x64 の `pasta.dll`（展開） | 4,467,712 | 同上 |
| arm64 の DLL 1 つの zip | 1,998,359 | .NET の `ZipFile`（Optimal）で手元で測った |
| x64 の DLL 1 つの zip | 2,103,366 | 同上 |
| v0.6.6 の `hello-pasta.nar` | 3,677,748 | GitHub Release |
| v0.6.6 の `pasta-starter.nar` | 3,662,160 | 同上 |
| v0.6.6 の `pasta.dll.zip` | 1,934,925 | 同上 |
| **見込み** `hello-pasta.nar` | 約 7,779,000（7.42 MiB） | 3,677,748＋4,101,725 |
| **見込み** `pasta-starter.nar` | 約 7,764,000 | 同様 |
| **見込み** `pasta.dll.zip` | 約 6,037,000 | 同様 |

- `pasta_check` の nar は `zip` クレートの Deflated（既定の水準）。.NET の Optimal とは数 % ずれうる。
- 7 MB（7,340,032）を約 0.44 MB 超える。12 MB（12,582,912）なら約 4.8 MB、10 MB（10,485,760）なら約 2.7 MB の余裕。
- 7 MB の根拠は `hello-pasta-shell-art`（2026-10-10 の Q5）の「切り詰めた予算ではなく、置き間違いや無圧縮の絵を捕まえる歯止め」。当時の .nar は約 2.0 MB で、DLL が大半だった。上限の考え方は同じまま、DLL 2 つ分を足すのが要件 3.5 の読み。

## 6. 実装の選択肢

### 6.1 arm64 の作成の環境（中心の論点）

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **A. vcvarsall を arm64 の作成だけに当てる** | `release.ps1`（か共通の作成スクリプト）が vswhere で VS を探し、`cmd /c "call vcvarsall.bat x64_arm64 && cargo build … --target aarch64-…"` のように子のプロセスの中だけで作る（あるいは `set` の出力を読んで、その作成の間だけ環境を差し替えて戻す） | 2026-12-08 に通ったやり方そのもの。手元とリリース CI と main の CI が同じ処理になる | vcvarsall の起動に数秒。5.1 と 7 の両方で書く。`cmd /c` の引用符の扱い |
| **B. 3 つの変数だけを arm64 の作成に渡す** | vswhere で `VSINSTALLDIR` を求め、`VSCMD_ARG_HOST_ARCH=x64`・`VSCMD_ARG_TGT_ARCH=arm64` と合わせて、arm64 の `cargo build` の間だけ置く（`VCINSTALLDIR` は置かない＝`cc` はレジストリで探したまま） | 最も軽い。`msvcbuild.bat` の作りに素直に合わせる | **未検証**（Research Needed）。`msvcbuild.bat` の中の作り（`:SETHOSTVARS` が呼ぶ `VsDevCmd.bat -arch=x64` の既定のホスト）に依る。`luajit-src` が上がると壊れうる |
| C. arm64 のランナーでネイティブに作る | CI の arm64 の DLL を `windows-11-arm` の job で作り、artifact で build の job へ渡す | x64 の機械でのクロスの工夫が CI に要らない | 手元（x64）は A か B が結局要り、手元と CI の作り方が分かれる（要件 2.2・6.1・6.2 とぶつかる）。ネイティブでも `VSCMD_ARG_TGT_ARCH=arm64` が要る見込み。`release.yml` の build が 2 つの job に割れる |
| D. CI だけ `msvc-dev-cmd` 系の action | 第三者の action で開発者の環境を作る | CI の書き方は短い | 手元は別の処理になる。第三者の action の SHA 固定・検証が増える。i686・x64 に漏らさない分け方が要る |
| E. `luajit-src` を直す | `[patch.crates-io]` で写しを持つか、上流に直しを出す | 根から直る | 写しの保守。`Cargo.lock` が変わる（割り込みの約束「`Cargo.lock` に依存を足さない」に触れる）。上流の取り込み待ち |

- どの案でも「i686・x64 の作成には環境を漏らさない」が条件。A・B とも、作成を子のプロセスに閉じるか、終わったら必ず戻す（`try/finally`）形になる。
- A と B は同じ入口に収まる（環境の作り方だけが違う）。B を試して駄目なら A に戻せる。

### 6.2 作成と検査の置き場所（要件 6.2 の「同じ手順」）

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **X. `release.ps1` に作成を足し、検査は新しいスクリプト** | 段 1 で 3 つを作る（arch の表と回し方は `package.ps1` に倣う）。検査は `.github/scripts/release/verify-pasta-dlls.ps1`（仮）に置き、`release.yml` と `build.yml` が呼ぶ。`build.yml` は `release.ps1 -…`（DLL だけ作る口）か、作成部分を切り出したスクリプトを呼ぶ | 手元と CI の作成が 1 つ。検査も 1 つ | `build.yml` から `release.ps1` 全体を走らせると cargo-about・pasta_check・nar まで作る（重いが、リリース CI と同じ物を全部確かめられる利点もある） |
| Y. 作成も共通のスクリプトへ切り出す | `crates/pasta_sample_ghost/` か `.github/scripts/release/` に `build-pasta-dlls.ps1`（仮）。`release.ps1` 段 1 と `build.yml` が呼ぶ | `build.yml` は DLL だけを作れる。役割がはっきりする | ファイルが 1 つ増える。`release.bat` 経由の 5.1 でも動かす |
| Z. `verify-recipe-zips.ps1` を一般化する | recipe と pasta.dll の両方を 1 本で見る | 道具の探し方・PE の読み方が 1 か所 | recipe の検査とその自己テスト（項目 15〜17）に手が入る。責務が混ざる |

- 検査の部品（`Get-PeMachine`・dumpbin の探し方・VC++ の正規表現）は、新しいスクリプトに写す（2 か所に同じ 10 行ほど）か、共通の `.ps1` を dot-source する（`verify-recipe-zips.ps1` も直す）かを選ぶ。brief の申し送り「判定を参考にできる」は写す方に読める。
- 新しい検査は `release-scripts-test.ps1` に、偽の DLL（MZ＋PE＋Machine）と偽の dumpbin で項目を足せる（ubuntu で走る既存の作り）。

### 6.3 main の CI の job の形（要件 6.1・6.4・6.5）

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **P. 新しい job を足す** | `windows-latest` の job（例 `pasta-dll`）が 6.2 の作成と検査を走らせて 3 つを artifact に上げる → `windows-11-arm` の job が arm64 の DLL を受けて `shiori4-testhost` で 1 往復 → 別の `windows-11-arm` の job がワークスペースのテスト | `recipe`・`recipe-arm64-smoke`・`recipe-arm64-test` と同じ並び。既存の job `build` を変えない（6.6） | job が 3 つ増え、CI の時間と arm64 のランナーの待ちが増える |
| Q. job `build` の matrix に aarch64 の行を足す | 行ごとに作成（aarch64 はクロス、テストは飛ばす） | 書き足しが少ない | matrix の行の中で `if` が増える。「リリース CI と同じ手順」（6.2）を満たすには、結局その行で共通のスクリプトを呼ぶ必要がある |

- `shiori4-testhost` は `cargo install shiori4_host --version 0.1.1 --example shiori4-testhost` で入れている。arm64 のランナーで入れればネイティブの arm64 のホストになる（`shiori4_host` が LuaJIT を含まないかは設計で確かめる）。
- 6.5 のテストを走らせるには、少なくとも (1) LuaJIT のネイティブの作成の変数（`VSCMD_ARG_TGT_ARCH=arm64` か vcvarsall `arm64`）、(2) `dll_fixture.rs` の `target_triple()` に `aarch64-pc-windows-msvc` の分岐、が要る見込み。

### 6.4 規模と危険

- **規模: M（3〜7 日）**。スクリプト 2〜3 本（作成・検査・自己テストの項目）、`release.yml` の検査の差し替え、`build.yml` の job 2〜3 つ、テストの小さな直し、文書 10 か所ほど。新しい依存は無い。
- **危険: 中〜高**。x64 → arm64 のクロスは通ることが分かっている（A）。高い所は、arm64 のランナーでのネイティブの作成（6.5。一度も走らせていない・LuaJIT の dasc の選び方）と、リリース CI の build の job の時間（`timeout-minutes: 60` に、LTO の `pasta_shiori` の作成が 2 つ増える）。

## 7. 設計への申し送り

### 7.1 設計で決めること

1. **arm64 の作成の環境の作り方**（6.1 の A・B・C・D・E）。B は軽いが未検証。A は確かめ済み。
2. **環境を arm64 の作成だけに閉じる方法**（子のプロセスに閉じるか、差し替えて `finally` で戻すか）。i686・x64 に漏れると LuaJIT の作成が壊れる（4.1 の 2）。
3. **作成の入口の置き場所**（6.2 の X・Y）。`release.bat` が Windows PowerShell 5.1 で呼ぶので、5.1 でも動く書き方にする。
4. **検査の置き場所と部品の共有**（新しいスクリプトに写すか、共通の部品を dot-source するか、`verify-recipe-zips.ps1` を一般化するか）。検査の項目は、4 つの中身・2 つの nar の 3 つの DLL・スターターの並び・機械の種類・VC++ ランタイム・DLL の版・zip と nar の DLL の一致。
5. **`release.ps1` の段の組み方**（段 1 を「3 つの DLL の作成」に広げて `/8` のままにするか、段を足して `/9` 以上にするか）。`release.bat` の説明・README・RELEASE.md・SKILL.md・steering の直す量が変わる（要件 2.6）。
6. **道具の欠けの見分け方**（要件 2.3）: `rustup target list --installed` と vswhere の `-requires Microsoft.VisualStudio.Component.VC.Tools.ARM64`（x64 は `…VC.Tools.x86.x64`）で前もって見るか、作成の失敗から読むか。
7. **main の CI の job の形**（6.3 の P・Q）と、arm64 のランナーの job の数（1 往復とテストを分けるか）。
8. **arm64 のランナーでのテスト**（要件 6.5）: LuaJIT の変数の与え方と、`dll_fixture.rs` の aarch64 の分岐。走らせて駄目なら、要件 6.5 のとおり開発者に戻す。
9. **.nar の上限の数字**（要件 3.5・OPEN QUESTION 3）: 実測の見込み 7.42 MiB に対し、12 MB（余裕約 4.8 MB）か 10 MB（約 2.7 MB）か。`README.md`・`art/README.md` の 7 MB の記述の扱い。
10. **`common/mod.rs` の除外を広げるか**（`pasta.dll` だけ → 3 つの名前、または `pasta*.dll`）。広げなくても通るが、テストが毎回約 8.7 MB を余計に写す。`hello-novel-sample` と同じファイル。
11. **`about.toml` の `targets` に aarch64 を足すか**。今の表示は変わらない（aarch64 にしか無いクレートは 0）。同じ設定を VSIX の表示も使う。
12. **SSP の利用者のネットワーク更新の重さ**（要件 3.6 で載せると決めた）: リリースごとに、使わない x64・arm64 の DLL も落とすことになる。受け入れるかの確認だけ。
13. **マニュアルの置き場所**: 自分のゴーストへの同梱（要件 7.2）を新しい節にするか、`download.md` の「SHIORI の本体」に書くか。`[loader] ffi` の arch の注意（7.3）を `startup.md` 249 行に寄せるか、`pasta-toml.md` の `#### ffi` にも書くか。

### 7.2 調べ残し（Research Needed）

- 6.1 の B（3 つの変数だけ）で arm64 の作成が通るか。手元で 1 回の作成で確かめられる（数分）。
- `windows-11-arm` で、`VSCMD_ARG_TGT_ARCH=arm64` を置いて（か vcvarsall `arm64` の中で）`cargo test --workspace` が通るか。LuaJIT の JIT が arm64 の Windows で全部のテストを通すか。`workflow_dispatch` で確かめられる。
- リリース CI の build の job の所要時間（今の時間＋x64・arm64 の LTO の作成）が 60 分に収まるか。`build.yml` に足す job の時間から読める。
- `shiori4_host` 0.1.1 の example が `windows-11-arm` でそのまま入るか。
- dumpbin を arm64 のランナーで使う場合の探し方（`Hostarm64`）。検査を x64 のランナーだけで走らせるなら要らない。

## 8. 次の段

`/kiro-design pasta-dll-multiarch` で設計に進む。上の 7.1 の 1〜5・7・9 が設計の柱になる。7.2 の B の確かめは、設計の前か設計の中で 1 回の作成で決着できる。

## 9. 設計の段の調べ（2026-12-08）

- 発見の種類: 軽い（既存の CI の拡張）。`build.yml` の job `build` の全 step を読み、`pasta-dll-*` の artifact を受け取る所と vswhere・vcvarsall を使う所を Grep で探した。外の調べ（Web）はしていない。新しい依存・action は無い。
- 使ったスキル: `kiro-spec-design`（規則 `design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）。ドメインのスキル（pasta-ghost-authoring・pasta-lua-coding・pasta-check）は CI の設定だけの変更なので使わない。

### 9.1 job `build` の step ごとの arm64 の扱い

| step | arm64 の行 | 理由 |
|------|-----------|------|
| Checkout・Install Rust toolchain・Setup Rust cache | そのまま動く | `${{ matrix.target }}` で書かれている |
| Set Japanese locale | そのまま動く | 害が無い。条件を増やさない |
| Build pasta_shiori | 外す | 素のビルドは LuaJIT で落ちる。arm64 専用の step で作る |
| Run tests・Run FFI tests with LongPathsEnabled=0 | 外す | x64 のランナーは arm64 のテストの exe を起こせない（要件 1.6） |
| Clippy・Install shiori4-testhost・SHIORI/4 v3 round trip | 既に x64 だけ | 変えない |
| Upload artifact | そのまま動く（`pasta-dll-arm64`） | `pasta-dll-*` を受け取る job は `build.yml`・`release.yml`・`manual.yml` に無い |

- vswhere は既に `.github/scripts/release/verify-recipe-zips.ps1` が dumpbin を探すのに使っている（`-latest -products * -find …`）。vcvarsall を呼ぶ所はリポジトリに無い。

### 9.2 決定

- **環境の作り方は 6.1 の A（vcvarsall）**: 2026-12-08 に開発機で通ったやり方そのもの。B（3 つの変数だけを step の `env:` に置く）は軽いが未検証で、`msvcbuild.bat` の `:SETHOSTVARS` が呼ぶ `VsDevCmd.bat -arch=x64` の振る舞いに依る。A が駄目になったときの代わりとして残す。D（`msvc-dev-cmd` 系の action）は第三者の action が増え、`$GITHUB_ENV` で後の step に変数を残すので採らない。C（arm64 のランナー）・E（`luajit-src` を直す）は範囲の外。
- **閉じ方は `shell: cmd` の step 1 つ**: vcvarsall の変数はその `cmd` のプロセスの中だけにあり、後の step・他の行（別の job）に届かない。`try/finally` で戻す形は要らない。
- **形は 6.3 の Q（matrix に行を足す）**: 範囲がビルドだけになったので、P（新しい job）の利点（arm64 のランナーでの試験）は要らない。開発者の言葉「x64 と同様に arm64 を足す」にも合う。
- **一般化・作るか採るか・簡単にする**: 一般化する所は無い（行 1 つ・step 1 つ）。道具はランナーにある vswhere・vcvarsall を採り、新しい action もスクリプトのファイルも作らない。ビルドの step を `if` 付きで分ける形が、1 つの step の中で arch で分ける形より短く読みやすい。

### 9.3 残る問い（設計の話し合いへ）

1. arm64 の行も artifact `pasta-dll-arm64`（7 日）を上げる（Upload artifact に条件を付けない）。配布ではないので範囲の中と読んだ。上げないなら `if: matrix.arch != 'arm64'` を 1 つ足す。
2. `.cargo/config.toml` 11 行のコメント「arm64（aarch64。pasta-recipe の arm64 版）」と `book/src/internals/shiori.md` の「aarch64 の段は pasta-recipe の arm64 版のため」は、arm64 の pasta.dll も CI でビルドするようになると少し古くなる。要件は `.cargo/config.toml` とマニュアルを触らないとしているので、今は直さないと読んだ。
