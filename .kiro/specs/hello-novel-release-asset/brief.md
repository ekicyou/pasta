# Brief: hello-novel-release-asset

## Problem

見本のノベル hello-novel を遊びたい人は、手で組み立てないと入れられない。Release の `Source code (zip)` を落として展開し、`hello-novel` フォルダを SSP の `ghost` の下へ写し、`pasta.dll.zip` から `pasta.dll` と `THIRD_PARTY_LICENSES.txt` を入れる 4 手順が要る（`book/src/novel/sample.md`）。hello-pasta とスターターは `.nar` を落としてドロップするだけなので、ノベルだけ入口が重い。

見本を直しても、遊んでいる人には届かない。hello-novel は `homeurl` を持たないので、SSP のネットワーク更新が効かない。

## Current State

- hello-novel は `crates/pasta_sample_ghost/ghosts/hello-novel/` にある 2 つ目の見本で、`type,ghost` のゴーストとして配る形は決まっている（`hello-novel-sample`）。Release への添付と CI への追加は、その spec で範囲の外にした（R18.3。`.kiro/specs/completed/hello-novel-sample/design.md`）。
- `pasta_check release --target crates/pasta_sample_ghost/ghosts/hello-novel --release release/hello-novel --nar release/hello-novel.nar --copy <pasta.dll などを置いたフォルダ>` で作った nar を、SSP に入れて動くことを手で確かめてある（2026-12-11。検査は誤り 0・注意 0、5,536,004 バイト・35 個。`manual-verification.md`）。
- `descript.txt` に `homeurl`・`craftmanurl` は無い。`install.txt` は `name,hello-novel`・`directory,hello-novel`。
- hello-pasta のネットワーク更新の作りが使い回せる。
  - `descript.txt` の `homeurl,https://ekicyou.github.io/pasta/hello-pasta/`。
  - `manual.yml` が最新 Release の `hello-pasta.nar` を落とし、`book/tools/ghost-site/ghost-site.mjs build --nar … --out book/book/hello-pasta --index book/tools/ghost-site/index.html` で展開・照合して Pages に置く。置き場所は最新 Release の nar そのままで、利用者に更新が届くのはリリースのときだけ（2026-11-21 の開発者の方針）。
  - `pasta_check validate` の `crates/pasta_check/src/validate/homeurl.rs` が、hello-pasta を写したゴーストに hello-pasta の `homeurl` が残っていると注意を出す（`HELLO_PASTA_UPDATE_URL`）。
- 配布物は `release.ps1`・`release.yml`・`github-release.ps1` で 8 つ、GitHub Release の添付は詳しいリリースノートを足して 9 つ。数はリリースの手順書（`procedure.md`・`release-state.ps1`）とテスト（`release-scripts-test.ps1`）にも書いてある。
- マニュアルの `book/src/novel/sample.md` は「自分のノベルを始めるときは `hello-novel` フォルダを丸ごと写し、名前を付け替える」と案内している。

## Desired Outcome

- Release に `hello-novel.nar` が添えられ、マニュアルのダウンロードのページから落として、SSP に出ているゴーストの上へドロップすれば入る。
- 入れた hello-novel は、SSP のネットワーク更新で最新 Release の中身になる。
- hello-novel を写して自分のノベルを始めた作者が `homeurl` を消し忘れても、`pasta_check validate` が注意で知らせる。作者のノベルが見本の中身で上書きされる事故を防ぐ。
- マニュアルの入れ方は「nar を落としてドロップする」手順になる。

## Approach

hello-pasta と同じ作りに、hello-novel を 1 本足す（開発者が 2026-12-19 に選んだ案 A）。

1. `descript.txt` に `homeurl,https://ekicyou.github.io/pasta/hello-novel/` を書く。
2. `release.ps1` と `release.yml` で `hello-novel.nar` を作る。`pasta_check release` を関門にし、hello-pasta と同じく `pasta.dll`・`THIRD_PARTY_LICENSES.txt` を重ねる。CI で中身を検査する（決まったファイルがある・`updates.txt` がある・`homeurl` が置き場所を指す）。
3. `github-release.ps1` で Release に添える。配布物は 9 つ、添付は 10 になる。
4. `manual.yml` が、最新 Release の `hello-novel.nar` から `book/book/hello-novel/` を作る（`ghost-site.mjs` を使い回す）。
5. `homeurl.rs` の注意を hello-novel の置き場所にも広げる。名前が hello-novel のときは注意を出さない。
6. マニュアルの `novel/sample.md` と `download.md` を書き直す。

