# 設計: hello-novel-release-asset

## 概要

**目的**: 見本のノベル hello-novel を `hello-novel.nar` として Release に添え、SSP のネットワーク更新に対応させる。利用者は hello-pasta と同じく、nar を落としてゴーストの上へドロップするだけで入れられる。見本の直しは、リリースのたびに SSP の更新で届く。

**利用者**: hello-novel を遊ぶ SSP の利用者と、hello-novel を写してノベルを書き始める作者。リリースを出す開発者とエージェント。

**変えること**: hello-pasta の nar の道筋（組み立て・CI の検査・添付・更新の置き場所・リリース後の見比べ・写したゴーストへの注意）に、hello-novel を 1 本並べる。hello-pasta の振る舞いは変えない。配布物は 8 つから 9 つ、Release の添付は 9 つから 10 になる。

### Goals

- `release.ps1` が `hello-novel.nar` を `pasta_check release` を関門にして作り、リリース CI が中身を検査して Release に添える。
- `manual.yml` が最新 Release の `hello-novel.nar` から `https://ekicyou.github.io/pasta/hello-novel/` を作り、リリース CI が公開後に見比べて報告の表に 1 行出す。
- `pasta_check validate` が、hello-novel の置き場所を指す写したゴーストに注意（`hello-novel-homeurl`）を出す。
- マニュアル・手順書・steering の配布物の数と名前が、すべて 9 つ・10 にそろう。

### Non-Goals

- hello-novel の辞書・絵・音の中身、`craftmanurl` のページ。
- hello-pasta の組み立て方（段 2 でフォルダに写す形）と、hello-pasta.nar の検査への `homeurl` の値の検査の追加。
- 見本の nar の組み立てを共通の部品にまとめること（見本は 2 つで、作り方も違う。3 つ目の予定は無い）。
- `manual.yml` で `hello-novel.nar` が無いときに置き場所だけ飛ばす分岐（2026-12-19 の決定 a2）。

## Boundary Commitments

### This Spec Owns

- hello-novel の `descript.txt` の `homeurl` の 1 行と、その値を指す 3 か所（`descript.txt`・`pasta_check` の定数・リリース CI の検査）の一致。
- `hello-novel.nar` の組み立て（`release.ps1` の段 4 と段 8）、CI の中身の検査と照合、Release への添付。
- hello-novel の更新の置き場所の組み立て（`manual.yml` の 2 step と入口のページ `hello-novel.html`）。
- リリース後の hello-novel の置き場所の見比べ（`publish-ghost-site.ps1` の引数 3 つと job の step 2 つ）と、報告の表の 1 行。
- `homeurl.rs` の見本の置き場所の表と、注意の種類 `hello-novel-homeurl`。
- 配布物 9 つ・添付 10 の数と名前を書いた文書とスクリプトのすべて。

### Out of Boundary

- hello-pasta の置き場所の中身と振る舞い、`hello-pasta-homeurl` の振る舞い、hello-pasta.nar の作り方と検査。
- `pasta-starter.nar`（ネットワーク更新をしない決まりのまま）。
- ネットワーク更新の仕組みと方針（置き場所は最新 Release の nar そのまま。2026-11-21）。
- `ghost-site.mjs` の組み立てと照合の処理（nar の名前に依らないので、そのまま使う）。
- areka 向けの配り方、作者がノベルを配る道具。

### Allowed Dependencies

- `pasta_check release`（`--copy` の重ね書き）と、その検査。
- `book/tools/ghost-site/ghost-site.mjs` の `build` と `verify-live`。
- GitHub の `releases/latest/download/<名前>`、`gh release download`、Pages（`manual.yml` の deploy）。
- hello-pasta の `ghost/master/` に `release.ps1` の段 2 が置いた `pasta.dll` と `THIRD_PARTY_LICENSES.txt`（hello-novel.nar に入れる物の元）。
- 依存の向き: `descript.txt`（値の元）→ `homeurl.rs` の定数（一致テストで縛る）／リリース CI の検査（`descript.txt` から読む）。手順書はスクリプトの名前と数に従い、逆の向きは無い。

### Revalidation Triggers

- 置き場所の URL（`https://ekicyou.github.io/pasta/hello-novel/`）を変えるとき。3 か所と、遊んでいる人の SSP の `homeurl` が食い違う。
- 添付の名前・数を変えるとき。`github-release.ps1`・`release-scripts-test.ps1`・`release-state.ps1`・`procedure.md`・`link-check.mjs`（`release.yml` から読む）がそろって変わる。
- `publish-ghost-site.ps1` の outputs の名前・step の名前を変えるとき。`report` の `Row` と `ci-result.ps1` の拾い方（`Publish ` で始まる step）が読めなくなる。
- hello-novel の `name` やシェルの絵の枚数を変えるとき（`novel-state-reads`・`actor-enter-contract` を含む）。CI の決まったファイルの一覧と注意の名前の判定が合わなくなる。
- download.md の hello-novel の節の見出しを変えるとき。`hello-novel.html` のリンク先の見出しが変わる。

## Architecture

### Existing Architecture Analysis

- `release.ps1` は 8 段。段 4 が `hello-pasta.nar` を作り、続けて `pasta-starter.nar` を作る。段 8 が `hello-pasta.nar` の 7 MB の上限を見る。`-SkipSetup` では段 1〜2 を飛ばし、hello-pasta の `ghost/master/` に前の実行が置いた DLL を使う。
- `release.yml` の build は「Verify release assets」で全部の配布物の中身を見て、問題を全部 `::error::` で出してから落ちる。続く「Check hello-pasta.nar with ghost-site build」が照合する。添付は「Upload release-assets」の `release/<名前>` の行で決まり、`link-check.mjs` もこの行から添付の名前を読む。
- `github-release.ps1` は添付の名前を 1 つの配列で持ち、そろってから公開する。足りない添付だけを付け、公開済みに全部あれば飛ばす。
- `publish-ghost-site.ps1` は 1 回の実行で「最新のタグの判定 → Release の nar を取る → `manual.yml` を起動して待つ → `verify-live`」を行う。nar の名前と summary の見出しは hello-pasta の決め打ち。`ci-result.ps1` は job `publish-ghost-site` の `Publish ` で始まる step ごとに `status=` の行を拾う。`report` の `Row` は outputs の接頭辞で行を分けられる。
- `manual.yml` は最新 Release の `hello-pasta.nar` を `curl -f` で取り、`ghost-site.mjs build` で `book/book/hello-pasta/` を作る。取れなければ失敗し、マニュアルを公開しない。
- `homeurl.rs` は `name` が `hello-pasta` なら何も見ずに `None` を返し、`homeurl` が hello-pasta の置き場所かその下を指すと注意を作る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    NovelDescript[hello-novel descript] --> ReleasePs1[release.ps1 stage 4 and 8]
    HelloMaster[hello-pasta master dll and licenses] --> ReleasePs1
    ReleasePs1 --> NovelNar[hello-novel nar]
    NovelNar --> VerifyStep[release.yml verify and ghost-site check]
    NovelDescript --> VerifyStep
    VerifyStep --> Upload[release-assets artifact]
    Upload --> GithubRelease[github-release.ps1 ten assets]
    GithubRelease --> SiteJob[publish-ghost-site job]
    SiteJob --> ManualYml[manual.yml dispatch once]
    ManualYml --> NovelSite[Pages hello-novel site]
    SiteJob --> Report[report row hello-novel]
    NovelDescript --> HomeurlRs[homeurl.rs sample site table]
    HomeurlRs --> Validate[pasta_check validate and release]
