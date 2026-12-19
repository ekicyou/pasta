# Implementation Plan

- [x] 1. 見本の置き場所の値を書く
  - hello-novel の `ghost/master/descript.txt` の最後の行（`shiori,pasta.dll`）の後に `homeurl,https://ekicyou.github.io/pasta/hello-novel/` を 1 行足す。改行と文字コードは今のファイルに合わせ、他の行は変えない
  - 見本の静的テストの「`homeurl` が無い」の確かめを、「`homeurl,` で始まる行がちょうど 1 つで、値が置き場所の URL」に変える。`name` が hello-pasta と違うことの確かめは残す
  - 完了: `cargo test -p pasta_sample_ghost` の見本の静的テストが新しい確かめで通る
  - _Dispatch: mechanical — 設計が行の値と位置、テストの条件を与える_
  - _Requirements: 1.1, 1.2_

- [x] 2. 写したゴーストへの注意を hello-novel の置き場所に広げる
- [x] 2.1 (P) 注意の種類 `hello-novel-homeurl` と文言を足す
  - 検査の結果の種類に hello-novel の置き場所の注意を足し、severity を注意に固定する。code は `hello-novel-homeurl`
  - 文言は設計の文（hello-pasta の文の見本の名前を替えた物）にする
  - 種類と文言の結合テストを、種類 47 個・文言の表 1 行増に直す
  - 完了: `cargo test -p pasta_check --test validate_report_test` が 47 個の code と新しい文言で通る
  - _Boundary: pasta_check report_
  - _Dispatch: mechanical — 既存の hello-pasta の種類に並べて足す_
  - _Requirements: 6.2, 6.7, 6.8_

- [x] 2.2 見本の置き場所の表で注意を出し分ける
  - hello-novel の置き場所の定数を足して公開し、見本の名前・URL・種類・文言の 4 つを持つ表を 2 行で持つ
  - 名前の判定を「当たった行の見本の名前と `name` が同じなら出さない」に変え、`descript.txt` の読み方と URL の見比べ方は今の物を両方の行で使う
  - 単体テストを足す: hello-novel の URL の正規化（`http`・大文字・末尾の `/`・下のパスは指す、`hello-novel-foo/` と `/pasta/` は指さない）、`name` の判定（`hello-novel` で出さない、`Hello-Novel` と `name` 無しで出す）、見本どうしの指し違い 2 通り、BOM・CRLF・重複したキーの先勝ち、hello-novel の `descript.txt` と定数の一致テスト
  - 完了: hello-pasta の既存の単体テストと一致テストが変えずに通り、足したテストが全部通る
  - _Depends: 1, 2.1_
  - _Dispatch: standard — 判定の分岐を表に組み替える_
  - _Requirements: 1.4, 6.1, 6.3, 6.4, 6.5, 6.6_

- [x] 2.3 検査のコマンドで注意が誤りにならないことを確かめる
  - 検査のコマンドの単体テストに「hello-novel の置き場所を指す写したゴーストは注意 1 件で終了コード 0」を足す（本体は変えない）
  - 完了: 足したテストと、hello-novel と hello-pasta の見本が誤り 0・注意 0 になる既存の CLI テストが通る
  - _Depends: 2.2_
  - _Dispatch: mechanical — 既存の hello-pasta のテストを写す_
  - _Requirements: 6.3, 6.6, 6.7_

- [x] 3. (P) hello-novel.nar を組み立てる
  - 組み立てのスクリプトの段 4 で、スターターの後に hello-novel.nar を作る。重ね書きのフォルダを毎回作り直して hello-pasta の `ghost/master/` から DLL とライセンス表示を写し、前の nar を消してから `pasta_check release` を `--copy` 付きで呼ぶ。失敗したら nar を作らずに止める
  - 段 8 の 7 MB の上限を hello-pasta.nar と hello-novel.nar の 2 つに当て、超えたら名前・大きさ・上限を出して止める
  - 冒頭の説明・段の表示・完了の一覧に hello-novel.nar と大きさを足す。`release.bat` に作る物の一覧があれば足す
  - 完了: 手元の実行で `release/hello-novel.nar` ができ、7 MB の内で、`git status` に hello-novel のフォルダの変更が出ない
  - _Boundary: release.ps1_
  - _Depends: 1_
  - _Dispatch: standard — 段 4 に新しい組み立ての道筋を足す_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.7, 2.8, 7.5_

