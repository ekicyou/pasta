# Requirements Document

## Project Description (Input)
見本のノベル hello-novel を遊びたい人（SSP の利用者と、ノベルを書き始める作者）は、今は手で組み立てないと入れられない。Release の `Source code (zip)` を展開し、`hello-novel` フォルダを SSP の `ghost` の下へ写し、`pasta.dll.zip` から `pasta.dll` と `THIRD_PARTY_LICENSES.txt` を入れる 4 手順が要る。hello-pasta とスターターは `.nar` を落としてドロップするだけで入る。また hello-novel は `homeurl` を持たないので、見本を直しても、遊んでいる人には SSP のネットワーク更新で届かない。

hello-pasta と同じ作りに hello-novel を 1 本足す（2026-12-19 に開発者が選んだ案 A）。Release に `hello-novel.nar` を添え、`descript.txt` に `homeurl,https://ekicyou.github.io/pasta/hello-novel/` を書き、マニュアルの公開で最新 Release の nar から更新の置き場所を作る。hello-novel を写して始めた作者が `homeurl` を消し忘れたときは、`pasta_check validate` が注意を出す。マニュアルの入れ方は「nar を落としてドロップする」手順に書き直す。配布物は 8 つから 9 つに、Release の添付は 9 つから 10 に増える。

## Introduction

この spec は、見本のノベル hello-novel を `hello-novel.nar` として Release に添え、SSP のネットワーク更新に対応させる。作りは hello-pasta のもの（nar の作成と検査、Release への添付、`manual.yml` が作る更新の置き場所、写したゴーストへの注意）をそのまま使い、hello-novel を 1 本足す。

この文書の主語は次のとおり。

- **リリースの組み立て**: 手元とリリース CI の build で配布物を作る処理（`release.ps1`）。
- **リリース CI**: リリースタグの push で動く `release.yml` の全体（検査・Release の作成と添付・置き場所の確かめ・報告）。
- **マニュアル公開 CI**: `manual.yml`。マニュアルと更新の置き場所を GitHub Pages に公開する。
- **pasta_check**: `pasta_check validate` と `pasta_check release` の検査。
- **リリース手順書**: `release` スキル（`procedure.md`・`release-state.ps1`）と `RELEASE.md`。
- **マニュアル**: `book/src/` の利用者マニュアル。

この spec の版は 0.7.1 とする。spec の完了の後、すぐに `/release 0.7.1` を出す（2026-12-19 開発者の決定）。`hello-novel.nar` を添える最初の版は 0.7.1 である。0.7.0 のタグの組み直しは採らない。この spec は `pasta_check` を変え、crates.io の 0.7.0 は上書きできないため。

## Boundary Context

- **In scope**:
  - hello-novel の `descript.txt` の `homeurl`
  - `hello-novel.nar` の作成と中身の検査、Release への添付、添付の数（9→10）と配布物の数（8→9）を書いた所すべて
  - hello-novel の更新の置き場所（`https://ekicyou.github.io/pasta/hello-novel/`）の公開と、リリース後の確かめ
  - `pasta_check validate` の写したゴーストへの注意を hello-novel の置き場所にも広げる
  - マニュアルの入れ方（`novel/sample.md`）・ダウンロードのページ（`download.md`）・検査の説明（`debug/validate.md`）
  - steering・サンプルゴーストの `README.md`・`RELEASE.md`・`pasta-check` スキルの配布物の記述
- **Out of scope**:
  - hello-novel の辞書・絵・音の中身
  - hello-novel 用の `craftmanurl` のページ（hello-pasta の `hello-pasta.html` に当たる物）
  - areka 向けの配り方（`novel-areka-output`・`novel-areka-contract` の領分）
  - スターターの `pasta-starter.nar`（ネットワーク更新をしない決まりのまま）
  - ネットワーク更新の仕組み自体の変更。置き場所は最新 Release の nar そのままで、利用者に更新が届くのはリリースのときだけ、という方針（2026-11-21）は変えない
  - 作者がノベルを配るための `pasta_check release` の機能追加
  - `hello-pasta.nar` の CI の検査に `homeurl` の値の検査を足すこと（hello-pasta の振る舞いを変えない。hello-pasta の `homeurl` は一致テストが守る）
- **Adjacent expectations**:
  - `hello-novel-sample` が決めた見本の形（`type,ghost`・`name,hello-novel`・`directory,hello-novel`・`scripts/` を作らない）をそのまま使う。
  - `hello-pasta-network-update` が作った置き場所の作り（nar を展開して `updates.txt` と照合する道具、リリース後の見比べ、報告の表）を使い回す。hello-pasta の置き場所の振る舞いは変えない。
  - `novel-state-reads`・`actor-enter-contract` は hello-novel の辞書を触る見込みがある。この spec が触る hello-novel のファイルは `descript.txt` だけである。