```

**Architecture Integration**:

- 選んだ形: 既存の道筋に hello-novel を並べ、繰り返しが目立つ 3 か所（段 8 の大きさの検査・`publish-ghost-site.ps1`・`homeurl.rs`）だけを小さく共通にする（ギャップ分析の案 C）。
- 境界: hello-pasta の step と行には手を入れず、hello-novel の step・行・outputs を別に足す。共通にする所は、hello-pasta の既定値で今と同じ振る舞いになる形にする。
- 新しい部品: 入口のページ `book/tools/ghost-site/hello-novel.html` だけ。他は既存のファイルの変更。
- steering: 本番の DLL は x86・静的 CRT（hello-pasta と同じ DLL を入れる）。置き場所は最新 Release の nar そのまま。PR を介して main に入れる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 組み立て | PowerShell 7・`pasta_check release`（同じリポジトリの版） | hello-novel.nar を作る・大きさを見る | 新しい依存は無い |
| CI | GitHub Actions（`release.yml`・`manual.yml`）・`gh` | 中身の検査・照合・添付・置き場所の公開と見比べ | 権限は今のまま（`manual.yml` は `contents: read`） |
| 道具 | Node 22・`ghost-site.mjs` | nar の展開と `updates.txt` の照合・実 URL の見比べ | 変更なし。入口のページだけ足す |
| 検査 | Rust 2024（`pasta_check`） | `hello-novel-homeurl` の注意 | 種類が 46 から 47 になる |
| 文書 | mdBook 0.5.4 | download.md・novel/sample.md・debug/validate.md | `link-check.mjs` が添付の名前を照らす |

## File Structure Plan

### Directory Structure

```
book/tools/ghost-site/
├── index.html            # hello-pasta の入口（変えない）
└── hello-novel.html      # 新規: hello-novel の置き場所の入口。download.html#見本のノベル と novel/sample.html へのリンクだけ
```

### Modified Files

**見本と検査（Rust）**

- `crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/descript.txt` — `homeurl,https://ekicyou.github.io/pasta/hello-novel/` の 1 行を足す。他の行は変えない。
- `crates/pasta_sample_ghost/tests/novel_static_test.rs` — 「`homeurl` が無い」の検査を、「`homeurl` の行がちょうど 1 つで、値が置き場所」に変える。
- `crates/pasta_check/src/validate/homeurl.rs` — 定数 `HELLO_NOVEL_UPDATE_URL` と見本の置き場所の表を足し、名前の判定を「当たった置き場所の見本の名前と同じなら出さない」に変える。単体テストと一致テストを足す。
- `crates/pasta_check/src/validate/mod.rs` — `HELLO_NOVEL_UPDATE_URL` を `pub use` に足す。
- `crates/pasta_check/src/validate/report.rs` — `FindingKind::HelloNovelHomeurl`（注意に固定）と `msg::hello_novel_homeurl()` を足す。
- `crates/pasta_check/tests/validate_report_test.rs` — 種類の表に `hello-novel-homeurl` を足し、数を 47 に、文言の表に 1 行足す。
- `crates/pasta_check/src/validate_cmd.rs` — 単体テストに「hello-novel の置き場所を指す写したゴーストは注意だけで終了コード 0」を 1 つ足す（本体は変えない）。

**組み立てとリリース CI**

- `crates/pasta_sample_ghost/release.ps1` — 段 4 に hello-novel.nar を足す。段 8 を 2 つの nar の繰り返しにする。冒頭の説明・表示・完了の一覧に hello-novel.nar を足す。
- `crates/pasta_sample_ghost/release.bat` — 作る物の一覧に hello-novel.nar を足す（書いてあれば）。
- `.github/workflows/release.yml` — 冒頭の数、build の step の名前、「Verify release assets」の hello-novel.nar の検査、「Check hello-novel.nar with ghost-site build」、「Upload release-assets」の 1 行、job `publish-ghost-site` の step 2 つ・outputs 2 つ・`timeout-minutes`、`report` の 1 行。
- `.github/scripts/release/github-release.ps1` — 添付の名前に `hello-novel.nar` を足し、数の文言（9→10、8→9）を直す。
- `.github/scripts/release/publish-ghost-site.ps1` — 引数 `-NarName`・`-SiteName`・`-NoDispatch` を足す。既定値で今と同じ振る舞い。
- `.github/scripts/release/release-scripts-test.ps1` — 既存の「1 つだけ無い」5 項目の名前の並びに `hello-novel.nar` を足し、「hello-novel.nar だけが無い」項目と `-NoDispatch` の項目を足す。
- `.github/workflows/manual.yml` — 「Fetch latest hello-novel.nar」と「Build hello-novel update site」を hello-pasta の 2 step の後に足す。冒頭の説明を直す。

**マニュアル・入口のページのテスト**

- `book/tools/ghost-site/ghost-site-test.mjs` — 入口のページの項目を 2 つのページで回し、リンク先の見出しが download.md にあることを確かめる。
- `book/src/download.md` — 表の 1 行と節「見本のノベル」。
- `book/src/novel/sample.md` — 冒頭の台詞、「置く」の手順と木、「写して始める」。
- `book/src/debug/validate.md` — 検査の 11 番、code の説明（107 行）、`descript.txt` の表に 1 行。

**手順書・スキル・記述**

- `.claude/skills/release/scripts/release-state.ps1` — 添付の名前を 10 に、`n/9` を `n/10` に。
- `.claude/skills/release/procedure.md` — 古い版の読み替え、公開先の数（8→9）、置き場所の行の読み方と F7・F8、結果表の行、定型コマンドの出力の例。
- `.claude/skills/release/SKILL.md` — 「8 つの公開先」を 9 つに。
- `.claude/skills/pasta-check/SKILL.md` — 注意の説明に hello-novel を足し、配布物の一覧に `hello-novel.nar` を足す。
- `crates/pasta_sample_ghost/README.md`・`crates/pasta_sample_ghost/RELEASE.md` — 配布物の一覧と数、段 4・段 8 の説明、置き場所の行の読み方と回復。
- `.kiro/steering/tech.md`・`structure.md`・`roadmap.md` — 配布物 9 つ・添付 10、報告の 9 行目、hello-novel を「配布物ではない」と書いた所。

`.gitignore` の hello-novel の 2 行は残す（組み立ては書かないが、開発者が手でフォルダに DLL を置いて SSP で試すときの誤ったコミットを防ぐ）。`ci-result.ps1` は変えない（新しい step の名前が `Publish ` で始まるので拾われる）。

## System Flows

### リリース CI の流れ（hello-novel の分）