- [x] 4. (P) マニュアルの入れ方・ダウンロード・検査の説明を直す
  - ダウンロードのページの表に「見本のノベルを遊ぶ」の行と hello-novel.nar のリンクを足し、「サンプルゴースト」の節の次に節「見本のノベル」を hello-pasta の節と同じ並びで書く（中身・入れ方・同梱の DLL の版・ネットワーク更新・手で入れた変更が消えること・写して始める）。紹介のページへのリンクは作らない
  - 見本の章の冒頭の台詞 2 本を設計の文に書き換え、「置く」を落とす・ドロップする・切り替える の 3 手順にし、フォルダの木の印を消し、「写して始める」に `homeurl` の行を消す項目を足す
  - 検査の説明のページの 11 番・code の説明・`descript.txt` の表に hello-novel を足す
  - 完了: `mdbook build` が台詞の変換を含めて通り、リンクの検査が新しいリンクを通す（添付の名前は 6.1 で足す。それまでは新しいリンクだけが落ちてよい）
  - _Boundary: book/src_
  - _Dispatch: standard — 設計の並びに沿って節の文を書く_
  - _Requirements: 8.1, 8.2, 8.3, 8.4, 8.6_

- [x] 5. hello-novel の置き場所の入口を作る
- [x] 5.1 入口のページとそのテストを足す
  - hello-pasta の入口と同じ形の静的なページを足す。本文は置き場所の説明と、ダウンロードのページの「見本のノベル」の節と見本の章へのリンクだけ。紹介のページ・スクリプト・自動の移動・版の数字は持たない
  - 置き場所の道具のテストの入口のページの項目を 2 つのページで回し、hello-novel のページが見本の章にリンクして hello-pasta の紹介のページにリンクしないこと、両ページのリンク先の見出しがダウンロードのページの `##` の行にあることを確かめる
  - 完了: ページが置き場所の組み立てで `index.html` として書かれ、`updates.txt` に載らない。テストの hello-pasta の項目は今のまま通る
  - _Depends: 4_
  - _Dispatch: mechanical — 既存の入口のページとテストを写す_
  - _Requirements: 4.6_

- [x] 5.2 マニュアルの公開で hello-novel の置き場所を組み立てる
  - マニュアル公開のワークフローで、hello-pasta の 2 step の後に、最新 Release の hello-novel.nar を `curl -f` で取る step と、入口のページを付けて置き場所を組み立てる step を足す。無いときに飛ばす分岐は作らない
  - 冒頭の説明に hello-novel の置き場所を足し、hello-pasta の step と `on.paths` は変えない
  - 完了: ワークフローの YAML が読め、hello-novel の 2 step が hello-pasta の 2 step の後、deploy の前に並ぶ
  - _Depends: 5.1_
  - _Dispatch: mechanical — 設計が 2 step の中身を与える_
  - _Requirements: 1.3, 4.1, 4.2, 4.3, 4.4, 4.5, 4.7_

- [x] 6. リリース CI に hello-novel.nar を通す
- [x] 6.1 build で中身を検査して照合し、添付に足す
  - リリースのワークフローの「Verify release assets」に hello-novel.nar の段落を足す。決まったファイル（ルートの 2 つ、`ghost/master/` の 3 つ、シェルの 2 つ、立ち絵 19 枚）が無いものを 1 件ずつ足し、nar の `descript.txt` の `homeurl` をリポジトリの `descript.txt` の値と比べる。今の、全部を出してから落ちる形のまま
  - hello-pasta の照合の後に、hello-novel の入口のページを付けた置き場所の組み立てで照合する step を足す
  - 「Upload release-assets」に hello-novel.nar の行を hello-pasta.nar の次に足し、冒頭の数と step の名前を直す
  - 完了: 3 の手元の nar にこの検査の段落を pwsh で当てて問題 0、置き場所の組み立てで照合が通る。リンクの検査が hello-novel.nar のリンクを通す
  - _Depends: 1, 3, 5.1_
  - _Dispatch: standard — zip の中身と homeurl を読む検査を書く_
  - _Requirements: 1.4, 2.5, 2.6, 3.1, 8.5_

