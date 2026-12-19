# 設計の検証: hello-novel-release-asset

> 実施: 2026-12-19（`22fbd90f` の上）。入力は `requirements.md`・`design.md`・`research.md`・steering。設計の主張は、`release.ps1`・`release.yml`・`manual.yml`・`github-release.ps1`・`publish-ghost-site.ps1`・`release-scripts-test.ps1`・`ci-result.ps1`・`release-state.ps1`・`homeurl.rs`・`report.rs`・`ghost-site.mjs`・`ghost-site-test.mjs`・`link-check.mjs` と照らした。

## 要約

設計は hello-pasta の道筋に hello-novel を 1 本並べ、繰り返しの目立つ 3 か所（段 8・`publish-ghost-site.ps1`・`homeurl.rs`）だけを共通にする。コードと照らした事実（`ci-result.ps1` の step の拾い方、`report` の `Row` の接頭辞、`link-check.mjs` が `release.yml` から添付の名前を読むこと、`FindingKind` が `Copy` であること、シェルの絵 19 枚、`descript.txt` の CRLF）はどれも設計の記述と合う。全要件に受け持ちの部品があり、実装に進める。直す所は、リリース後の見比べの step の条件と、その自己テストの 2 つ。

## 重大な指摘

### 1. hello-pasta の step が見比べの前で失敗すると、hello-novel の行の reason が `verify` に化ける

- **問題**: hello-novel の step の条件は `!cancelled() && steps.site.outcome != 'skipped'`（未決 1 の仮定）。hello-pasta の step が `dispatch`・`build`・`transient`（nar の取得や run の待ち）で失敗しても、hello-novel の step は `-NoDispatch` で `verify-live` を 30 秒 × 30 回まで回し、`failed`・`verify` で終わる。0.7.1 では hello-novel の置き場所がまだ無いので、manual.yml の run が失敗すると必ずこの形になる。
- **影響**: 報告の表の hello-novel の行が本当の原因と違う reason を示し、手順書の「reason ごとの次の手」（7.3）を読み違える。job も 15 分長く走る。
- **推奨**: スクリプトに引数を足さず、YAML だけで解く。hello-novel の step は、hello-pasta の step が manual.yml の run の完了まで進んだとき（`steps.site.outputs.status` が `published`、または `failed` で reason が `verify`・`publish`）だけ走らせる。走らなかったときは、hello-novel の集約の step が hello-pasta の `status`・`reason` をそのまま写す（`skipped`・`stale-tag` もこれで 5.4 を満たす）。
- **対応する要件**: 5.1、5.3、5.4、7.3
- **設計の箇所**: 「SiteVerify」の State Management、「Open Questions / Risks」の未決 1

### 2. 自己テストの偽の gh が `--pattern` を見ないので、`-NoDispatch` の項目 (b) が書いたとおりには通らない

- **問題**: `release-scripts-test.ps1` の偽の gh は、`release download` で `--pattern` に関わらず `hello-pasta.nar` を書く（379 行）。スクリプトは `Join-Path $narDir $NarName` の在りかを確かめるので、`-NarName hello-novel.nar` では nar が無いとみなして `failed`・`transient` で終わる。
- **影響**: hello-novel の見比べの道筋は 0.7.1 の本番でだけ全部が通る（設計のリスク）。手元で届く唯一の確かめである自己テストが、偽物の作りのせいで書けない。
- **推奨**: 偽の gh が `--pattern` の値の名前で書くように直す。Implementation Notes の項目 (b) に、`release download` の引数に `--pattern hello-novel.nar` が渡ることと、引数なしの既存の項目（18〜28）の記録に `--pattern hello-pasta.nar` が残ることの確かめを足す。
- **対応する要件**: 3.5、5.1、5.4
- **設計の箇所**: 「SiteVerify」の Implementation Notes、「Testing Strategy」の結合テスト

## 良い点

- 値の向きがはっきりしている。URL の元は `descript.txt` で、`pasta_check` の定数は `include_str!` の一致テストで縛り、リリース CI の検査は同じファイルを読む。`release.yml` に URL を書かないので、3 か所の一致（1.4）を新しいテストを作らずに満たす。
- 組み立ては 2026-12-11 に手で確かめた重ね書き（`--copy`）の形で、hello-novel のフォルダに何も書かない。2.8 と「`scripts/` が無い」を作りで満たし、`-SkipSetup` でもスターターと同じ DLL を使う。

## 判定

**GO**

- 理由: 既存の作りとの食い違いは無く、全要件に部品とテストがある。指摘 2 つは `publish-ghost-site` の job の条件と自己テストの偽物に閉じており、設計の議論で決めてそのまま実装できる。
- 次の手: 設計の議論で指摘 1（未決 1 の答え）と指摘 2 を決め、design.md に反映してから `/kiro-spec-tasks hello-novel-release-asset` に進む。