```mermaid
sequenceDiagram
    participant Build as build job
    participant GR as github-release job
    participant Site as publish-ghost-site job
    participant Manual as manual.yml
    participant Pages as Pages
    participant Report as report job
    Build->>Build: release.ps1 makes hello-novel nar
    Build->>Build: verify entries and homeurl
    Build->>Build: ghost-site build check
    Build->>GR: release-assets with 9 files
    GR->>GR: attach 10 and publish
    GR->>Site: success
    Site->>Manual: step hello-pasta dispatches and waits
    Manual->>Pages: deploy hello-pasta and hello-novel sites
    Site->>Pages: step hello-pasta verify-live
    Site->>Pages: step hello-novel verify-live without dispatch
    Site->>Report: status and hello_novel_status
    Report->>Report: row GitHub Pages hello-novel
```

- `manual.yml` の起動は hello-pasta の step の 1 回だけ。1 回の run が 2 つの置き場所を作る。hello-novel の step は起動も待ちもせず、最新のタグの判定・nar の取得・見比べだけを行う。
- hello-novel の step も自分で最新のタグを判定するので、古いタグの再実行では hello-pasta と同じく `skipped`（`stale-tag`）になる（5.4）。

### マニュアル公開 CI の流れ

`manual.yml` の build は、今の hello-pasta の 2 step（取る・組み立てる）の後に、同じ形の hello-novel の 2 step を続ける。どちらの取得・照合が失敗しても build が失敗し、deploy は走らない。`main` に入れてから 0.7.1 のリリースまでは、hello-novel の取得が 404 で失敗する（4.4 の決まり）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | `homeurl` の行を 1 行 | NovelDescript | descript.txt | — |
| 1.2 | 他の行を変えない | NovelDescript | novel_static_test | — |
| 1.3 | SSP が違うファイルだけ取り直す | NovelSiteBuild・NovelNarStage | ghost-site.mjs build | マニュアル公開 CI |
| 1.4 | 3 か所の一致とテスト | HomeurlSites・NovelNarVerify | 一致テスト・CI の検査 | — |
| 2.1 | 手元と CI で作る | NovelNarStage | release.ps1 段 4 | リリース CI |
| 2.2 | 検査を関門にする | NovelNarStage | pasta_check release | — |
| 2.3 | 同じ DLL とライセンス表示 | NovelNarStage | `--copy` の重ね書き | — |
| 2.4 | `install.txt` と `updates.txt` | NovelNarStage・NovelNarVerify | pasta_check release | — |
| 2.5 | 決まったファイルと `homeurl` の検査 | NovelNarVerify | Verify release assets | リリース CI |
| 2.6 | Release の前の照合 | NovelNarVerify | ghost-site.mjs build | リリース CI |
| 2.7 | 7 MB の上限 | NarSizeCheck | release.ps1 段 8 | — |
| 2.8 | git の変更を残さない | NovelNarStage | `release/hello-novel-overlay` | — |
| 3.1 | 10 の添付 | ReleaseAssets | github-release.ps1・Upload | リリース CI |
| 3.2 | そろってから公開 | ReleaseAssets | github-release.ps1 | — |
| 3.3 | そろっていれば飛ばす | ReleaseAssets | github-release.ps1 | — |
| 3.4 | 1 つだけ無いときと同じ | ReleaseAssets | github-release.ps1 | — |
| 3.5 | テストの名前と項目 | ReleaseAssets | release-scripts-test.ps1 | — |
| 3.6 | 固定のリンク | ReleaseAssets | GitHub の latest/download | — |
| 4.1 | 置き場所を作る | NovelSiteBuild | manual.yml 2 step | マニュアル公開 CI |
| 4.2 | nar そのまま | NovelSiteBuild | ghost-site.mjs build | — |
| 4.3 | 照合の失敗で止める | NovelSiteBuild | ghost-site.mjs build | — |
| 4.4 | 取れなければ止める | NovelSiteBuild | `curl -f` | マニュアル公開 CI |
| 4.5 | 同じ実行で公開 | NovelSiteBuild・SiteVerify | manual.yml の 1 回の run | リリース CI |
| 4.6 | 入口のページ | NovelIndexPage | hello-novel.html・ghost-site-test | — |
| 4.7 | hello-pasta の置き場所は今のまま | NovelSiteBuild | hello-pasta の step を触らない | — |
| 5.1 | 実 URL の見比べ | SiteVerify | publish-ghost-site.ps1 `-NoDispatch` | リリース CI |
| 5.2 | 報告の表の 1 行 | SiteVerify | report の Row | リリース CI |
| 5.3 | 失敗は他の行を変えない | SiteVerify | step と outputs を分ける | — |
| 5.4 | 古いタグで skipped | SiteVerify | 最新のタグの判定 | — |
| 6.1 | 注意を出す | HomeurlSites | derived_homeurl_finding | — |
| 6.2 | 注意の文 | HomeurlSites | msg::hello_novel_homeurl | — |
| 6.3 | hello-novel 自身には出さない | HomeurlSites | 見本の名前の判定 | — |
| 6.4 | 見本どうしの指し違い | HomeurlSites | 見本の名前の判定 | — |
| 6.5 | 見比べ方と読み方を同じに | HomeurlSites | normalize・行の読み方を共有 | — |
| 6.6 | hello-pasta の注意は変えない | HomeurlSites | 表の hello-pasta の行 | — |
| 6.7 | 注意であって誤りでない | HomeurlSites | severity は Warning | — |
| 6.8 | 別の code | HomeurlSites | FindingKind::HelloNovelHomeurl | — |
| 7.1 | 10 の名前で判定 | ReleaseHandbook | release-state.ps1 | — |
| 7.2 | 版ごとの読み替え | ReleaseHandbook | procedure.md | — |
| 7.3 | 置き場所の行の読み方と回復 | ReleaseHandbook | procedure.md・RELEASE.md | — |
| 7.4 | 記述の数 | DocCounts | スキル・README・RELEASE.md・steering | — |
| 7.5 | 段の表示と説明 | NovelNarStage・NarSizeCheck・DocCounts | release.ps1・RELEASE.md | — |
| 8.1 | ダウンロードのページ | ManualPages | download.md | — |
| 8.2 | 入れ方の手順 | ManualPages | novel/sample.md | — |
| 8.3 | 写して始める | ManualPages | novel/sample.md | — |
| 8.4 | 検査の説明 | ManualPages | debug/validate.md | — |
| 8.5 | リンクの検査を通る | ManualPages・ReleaseAssets | link-check.mjs が release.yml の名前を読む | — |
| 8.6 | 書き方をそろえる | ManualPages | download.md の hello-pasta の節にならう | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| NovelDescript | 見本 | 置き場所の URL の元 | 1.1, 1.2 | — | State |
| HomeurlSites | 検査（Rust） | 見本の置き場所ごとの注意 | 1.4, 6.1〜6.8 | NovelDescript (P0) | Service |
| NovelNarStage | 組み立て | hello-novel.nar を作る | 2.1〜2.4, 2.8, 7.5 | pasta_check release (P0)・hello-pasta の DLL (P0) | Batch |
| NarSizeCheck | 組み立て | 2 つの nar の 7 MB の上限 | 2.7, 7.5 | NovelNarStage (P0) | Batch |
| NovelNarVerify | リリース CI | 中身・`homeurl`・照合 | 1.4, 2.5, 2.6 | NovelDescript (P0)・ghost-site.mjs (P0) | Batch |
| ReleaseAssets | リリース CI | 10 の添付 | 3.1〜3.6, 8.5 | gh (P0) | Batch |
| NovelSiteBuild | マニュアル公開 CI | 置き場所を作る | 1.3, 4.1〜4.5, 4.7 | GitHub の latest/download (P0)・ghost-site.mjs (P0) | Batch |
| NovelIndexPage | マニュアル公開 CI | 置き場所の入口 | 4.6 | download.md の見出し (P1) | — |
| SiteVerify | リリース CI | 公開後の見比べと報告の行 | 4.5, 5.1〜5.4 | manual.yml の run (P0)・gh (P0) | Batch・State |
| ReleaseHandbook | 手順書 | 添付と置き場所の行の読み方 | 7.1〜7.3 | release-state.ps1 (P0) | — |
| ManualPages | マニュアル | 入れ方・ダウンロード・検査の説明 | 8.1〜8.6 | release.yml の添付の名前 (P0) | — |
| DocCounts | 記述 | 数と名前をそろえる | 7.4, 7.5 | — | — |

