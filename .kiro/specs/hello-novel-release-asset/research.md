# ギャップ分析: hello-novel-release-asset

> 実施: 2026-12-19（`2127543c` の上。最新の Release は v0.7.0）。入力は `requirements.md`（未承認のたたき台）・`brief.md`・steering。コードは変えていない。決定ではなく、選択肢と材料を出す。

## 1. 分析の要約

- **既にあるもの**: hello-pasta のネットワーク更新の作りが、ほぼそのまま使える。`ghost-site.mjs` は nar の名前を引数で受ける汎用の道具で、`--index` で入口のページも差し替えられる。`pasta_check release --copy` で hello-novel の nar を作り、SSP に入れて動くことは 2026-12-11 に手で確かめてある（5,536,004 バイト・35 個）。`.gitignore` には hello-novel の `pasta.dll`・`THIRD_PARTY_LICENSES.txt` の行が既にある。`link-check.mjs` は添付の名前を `release.yml` の `release/<名前>` の行から読むので、`release.yml` に 1 行足せば R8.5 は通る。
- **無いもの**: `release.ps1` の hello-novel の段、`release.yml` の中身の検査と照合の段、`github-release.ps1` の 10 個目の名前、`manual.yml` の hello-novel の段、hello-novel の入口のページ、`homeurl.rs` の 2 つ目の置き場所、報告の 9 行目。`publish-ghost-site.ps1` は nar の名前（`hello-pasta.nar`）と summary の見出しを決め打ちしている。
- **すぐ壊れるもの**: `crates/pasta_sample_ghost/tests/novel_static_test.rs` 168 行が「hello-novel の `descript.txt` に `homeurl` が無い」ことを確かめている。R1.1 を入れるとこのテストが落ちるので、同じ変更で逆にする。
- **未決の 4 問**: (a) `manual.yml` は、`hello-novel.nar` を添えた最初のリリースの前だと `curl -f` で必ず落ちる（v0.7.0 の添付に `hello-novel.nar` は無い。実測で 302→404）。(b) 7 MB の上限は「絵の置き間違いや無圧縮の絵を捕まえる歯止め」として置いた物で、hello-novel にも同じ理由が当てはまる。(c) `publish-ghost-site.ps1` を広げるなら、`manual.yml` の起動は 1 回にして見比べだけ 2 回にする形が無駄が少ない。(d) 注意の code はコマンドの出力にもエディタにも出ず、マニュアルの表にだけ出る。
- **規模とリスク**: 全体で **M（3〜7 日）**、リスクは **Low〜Medium**。形は前例どおりだが、触るファイルが約 25 あり、リリース CI の新しい道筋は本番のリリースでしか通らない。

## 2. 現状の調査

### 2.1 見本のフォルダとテスト

| 資産 | 事実 | この spec への含意 |
|------|------|-------------------|
| `ghosts/hello-novel/ghost/master/descript.txt` | `charset`・`type`・`name,hello-novel`・3 人の名前・`craftman`・`craftmanw`・`shiori,pasta.dll` の 9 行。`homeurl`・`craftmanurl` は無い | R1.1 は 1 行足すだけ |
| `ghosts/hello-novel/install.txt` | `charset,UTF-8`・`type,ghost`・`name,hello-novel`・`directory,hello-novel`・`accept,` | R2.4 は今のままで満たす |
| `ghosts/hello-novel/` の中身 | 追跡しているファイルは 31 個。`ghost/master/sound/` に ogg 3 つ（計 1,776,516 バイト）。シェルは `surface0`〜`8`・`10`〜`18`・`20` の 19 枚（hello-pasta の 18 枚と同じ物＋`surface20.png`）と `descript.txt`・`surfaces.txt` | R2.5 の「立ち絵の画像」は hello-pasta と枚数が違う（`surface20.png` がある） |
| `tests/novel_static_test.rs` 160〜185 行 | `assert!(!descript.contains("homeurl"))`。`name` が hello-pasta と違うことも確かめる。別のテストで `ghost/master/scripts` が無いことを確かめる | `homeurl` の検査を逆にする。`release.ps1` が hello-novel に `scripts/` を写してはいけない |
| `tests/novel_common/mod.rs` 48〜65 行 | テスト用の写しは `profile/` と `pasta.dll` を除く | フォルダに生成物を置く案でも、テストは今のまま動く |
| `.gitignore` 43〜44 行 | hello-novel の `pasta.dll`・`THIRD_PARTY_LICENSES.txt` は既に無視している（`scripts/` の行は無い） | フォルダに生成物を置く案なら R2.8 はほぼ満たす。置かない案ならこの 2 行は不要になる |

### 2.2 リリースの組み立て（`release.ps1`・`release.bat`）

- 8 段。段 2 が hello-pasta の `ghost/master/` に `pasta.dll`・`THIRD_PARTY_LICENSES.txt` を作り、`scripts/` を写す。段 4 が `pasta_check release` で `hello-pasta.nar` を作り、続けて `pasta-starter.nar` を作る（`release/pasta-starter-src/` に組み、DLL とライセンス表示は hello-pasta の `ghost/master/` から写す）。
- 段 8 の大きさの上限（`$NarMaxBytes = 7MB`）は `hello-pasta.nar` だけを見る。`pasta-starter.nar` には上限が無い。
- `-SkipSetup` では段 1〜2 を飛ばし、前の実行が hello-pasta に置いた DLL を使う。スターターも同じ DLL を使う。
- hello-novel の nar の作り方は 2026-12-11 の手の確かめで決まっている（`hello-novel-sample/manual-verification.md` 31 行）。`release/hello-novel-overlay/ghost/master/` に DLL とライセンス表示を置き、`pasta_check release --target …/hello-novel --release release/hello-novel --nar release/hello-novel.nar --copy release/hello-novel-overlay`。検査は誤り 0・注意 0、`updates.txt` は 33 行。この形なら hello-novel のフォルダに何も書かない。
- `release.bat` と冒頭のコメント・段の表示（`[n/8]`）・完了の表示に、作る物の一覧がある（R7.5）。