- [x] 6.2 (P) Release の添付を 10 にする
  - Release の作成のスクリプトの添付の名前に hello-novel.nar を hello-pasta.nar の次に足し、数の文言（添付 10・配布物 9 つ）を直す
  - スクリプトの自己テストの「1 つだけ無い」項目の名前の並びに hello-novel.nar を足し、「hello-novel.nar だけが無いとき、終了コード 1 でその名前を示し、hello-pasta.nar を示さない」項目を足す
  - 完了: 自己テストが全部通る
  - _Boundary: github-release.ps1_
  - _Dispatch: mechanical — 名前の配列と文言、既存の項目を写したテスト_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.6_

- [x] 6.3 置き場所の見比べのスクリプトを hello-novel にも使えるようにする
  - 見比べのスクリプトに `-NarName`・`-SiteName`・`-NoDispatch` を足す。既定値では今と同じ振る舞い。`-NoDispatch` では最新のタグの判定・nar の取得・`homeurl` の読み取り・実 URL の見比べだけを行い、`main` 以外の参照では見比べずに終え、`-DryRun` では起動しない旨を出す
  - 自己テストの偽の gh が `--pattern` の名前のファイルを書くように直し、既存の項目で `--pattern hello-pasta.nar` が渡ることを確かめる
  - `-NoDispatch -NarName hello-novel.nar` の 3 項目（古いタグで `skipped`・`stale-tag`、起動と待ちを呼ばずに `published` で見出しが「置き場所（hello-novel）」、`-DryRun` の表示）を足す
  - 完了: 自己テストの既存の項目が引数なしのまま通り、足した項目も通る
  - _Depends: 6.2_
  - _Dispatch: standard — 起動を飛ばす分岐と出力の名前を足す_
  - _Requirements: 5.1, 5.4_

- [x] 6.4 リリースの job に hello-novel の見比べと報告の行をつなぐ
  - job `publish-ghost-site` に hello-novel の見比べの step（`manual.yml` の run が完了したときだけ走る条件）と集約の step（走らなかったときは hello-pasta の status と reason を写す）を足し、outputs に `hello_novel_status`・`hello_novel_reason` を足し、`timeout-minutes` を 80 にする。hello-pasta の step と outputs は変えない
  - 報告の job に「GitHub Pages hello-novel」の行を hello-pasta の行の次に足す
  - 完了: ワークフローの YAML が読め、step の名前が `Publish ` で始まり、報告の表の作りが 9 行の公開先を出す（`-DryRun` で見比べのスクリプトの呼び方を確かめる）
  - _Depends: 6.1, 6.3_
  - _Dispatch: standard — 設計の YAML の形に沿って条件と集約を書く_
  - _Requirements: 4.5, 5.1, 5.2, 5.3, 5.4_

- [x] 7. 手順書と記述の数をそろえる
- [x] 7.1 (P) リリース手順書を 10 の添付・9 つの公開先にする
  - 状態のスクリプトの添付の名前に hello-novel.nar を足し、`/9` と `-eq 9` を 10 に直す
  - 手順書の古い版の読み替えを 0.7.0 以下まで広げ（3/10・5/10・8/10・9/10）、`9/9` と `n/9` を 10 に、公開先の数を 9 に直し、結果表の作り方・置き場所の行の読み方・F7 と F8 の条件・最終報告の例に hello-novel の行を足す。スキルの本文の公開先の数も 9 にする
  - `.claude/skills/` の編集が止められたら、入った分と残りを示して開発者に頼む
  - 完了: 状態のスクリプトが 10 の名前で判定し、手順書に 9 の数と hello-novel の行の読み方がある
  - _Boundary: release skill_
  - _Depends: 6.2_
  - _Dispatch: standard — 読み替えと行の読み方の節を書き足す_
  - _Requirements: 7.1, 7.2, 7.3_