### 見本と検査

#### NovelDescript

| Field | Detail |
|-------|--------|
| Intent | hello-novel の置き場所の URL の元になる 1 行 |
| Requirements | 1.1, 1.2 |

**Responsibilities & Constraints**

- `ghost/master/descript.txt` に `homeurl,https://ekicyou.github.io/pasta/hello-novel/` を 1 行足す。置く位置は最後の行（`shiori,pasta.dll`）の後。改行と文字コードは今のファイルに合わせる。
- `novel_static_test.rs` の `assert!(!descript.contains("homeurl"))` を、「`homeurl,` で始まる行がちょうど 1 つで、値が `https://ekicyou.github.io/pasta/hello-novel/`」に変える。`name` が hello-pasta と違うことの検査はそのまま残す。

**Contracts**: State [x]

- 値の元はこのファイル。`homeurl.rs` の定数は一致テストで、リリース CI の検査はこのファイルを読むことで、同じ値に縛られる（1.4）。

#### HomeurlSites（`homeurl.rs`）

| Field | Detail |
|-------|--------|
| Intent | 見本の置き場所を指す写したゴーストに、見本ごとの注意を出す |
| Requirements | 1.4, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8 |

**Responsibilities & Constraints**

- 見本の置き場所を表で持つ。行は見本の名前・置き場所の URL・注意の種類・文言の 4 つ。
- 2 つの URL は互いの前方一致にならないので、1 つの `homeurl` が当たるのは多くても 1 行。注意は多くても 1 件。
- 名前の判定は「当たった行の見本の名前と `name` が同じなら出さない」。名前の比べ方は今と同じ（前後の空白を除き、大文字小文字を区別する）。
- `descript.txt` の読み方（BOM・改行・重複したキーは先の行が勝つ・キーの大文字小文字を区別しない）と URL の見比べ方（`http`/`https`・大文字小文字・末尾の `/`・前方一致は `/` の区切りで）は、今の関数の中のものを両方の行で使う（6.5）。`descript.txt` が無い・読めないときに何も出さないのは、呼び出し元 `validate_cmd::check_master` の今の処理のまま。
- hello-pasta の行の結果は今と同じ。`name` が `hello-pasta` で hello-pasta の置き場所を指せば出さず、他の名前なら `hello-pasta-homeurl` を出す（6.6）。新しく出るのは「hello-novel の置き場所を指し、`name` が `hello-novel` でない」ときだけ（6.1・6.4）。

**Dependencies**

- Inbound: `validate_cmd::check_master` — `validate` と `release` の検査から呼ぶ（P0。変更なし）
- Outbound: `report::FindingKind`・`report::msg` — 種類と文言（P0）

**Contracts**: Service [x]

##### Service Interface

```rust
/// hello-pasta の更新の置き場所（今のまま）
pub const HELLO_PASTA_UPDATE_URL: &str = "https://ekicyou.github.io/pasta/hello-pasta/";
/// hello-novel の更新の置き場所（descript.txt の homeurl と同じ値。一致テストで守る）
pub const HELLO_NOVEL_UPDATE_URL: &str = "https://ekicyou.github.io/pasta/hello-novel/";

/// 見本の置き場所 1 つ分（モジュールの中だけで使う）
struct SampleSite {
    name: &'static str,          // 見本の descript.txt の name
    url: &'static str,           // 上の定数
    kind: FindingKind,           // HelloPastaHomeurl / HelloNovelHomeurl
    message: fn() -> String,     // msg::hello_pasta_homeurl / msg::hello_novel_homeurl
}
const SAMPLE_SITES: [SampleSite; 2] = [/* hello-pasta, hello-novel */];

/// 署名は今のまま。出さないときは None
pub fn derived_homeurl_finding(descript: &[u8]) -> Option<Finding>;
```

- 事前条件: なし（bytes を受ける純関数。ファイルを読まない）。
- 事後条件: `Some` のとき、`path` は `"descript.txt"`、`line` は `homeurl` の行、`column` は `None`、`code` と `message` は当たった行のもの。
- 不変条件: `FindingKind::HelloNovelHomeurl` の severity は Warning に固定（`report.rs` の `severity()` に足す）。code は `hello-novel-homeurl`（serde の kebab-case）。

**文言**（`msg::hello_novel_homeurl()`。hello-pasta の文の見本の名前を替えた物）

> homeurl が hello-novel の更新の置き場所を指しています。ネットワーク更新のたびに、このゴーストの辞書が hello-novel のもので上書きされます。homeurl の行を消すか、自分の更新の置き場所に直してください

**Implementation Notes**

- 単体テストは今の 6 本の形を表の両方の行で回す。足す確かめ: hello-novel の URL の正規化（`hello-novel-foo/` は指さない）、`name,hello-novel` で出さない、`name,hello-pasta` で hello-novel を指すと `HelloNovelHomeurl`、`name,hello-novel` で hello-pasta を指すと `HelloPastaHomeurl`、`constant_matches_hello_novel_descript`（`include_str!` で hello-novel の `descript.txt` を読み、値が定数と同じで、自分には出さない）。
- `validate_report_test.rs` の `every_kind_has_fixed_severity_and_code` は 47 個、`messages_follow_wording_table` に 1 行。
- コードのコメントに `.kiro`・要件の番号を書かない。

### 組み立て

#### NovelNarStage（`release.ps1` の段 4）

| Field | Detail |
|-------|--------|
| Intent | hello-novel.nar を、hello-novel のフォルダに何も書かずに作る |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.8, 7.5 |

**Responsibilities & Constraints**