## Requirements

### Requirement 1: hello-novel の更新の置き場所を書く

**Objective:** As a hello-novel を遊ぶ利用者, I want 入れた hello-novel が SSP のネットワーク更新の対象になること, so that 見本の直しが、入れ直さなくても届く

#### Acceptance Criteria

1. The hello-novel の `descript.txt` shall `homeurl,https://ekicyou.github.io/pasta/hello-novel/` の行を 1 行だけ持つ。
2. The hello-novel の `descript.txt` shall `homeurl` 以外の既存の行（`name,hello-novel` など）を変えない。
3. When 利用者が `homeurl` を持つ版の `hello-novel.nar` を入れた後に、SSP で更新を確かめる, the 置き場所 shall 最新 Release の `hello-novel.nar` の `updates.txt` と中身を返し、SSP が違うファイルだけを取り直せるようにする。
4. The 置き場所の URL shall hello-novel の `descript.txt`・`pasta_check` の注意・リリース CI の検査の 3 か所で同じ値であり、ずれたときはテストが失敗する。

### Requirement 2: hello-novel.nar を作る

**Objective:** As a 開発者, I want hello-novel.nar が hello-pasta.nar と同じ手順と関門で作られること, so that 壊れた nar を Release に出さない

#### Acceptance Criteria

1. When リリースの組み立てが走る, the リリースの組み立て shall hello-pasta.nar・pasta-starter.nar に加えて `hello-novel.nar` を作る。手元の実行とリリース CI の build のどちらでも作る。
2. The リリースの組み立て shall `hello-novel.nar` を `pasta_check release` の検査を関門にして作り、検査に誤りがあれば nar を作らずに失敗する。
3. The `hello-novel.nar` shall 同じリリースの `hello-pasta.nar` と同じ `pasta.dll`（x86）と `THIRD_PARTY_LICENSES.txt` を `ghost/master/` に持つ。
4. The `hello-novel.nar` shall ルートに `install.txt` と `updates.txt` を持ち、`install.txt` は `name,hello-novel`・`directory,hello-novel` のままとする。
5. When `hello-novel.nar` ができる, the リリース CI shall 中身を検査し、決まったファイル（`install.txt`・`updates.txt`・`ghost/master/descript.txt`・`ghost/master/pasta.dll`・`ghost/master/THIRD_PARTY_LICENSES.txt`・シェルの `descript.txt`・`surfaces.txt`・立ち絵の画像）が無いとき、または `descript.txt` の `homeurl` が Requirement 1 の置き場所を指さないときは、足りないものと違うものを全部示してから失敗する。
6. When `hello-novel.nar` ができる, the リリース CI shall Release を作る前に、nar を展開して `updates.txt` の全行と中身を照合し（hello-pasta.nar と同じ照合）、合わないときは Release を作らずに失敗する。
7. If `hello-novel.nar` が 7 MB（7,340,032 バイト）を超える, then the リリースの組み立て shall 大きさと上限を示して失敗する。上限は hello-pasta.nar と同じで、置き間違いや無圧縮のファイルを捕まえる歯止めである。
8. The リリースの組み立て shall hello-novel のフォルダに置いた生成物（`pasta.dll`・`THIRD_PARTY_LICENSES.txt`）を、git の変更として残さない。

### Requirement 3: Release に添える

**Objective:** As a 利用者, I want hello-novel.nar が Release の Assets にあること, so that ダウンロードのページから落として入れられる

#### Acceptance Criteria

1. When リリース CI が Release を作る, the リリース CI shall 配布物 9 つ（今の 8 つと `hello-novel.nar`）と詳しいリリースノートの、計 10 を添付する。
2. The リリース CI shall 10 の添付がそろってから Release を公開する。
3. When 公開済みの Release に 10 の添付がそろっている状態で再実行される, the リリース CI shall 添付を飛ばす。
4. If 公開済みの Release に `hello-novel.nar` だけが無い, then the リリース CI shall 他の添付が 1 つだけ無いときと同じ振る舞いをする。
5. The リリース CI のスクリプトのテスト shall 添付の名前の一覧に `hello-novel.nar` を含め、「`hello-novel.nar` だけが無い」場合を 1 つの項目として確かめる。
6. The `https://github.com/ekicyou/pasta/releases/latest/download/hello-novel.nar` shall 0.7.1 のリリースの後、最新の `hello-novel.nar` を返す。