### 2.3 リリース CI（`release.yml` と補助スクリプト）

| 箇所 | 事実 | 含意 |
|------|------|------|
| build の「Verify release assets」 | `hello-pasta.nar` は決まったファイルが在ることだけを見る（`homeurl` は見ない）。`pasta-starter.nar` は中身の過不足と `homeurl` が無いことを見る。問題を全部 `::error::` で出してから落ちる | R2.5 の hello-novel の検査はこの段に足せる。`homeurl` の値の検査は hello-pasta に無い新しい物 |
| build の「Check hello-pasta.nar with ghost-site build」 | `ghost-site.mjs build` で照合する | R2.6 は同じ 1 行を hello-novel に足す |
| 「Upload release-assets」 | `release/<名前>` を 1 行 1 つで並べる | 1 行足すと `link-check.mjs` の添付の名前にも入る |
| `github-release.ps1` | 9 個の名前を 1 か所に持つ。数を書いたコメントと文言が 3 か所（71・89・103 行） | 名前を 1 つ足し、文言の数を直す |
| `release-scripts-test.ps1` | 「1 つだけ無い」の項目が 5 つ（10・11・13・14・29）。どれも残りの 8 個の名前を並べる | R3.5 は項目を 1 つ足し、既存 5 つの名前の並びにも `hello-novel.nar` を足す |
| job `publish-ghost-site` | 1 step で `publish-ghost-site.ps1` を呼ぶ。outputs は `status`・`reason` | (c) を参照 |
| `publish-ghost-site.ps1` | nar の名前（`hello-pasta.nar`）・summary の見出し「置き場所（hello-pasta）」・dry-run の表示が決め打ち。`homeurl` は `-DescriptPath` から読む | 広げるなら名前を引数にする |
| job `report` | `Row` 関数が `Prefix` 付きの outputs を読める（crates.io の 5 行で使用中）。置き場所の行は `$siteLabel` を使う | 9 行目は `Row` に 1 行足すだけで書ける |

### 2.4 マニュアル公開 CI（`manual.yml`）と `ghost-site`

- 「Fetch latest hello-pasta.nar」は `curl -fsSL --retry 3 --retry-all-errors` で `releases/latest/download/hello-pasta.nar` を取る。404 も他の失敗も同じく落ちる。「Build hello-pasta update site」が `ghost-site.mjs build --nar … --out book/book/hello-pasta --index book/tools/ghost-site/index.html` を呼ぶ。
- `manual.yml` の権限は `contents: read` だけ。`gh` は ubuntu のランナーにあるが、今の step は `GH_TOKEN` を渡していない。
- `ghost-site.mjs` は nar の名前に依らない。`buildSite` は nar に `index.html` があれば落ち、出力の一覧が nar＋`index.html` と一致することを確かめる。
- `index.html` は hello-pasta 専用の文（題名・紹介のページ `hello-pasta.html`・`download.html#サンプルゴースト`）。`ghost-site-test.mjs` は `INDEX` を 1 つの固定のパスで読み、ダウンロードのページへのリンクと、`<script>`・版の数字が無いことを確かめる。
- `link-check.mjs` は `book/src` と読者に届く文書だけを見る。`book/tools/ghost-site/*.html` の中のリンクと見出しは誰も確かめていない。

### 2.5 `pasta_check` の注意（`homeurl.rs`）

- `derived_homeurl_finding` は、`name` が `hello-pasta` なら URL を見ずに `None` を返す。その後で `homeurl` が hello-pasta の置き場所かその下を指すかを見る。
- このため今は「`name,hello-pasta` で hello-novel の置き場所を指す」も「`name,hello-novel` で hello-pasta の置き場所を指す」も注意が出ない。前者は R6.4 で注意を出す側に変わる。後者は今でも注意が出る（hello-novel は hello-pasta でないため）。
- 種類は `FindingKind::HelloPastaHomeurl`（kebab-case で `hello-pasta-homeurl`）。`report.rs` の `severity()` で注意に固定。文言は `msg::hello_pasta_homeurl()` で、hello-pasta の名前を文の中に持つ。
- 呼ぶのは `validate_cmd::check_master` だけで、`release` の検査もここを通る。エディタ（LSP・WASM）は呼ばない。
- code が見える場所: `book/src/debug/validate.md` の表だけ。同じ章の 107 行に「コマンドの出力には code は出ず、理由の文で見分ける」とある。テスト `every_kind_has_fixed_severity_and_code`（`tests/validate_report_test.rs`）が 46 個の code を固定している。
- 定数と `descript.txt` の一致は `constant_matches_hello_pasta_descript`（`include_str!`）が守る。

### 2.6 手順書・スキル・steering・マニュアル

| ファイル | 直す所 |
|---------|--------|
| `.claude/skills/release/scripts/release-state.ps1` 84〜87 行 | 名前の一覧と `n/9` の 3 か所 |
| `.claude/skills/release/procedure.md` | 152 行（古い版の読み替え。「`V_MAIN` が 0.6.2 以下」の条件も）、414・418・423・434・447・461・466〜467・488・525・593・599・649 行（公開先の数 8、`9/9`、置き場所の行の名前） |
| `.claude/skills/release/SKILL.md` 26 行 | 「8 つの公開先」 |
| `.claude/skills/release/scripts/ci-result.ps1` | 対象の job は名前で絞る。step は `Publish [^\t]*` で拾う。同じ job に `Publish hello-novel …` の step を足すなら変更は要らない。job を足すなら job の名前を足す |
| `.claude/skills/pasta-check/SKILL.md` 53・179 行 | 注意の説明と配布物の一覧 |
| `crates/pasta_sample_ghost/README.md` 46・79・83 行、`RELEASE.md` 6・15〜22・53〜77・120〜131・147 行 | 配布物の一覧と数、段の説明、置き場所の行の読み方と回復 |
| `.kiro/steering/tech.md` 218・222 行、`structure.md` 219・256・299 行、`roadmap.md` 43 行 | 数（8→9・9→10）と「配布物ではない」 |
| `book/src/download.md` | 表に 1 行と節を 1 つ。`talk.mjs` はこの章に台詞を置かせない（`NO_TALK_CHAPTERS`） |
| `book/src/novel/sample.md` | 「置く」の 4 手順と木、冒頭のアンソニーの台詞（5 行）とクローディアの返し（7 行）、「写して始める」 |
| `book/src/debug/validate.md` 103・107・235 行 | 検査の 11 番、code の説明、表の行 |
| `.github/workflows/release.yml` 3・100 行、`manual.yml` 冒頭のコメント | 数と作る物の一覧 |