- [x] 7.2 (P) 配布物の数と hello-novel の扱いを書いた記述を直す
  - `pasta-check` スキル・サンプルゴーストの `README.md`・`RELEASE.md`・steering（`tech.md`・`structure.md`・`roadmap.md`）の配布物を 9 つ、添付を 10、公開先を 9 つにし、hello-novel を「配布物ではない」と書いた所を直す。`RELEASE.md` に段 4・段 8 の hello-novel.nar と 7 MB の上限、置き場所の行の読み方と回復を書く
  - `.claude/skills/` の編集が止められたら、入った分と残りを示して開発者に頼む
  - 完了: このタスクの 6 つのファイルに、設計の `git grep` の言葉（古い配布物・添付の数、「配布物ではない」）が残らない
  - _Boundary: docs and steering_
  - _Depends: 3_
  - _Dispatch: mechanical — 数と名前の書き換え_
  - _Requirements: 7.4, 7.5_

- [x] 8. 全体を確かめる
  - `cargo test -p pasta_check -p pasta_sample_ghost` と clippy、見比べのスクリプトの自己テスト、置き場所の道具のテスト、`mdbook build` とリンクの検査を通す
  - 手元で組み立てのスクリプトを通し、hello-novel.nar に build の検査の段落と置き場所の照合を当て、`git status` が汚れないことを見る
  - 見比べのスクリプトを `-Tag v0.7.0 … -NarName hello-novel.nar -SiteName hello-novel -NoDispatch -DryRun` で走らせ、表示を確かめる
  - 設計の `git grep` の言葉でリポジトリ全体を探し、`.kiro/specs/completed/` と `doc/release-notes/` の外に古い数が残らないことを見る
  - 本番でだけ確かめられること（10 の添付・hello-novel の行の `published`・固定のリンク・置き場所の入口）は、`/release 0.7.1` の最終報告で確かめる、と残す
  - 完了: 上の確かめが全部通り、結果を記録している
  - _Dispatch: mechanical — 決まったコマンドを走らせて結果を読む_
  - _Requirements: 1.3, 1.4, 2.1, 2.5, 2.6, 2.7, 2.8, 3.6, 4.5, 4.6, 5.1, 8.5_

## Implementation Notes
- 2026-12-19 タスク 8 の結果: `cargo test -p pasta_check -p pasta_sample_ghost`・clippy（`-D warnings`）・`cargo fmt --check` が通った。`release-scripts-test.ps1` 33/33、`ghost-site-test.mjs` 62/0、`mdbook build`・着色・台詞の変換・`link-check.mjs`・`link-check-test.mjs` 166/0 が通った。`release.ps1 -SkipSetup` で `hello-novel.nar` 5,597,201 バイト、build の検査の段落で問題 0、置き場所の照合も通った。`publish-ghost-site.ps1 -NoDispatch -DryRun` は起動しない計画を出した。古い数の掃き出しで `structure.md` の一覧を 1 つ直した
- 本番でだけ確かめられること（10 の添付・hello-novel の行の `published`・`releases/latest/download/hello-novel.nar`・置き場所の入口）は `/release 0.7.1` の最終報告で確かめる。main に入れてから 0.7.1 までは `manual.yml` が hello-novel.nar の取得で失敗する（設計どおり）
- 完了時の棚卸（2026-12-19）: その場で解決 3 件・申し送り 1 件・起票 0 件
  - 完了時にその場で解決: `corpus_reading_test` が `release.ps1` の組み立て物 `release/hello-novel/` を辞書として読み、「」なしの文字列で落ちた。`release/` を走査から外した（00aeca4d。最終検証で見つけた）
  - 完了時にその場で解決: `procedure.md` の hello-novel の行の条件を「run が完了したとき」から step の `if:` と同じ言い方に直した
  - 完了時にその場で解決: `RELEASE.md` の「利用者に更新が届く条件」に hello-novel.nar（0.7.1 から）を足した
  - 申し送り: roadmap の 0.7.1 の行に、`/release 0.7.1` の最終報告で本番でだけ確かめられること（10 の添付・hello-novel の行の `published`・固定のリンク・置き場所の入口）を確かめる、と足す