### Requirement 4: 更新の置き場所を公開する

**Objective:** As a hello-novel を遊ぶ利用者, I want 置き場所に最新 Release の hello-novel の中身があること, so that SSP の更新で最新の見本になる

#### Acceptance Criteria

1. When マニュアル公開 CI が走る, the マニュアル公開 CI shall 最新 Release の `hello-novel.nar` を取り、展開して `updates.txt` と照合し、`https://ekicyou.github.io/pasta/hello-novel/` に置く。
2. The 置き場所の中身 shall 最新 Release の `hello-novel.nar` の中身そのものとし、`main` の辞書を重ねない。マニュアルの更新だけでは置き場所の中身は変わらない。
3. If 最新 Release の `hello-novel.nar` の照合が合わない, then the マニュアル公開 CI shall 合わないファイルと理由を 1 件 1 行で示し、マニュアルを公開せずに失敗する。PR とブランチの実行でも失敗する。
4. If 最新 Release の `hello-novel.nar` が取れない（添付されていないときも）, then the マニュアル公開 CI shall hello-pasta.nar が取れないときと同じく、マニュアルを公開せずに失敗する。PR とブランチの実行でも失敗する。無いときに置き場所だけを飛ばす分岐は作らない。
   - この spec を `main` に入れてから 0.7.1 のリリースまでは、最新 Release（v0.7.0）に `hello-novel.nar` が無いので失敗する。その間は公開済みのマニュアルが前のまま残り、利用者がまだ無い nar へのリンクを見ることはない。リリースの手順は `main` の CI を見ないので、リリースは止まらない。
5. When 0.7.1 のリリース CI がマニュアル公開 CI を起動する, the マニュアル公開 CI shall 同じ実行で、新しいマニュアルと hello-novel の置き場所を公開する。
6. When ブラウザが `https://ekicyou.github.io/pasta/hello-novel/` を開く, the 置き場所 shall 404 でなく、ここが hello-novel の更新の置き場所であることと、マニュアルのダウンロードのページ（hello-novel の節）と見本の章（`novel/sample.html`）へのリンクだけを載せた静的なページを返す。このページは `updates.txt` に載らず、照合の結果に影響しない。
7. The hello-pasta の置き場所 shall この spec の前と同じ中身と振る舞いのままとする。

### Requirement 5: リリースの後に置き場所を確かめる

**Objective:** As a 開発者, I want リリースの後、hello-novel の置き場所が Release の nar と同じになったことを CI が確かめて報告すること, so that 利用者の更新が壊れていないと分かる

リリース後の見比べを hello-novel にも広げ、報告の表に行を 1 つ足す（公開先は 8 つから 9 つになる）。マニュアル公開 CI の起動は 1 回のままで、見比べだけを置き場所ごとに行う。

#### Acceptance Criteria

1. When リリース CI がマニュアル公開 CI の公開を待ち終える, the リリース CI shall 実際の URL（`https://ekicyou.github.io/pasta/hello-novel/updates.txt`）を取り、その Release の `hello-novel.nar` の `updates.txt` と、hello-pasta と同じ見比べ方で比べる。
2. The リリース CI shall 結果を報告の表に hello-novel の置き場所の 1 行として、他の行と同じ書式（公開先・status・reason）で出す。
3. If hello-novel の置き場所の見比べが合わない、または取れない, then the リリース CI shall その行を `failed` にし、他の公開先（crates.io・Marketplace・GitHub Release・hello-pasta の置き場所）の status を変えない。
4. If 最新ではない Release のタグでリリース CI が再実行される, then the リリース CI shall hello-pasta の行と同じく hello-novel の行を `skipped`（理由: 最新ではないタグ）にする。

### Requirement 6: 写したゴーストへの注意

**Objective:** As a hello-novel を写して自分のノベルを始めた作者, I want `homeurl` を消し忘れたら pasta_check が知らせること, so that ネットワーク更新で自分のノベルが見本の中身に上書きされない

#### Acceptance Criteria

1. When `pasta_check validate`（と `release` の検査）が、`name` が `hello-novel` でない（`name` の行が無いときも）ゴーストの `descript.txt` で、`homeurl` が `https://ekicyou.github.io/pasta/hello-novel/` かその下を指しているのを見つける, the pasta_check shall `homeurl` の行を示して注意を出す。
2. The 注意の文 shall どの見本（hello-novel）の置き場所を指しているかと、`homeurl` の行を消すか自分の置き場所に直せばよいことを示す。
3. When ゴーストの `name` が `hello-novel` で、`homeurl` が hello-novel の置き場所を指している, the pasta_check shall 注意を出さない。
4. If ゴーストの `name` が `hello-pasta` で、`homeurl` が hello-novel の置き場所を指している（またはその逆）, then the pasta_check shall 注意を出す。
   - 注意を出さない名前は、指している置き場所の見本の名前だけとする。