`.claude/skills/` の下の編集は、分類器が止めることがある（`pasta-skills-release-asset` の前例と開発者の記録）。止まったら、入った分と残りを示して開発者に頼む段取りが要る。

### 2.7 外部の事実（2026-12-19 に確かめた）

- v0.7.0 の添付は 9 個。`hello-pasta.nar` は 3,828,201 バイト、`pasta.dll.zip` は 2,085,356 バイト。`hello-novel.nar` は無い。
- `https://github.com/ekicyou/pasta/releases/latest/download/hello-novel.nar` は 302 を返し、転送先が 404 になる（`curl -fL` なら失敗）。
- `https://ekicyou.github.io/pasta/hello-novel/` は 404。

## 3. 要件と資産の対応表

| 要件 | 使える資産 | ギャップ | 区分 |
|------|-----------|---------|------|
| 1.1〜1.2 `homeurl` の行 | `descript.txt` | 1 行足す。`novel_static_test.rs` を逆にする | Missing |
| 1.3 SSP の更新 | hello-pasta で実機の確認済みの仕組み | hello-novel の実機の確認は最初のリリースの後 | Unknown（本番でだけ確かめられる） |
| 1.4 3 か所の一致 | `include_str!` の一致テスト | Rust の定数とリリース CI の検査の値の置き方が決まっていない | Missing / 設計判断 |
| 2.1〜2.4 nar を作る | 段 4 のスターターの形、`--copy` の手の確認 | `release.ps1` の段 | Missing |
| 2.5 中身の検査 | 「Verify release assets」の hello-pasta・スターターの検査 | 決まったファイルの一覧（`surface20.png` を含む 19 枚）、`homeurl` の値の検査（hello-pasta には無い） | Missing |
| 2.6 照合 | 「Check hello-pasta.nar with ghost-site build」 | 1 step 足す | Missing |
| 2.7 7 MB | 段 8 | 対象を 2 つにする | Missing / 設計判断 (b) |
| 2.8 git の変更を残さない | `.gitignore` 43〜44 行、`--copy` の形 | 作り方で決まる | Constraint |
| 3.1〜3.5 添付 | `github-release.ps1`・`release-scripts-test.ps1` | 名前 1 つ、数の文言、テスト 1 項目と既存 5 項目の並び | Missing |
| 3.6 固定のリンク | GitHub の `latest/download` | 最初のリリースまで 404 | Constraint（時期） |
| 4.1〜4.3 置き場所 | `manual.yml` の hello-pasta の 2 step、`ghost-site.mjs` | 2 step 足す | Missing |
| 4.4〜4.5 無いときと取れないとき | なし | 「添付されていない」と「取れない」を分ける手段 | Missing / 設計判断 (a) |
| 4.6 入口のページ | `index.html`・`ghost-site-test.mjs` | hello-novel の HTML とテスト。中のリンクは誰も検査しない | Missing |
| 4.7 hello-pasta は変えない | — | hello-pasta の step を触らない形にする | Constraint |
| 5.1〜5.4 リリース後の見比べ | `publish-ghost-site.ps1`・`report` の `Row` | 名前の決め打ち、起動を 1 回にするか、outputs の名前 | Missing / 設計判断 (c) |
| 6.1〜6.7 注意 | `homeurl.rs` の純関数と正規化 | 置き場所を 2 つにし、名前の判定を置き場所ごとにする。code と文言 | Missing / 設計判断 (d) |
| 7.1〜7.2 手順書の数 | `release-state.ps1`・`procedure.md` | 10 の名前、版ごとの読み替え。境の版は、最初に添える版が決まるまで書けない | Missing / Unknown |
| 7.3 置き場所の行の読み方 | `procedure.md`・`RELEASE.md` の hello-pasta の行 | 行を 1 つ足し、F7・F8 の条件を 2 つの置き場所に広げる | Missing |
| 7.4〜7.5 記述 | 2.6 の表 | 数と「配布物ではない」 | Missing |
| 8.1〜8.6 マニュアル | `download.md` の hello-pasta の節 | 表の 1 行と節、`sample.md` の書き直し、`validate.md` | Missing |

## 4. 未決の 4 問への材料

### (a) 最初のリリースの前の `manual.yml`

**事実**

- `hello-pasta-network-update` の要件 4.4 は「nar が無ければ失敗」で、PR とブランチでも落とす。そのときは、`hello-pasta.nar` が前から Release にあったので、この道を通らなかった。最初の公開は `homeurl` の無い版の nar で、誰にも使われないので害が無いと判断している（同 spec の `research.md` 224 行）。
- hello-novel では、この spec が main に入ってから次のリリースまで、最新の Release に `hello-novel.nar` が無い。今の書き方のまま足すと、その間の `manual.yml` は main でも PR でも落ち、マニュアルが公開されない。この spec の PR 自身も `manual.yml` で落ちる。
- 最初のリリースの後は、`github-release.ps1` が 10 個そろってから公開するので、「最新の Release に `hello-novel.nar` が無い」状態は作られない。
- その間に `homeurl` を持つ hello-novel を入れた利用者はいない。置き場所が無くても、誰の更新も壊れない。

**選択肢**