- 段 4 の `pasta-starter.nar` の後に続ける。段の数は 8 のまま（段 4 は「見本と入門の nar を作る段」になる）。
- 重ね書きのフォルダ `release/hello-novel-overlay/ghost/master/` を毎回作り直し、hello-pasta の `ghost/master/` から `pasta.dll` と `THIRD_PARTY_LICENSES.txt` を写す（スターターと同じ元。`-SkipSetup` でも動き、2.3 を作りで満たす）。
- 前の実行の `release/hello-novel.nar` を消してから、`pasta_check release --target crates/pasta_sample_ghost/ghosts/hello-novel --release release/hello-novel --nar release/hello-novel.nar --copy release/hello-novel-overlay` を呼ぶ。終了コードが 0 でなければ `ERROR: pasta_check release failed for hello-novel` を出して `exit 1`。
- `updates.txt` は消さない（hello-pasta と同じくネットワーク更新に使う）。`scripts/` は写さない。
- 表示: `  Building hello-novel.nar...` と `  Created hello-novel.nar` を、スターターと同じ書き方で出す。冒頭の説明（2 行目）と完了の一覧に `hello-novel.nar` を足す。

**Contracts**: Batch [x]

##### Batch / Job Contract

- Trigger: `release.ps1` の実行（手元・リリース CI の build）。
- Input / validation: hello-novel のフォルダ（追跡しているファイル）と、hello-pasta の `ghost/master/` の DLL・ライセンス表示。検査は `pasta_check release` が行い、誤りがあれば nar を作らない。
- Output / destination: `release/hello-novel.nar`（ルートに `install.txt`・`updates.txt`）。作業のフォルダ `release/hello-novel/`・`release/hello-novel-overlay/`（`release/` はコミットしない）。
- Idempotency & recovery: 毎回、重ね書きのフォルダと nar を作り直す。hello-novel のフォルダに書かないので、git の変更は残らない（2.8）。

#### NarSizeCheck（`release.ps1` の段 8）

| Field | Detail |
|-------|--------|
| Intent | 2 つの見本の nar が 7 MB を超えたら止める |
| Requirements | 2.7, 7.5 |

- `$NarMaxBytes = 7MB` を、`hello-pasta.nar` と `hello-novel.nar` の 2 つに繰り返して当てる。超えたら今と同じ形で `ERROR: <名前> is <MB> MB (<バイト> bytes), over the 7 MB limit (7340032 bytes)` を出して `exit 1`。
- 完了の表示に `Novel NAR: <パス> (<MB> MB)` を足す。
- 今の main から作った `hello-novel.nar` は 5,597,153 バイトで、上限まで約 1.66 MiB 余る（Data Models を参照）。

### リリース CI

#### NovelNarVerify（`release.yml` の build）

| Field | Detail |
|-------|--------|
| Intent | hello-novel.nar の中身と `homeurl` を検査し、Release の前に照合する |
| Requirements | 1.4, 2.5, 2.6 |

**Responsibilities & Constraints**

- 「Verify release assets」に hello-novel.nar の段落を足す。今の `$errors` に足し、全部を `::error::` で出してから落ちる形はそのまま。
- 決まったファイル: `install.txt`・`updates.txt`・`ghost/master/descript.txt`・`ghost/master/pasta.dll`・`ghost/master/THIRD_PARTY_LICENSES.txt`・`shell/master/descript.txt`・`shell/master/surfaces.txt`・立ち絵 `shell/master/surface{0..8,10..18,20}.png`（19 枚）。無いものを 1 件ずつ `hello-novel.nar に <名前> が無い` で足す。
- `homeurl`: nar の `ghost/master/descript.txt` を zip のエントリから直接読み（`package.json` を読む今の書き方と同じ）、最初の `homeurl,` の行の値（前後の空白と改行を除く）を、リポジトリの `crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/descript.txt` の最初の `homeurl,` の行の値と比べる。リポジトリ側に値が無い、nar 側に無い、違う、のどれも `hello-novel.nar の descript.txt の homeurl が <期待> でない: <実際>` で足す。
- 照合: 「Check hello-novel.nar with ghost-site build」を hello-pasta の照合の後に足す。`node book/tools/ghost-site/ghost-site.mjs build --nar release/hello-novel.nar --out "$env:RUNNER_TEMP/ghost-site-check-novel" --index book/tools/ghost-site/hello-novel.html`。
- 期待値をリポジトリの `descript.txt` から読むので、リリース CI の検査の値は作りで `descript.txt` と同じになる。`descript.txt` と `pasta_check` の定数のずれは、gate の `cargo test`（一致テスト）が止める（1.4）。

**Contracts**: Batch [x]

- Trigger: build の job。Input: `release/hello-novel.nar` とタグのコミットの `descript.txt`。Output: 成功、または `::error::` の行と失敗。Idempotency: 読むだけ。

#### ReleaseAssets（`github-release.ps1`・Upload・テスト）

| Field | Detail |
|-------|--------|
| Intent | 10 の添付をそろえて公開する |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 8.5 |

- `release.yml` の「Upload release-assets」に `release/hello-novel.nar` を `release/hello-pasta.nar` の次に足す。`link-check.mjs` はこの行から添付の名前を読むので、download.md の新しいリンクが照合を通る（8.5）。
- `github-release.ps1` の `$names` に `'hello-novel.nar'` を `'hello-pasta.nar'` の次に足す。数の文言を直す: 引数の説明（18 行）、「10 の添付（配布物 9 つと詳しいリリースノート）」（71 行）、「公開済みで 10（配布物 9 つと詳しいリリースノート）が添付済みのため飛ばした」（89 行）、「10 がそろってから公開する」（103 行）。判定の処理は名前の一覧に依らないので、3.2〜3.4 は今の処理で満たす。
- `release-scripts-test.ps1`: 項目 10・11・13・14・29 の名前の並びに `'hello-novel.nar'` を足し、説明の「添付 9 つ」を「添付 10」に直す。項目 30「`github-release.ps1` が、添付 10 のうち `hello-novel.nar` だけが無いとき、終了コード 1 で、出力にその名前を示し、`hello-pasta.nar` を示さない」を足す（3.5）。
- 3.6 の固定のリンクは、0.7.1 の Release に添付が付いた時点で GitHub が返す。作る物は無い。

#### SiteVerify（`publish-ghost-site.ps1` と job `publish-ghost-site`）

| Field | Detail |
|-------|--------|
| Intent | 1 回の起動の後、置き場所ごとに見比べて行を分けて報告する |
| Requirements | 4.5, 5.1, 5.2, 5.3, 5.4 |

**Responsibilities & Constraints**

- スクリプトに引数を 3 つ足す。既定値では今と同じ振る舞いで、hello-pasta の step の呼び方は変えない。
- job に hello-novel の step を 2 つ足す（見比べと集約）。hello-pasta の step と集約の step は変えない。
- outputs を分ける。hello-pasta は今の `status`・`reason`、hello-novel は `hello_novel_status`・`hello_novel_reason`。hello-novel の失敗は、hello-pasta の値を変えない（5.3）。
- hello-novel の step を走らせるのは、`manual.yml` の run が完了したときだけ。つまり hello-pasta の集約の結果が `published`、または `failed` で reason が `verify`・`publish` のとき。走らなかったとき（hello-pasta が `skipped`、または `failed` で reason が `dispatch`・`build`・`transient` など）は、hello-novel の集約の step が hello-pasta の status と reason をそのまま写す。原因は同じ 1 回の run なので、同じ reason が正しい読みになる。スクリプトに引数は足さない（2026-12-19 の決定）。
- `timeout-minutes` を 60 から 80 にする。最悪の場合（run の待ち 30 分＋hello-pasta の見比べ 15 分＋hello-novel の見比べ 15 分）でも、集約の step が走り終える余りを残す。