5. The pasta_check shall URL の見比べ方（`http`/`https`・大文字小文字・末尾の `/` の違いを同じとみなし、`hello-novel-foo/` のような別のパスは指さないとみなす）と、`descript.txt` の読み方（BOM・改行・重複したキーは先の行が勝つ・読めないときは何も出さない）を、hello-pasta の注意と同じにする。
6. The pasta_check shall hello-pasta の置き場所への注意の振る舞いを変えない。
7. The pasta_check の注意 shall 注意であって誤りではなく、検査の結果を失敗にしない（hello-pasta の注意と同じ）。
8. The pasta_check shall hello-novel の置き場所への注意を、hello-pasta の注意（code `hello-pasta-homeurl`）とは別の種類（code `hello-novel-homeurl`）として出す。今の code は変えない。

### Requirement 7: リリース手順書と記述の数

**Objective:** As a リリースを実行するエージェントと開発者, I want 配布物と添付の数と名前が全部の手順書・スクリプト・記述でそろっていること, so that 添付の判定を読み違えない

#### Acceptance Criteria

1. The リリース手順書 shall 添付の判定を 10 の名前で行い、`あり（公開・添付 10/10）`・`下書き（添付 n/10）`・`添付不足（公開・添付 n/10）` で示す。
2. The リリース手順書 shall `hello-novel.nar` を持たない古い版の Release を添付不足と読み違えないよう、版ごとの添付の数の読み替え（0.4.1 以前は 3/10、0.4.2〜0.5.2 は 5/10、0.6.0〜0.6.2 は 8/10、0.6.3〜0.7.0 は 9/10、0.7.1 から 10/10）を載せる。
3. The リリース手順書 shall hello-novel の置き場所の行の読み方（`published`・`skipped`・`failed` と reason ごとの次の手）と、回復の手順（失敗した job の再実行、または `manual.yml` を `main` で手動実行）を、hello-pasta の行と同じ形で載せ、公開先の数（Requirement 5 で 8 つから 9 つ）を直す。
4. The `pasta-check` スキル・サンプルゴーストの `README.md`・`RELEASE.md`・steering（`tech.md`・`structure.md`・`roadmap.md`）shall 配布物を 9 つ、添付を 10 と書き、hello-novel を「配布物ではない」と書いた所を直す。
5. The リリースの組み立ての段の表示と説明 shall `hello-novel.nar` を作ることと、その大きさの上限（Requirement 2.7）を書く。

### Requirement 8: マニュアルの入れ方

**Objective:** As a hello-novel を遊びたい利用者, I want マニュアルどおりに nar を落としてドロップするだけで入れられること, so that hello-pasta と同じ手間で見本のノベルを遊べる

#### Acceptance Criteria

1. The マニュアルのダウンロードのページ shall 表に「見本のノベルを遊ぶ」の行と、`releases/latest/download/hello-novel.nar` へのリンクを持ち、hello-novel の節で、中身（`pasta.dll` とシェルを含む一式）・入れ方・ネットワーク更新に対応していることと、更新で辞書に手で入れた変更が消えることがあることを書く。
2. The マニュアルの `novel/sample.md` shall 入れ方を「ダウンロードのページから `hello-novel.nar` を落とし、SSP に出ているゴーストの上へドロップし、ゴーストを hello-novel に切り替える」手順にし、`Source code (zip)` を展開してフォルダを写す手順と、hello-novel が `.nar` で配られていないという台詞を消す。
3. The マニュアルの `novel/sample.md` の「写して始める」 shall 写したフォルダの `descript.txt` から `homeurl` の行を消すことと、消し忘れると `pasta_check validate` が注意を出すことを書く。
4. The マニュアルの検査の説明（`debug/validate.md`）shall `descript.txt` の検査が hello-pasta と hello-novel の両方の置き場所を見ることと、hello-novel の注意の意味と直し方を書く。
5. The マニュアル shall ダウンロードのページの新しいリンクが、リンクの検査（添付の名前の照合）を通る状態で公開される。
6. The マニュアルの文 shall hello-pasta の節と同じ書き方にそろえ、`craftmanurl` のページ（hello-novel の紹介のページ）へのリンクを作らない。