| 案 | 内容 | 良い点 | 弱い点 |
|----|------|--------|--------|
| a1 | 最新の Release の添付の一覧を取り（`gh api repos/{repo}/releases/latest` に `GH_TOKEN` を渡す）、`hello-novel.nar` が無ければ `::notice::` を出して置き場所の 2 step を飛ばす。一覧が取れない・在るのに取れないときは落とす（R4.4〜4.5 の仮定どおり） | PR 1 本で入る。マニュアルの公開が止まらない。「無い」と「取れない」を分けられる | 最初のリリースの後は通らない分岐が残る。hello-pasta と書き方がずれる |
| a2 | `curl -f` のまま足し、この spec をリリースの直前に main へ入れる | hello-pasta と同じ書き方 | 入れてからリリースまでマニュアルの公開が止まる。この spec の PR の CI が落ちる。リリースが遅れると長く止まる |
| a3 | a1 の飛ばしを入れ、最初のリリースの後に消す（消す作業を brief か roadmap に書いて残す） | 最後は hello-pasta と同じ形になる | 後の作業が 1 つ増える。消し忘れの恐れ |
| a4 | 無いときは main のフォルダから置き場所を作る | 置き場所が先にできる | 「置き場所は最新 Release の nar そのまま」の方針（2026-11-21）に反する。採れない |

**補足**

- `curl -f` の終了コード 22 は、404 と 5xx を分けない。添付の一覧で見分ける方が確か。
- `gh api` に渡すトークンは `github.token`（`contents: read`）で足りる見込み。トークン無しの API はランナーの IP で回数の上限（1 時間 60 回）を共有するので避ける。

### (b) 7 MB の上限

**事実**

- 上限を決めたのは `hello-pasta-shell-art`（2026-10-10 の Q5）。理由は「切り詰めた予算ではなく、置き間違いや無圧縮の絵を捕まえる歯止め」。当時の nar は約 2.0 MB だった。
- `pasta-dll-multiarch` の調べでは、x64・arm64 の DLL を足すと 7 MB を超える（約 7.42 MiB）。その spec は配布を変えないと決めた（2026-12-08）ので、上限も 7 MB のまま残った。
- `hello-novel.nar` は 5,536,004 バイト（2026-12-11 の手作り）。7 MB まで 1,804,028 バイト（約 1.72 MiB）の余り。中身の大きな物は DLL・シェルの絵（約 1.75 MB）・ogg 3 つ（1,776,516 バイト）。
- 歯止めの理由は hello-novel にも当てはまる。ogg の代わりに無圧縮の wav を入れると、1 分の 44.1 kHz ステレオで約 10 MB になり、7 MB の上限で止まる。

**選択肢**

| 案 | 内容 | 弱い点 |
|----|------|--------|
| b1 | 同じ 7 MB（R2.7 の仮定） | 余りが約 1.7 MB。BGM を 2 曲足すと超えうる。そのときは上限を上げる判断が要る |
| b2 | hello-novel だけ別の上限（例 8 MB・10 MB） | 数の根拠を新しく決める必要がある |
| b3 | 上限を置かない（スターターと同じ） | 置き間違いを見逃す。歯止めの趣旨に合わない |

段 8 を 2 つの nar の繰り返しにすれば、b1 と b2 のどちらでも、表示とエラーの形は今のままにできる。

### (c) リリースの後の見比べ（`publish-ghost-site.ps1`）

**事実**

- スクリプトは 1 回の実行で「最新のタグの判定 → Release の nar を取る → `manual.yml` を起動して待つ → `verify-live`」を行う。nar の名前と summary の見出しは hello-pasta の決め打ち。
- `manual.yml` は 1 回の run で hello-pasta と hello-novel の両方の置き場所を作る。見比べだけを 2 回すれば足りる。
- `manual.yml` の concurrency（`pages`・待ちは 1 つ）では、続けて 2 回起動すると前の待ちが取り消される。スクリプトは `cancelled` を見比べへ進めてよいとしているので、壊れはしないが、Pages の公開が 2 回走る。
- `ci-result.ps1` は job `publish-ghost-site` の中の `Publish …` で始まる step を拾い、step ごとに `status=` の行を読む。1 つの step が 2 つの `status=` を書くと、どちらの置き場所の物か分からない。
- `report` の `Row` は `Prefix` で outputs を分けられる。

**選択肢**

| 案 | 内容 | 良い点 | 弱い点 |
|----|------|--------|--------|
| c1 | 同じ job に step を 2 つ。1 つ目は今のまま（起動・待ち・hello-pasta の見比べ）。2 つ目は起動しない形（例 `-NoDispatch`）で、hello-novel の nar を取って見比べるだけ。outputs は `hello_pasta_status`・`hello_novel_status` のように分ける | 起動は 1 回。`ci-result.ps1` は変えずに済む。step の名前で行が分かれる | 1 つ目の起動が失敗したとき、2 つ目をどうするか（走らせて `verify` で落とすか、`not-run` にするか）を決める必要がある |
| c2 | スクリプトに置き場所の一覧を渡し、1 step の中で 2 つを見比べる | step が 1 つ | `ci-result.ps1`・`procedure.md` の読み方が変わる。R5.3 の「他の行を変えない」を 1 つのスクリプトの中で守る必要がある |
| c3 | job を足し、それぞれが `manual.yml` を起動する | job ごとに独立 | 起動が 2 回。`ci-result.ps1` の job の一覧・`report` の `needs` も変わる |
| c4 | 見比べを hello-novel に広げない | 変更が小さい | R5（仮定 OQ-3）を落とすことになる。hello-novel の置き場所が壊れても気づくのは利用者 |

どの案でも、スクリプトの nar の名前と summary の見出しは引数にする必要がある（hello-novel 用に写したスクリプトを作る案は、ほぼ同じ 200 行を 2 つ持つことになる）。

### (d) `homeurl.rs` の code と、見本どうしの指し違い

**事実**