**Contracts**: Batch [x] / State [x]

##### Batch / Job Contract（スクリプトの引数）

| 引数 | 型・既定 | 意味 |
|------|---------|------|
| `-NarName` | string・`'hello-pasta.nar'` | Release から取る nar の名前（`gh release download --pattern` と保存のファイル名） |
| `-SiteName` | string・`'hello-pasta'` | summary の見出し「置き場所（<名前>）」と、メッセージの中の見本の名前 |
| `-NoDispatch` | switch | `manual.yml` を起動せず、run も待たない。最新のタグの判定・nar の取得・`homeurl` の読み取り・`verify-live` だけを行う |

- `-NoDispatch` の順: (1) 最新のタグの判定（今と同じ。古ければ `skipped`・`stale-tag`）→ (2) nar を取る（失敗は `failed`・`transient`）→ (5) `homeurl` を読む（無ければ `failed`・`publish`）→ `verify-live`（合わなければ `failed`・`verify`、合えば `published`）。(3) 起動・(4) 待ちは行わない。
- `-NoDispatch` で `-Ref` が `main` 以外のときは、見比べずに終える（今のリハーサルと同じ扱い）。
- `-DryRun` の表示は `-NarName` の名前を使い、`-NoDispatch` では起動と待ちの行の代わりに「起動しない（同じ job の hello-pasta の step が起動して待つ）」を出す。
- 出力（`status=`・`reason=`・summary の 1 行）の形は今と同じ。

##### State Management（job の step と outputs）

```yaml
publish-ghost-site:
  timeout-minutes: 80
  outputs:
    status: ${{ steps.result.outputs.status }}            # 今のまま（hello-pasta）
    reason: ${{ steps.result.outputs.reason }}
    hello_novel_status: ${{ steps.result_novel.outputs.status }}
    hello_novel_reason: ${{ steps.result_novel.outputs.reason }}
  steps:
    # Checkout・Setup Node・Publish hello-pasta ghost site（id: site）・Summarize ghost site result（id: result）は今のまま
    - name: Publish hello-novel ghost site
      id: site_novel
      if: ${{ !cancelled() && (steps.result.outputs.status == 'published' || (steps.result.outputs.status == 'failed' && (steps.result.outputs.reason == 'verify' || steps.result.outputs.reason == 'publish'))) }}
      env: { GH_TOKEN: ${{ github.token }} }
      run: ./.github/scripts/release/publish-ghost-site.ps1 -Tag $env:GITHUB_REF_NAME -DescriptPath crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/descript.txt -NarName hello-novel.nar -SiteName hello-novel -NoDispatch
    - name: Summarize hello-novel ghost site result
      id: result_novel
      if: always()
      # site_novel が走らなかったときは steps.result の status・reason を写す。
      # 走ったときは今の集約の step と同じ。値が空なら failed/publish と summary の 1 行「置き場所（hello-novel）…」
```

- `report` に `$lines += Row 'GitHub Pages hello-novel' 'publish-ghost-site' 'hello_novel_' $siteLabel` を hello-pasta の行の次に足す。job が走らなかった（github-release の失敗）ときは、今の `Row` の規則で 2 行とも `not-run` になる。
- `ci-result.ps1` は step の名前 `Publish hello-novel ghost site` と、その step のログの `status=` の行を今の正規表現で拾う。変更は要らない。

**Implementation Notes**

- 自己テストの偽の gh（`release-scripts-test.ps1` の `release download` の分岐）は、今はいつも `hello-pasta.nar` を書く。`--pattern` で渡された名前のファイルを書くように直す（そのままでは下の (b) が `failed`・`transient` で落ちる）。引数なしの既存の項目 18〜28 では `--pattern hello-pasta.nar` が渡ることも確かめる。
- 自己テスト（`release-scripts-test.ps1`）に足す項目: `-NoDispatch -NarName hello-novel.nar` で、(a) 古いタグで `skipped`・`stale-tag`、(b) 偽の gh と node で、`release download … --pattern hello-novel.nar` を呼び、`dispatches` と `run view` を呼ばず、`verify-live` に hello-novel の `homeurl` を渡して `published`、summary の見出しが「置き場所（hello-novel）」、(c) `-DryRun` の表示に `hello-novel.nar` と「起動しない」が出る。今の項目 18〜28 は引数なしのまま通る（既定値で振る舞いが変わらないことの確かめ）。
- リスク: 新しい step は本番のリリースでだけ全部が通る。`-DryRun` と偽の gh・node の自己テストで届く所まで確かめる。

#### NovelSiteBuild（`manual.yml`）

| Field | Detail |
|-------|--------|
| Intent | 最新 Release の hello-novel.nar をそのまま置き場所にする |
| Requirements | 1.3, 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 |

- hello-pasta の 2 step の後に足す:
  - 「Fetch latest hello-novel.nar」: `curl -fsSL --retry 3 --retry-all-errors -o "$RUNNER_TEMP/hello-novel.nar" "https://github.com/${GITHUB_REPOSITORY}/releases/latest/download/hello-novel.nar"`。
  - 「Build hello-novel update site」: `node book/tools/ghost-site/ghost-site.mjs build --nar "$RUNNER_TEMP/hello-novel.nar" --out book/book/hello-novel --index book/tools/ghost-site/hello-novel.html`。
- 取れない・照合が合わないときは build が失敗し、deploy が走らない。PR とブランチでも同じ（4.3・4.4）。無いときに飛ばす分岐は作らない。
- 照合の失敗の行（合わないファイルと理由を 1 件 1 行）は `ghost-site.mjs` が今の形で出す（4.3）。
- 冒頭の説明の「hello-pasta の更新の置き場所」の行に hello-novel を足す。`on.paths` は変えない（置き場所の中身は Release の nar で決まり、リポジトリの変更では変わらない。4.2）。
- hello-pasta の 2 step は変えない（4.7）。

#### NovelIndexPage（`hello-novel.html`）

| Field | Detail |
|-------|--------|
| Intent | 置き場所の URL を開いた人に、ここが何かを示す |
| Requirements | 4.6 |

- `index.html` と同じ形の静的な HTML（`lang="ja"`・`charset`・`viewport`・`<title>hello-novel の更新の置き場所</title>`）。本文は 2 段落: 「ここは、見本のノベル hello-novel のネットワーク更新の置き場所です（SSP が更新を取りに来る場所）。」と、`https://ekicyou.github.io/pasta/download.html#見本のノベル` と `https://ekicyou.github.io/pasta/novel/sample.html` へのリンク。紹介のページ（`craftmanurl`）へのリンクは作らない。`<script>`・`http-equiv="refresh"`・版の数字を持たない。
- `ghost-site.mjs build` は入口を `index.html` として書き、`updates.txt` には載せない（今の処理）。
- `ghost-site-test.mjs` の入口のページの項目を、`index.html` と `hello-novel.html` の 2 つで回す。足す確かめ: hello-novel のページが `novel/sample.html` にリンクし、`hello-pasta.html` にリンクしないこと。両方のページについて、`download.html#<見出し>` の見出しが `book/src/download.md` の `## <見出し>` の行にあること（`link-check.mjs` はこのページを見ないため）。