案 B（nar を添えるだけで、ネットワーク更新はしない）は採らなかった。見本の直しが遊んでいる人に届かないため。

## Scope

- **In**:
  - hello-novel の `descript.txt` の `homeurl`
  - `release.ps1`・`release.yml` での `hello-novel.nar` の作成と中身の検査
  - `github-release.ps1` の添付と、そのテスト（`release-scripts-test.ps1`）
  - リリースの手順書の数と名前（`.claude/skills/release/procedure.md`・`release-state.ps1`）、`pasta-check` スキルの配布物の一覧
  - `manual.yml` の更新の置き場所（`book/book/hello-novel/`）
  - `pasta_check validate` の派生ゴーストの `homeurl` の注意を hello-novel に広げる（`homeurl.rs` とテスト。置き場所の定数と `descript.txt` の一致テスト）
  - マニュアル: `novel/sample.md` の入れ方、`download.md` の行、写して始めるときに `homeurl` を消す案内
  - steering の配布物の記述（`tech.md`・`roadmap.md`・`structure.md`）と `crates/pasta_sample_ghost/README.md`・`RELEASE.md`
- **Out**:
  - hello-novel の辞書・絵・音の中身
  - hello-novel 用の `craftmanurl` のページ（hello-pasta の `hello-pasta.html` に当たる物）
  - areka 向けの配り方（`novel-areka-output`・`novel-areka-contract` の領分）
  - スターターの `pasta-starter.nar`（ネットワーク更新をしない決まりのまま）

## Boundary Candidates

- 配布物の作成と検査（`release.ps1`・`release.yml`）
- Release への添付と、リリースの手順書の数（`github-release.ps1`・`procedure.md`・`release-state.ps1`）
- 更新の置き場所（`manual.yml`・`ghost-site.mjs`）
- 写したゴーストへの注意（`pasta_check validate` の `homeurl.rs`）
- マニュアルの入れ方の章

## Out of Boundary

- 見本の物語そのものの直し
- ネットワーク更新の仕組み自体の変更（置き場所は最新 Release の nar そのまま、という方針は変えない）
- ノベルを作者が配るときの道具（`pasta_check release` の機能追加）

## Upstream / Downstream

- **Upstream**: `hello-novel-sample`（見本の中身）、`hello-pasta-network-update`（更新の置き場所の作りと `ghost-site.mjs`・`homeurl.rs`）、`manual-reader-first`（スターターの nar を足した前例）、`pasta-skills-release-asset`・`pasta-check-release-asset`（配布物を足した前例）、リリース CI（`release.yml`）
- **Downstream**: 次のリリース（添付が 10 になる）。areka 向けの配り方を決める `novel-areka-output`

## Existing Spec Touchpoints

- **Extends**: なし（完了した `hello-novel-sample` が範囲の外にした R18.3 を、新しい spec として引き受ける）
- **Adjacent**: `novel-state-reads`・`actor-enter-contract`（hello-novel の辞書を触る見込み。この spec は辞書を触らないので、`descript.txt` 以外は重ならない）

## Constraints

- **初めのリリースの前の Pages**: `manual.yml` は最新 Release の nar を落とす。`hello-novel.nar` を添えたリリースが出るまで、最新 Release に `hello-novel.nar` は無い。そのまま足すと、マニュアルの公開が 404 で失敗する。無いときの扱い（飛ばす・リリースの後に足す）を要件で決める。hello-pasta のときの扱いは `hello-pasta-network-update` を見る。
- **大きさ**: hello-pasta の nar には 7 MB の上限が `release.ps1` にある。hello-novel は 5.5 MB 前後。同じ上限を置くかを要件で決める。
- **数の書き換え漏れ**: 配布物 8→9・添付 9→10 の数は、スクリプト・テスト・手順書・steering・マニュアルに散っている。前例の spec が入れた箇所を全部たどる。リリースの手順書の古い版の読み替え（`公開・添付 N/9` の表）は、版ごとの添付の数を足して直す。
- `.claude/skills/` の編集は分類器が拒否することがある。拒否されたら、入った分と残りを示して開発者の許可を求める。
- 本番の `pasta.dll` は x86。nar に入れる DLL は hello-pasta と同じ物を使う。