- code はコマンドの出力に出ず、この注意はエディタにも出ない。code が見えるのは `validate.md` の表だけ。文言は R6.2 で見本ごとに変わるので、関数は 2 つか、名前を引数にする形になる。
- 2 つの置き場所の URL（`…/pasta/hello-pasta/` と `…/pasta/hello-novel/`）は互いの前方一致にならない。1 つの `homeurl` が当たるのは多くても 1 つで、注意は多くても 1 件。
- 名前の判定は、今の「`name` が hello-pasta なら何も見ない」を、「当たった置き場所の見本の名前と同じなら出さない」に変える必要がある（R6.3・6.4）。こうすると、hello-pasta の置き場所への注意の振る舞いは変わらない（R6.6）。

**選択肢**

| 案 | 内容 | 良い点 | 弱い点 |
|----|------|--------|--------|
| d1 | 新しい code `hello-novel-homeurl` を足す（`FindingKind::HelloNovelHomeurl`・`msg::hello_novel_homeurl`） | 今の code を変えない。表の行が見本ごとに分かれ、読む人が意味を取り違えない | 種類が 47 になる。ほぼ同じ文言と行が 2 つになる |
| d2 | 同じ `hello-pasta-homeurl` のまま、文言だけ見本の名前で変える | 種類が増えない | code の名前と中身が合わない（hello-novel の注意に hello-pasta の名前が付く） |
| d3 | 両方を新しい 1 つの code（例 `sample-homeurl`）にまとめ、文言を見本の名前で変える | 種類は 46 のまま。名前と中身が合う | 今の code の名前が変わる。`validate.md` の表、テストの固定値、前の spec の記録との対応が変わる（code はマニュアルの表にしか出ないので、利用者への影響は小さい） |

**指し違い（R6.4）**: 案に依らず、置き場所ごとに「見本の名前」を持てば、`name,hello-pasta` で hello-novel の置き場所を指すと注意が出る。今は出ないので、hello-pasta から写して名前を変えないまま `homeurl` を hello-novel に書き換えた人だけが新しく注意を受ける。

## 5. 実装方式の選択肢

### 案 A: 既存の物を広げる（hello-pasta の道筋に hello-novel を並べる）

- `release.ps1` の段 4 にスターターと同じ形で hello-novel の nar を足す。`release.yml` の検査・照合・添付に 1 つずつ足す。`manual.yml` に 2 step。`homeurl.rs` は置き場所の表を持つ形にする。`publish-ghost-site.ps1` は名前を引数にする。
- 良い点: 新しいファイルは hello-novel の入口のページだけ。前例の形を保つ。
- 弱い点: `release.ps1` と `release.yml` の「Verify release assets」がさらに長くなる（今は 476 行と約 110 行）。

### 案 B: 新しい部品を作る

- 例: 見本の nar を作る処理を `release.ps1` から別のスクリプトに出し、hello-pasta と hello-novel の両方を同じ関数で作る。中身の検査も見本ごとの表から回す。
- 良い点: 見本が 3 つ目に増えたときに楽。
- 弱い点: hello-pasta の作り方（段 2 でフォルダに写す）と hello-novel の作り方（`--copy`）が違うので、共通にするには hello-pasta 側も変えることになり、R4.7・R6.6 の「hello-pasta は変えない」と範囲がぶつかる。今 3 つ目の予定は無い。

### 案 C: 混ぜる

- 組み立てと CI は案 A で並べ、繰り返しが目立つ所だけ小さく共通にする（段 8 の大きさの検査を nar の一覧の繰り返しにする、`publish-ghost-site.ps1` を名前の引数で 2 回使う、`homeurl.rs` を置き場所の表にする）。
- 良い点: 変更の量は案 A とほぼ同じで、同じ文の写しを減らせる。hello-pasta の振る舞いは変えない。
- 弱い点: どこまで共通にするかの線を設計で引く必要がある。

### 組み立ての細かい選択肢（R2.1・2.3・2.8）

| 案 | 内容 | 良い点 | 弱い点 |
|----|------|--------|--------|
| N1 | `release/hello-novel-overlay/ghost/master/` に DLL とライセンス表示を置き、`--copy` で重ねる（2026-12-11 の手の確認と同じ） | hello-novel のフォルダに何も書かない。R2.8 を作りで満たす。`scripts/` が入る心配が無い | `.gitignore` の hello-novel の 2 行は要らなくなる（残しても害は無い） |
| N2 | 段 2 で hello-pasta と同じく hello-novel の `ghost/master/` に写す（`scripts/` は写さない） | hello-pasta と同じ形 | `-SkipSetup` で前の DLL が残る。`scripts/` を写さない分岐が要る |
| N3 | スターターと同じく `release/hello-novel-src/` に全部を写して組む | スターターと同じ形 | 写す量が多い（約 3.5 MB）。N1 で足りる |

DLL とライセンス表示の元は、スターターと同じく hello-pasta の `ghost/master/` にすれば R2.3（同じ物）が作りで満たされ、`-SkipSetup` でも動く。

## 6. 複雑さとリスク

- **規模: M（3〜7 日）**。新しい仕組みは無く、前例の形を並べる作業。ただし触るファイルが約 25（スクリプト 6・ワークフロー 2・Rust 3・テスト 4・手順書とスキル 5・steering 3・マニュアル 3・README 類 2）あり、数の書き換えが散らばる。
- **リスク: Low〜Medium**。
  - リリース CI の新しい道筋（添付 10・2 つ目の照合・見比べ）は、本番のリリースでしか全部は通らない。`-DryRun` と自己テストで届く所まで確かめる前例（`hello-pasta-network-update` のリハーサル）がある。
  - (a) を a1 にすると、飛ばす分岐は最初のリリースの前にしか通らない。逆に、最初のリリースの後に置き場所を作る道は、本番のリリースまで通らない。
  - `.claude/skills/` の下の編集（`release`・`pasta-check`）は分類器に止められることがある。
  - SSP での実際の更新（R1.3）は、hello-pasta で確かめた仕組みと同じだが、hello-novel の nar で確かめられるのは最初のリリースの後になる。

## 7. Research Needed（設計へ持ち越す）