### 手順書・マニュアル・記述

#### ReleaseHandbook

| Field | Detail |
|-------|--------|
| Intent | 添付の判定と置き場所の行の読み方を、10 の添付・9 つの公開先にそろえる |
| Requirements | 7.1, 7.2, 7.3 |

- `release-state.ps1`: 名前の配列に `'hello-novel.nar'` を足し、`/9` の 3 か所を `/10` に、`-eq 9` を `-eq 10` に。
- `procedure.md`:
  - 古い版の読み替え: 条件を「`V_MAIN` が 0.7.0 以下」にし、`公開・添付 3/10`（0.4.1 以下）・`5/10`（0.4.2〜0.5.2）・`8/10`（0.6.0〜0.6.2）・`9/10`（0.6.3〜0.7.0）を並べる。`hello-novel.nar` は 0.7.1 から添付する、と書き足す。
  - `9/9` を `10/10` に、`n/9` を `n/10` に。公開先の数 8 を 9 に（414・418 行など）。
  - 結果表の作り方の表に「GitHub Pages hello-novel（job `publish-ghost-site`）｜なし｜`Publish hello-novel ghost site`」の行を足す。
  - 置き場所の行の読み方（`published`・`skipped`・`failed` と reason ごとの次の手）を hello-novel にも書き、F7・F8 の条件を「`failed` が置き場所の行（hello-pasta・hello-novel）だけ」に広げる。回復は今と同じく、失敗した job の再実行か `manual.yml` を `main` で手動実行（どちらも 2 つの置き場所を作り直す）。
  - 最終報告の例（525 行）に hello-novel の置き場所の行を足す。
- `SKILL.md`（release）: 「8 つの公開先」を「9 つの公開先」に。
- `.claude/skills/` の下の編集は分類器が止めることがある。止まったら、入った分と残りを示して開発者に頼む。

#### ManualPages

| Field | Detail |
|-------|--------|
| Intent | 入れ方を「nar を落としてドロップする」にし、注意の意味を書く |
| Requirements | 8.1, 8.2, 8.3, 8.4, 8.5, 8.6 |

- `download.md`:
  - 表の hello-pasta の行の次に `| [見本のノベルを遊ぶ](#見本のノベル) | [`hello-novel.nar`](https://github.com/ekicyou/pasta/releases/latest/download/hello-novel.nar) |`。
  - 「サンプルゴースト」の節の次に節「見本のノベル」（2026-12-19 の決定。章の題と台詞の言い方にそろえる）。hello-pasta の節と同じ並びで書く: 中身（`pasta.dll` とシェルを含む見本のノベルの一式）・入れ方（SSP に出ているゴーストの上へドロップ）・同梱の `pasta.dll` の版・ネットワーク更新に対応（対応した版を入れた後から）・更新で辞書や `pasta.toml` に手で入れた変更が消えることがある・自分のノベルは写して始める（`novel/sample.md#写して始める`）・入れ方は `novel/sample.md`。紹介のページへのリンクは作らない（8.6）。