1. `manual.yml` の step から `gh api repos/{repo}/releases/latest` を `github.token`（`contents: read`）で呼べることを、ブランチの手動実行で確かめる（案 a1 を採るとき）。
2. いまの main から作った `hello-novel.nar` の大きさ（2026-12-11 の後に `appearance-in-rust` で DLL が変わった。v0.7.0 の `pasta.dll.zip` は 2,085,356 バイト）。上限との余りを数え直す。
3. `publish-ghost-site.ps1` を起動しない形で呼ぶとき、古いタグの判定（`stale-tag`）を 2 つ目の step でも同じに出せるか。1 つ目の step の結果（起動の失敗）を 2 つ目へどう渡すか。
4. hello-novel の入口のページのリンク先の見出し（`download.md` の hello-novel の節の名前で決まる）。`link-check.mjs` はこのページを見ないので、設計で確かめ方を決める（`ghost-site-test.mjs` で見出しの名前を照らすなど）。
5. `procedure.md` 152 行の読み替えの境の版。最初に `hello-novel.nar` を添える版が決まらないと「0.6.3〜X は 9/10」の X が書けない。次の版を 0.7.1 と置くなら X は 0.7.0。

## 8. 設計判断の項目（要件ディスカッションの材料）

1. **最初のリリースの前の `manual.yml`**（(a)）: a1（無ければ飛ばす・取れなければ落とす）、a2（落とすまま・リリースの直前に入れる）、a3（a1 を入れて後で消す）。材料は 4 (a)。
2. **「添付されていない」の見分け方**: 添付の一覧（`gh api`・トークンあり）で見るか、`curl` の HTTP の状態で見るか。項目 1 で a1 か a3 を選ぶときだけ要る。
3. **大きさの上限**（(b)）: 同じ 7 MB か、hello-novel だけ別の数か。材料は 4 (b)。
4. **nar の組み立て方**: N1（`--copy` で重ねる）・N2（フォルダに写す）・N3（全部を写して組む）。DLL の元を hello-pasta の `ghost/master/` にするか。`.gitignore` の hello-novel の 2 行を残すか消すか。
5. **`release.ps1` の段の数**: 段 4 の中に足して 8 段のままにするか、段を足すか。README・RELEASE.md の「8 段」の書き方が変わる。
6. **リリース後の見比べの形**（(c)）: c1（同じ job に 2 step・起動は 1 回）・c2（1 step で 2 つ）・c3（job を足す）・c4（広げない）。c1 なら、1 つ目の起動が失敗したときの 2 つ目の行の扱いも決める。
7. **注意の code**（(d)）: d1（`hello-novel-homeurl` を足す）・d2（同じ code で文言だけ変える）・d3（1 つの新しい code にまとめる）。
8. **3 か所目の値（R1.4・2.5）**: リリース CI の `homeurl` の検査の期待値を、`release.yml` に書くか、リポジトリの `descript.txt` から読むか。書くなら、Rust の定数か `descript.txt` と照らすテストをどこに置くか。読むなら「3 か所の一致」の 3 か所目は作りで同じになる（検査が見つけるのは nar の作り間違いだけ）。
9. **hello-pasta.nar にも同じ `homeurl` の検査を足すか**: R2.5 は hello-novel だけ。hello-pasta.nar の検査には今 `homeurl` が無い。足すと R4.7 の範囲（hello-pasta の振る舞いを変えない）との関係を決める必要がある。
10. **R2.5 の決まったファイルの一覧**: シェルの絵は hello-novel の 19 枚（`surface20.png` を含む）。`pasta.toml`・`dic/` の 4 枚・`sound/` の 3 つを一覧に入れるか（hello-pasta の検査は辞書を見ていない）。
11. **入口のページ**: ファイルの名前（例 `book/tools/ghost-site/hello-novel.html`）と、`ghost-site-test.mjs` で 2 つのページを同じ項目で確かめる形。
12. **main へ入れる時期**: 入れてから次のリリースまで、マニュアルのダウンロードのリンク（`latest/download/hello-novel.nar`）と `novel/sample.md` の入れ方は、無い nar を指す。前例の `manual-reader-first` は「リリースの直前に入れる」とした。同じにするか、次のリリース（0.7.1 など）をこの spec のすぐ後に切るか。
13. **手順書の版の境**（R7.2）: 「0.6.3 から `hello-novel.nar` を添える前の版までは 9/10」の終わりの版の書き方（項目 12 と連動）。`procedure.md` 152 行の「`V_MAIN` が 0.6.2 以下」の条件も同じ境で直す。
14. **`procedure.md` の F7・F8 の条件**: 「`failed` が GitHub Pages hello-pasta だけ」を「置き場所の行だけ」に広げる。2 つの置き場所の片方だけが落ちたときの次の手を、行ごとに分けて書くか、まとめて書くか。

## 9. 設計フェーズへの推奨（情報として）

- 全体は案 C（案 A で並べ、繰り返しの目立つ 3 か所だけ小さく共通にする）が、変更の量と hello-pasta を変えない約束の両方に合う。
- 組み立ては N1（手で確かめ済みの形）にすると、R2.8 とテストの「`scripts/` が無い」を作りで満たせる。
- (a) は、利用者が困らないことと PR 1 本で入ることから、a1 か a3 が有力。どちらでも「取れない」は落とす。
- (c) は c1 が、起動の回数と `ci-result.ps1` を変えない点で有力。
- (d) は d1 が、今の code を変えずに表の意味を分けられる点で無難。d3 は名前の正しさを取る代わりに今の code を変える。
- 設計の早い段で、Research Needed の 1（`gh api` の権限）と 2（今の nar の大きさ）を確かめる。

## 10. 要件の議論で決まったこと（2026-12-19）

- 版は 0.7.1。spec の完了の後すぐ `/release 0.7.1` を出す。0.7.0 のタグの組み直しは採らない（`pasta_check` を変えるので、crates.io の 0.7.0 と中身が食い違う）。
- 項目 1・2・12・13: (a) は a2 の形（hello-pasta と同じく、取れなければ失敗）。飛ばす分岐も `gh api` も作らない。`main` に入れてから 0.7.1 までは `manual.yml` が失敗し、公開済みのマニュアルが前のまま残る。0.7.1 のリリース CI の起動で、マニュアルと置き場所が同時に公開される。読み替えは「0.6.3〜0.7.0 は 9/10」。Research Needed の 1 は不要になった。
- 項目 3: 7 MB（b1）。
- 項目 6: 見比べを広げる（形は設計で決める。c1 が有力）。
- 項目 7: d1（`hello-novel-homeurl` を足す）。
- 項目 9: 足さない（範囲の外）。
- R6.4: 見本どうしの指し違いにも注意を出す。

## 11. 設計の調べ（2026-12-19）

### 11.1 要約

- **調べの種類**: 既存の仕組みを広げる（Extension）。軽い調べ（`design-discovery-light`）を、ギャップ分析の後の差分だけについて行った。外部の新しい依存は無い。
- **使ったガイド**: `kiro-spec-design` の `design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`、文書の書き方は `japanese-writing`。
- **分かったこと**:
  - 今の main から作った `hello-novel.nar` は 35 個・5,597,153 バイト。7 MB まで約 1.66 MiB 余る（Research Needed 2 は解決）。
  - `ci-result.ps1` は job `publish-ghost-site` の `Publish ` で始まる step を拾うので、step を足しても変えずに済む。
  - `validate.md`・`download.md`・`novel/sample.md` は `gen-skill-refs.mjs` の生成元に入っていない。マニュアルを直してもスキルの references は作り直さなくてよい。

### 11.2 調べたこと

#### hello-novel.nar の大きさ（Research Needed 2）

- **きっかけ**: 2026-12-11 の後に DLL が変わった。7 MB の上限（決定 b1）との余りを数え直す。
- **やり方**: スクラッチのフォルダを `CARGO_TARGET_DIR` にして、`cargo build --release --target i686-pc-windows-msvc -p pasta_shiori` と `cargo build --release --target x86_64-pc-windows-msvc -p pasta_check` を作った。`cargo about generate` のライセンス表示と DLL を重ね書きのフォルダに置き、`pasta_check release --target crates/pasta_sample_ghost/ghosts/hello-novel --release <スクラッチ> --nar <スクラッチ> --copy <スクラッチの重ね書き>` を走らせた。リポジトリの作業ツリーは変わらなかった（`git status` で確かめた）。
- **結果**: 検査は通り、`updates.txt` は 33 行。nar は 35 個・5,597,153 バイト（`pasta.dll` は 3,999,232 バイト、ライセンス表示は 110,118 バイト）。nar の中に `updates.txt` と `ghost/master/updates.txt` の 2 つがある（hello-pasta.nar と同じ）。`descript.txt` に `homeurl` の 1 行を足しても、大きさはほぼ変わらない。
- **含意**: 7 MB の上限で足りる。BGM を足すと超えうる、というギャップ分析の見立ては変わらない。

#### リリース後の見比べ（Research Needed 3）

- **きっかけ**: `manual.yml` の起動を 1 回にしたまま、hello-novel の見比べを別の行にしたい。
- **調べた所**: `publish-ghost-site.ps1`（187 行）、`release.yml` の job `publish-ghost-site` と `report`、`.claude/skills/release/scripts/ci-result.ps1`。
- **分かったこと**: スクリプトの (1) 最新のタグの判定は起動に依らない。(3) 起動と (4) 待ちを飛ばせば、同じスクリプトで「判定・nar の取得・見比べ」だけができる。古いタグの判定は 2 つ目の step でも自分で行えるので、1 つ目の結果を渡さなくても `stale-tag` が出る。`report` の `Row` は接頭辞付きの outputs を読める。
- **含意**: 引数 `-NarName`・`-SiteName`・`-NoDispatch` を足し、既定値で今と同じにする（案 c1）。1 つ目の step が起動・待ちで失敗したときに 2 つ目を走らせるかは、設計の議論へ渡す（未決 1）。

#### 入口のページのリンク先（Research Needed 4）

- **調べた所**: `book/tools/ghost-site/index.html`・`ghost-site-test.mjs`・`book/src/download.md`。
- **分かったこと**: 今の `index.html` は `download.html#サンプルゴースト` を指すが、見出しがあることは誰も確かめていない。`ghost-site-test.mjs` は `INDEX` を 1 つの固定のパスで読む。
- **含意**: 入口のページの項目を 2 つのページで回し、`download.html#<見出し>` の見出しが `download.md` の `## <見出し>` の行にあることを確かめる。

#### その他

- Research Needed 1（`gh api` の権限）は 10 章の決定（a2）で不要になった。Research Needed 5（読み替えの境の版）は 10 章の決定で「0.6.3〜0.7.0 は 9/10」に決まった。
- job `publish-ghost-site` の `timeout-minutes` は 60。hello-novel の見比べ（最大 15 分）を足すと、最悪の場合（run の待ち 30 分＋見比べ 15 分×2）で 60 分に届く。80 分にする。
- `FindingKind` を網羅して match しているのは `pasta_check` の中だけ（`report.rs` の `severity()` と `validate_report_test.rs`）。`pasta_lsp` は `Syntax` だけを使う。

### 11.3 作りの案の比べ

| 案 | 内容 | 良い点 | 弱い点 | 判断 |
|----|------|--------|--------|------|
| A | hello-pasta の道筋に hello-novel を写して並べる | 前例どおり | `publish-ghost-site.ps1` がほぼ同じ 2 本になる。段 8 と `homeurl.rs` も写しになる | 採らない |
| B | 見本の nar の組み立てと検査を共通の部品にする | 3 つ目の見本で楽 | hello-pasta の作り方（段 2 で写す）も変えることになり、「hello-pasta を変えない」とぶつかる。3 つ目の予定は無い | 採らない |
| C | 並べたうえで、段 8・`publish-ghost-site.ps1`・`homeurl.rs` の 3 か所だけ共通にする | 写しが無く、hello-pasta の振る舞いは既定値で今のまま | 共通にした 3 か所は hello-pasta の確かめ（既存のテスト）も通す必要がある | 採る |