- `novel/sample.md`:
  - 冒頭の台詞のうち、`.nar` で配られていないという 2 本（5・7 行）を、次の文に書き換える（2026-12-19 の決定）。クローディアの 1 行目は今のまま。
    - 【アンソニー】お嬢様、hello-novel も `.nar` で配られているのでございますね。
    - 【したり顔】ええ。hello-pasta と同じく、落としてドロップするだけですわ。
  - 「置く」の手順を 3 つにする: 1. [ダウンロード](../download.md#見本のノベル)のページから `hello-novel.nar` を落とす。2. SSP に出ているゴーストの上へドロップする。3. ゴーストを右クリックして、メニューの「ゴースト切り替え」から hello-novel を選ぶ。`Source code (zip)` とフォルダを写す手順は消す。
  - フォルダの木は残し、「← 3 で入れる」の印を消す（入った後のフォルダの中身を示す）。見出し「置く」は変えない。
  - 「写して始める」に 1 項目足す: 写したフォルダの `ghost/master/descript.txt` から `homeurl` の行を消す。消し忘れると、ネットワーク更新で自分のノベルが見本の中身で上書きされ、`pasta_check validate` が注意を出す（`../debug/validate.md#descripttxt` へのリンク）。
- `debug/validate.md`:
  - 検査の 11 番: 「hello-pasta と hello-novel の更新の置き場所を指していないか」に。
  - 107 行: 「コマンドにしか無い `hello-pasta-homeurl`・`hello-novel-homeurl` は除く」に。
  - `descript.txt` の表に `hello-novel-homeurl` の行を足す。意味は hello-pasta の行の見本の名前と URL を替えた物、直し方は同じ。
- 台詞の引用は登録済みの話し手と表情だけを使う（`talk-html.mjs` が未知のタグで止める）。`download.md` には台詞を置かない。

#### DocCounts

| Field | Detail |
|-------|--------|
| Intent | 配布物 9 つ・添付 10・公開先 9 つを、全部の記述でそろえる |
| Requirements | 7.4, 7.5 |

- 対象: `.claude/skills/pasta-check/SKILL.md`（53・179 行）、`crates/pasta_sample_ghost/README.md`（46・79・83 行）、`crates/pasta_sample_ghost/RELEASE.md`（6・15〜22・53〜77・120〜131・147 行。段 4 と段 8 の説明に hello-novel.nar と 7 MB の上限、置き場所の行の読み方と回復）、`.kiro/steering/tech.md`（成果物の一覧・置き場所の段落・報告の 9 行目）、`structure.md`（hello-novel の「配布物ではない」・ghost-site の説明）、`roadmap.md`（配布物の数）、`release.yml` の冒頭と step の名前、`release.ps1`・`release.bat` の説明。
- 漏れの確かめ: 実装の終わりに `git grep -n -e "8 つの配布物" -e "配布物 8" -e "9 つの添付" -e "添付 9" -e "/9" -e "配布物ではない"` などで、数の書き換えの残りを探す（`.kiro/specs/completed/` と `doc/release-notes/` の過去の記録は直さない）。

## Data Models

### 見本の置き場所の表（`homeurl.rs`）

| name | url | kind（code） | message |
|------|-----|-------------|---------|
| `hello-pasta` | `https://ekicyou.github.io/pasta/hello-pasta/` | `HelloPastaHomeurl`（`hello-pasta-homeurl`） | `msg::hello_pasta_homeurl()`（今のまま） |
| `hello-novel` | `https://ekicyou.github.io/pasta/hello-novel/` | `HelloNovelHomeurl`（`hello-novel-homeurl`） | `msg::hello_novel_homeurl()` |

- 不変条件: どの 2 行の URL も、正規化した後で互いの前方一致（`/` の区切り）にならない。表の行が増えても注意は多くても 1 件。

### 添付の名前（10）

`pasta.dll.zip`・`hello-pasta.nar`・`hello-novel.nar`・`pasta-starter.nar`・`pasta-vscode-X.Y.Z.vsix`・`pasta_check.zip`・`pasta-skills.zip`・`pasta-recipe.x64.zip`・`pasta-recipe.arm64.zip`・`release-notes-vX.Y.Z.md`。この一覧は `github-release.ps1` と `release-state.ps1` に同じ順で書く。

### hello-novel.nar の中身

- ルート: `install.txt`（`name,hello-novel`・`directory,hello-novel`）・`updates.txt`。
- `ghost/master/`: 追跡している `descript.txt`・`pasta.toml`・`dic/` の 4 枚・`sound/` の 3 つと、重ねた `pasta.dll`・`THIRD_PARTY_LICENSES.txt`、`pasta_check release` が書く `updates.txt`（hello-pasta.nar と同じ）。
- `shell/master/`: `descript.txt`・`surfaces.txt`・立ち絵 19 枚。
- 2026-12-19 に今の main から作った nar は 35 個・5,597,153 バイト。7 MB の上限まで 1,742,879 バイト（約 1.66 MiB）余る。`updates.txt` は 33 行。

## Error Handling

| 場所 | 失敗 | 出し方 | 次の手 |
|------|------|--------|--------|
| `release.ps1` 段 4 | `pasta_check release` の誤り | `ERROR: pasta_check release failed for hello-novel`・`exit 1`。nar は作られない | 検査の出力を読んで辞書を直す |
| `release.ps1` 段 8 | 7 MB を超えた | 名前・大きさ・上限を出して `exit 1` | 置き間違い・無圧縮のファイルを探す。上限を上げるのは開発者の判断 |
| build の検査 | 足りないファイル・`homeurl` の違い | 1 件 1 行の `::error::` を全部出してから失敗。Release は作られない | 組み立て・`descript.txt` を直してタグを打ち直す前の段で止まる |
| build の照合 | `updates.txt` と中身が合わない | `ghost-site.mjs` の NG の行・失敗 | 同上 |
| `github-release.ps1` | 添付が足りない | `failed`・`publish`（名前を示す） | 今の手順と同じ |
| `manual.yml` | 取れない・照合が合わない | build の失敗。マニュアルは前のまま | 0.7.1 の前は想定どおり。後なら Release の添付を確かめる |
| hello-novel の見比べ | 合わない・取れない | 行が `failed`（`verify`・`transient`・`publish`）。他の行は変わらない | 失敗した job の再実行か、`manual.yml` を `main` で手動実行 |

## Testing Strategy

### 単体テスト（Rust・`cargo test`）

- `homeurl.rs`: hello-novel の URL の正規化（`http`・大文字・末尾の `/` の有無・`//`・下のパスは指す、`hello-novel-foo/` と `/pasta/` は指さない）。名前の判定（`hello-novel` で出さない、`Hello-Novel` は別名で出す、`name` 無しで出す）。見本どうしの指し違い 2 通り（6.4）。BOM・CRLF・重複したキーの先勝ちを hello-novel でも（6.5）。
- `constant_matches_hello_novel_descript`: 定数と `descript.txt` の値が同じで、hello-novel 自身には出さない（1.4・6.3）。今の `constant_matches_hello_pasta_descript` はそのまま通る（6.6）。
- `validate_report_test.rs`: 47 個の code と severity、`hello-novel-homeurl` の文言（6.2・6.7・6.8）。
- `novel_static_test.rs`: `homeurl` の行がちょうど 1 つで値が置き場所。`name` は hello-pasta と違う（1.1・1.2）。

### 結合テスト

- `validate_cli_test.rs` の `test_validate_hello_novel_clean`: `homeurl` を足した後も hello-novel は誤り 0・注意 0（6.3 を実物で確かめる）。今の `test_validate_hello_pasta_clean` も通る（6.6）。
- `validate_cmd.rs` の単体テスト: hello-novel の置き場所を指す写したゴーストで、注意 1 件・終了コード 0（6.7）。
- `release-scripts-test.ps1`: 項目 30（`hello-novel.nar` だけが無い。3.5）と、`-NoDispatch` の 3 項目（5.1・5.4）。偽の gh は `--pattern` の名前のファイルを書く。既存の 18〜29 が引数なしで通り、`--pattern hello-pasta.nar` が渡る（hello-pasta の行が変わらない）。
- `ghost-site-test.mjs`: 2 つの入口のページの形とリンク先の見出し（4.6）。

### 手での確かめ（実装の中）

- `release.ps1` を手元で通し、`release/hello-novel.nar` ができ、`git status` に hello-novel のフォルダの変更が出ないこと（2.1・2.8）。nar の大きさが 7 MB の内であること（2.7）。
- できた nar に「Verify release assets」の hello-novel の段落と同じ検査を当てる（手元の pwsh で該当の段落を走らせる）。`ghost-site.mjs build` に当てて照合が通ること（2.5・2.6）。
- `publish-ghost-site.ps1 -Tag v0.7.0 -DescriptPath <hello-novel の descript.txt> -NarName hello-novel.nar -SiteName hello-novel -NoDispatch -DryRun` の表示（5.1）。
- `node book/tools/link-check.mjs`・`talk-html` を通すための `mdbook build`（8.5）。

### 本番でだけ確かめられること

- 0.7.1 のリリース CI の 10 の添付・hello-novel の行の `published`・`releases/latest/download/hello-novel.nar`・`https://ekicyou.github.io/pasta/hello-novel/` の入口のページ（3.1・3.6・4.5・4.6・5.1）。SSP で hello-novel.nar を入れて更新を確かめるのは、次の版のリリースの後（1.3）。結果は `/release 0.7.1` の最終報告で確かめる。

## Migration Strategy

1. この spec の PR を main に入れる。`manual.yml` は最新 Release（v0.7.0）に `hello-novel.nar` が無いので失敗し、公開済みのマニュアルは前のまま残る（4.4 の決まり。この PR の CI でも同じく失敗する）。
2. 間を空けずに `/release 0.7.1` を出す。リリースの手順は main の CI を見ないので止まらない。
3. 0.7.1 のリリース CI が 10 の添付で Release を公開し、job `publish-ghost-site` が `manual.yml` を起動する。その run で、新しいマニュアルと 2 つの置き場所が同時に公開される（4.5）。
4. 報告の表の hello-novel の行が `published` なら完了。`failed` なら、失敗した job の再実行か `manual.yml` を `main` で手動実行する。

## Open Questions / Risks

設計の議論（2026-12-19）で、未決の 3 件は全部推奨案で決めた（SiteVerify・ManualPages に書いた）。

- リスク: リリース CI の新しい道筋（添付 10・hello-novel の検査と照合・見比べ）は、0.7.1 の本番でだけ全部が通る。自己テストと手元の `release.ps1` で届く所まで確かめる。
- リスク: `.claude/skills/` の下の編集（`release`・`pasta-check`）は分類器に止められることがある。
- リスク: main に入れてから 0.7.1 までマニュアルが公開されない。0.7.1 を間を空けずに出すことで短くする。