### 11.4 設計の決定

#### 決定: hello-novel.nar は重ね書きで作る（N1）

- **きっかけ**: R2.3・R2.8。
- **比べた案**: N1 `--copy` で重ねる／N2 hello-novel のフォルダに写す／N3 全部を写して組む。
- **選んだ形**: `release/hello-novel-overlay/ghost/master/` に hello-pasta の `ghost/master/` から DLL とライセンス表示を写し、`pasta_check release --copy` で重ねる。段の数は 8 のまま、段 4 に足す。
- **理由**: 2026-12-11 に手で確かめた形で、hello-novel のフォルダに何も書かない（R2.8 と `scripts/` が無いことを作りで満たす）。DLL の元がスターターと同じで、`-SkipSetup` でも動く。
- **その後**: `.gitignore` の hello-novel の 2 行は残す（開発者が手でフォルダに DLL を置いて試すときの誤ったコミットを防ぐ）。

#### 決定: リリース CI の `homeurl` の期待値はリポジトリの `descript.txt` から読む

- **きっかけ**: R1.4・R2.5（ギャップ分析 8 章の項目 8）。
- **比べた案**: `release.yml` に URL を書き、別のテストで照らす／リポジトリの `descript.txt` から読む。
- **選んだ形**: 読む。nar の `descript.txt` の値と、タグのコミットの `descript.txt` の値を比べる。
- **理由**: `publish-ghost-site.ps1` も `homeurl` を `descript.txt` から読んでいる（今の作りと同じ）。3 か所目は作りで同じ値になり、`descript.txt` と `pasta_check` の定数のずれは gate の一致テストが止める。`release.yml` を読むテストを新しく作らずに済む。
- **弱い点**: CI の検査が見つけるのは nar の作り間違い（古い `descript.txt` が入った等）だけになる。URL 自体の誤りは一致テストに任せる。

#### 決定: 見比べは同じ job の step 2 つ・起動は 1 回（c1）

- **選んだ形**: `publish-ghost-site.ps1` に `-NarName`・`-SiteName`・`-NoDispatch` を足す。hello-pasta の step は今の呼び方のまま。hello-novel の step は `-NoDispatch` で見比べだけを行い、集約の step で `hello_novel_status`・`hello_novel_reason` を outputs に書く。`report` に 1 行足す。
- **理由**: 起動は 1 回で済み、`ci-result.ps1` は変えなくてよい。step と outputs が分かれるので、片方の失敗が他方の行を変えない（R5.3）。
- **未決**: 1 つ目の step が起動・待ちで失敗したときの 2 つ目の扱い（design.md の未決 1）。

#### 決定: 注意は見本の置き場所の表で出す（d1）

- **選んだ形**: `homeurl.rs` に（見本の名前・URL・種類・文言）の表を持ち、当たった行の見本の名前と `name` が同じなら出さない。種類 `HelloNovelHomeurl`（`hello-novel-homeurl`）を足す。関数の署名は変えない。
- **理由**: hello-pasta の行の結果は今と同じで（R6.6）、指し違いにも注意が出る（R6.4）。見比べ方と読み方を 2 つの行で共有できる（R6.5）。

#### 決定: 入口のページは見本ごとに 1 枚

- **選んだ形**: `book/tools/ghost-site/hello-novel.html` を足し、`index.html` は変えない。`ghost-site-test.mjs` で 2 枚を同じ項目で確かめ、リンク先の見出しが `download.md` にあることも確かめる。
- **理由**: `ghost-site.mjs build --index` が入口のファイルを受けるので、道具は変えずに済む。

### 11.5 合成の結果

- **一般化**: 「見本の置き場所」を (名前・URL・nar の名前) の組として扱う。`homeurl.rs` の表、`publish-ghost-site.ps1` の引数、段 8 の繰り返しが同じ組を使う。作りは今の 2 つの見本だけに絞り、設定ファイルや見本の一覧の共通の置き場は作らない。
- **作るか使うか**: 新しい道具・依存は無い。`pasta_check release --copy`・`ghost-site.mjs`・`gh`・GitHub の `latest/download` をそのまま使う。
- **省いた物**: `manual.yml` の「無ければ飛ばす」分岐と `gh api`（10 章の決定）。hello-pasta.nar への `homeurl` の検査（範囲の外）。見本の nar の組み立ての共通の部品（案 B）。`.gitignore` の行の削除。

### 11.6 リスクと手当て

- リリース CI の新しい道筋は 0.7.1 の本番でだけ全部が通る — 自己テスト（偽の gh・node）と、手元の `release.ps1`・`-DryRun` で届く所まで確かめる。
- `main` に入れてから 0.7.1 までマニュアルが公開されない（決定 a2） — 間を空けずに `/release 0.7.1` を出す。
- `.claude/skills/` の下の編集が分類器に止められる — 入った分と残りを示して開発者に頼む。
- 数の書き換えの漏れ — 実装の終わりに `git grep` で数と名前の残りを探す（design.md の DocCounts）。

## 12. 設計の議論で決まったこと（2026-12-19）

- hello-novel の見比べの step は、`manual.yml` の run が完了したとき（hello-pasta の行が `published`、または `failed` で reason が `verify`・`publish`）だけ走らせる。走らなければ hello-pasta の status と reason を写す。YAML だけで直し、スクリプトに引数を足さない。検証の指摘 1（15 分待った末に reason が `verify` になり、手順書の道を読み違える）への対処。
- ダウンロードのページの節の名前は「見本のノベル」。
- `novel/sample.md` の冒頭の台詞は、設計の仮定の文のとおり。
- 検証の指摘 2（自己テストの偽の gh が `--pattern` を見ない）は自明な修正として設計に足した。
