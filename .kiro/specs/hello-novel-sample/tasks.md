# 実装計画

- 実装は、すべて開発者の Windows の機械で行う（SSP 2.9.34 以降・fal.ai・音の素材・`pasta_check release` が手元にある）。SSP を起動して確かめる所は、早い段の確かめ（2.4）と最後の通し（5.1）と配布の確かめ（5.2）をタスクにした。ほかのタスクの中でも、役に立つ時は SSP で軽く確かめてよい（結果は `manual-verification.md` に 1 行足す）。
- 素材（1.3・1.4）は早い順に置いた。音のファイルと、物語の表情と掛け合いのコツは、そのタスクで開発者に選んでもらうか確かめてもらう。
- `.claude/skills/pasta-ghost-authoring/` の書き換え（4.8）は、その段で開発者の許可を取る。
- 触らない物: ルートの `Cargo.toml`・`Cargo.lock`、`release.ps1`・`release.yml`、`crates/pasta_sample_ghost/tests/common/mod.rs`、hello-pasta の辞書・シェル・テスト・入門の章、`book/src/grammar/call-jump.md`、エンジン（Rust と Lua の源）。ただし 2.7 の 2 件は、開発者の決定（2026-12-11）でこの spec のエンジンの直しとする。見本の実機で見つけたエンジンの不具合は、ゴーストの側の Lua でよけず、pasta の側で吸収する。
- 関門: 辞書を変えたタスクは、同じ変更で `pasta_check validate` を見本に当て、誤りを出さない（誤り 0・注意 0 は 3.6 のテストで固める）。4 以降に辞書を変えたら、同じ変更で部の作例を直し `node book/tools/novel-check.mjs` を通す。テストの後に辞書を変えたら、同じ変更でテストの期待を直す。
- 4.8 で references を生成した後は、部の章を変える変更はどれも、同じ変更で `node book/tools/gen-skill-refs.mjs` を走らせて references を作り直す（`.claude/skills/pasta-ghost-authoring/` を書き換えるので、4.8 と同じく開発者の許可を取る）。辞書を直して作例を直した時も同じ。
- steering の `roadmap.md`・`structure.md` の直しは、完了の時（`kiro-complete`）に行う。この計画に入れない。

- [x] 1. 土台: 見本のゴーストの骨組みと素材
- [x] 1.1 hello-novel のゴーストの定義と設定を置き、クレートの説明に 2 つ目の見本を足す
  - `ghosts/hello-novel/` に `install.txt`（hello-pasta と同じ形の 5 行: `charset,UTF-8`・`type,ghost`・`name,hello-novel`・`directory,hello-novel`・`accept,`。1 行目の `charset,UTF-8` は `pasta_check release` の段 5 が求める）と `ghost/master/descript.txt`（`charset,UTF-8`・`type,ghost`・`name,hello-novel`・`sakura.name,女の子`・`kero.name,男の子`・`char2.name,メニュー`・`craftman` の 3 行・`shiori,pasta.dll`）を置く。`homeurl`・`craftmanurl` は書かない
  - `pasta.toml` は hello-pasta の `[loader]`・`[logging]`・`[talk]`・`[persistence]`・`[debug]` を写し、`[scene] match = "exact"` とアクター 3 人のスポット（女の子 0・男の子 1・メニュー 2）を書く。`[ghost]` と `scripts/` は作らない
  - `.gitignore` に hello-novel の `ghost/master/pasta.dll`・`THIRD_PARTY_LICENSES.txt` の 2 行を足す
  - クレートの `README.md` に 2 つ目の見本の段落、`src/lib.rs` の `//!` に 1 行を足し、`Cargo.toml` の `description` を 2 つの見本を言う字にする（依存は変えない）
  - 完了の状態: `cargo build -p pasta_sample_ghost` が通り、`Cargo.lock` とルートの `Cargo.toml` と hello-pasta の側に差分が無い。`install.txt` の 1 行目が `charset,UTF-8` で、`descript.txt` に `homeurl` が無く、ゴースト・フォルダの名前が `hello-novel` である
  - _Dispatch: mechanical — 設計が定義の行と toml の形を与える_
  - _Requirements: 1.1, 1.2, 1.3, 1.5, 13.1_

- [x] 1.2 (P) 立ち絵を写してシェルを組み、素材の記録を新設する
  - hello-pasta の `surface0〜8.png`・`surface10〜18.png` を、別のファイルとしてバイトごと写す（共有もリンクもしない）
  - シェルの `descript.txt` は hello-pasta の写しに `char2.seriko.defaultsurface,20` を足す。右クリックのメニューの設定（`sakura.popupmenu.*` など）は書かない
  - `surfaces.txt` は 0〜8・10〜18 の写し（`Face`・`Head`・`Body` の当たり判定）と、サーフェス 20（`surface20.png` 1 枚・ボタンの全体に当たり判定 `Menu`）を書く。絵は 1.3 で置く
  - 素材の記録 `art/hello-novel/README.md` を、1 素材 1 行の表（ファイルのパス・作り方か入手先・利用条件・写しの元）で新設し、写した 18 枚の行（写しの元は hello-pasta の `art/README.md`）を書く。ボタンと音の行は 1.3・1.4 が足す
  - 完了の状態: 写した 18 枚が hello-pasta の同じ番号の絵と sha256 で一致し、hello-pasta の `shell/master/` に差分が無い。記録の表に 18 行ある
  - _Boundary: ShellAssets, AssetRecord_
  - _Dispatch: mechanical — 写しと、今の surfaces.txt の形に 1 定義を足す_
  - _Requirements: 1.4, 11.4, 15.1, 15.3, 15.4_

- [x] 1.3 メニューのボタンの絵を作って置く
  - fal.ai で、`hello-pasta-shell-art` の前例の手順（モデルの選び方・指示文・request_id・費用の控え）でボタンの絵を作る
  - 透過 PNG の `surface20.png` として置き、`surfaces.txt` の `Menu` の矩形を絵の大きさに合わせる
  - 記録に、サービスとモデル・指示文・request_id・費用・利用条件の行を足す。利用条件が再配布か、作者が写して使うことを許さなければ、使わずに作り直す
  - SSP で、3 つ目の窓にボタンが出るかを軽く覗いてよい（正式な確かめは 2.4）
  - 完了の状態: `surface20.png` が読める透過 PNG で、`Menu` の矩形が絵の中に収まる。記録にボタンの行がある
  - _Dispatch: standard — 前例の手順で絵を作り、当たり判定を合わせる_
  - _Requirements: 11.1, 15.1, 15.3, 15.4, 15.5_

- [x] 1.4 曲 2 つと効果音 1 つを置き、記録する
  - 開発者に、CC0 か自作の音を選んでもらう。再配布か、作者が写して使うことを許さない物は入れない
  - `.ogg`（Ogg Vorbis）に揃え、曲は短いループにする。`ghost/master/sound/` に `day.ogg`（昼の曲）・`dusk.ogg`（夕方の曲）・`key.ogg`（効果音）を置く。合計 3 MiB（3,145,728 バイト）まで
  - 記録に、ファイルごとの入手先（出典の URL と確かめた日）か作り方と、利用条件を足す
  - 完了の状態: 3 つのファイルが頭の 4 バイト `OggS` で始まり、合計 3 MiB 以下。記録に 3 行ある
  - _Dispatch: mechanical — 開発者が選んだ音を形を揃えて置き、記録する_
  - _Requirements: 4.1, 4.2, 15.2, 15.3, 15.4, 15.5_

- [ ] 2. 見本の辞書
- [x] 2.1 (P) アクター辞書に表情とパラレルの印の単語を書く
  - 女の子（サーフェス 0〜8）・男の子（10〜18）の表情の単語を、hello-pasta の `03-face.pasta` と同じ名前と番号で書く
  - パラレルの印の単語を 1 つ持つ（例 `＠びくっ：\![parallel,1]\s[3]\_w[300]`）。メニューのアクターの単語は置かない
  - 完了の状態: `dic/01-actors.pasta` があり、`pasta_check validate` がこのファイルに誤りを出さない
  - _Boundary: ActorDic_
  - _Dispatch: mechanical — hello-pasta の表情の単語を写し、1 語足す_
  - _Requirements: 3.5, 4.3_

- [x] 2.2 物語を書く（演劇の走り方・柱・ト書き・選択肢・待つ場面・結末・あとがき）
  - ファイル属性の行は `＆再生モード：演劇` の 1 行だけ。作者の `\x`・背景のアクター・`！舞台`・`！転換`・Lua のブロックを書かない
  - 物語の筋の契約の表どおりに、`＊放課後`・`＊鍵さがし`・`＊廊下`・`＊結末`（`＆優先：１　＆＄＊スロット好感度≧２`）と条件の無い `＊結末`・`＊あとがき`（`＆再生モード：トーク　＆曲：なし`、字のある行）・ト書きの束 `＊消えて現れる`（引数つきで呼ぶ）を書く。場面の移り目は最後の行の `＞`
  - 曲を鳴らすグローバルシーン全部に `＆曲：sound/…` と `＆表題` を書き、章の頭に `＞スロット保存（「自動保存」）` を書く。曲は `＊廊下` で替わる
  - ト書き: `！効果音（sound/key.ogg）`・`！待つ（５００）`・`！クリック待ち（２０００）`・引数なしの `！クリック待ち`・束の中の `！透明度` を 1 回以上使う。`＠びくっ` を 1 回以上使い、字の無い行はパラレルの印の単語の行だけにする
  - 待つ場面: 当たり判定の条件付きのローカル `・OnMouseClick`（`＄ｒ３`・`＄ｒ４`（`Face`・`Head`・`Body`）・`＄ｒ５＝０`）を 4〜6 個置く。外れは `＞鍵さがし`、当たりは `＞廊下`。条件の無い `・OnMouseClick` は置かない。最後の 1 本は、二人を押して聞くよう促す台詞にする
  - 選択肢 1（`・手伝う` で好感度＋1）、選択肢 2 と `！select（１００００、迷う）`（`・お礼` の条件 `＆＄＊スロット好感度≧１`）。好感度を上げるのは選択肢だけ。結末で `＄＊見た結末Ａ`・`＄＊見た結末Ｂ` を 1 にする
  - 台詞は筋に要る所だけにする。表情と掛け合いのコツに当たる書き方は、開発者に確かめた物だけを書く。1 周が、選ぶ時間を含めて数分で読み終わる長さにする
  - 完了の状態: `dic/10-story.pasta` に表の 7 つのシーンがあり、`\x`・`！舞台`・`！転換`・Lua のブロックが無い。`pasta_check validate` がこのファイルに誤りを出さない
  - _Dispatch: standard — 筋の契約の表から台本と分岐を書き起こす_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 3.5, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 5.1, 5.2, 5.3, 5.4, 5.5, 5.7, 6.1, 6.2, 6.4, 6.5, 6.6, 7.1, 7.2, 7.4, 14.1_

- [x] 2.3 (P) システム画面の起動・タイトル・メニュー・別れを書く
  - ファイル属性の行は `＆再生モード：設定` の 1 行だけ。`＊OnBoot`・`＊OnFirstBoot`・`＊OnGhostChanged` は `＞タイトル` の 1 行にする
  - `＊タイトル`: どれかのスロットに保存があるかを、`＠スロット情報（…）＾日時` の 4 つの連結で `＄有り` に作る（回りくどい 1）。項目は「はじめから」（`＞スロット消去` の後に `＞放課後`）・「つづきから」（`＆＄有り≠「」` で `＞読込画面`）・「デスクトップで過ごす」（`＞デスクトップ`）・「終わる」（`＞お別れ`）。タイトルのローカルの `・OnMouseClick　＆＄ｒ４＝Menu`・`・OnKeyPress　＆＄ｒ１＝２７` は、字を出さない代入の 1 行だけを持つ（回りくどい 3）
  - `＊デスクトップ`（`＆再生モード：トーク`、台詞のある 1 本）と、入口 `＊OnMouseClick　＆＄ｒ４＝Menu`・`＊OnKeyPress　＆＄ｒ１＝２７`（`＞メニュー` の 1 行）を書く
  - `＊メニュー`: 保存（`＞保存画面`）・読込（`＞読込画面`）・読み方（`＞読み方画面`）・演劇へ戻る（`＞演劇再開`）・タイトルへ（`＞タイトル`）・終わる（`＞お別れ`）。3 つの画面は 2.5 で書く
  - `＊OnClose` → `＞お別れ`（挨拶の行の末尾に `\_w[1500]\-` を直に書く。回りくどい 4）、`＊OnGhostChanging` → `＞切り替えの挨拶`（`！クリック待ち（１５００）` と挨拶の 1 本）
  - 物語のシーンの名前は `＞放課後` の 1 か所だけにし、スロット変数の名前を書かない。ローカルシーンの名前を、そこから呼ぶグローバルシーンの名前と同じにせず、組み込みの名前で始めない
  - 完了の状態: `dic/20-system.pasta` で物語のシーンの名前が `＞放課後` の 1 か所だけで、`＄＊スロット` の字が無い（検索で確かめる）。`pasta_check validate` が誤り 0（注意は 2.2 と 2.5 で書く飛び先についての物だけ）
  - _Boundary: SystemDic_
  - _Dispatch: standard — 画面の契約と回りくどい 1・3・4 を書き起こす_
  - _Requirements: 8.1, 8.2, 8.3, 8.10, 8.11, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 11.2, 11.3, 12.5, 12.6, 13.2, 14.1, 14.4_

- [x] 2.4 辞書の骨組みとシェルと音で、SSP の早い段の確かめを行う
  - `pasta.dll` は、`rustup target add i686-pc-windows-msvc` の後に `cargo build --release --target i686-pc-windows-msvc -p pasta_shiori` で作った 32 ビットの `target/i686-pc-windows-msvc/release/pasta.dll` を使う（`release.ps1` が hello-pasta の `ghost/master/` に置いた物を写してもよい）。`THIRD_PARTY_LICENSES.txt` は、リポジトリのルートで `cargo about generate --output-file <出力先> about.hbs`（`release.ps1` と同じ）で作るか、hello-pasta の `ghost/master/` に置かれた物を写す。どちらも hello-novel の `ghost/master/` に置く（`.gitignore` 済み。コミットしない）。5.2 も同じ物を使う
  - SSP 2.9.34 以降で見本を起動する
  - 確かめる 5 つ: 3 つ目の窓のボタンが起動から出るか・ボタンの押下が `OnMouseClick` の Reference3 `2`・Reference4 `Menu` で届くか・Escape の Reference0 の値（記録だけ。条件は Reference1 の `27`）・`＆曲：sound/day.ogg` が鳴るか・閉じる時に挨拶の後に `\_w[1500]\-` で閉じるか、ゴーストの切り替えで挨拶の後に切り替わるか
  - 仮定と違えば見本の中で直す（ボタンが出なければ、物語の頭とタイトルでパラレルの印の単語 `\p[2]\s[20]` を出す形にする・音のパスが読めなければ「」で囲む、など）。直した辞書に `pasta_check validate` を当てる。エンジンの物は持ち主の spec へ送り、取り決めに足りない物は取り決めの章の「版の表と取り決めを変える手順」で直して areka のセッションへ知らせる
  - `.kiro/specs/hello-novel-sample/manual-verification.md` を、確かめの項目表（早い段・最後の通し・配布）の形で新設し、早い段の手順と結果を書く
  - 完了の状態: `manual-verification.md` に早い段の 5 つの結果（Escape の Reference0 の値を含む）があり、違った所は、直した所か送り先が書かれている
  - _Depends: 1.3, 1.4, 2.2, 2.3_
  - _Dispatch: standard — 実機の結果で見本の仮定を確かめ、違えば直す_
  - _Requirements: 11.1, 11.3, 12.5, 12.6, 14.3, 15.2, 17.4_

- [x] 2.5 システム画面の保存・読込・読み方の画面を書く
  - `＊保存画面`: スロット 1〜3 の表題と日時か「空き」を、条件つきの同名のローカルシーン（`・欄　＆優先：１　＆＄情報` と条件の無い `・欄`）を途中の `＞欄` で呼んで表示用のローカル変数に作り、1 つのアクション行に並べる（回りくどい 2）。`１`〜`３` → `＞スロット保存（Ｎ）`・「保存したよ」の 1 本・`＞演劇再開`。`やめる` → `＞メニュー`
  - `＊読込画面`: 自動保存と 1〜3 を同じ形で並べ、保存の在るスロットだけを項目に出す（`＆＄自動`・`＆＄一` など）→ `＞スロット読込（…）`。`やめる` は、どこから開いても `＞メニュー`
  - `＊読み方画面`: 先に `＄待ち＝＄＊クリック待ちモード`・`＄既読＝＄＊既読スキップモード` とローカル変数に写してから条件に書く（回りくどい 5）。今の値を 1 本で出し、今と違う値への項目（`＞クリック待ちモード（オート、３０００）`・`＞クリック待ちモード（クリック）`・`＞既読スキップモード（入）`・`＞既読スキップモード（切）`）だけを出す。切り替えた後は知らせの 1 本と `＞演劇再開`。`メニューへ戻る` → `＞メニュー`。曲の音量の項目は置かない
  - 番号のスロットは 1〜3、自動保存のスロットは `「自動保存」`。画面の名前は `保存画面`・`読込画面`（組み込みの名前で始めない）
  - SSP で、メニューから 3 つの画面を開いて軽く見てよい
  - 2.3 と同じファイルを書き、2.4 の直しを受けてから書くので (P) にしない
  - 完了の状態: `pasta_check validate` が `dic/20-system.pasta` に誤りも `cond-var-unassigned` の注意も出さない
  - _Dispatch: standard — 表示用のローカル変数を作る形を 3 つの画面に当てる_
  - _Requirements: 7.4, 8.1, 8.4, 8.5, 8.6, 8.7, 8.8, 8.9, 8.11, 10.1, 10.2, 10.3, 10.5, 13.2, 14.1, 14.4_

- [x] 2.6 (P) いつもの反応を書く
  - ファイル属性の行を書かず、どのシーンにも `＆再生モード` を書かない
  - トークの走り方の間の入口 `＊OnMouseClick　＆優先：１　＆＄ｒ４＝Menu　＆＄ｒ５＝０`・`＊OnKeyPress　＆優先：１　＆＄ｒ１＝２７` を `＞タイトル` へ送る（回りくどい 3。2.4 で確かめたキーの値に合わせる）
  - `＊OnMouseClick　＆＄ｒ５＝０`（左クリックの一言）・`＊OnMouseDoubleClick`・近道 `＊つっつき反応その他` を 1 つずつ置く。ランダムトーク `＊会話` は、条件の無い物（「また読む？」の選択肢 `・読む` → `＞タイトル`）と、`＆優先：１　＆＄＊見た結末Ａ＝１` の物（見た結末を話す）。時報は置かない
  - SSP で、トークの走り方の間のボタンと Escape がタイトルを開くかを軽く見てよい
  - 完了の状態: `dic/30-desktop.pasta` に `＆再生モード` の字が無く、`pasta_check validate` がこのファイルに誤りを出さない
  - _Boundary: DesktopDic_
  - _Depends: 2.4_
  - _Dispatch: mechanical — 設計がシーンと条件を与える_
  - _Requirements: 5.6, 11.5, 12.1, 12.2, 12.3, 12.4, 14.1, 14.4_

- [x] 2.7 見本の実機で見つかったエンジンの 2 件を pasta の側で直す
  - 持ち主は完了済みの `novel-talk-flow`。開発者の決定で、この spec で直す。見本の辞書は約束どおりのまま変えず、ゴーストの側の Lua でもよけない
  - 1 件目（出し直しで台詞が消える）: 同じアクターの続く行を 1 本に合わせた後（`pasta/act.lua` の `merge_consecutive_talks`）に `FRAME.strip_parallel(tokens, true)`（`pasta/play_frame.lua`・`pasta/shiori/act.lua`）がパラレルの区間を縮めるので、パラレルの印の単語の行と次の行がまとまった 1 本を、演劇再開と既読スキップで出し直すと台詞が消える。単語の終わりの境目を保って、印の区間だけを縮める
  - 2 件目（最後の行の時間つきのクリック待ちが解けない）: 最後のアクション行の `！クリック待ち（ミリ秒）` は `\![timerraise,…,OnPlayNext,N]\x` を出すが、時間が来た `OnPlayNext N` に返す物が無く 204 になり、`\x` が残る。`＊切り替えの挨拶` で、SSP がクリックするまで切り替えない（開発者の実機）。返す行が無い時の時間の `OnPlayNext` は、待ちを解く 1 本を返す
  - どちらも、直す前に落ちるテストを pasta_lua に足す（演劇再開・既読スキップの出し直しで台詞が残る・最後の行の時間の `OnPlayNext` が待ちを解く）。マニュアルの文法・走り方の章に、直した振る舞いと食い違う記述があれば同じ変更で直す
  - 完了の状態: 足したテストと `cargo test -p pasta_lua` が通り、`cargo clippy -p pasta_lua --all-targets -- -D warnings` が警告 0。SSP で、`＊放課後` の `＠びくっ` の行で演劇再開しても台詞が出て、ゴーストの切り替えがクリックせずに進む（`manual-verification.md` に 1 行）
  - _Depends: 2.4_
  - _Dispatch: judgment — 完了済みの走り方のエンジンを、取り決めを崩さずに直す_
  - _Requirements: 12.6, 17.3_

- [x] 2.8 選択肢の表示の字に、台詞と同じく変数・単語・関数の呼び出しを書けるようにする
  - 開発者の決定（2026-12-11、5.1 の実機）: 読込画面で、一覧の字と短い選択肢が 2 段に分かれ、一覧の行を直に押せない。選択肢の表示の字（`＠？名前「表示」` の「」の中）が字をそのまま出すだけで、`＄変数`・`＠単語`・`＠関数（…）＾キー` を書けないため。この spec で pasta の側を直し、見本はゴーストの側の Lua でよけない
  - 作者が書きたい形: `＠？スロット１「１　＠スロット情報（１）＾表題」　＆＄一`。表示の字の中身は、台詞の行（アクション行）の中に書ける物と同じにする。`「` `」` の囲みの決まり（1 重・`」` を含めない）と、ジャンプ先・条件・フラグの書き方は変えない
  - 文法（pasta_dsl）、それを Lua に直す所、選択肢の表示の字を台詞と同じ道で組み立てる所、エディタの色付け（TextMate 文法）、LSP（選択肢の行の解析に関わる所があれば）、文法の章の「選択肢行」を同じ変更で直す。直す前に落ちるテストを足す
  - 見本の `＊読込画面` と `＊保存画面` を、一覧の行そのものを選択肢にする形へ書き直す（2 段の一覧の字をやめる）。読込画面は表示用の `＞欄` の回り道が要らなくなる。保存画面の「空き」は条件の付いた選択肢で書き分ける。テスト（3.4 のシステム画面）と、それを引くマニュアルの章（system-screens ほか）の作例を同じ変更で直し、作例を直したら `node book/tools/gen-skill-refs.mjs` で references を作り直す（開発者の許可は 2026-12-11 に取得済み）
  - 完了の状態: 足したテストと、`cargo test` の pasta_dsl・pasta_lua・pasta_sample_ghost・pasta_check、`cargo clippy --all-targets --workspace -- -D warnings`、マニュアルの検査一式（novel-check・tutorial-check・link-check・verify-content・gen-skill-refs --check）が通る。SSP で、読込画面の一覧の行を押して読込ができる
  - _Depends: 2.5, 3.4_
  - _Dispatch: judgment — 文法の決まりを広げ、台詞と同じ組み立てを選択肢へ通す_
  - _Requirements: 8.4, 8.5, 8.6, 8.7, 14.3_

- [x] 2.9 場面の反応が、その答えの台詞を出している間に拾わないようにする
  - 開発者の決定（2026-12-11、5.1 の実機）: `＊鍵さがし` の男の子の `Body` の答え（「あ、これ？」→「それ、わたしの鍵！」→ `＞廊下`）を読んでいる間に女の子の体を押すと、`・OnMouseClick` の別の反応（「ポケットは、もう見たよ。」→ `＞鍵さがし`）が拾い、見つけた鍵の後から探す所へ戻る。保存の後の演劇再開で出し直した「あ、これ？」の間に男の子を押すと、同じ答えと効果音がもう一度出る。pasta の側で直し、見本の辞書は変えない
  - 決める振る舞い: 今のシーンのローカルシーンのイベントの反応は、その反応（ローカルシーン）の行を出している間は選ばない。その間の押下は、いつもの 1 行ずつの走り方の「進める」になる。反応が `＞` で場面の頭へ戻るか、別の場面へ移れば、また選ぶ。場面の本文の行（促す台詞）と、場面が終わった後は、今までどおり選ぶ。出し直し・演劇再開・読込で戻った答えの行も「答えを出している間」として扱う
  - 直す前に落ちるテストを pasta_lua（と、見本の筋書きで再現できれば pasta_sample_ghost の待つ場面のテスト）に足す。マニュアルの「イベントのシーンの探し方」（lua/shiori-events.md）と `novel/waiting-scene.md` に 1 行で書き足し、作例を直したら `node book/tools/gen-skill-refs.mjs` で references を作り直す
  - 完了の状態: 足したテストと、`cargo test` の pasta_lua・pasta_shiori・pasta_sample_ghost、`cargo clippy --all-targets --workspace -- -D warnings`、luacheck、マニュアルの検査一式が通る。SSP で、答えの台詞の間に人物を押しても 1 行進むだけで、物語が戻らない（`manual-verification.md` に 1 行）
  - _Depends: 2.7, 3.3_
  - _Dispatch: judgment — 完了済みのイベントのシーンの探し方を、取り決めを崩さずに直す_
  - _Requirements: 6.3, 6.4, 6.5, 17.3_

- [x] 2.10 演劇再開で戻る 1 本が、既読スキップとオートの走り方に従うようにする
  - 5.1 の実機（2026-12-11、2 周目）: メニューの「読み方」で「読んだ所を飛ばす」を選んで `＞演劇再開` で戻ると、待っていた既読の 1 本が `\__v\x` のクリック待ちで出直す。読み手が押すと、その押下で既読スキップが切れ、飛ばさずに 1 行ずつ進む。読み方画面を開き直すと「押して進む」に戻っている。「読んだ所を飛ばす」がどこからも効かない。開発者の原則（見本で見つかったエンジンの穴は pasta の側で直す・見本の辞書は変えない）で直す
  - 決める振る舞い: 演劇再開（と出し直し）で組み直す 1 本は、その時の走り方の待ち方で出す。既読スキップが入で、その 1 本が既読なら、押さずに次へ進む形（いつもの既読スキップの 1 本と同じ形）。クリック待ちモードがオートなら、時間で進む形。押して進むなら、今までどおりクリック待ち。表題の行の字や、瞬間の命令を出さない決まり（出し直しの 1 本の形）は変えない
  - 直す前に落ちるテストを pasta_lua（演劇再開・出し直し × 既読スキップ入・オート・押して進む）と pasta_sample_ghost（読み方画面で「読んだ所を飛ばす」→ 演劇へ戻ると、既読の行を押さずに進み、未読の行か選択肢で止まる。`novel_story_test.rs` か `novel_system_test.rs`）に足す。マニュアルの走り方・出力の章（`internals/talk-output.md` の again の行ほか）に食い違いがあれば同じ変更で直し、references を作り直す
  - 完了の状態: 足したテストと、`cargo test` の pasta_lua・pasta_shiori・pasta_sample_ghost、`cargo clippy --all-targets --workspace -- -D warnings`、luacheck、マニュアルの検査一式が通る。SSP で、2 周目に「読んだ所を飛ばす」を選ぶと、既読の台詞が飛んで、選択肢か初めての台詞で止まる（`manual-verification.md` に 1 行）
  - _Depends: 2.5, 3.7_
  - _Dispatch: judgment — 完了済みの走り方の出し直しの形を、既読スキップ・オートの取り決めと揃える_
  - _Requirements: 10.1, 10.2, 10.4, 17.3_

- [x] 2.11 既読スキップを、選択肢で止めても切に戻さない
  - 開発者の決定（2026-12-11、5.1 の実機）: 既読スキップが選択肢に着くと切に戻り、選んだ先が既読でも 1 行ずつ押すことになる。ノベルゲームの既読スキップらしくない。pasta の側で直し、見本の辞書は変えない
  - 決める振る舞い: 既読スキップが入のまま選択肢に着いたら、選択肢を出して読み手が選ぶのを待つが、モードは入のまま残す。選んだ先の既読の行は飛ばし続け、未読の行に着いたら止まって切にする。演劇の間の押下で切にする決まり、設定の間の押下で切らない決まり（2.10）、選択肢の時間切れ（`！select（ミリ秒、飛び先）`）は変えない。待つ場面（どのローカルの反応も拾わず促す台詞で待つ）で、促す台詞が既読なら、今の既読スキップの形のまま（押さずに進み、場面の終わりで待つ）でよいかを確かめ、変える所があれば報告する
  - 直す前に落ちるテストを pasta_lua と pasta_sample_ghost（3 周目の筋書き: 既読の選択肢の先を飛ばし続け、未読の行で止まって切になる）に足す。完了済み `novel-talk-flow` の取り決めの「選択肢で切」を書いたマニュアルの文（`grammar/call-jump.md` の既読スキップ・`internals/talk-output.md` ほか）を同じ変更で直し、references を作り直す
  - 完了の状態: 足したテストと、`cargo test` の pasta_lua・pasta_shiori・pasta_sample_ghost、`cargo clippy --all-targets --workspace -- -D warnings`、luacheck、マニュアルの検査一式が通る。SSP で、既読の選択肢を選んだ後も飛ばし続け、初めての台詞で止まる（`manual-verification.md` に 1 行）
  - _Depends: 2.10_
  - _Dispatch: judgment — 完了済みの既読スキップの取り決めを、ノベルゲームの読み方へ合わせて直す_
  - _Requirements: 10.2, 10.4, 17.3_

- [x] 2.12 タイトルから読み方画面を開けるようにする
  - 開発者の指摘（2026-12-11、5.1 の実機）: タイトルの項目が「はじめから」「つづきから」などだけで、読み方（設定）の画面へ行けないと困る。`＊タイトル` に、メニューと同じ「読み方」の項目を足し、`＊読み方画面` を開いた所（タイトルかメニュー）へ戻れるようにする
  - 読込画面の `＞読込画面（「タイトル」）` と同じく、開いた所を引数で渡す形を基本にする。設定を変えた後と「やめる」で、メニューから開いた時は今までどおり（設定を変えたら `＞演劇再開`、やめたらメニュー）、タイトルから開いた時はタイトルへ戻る。DSL の素直な書き方で書けない所があれば、回り道を書かずに報告する（見本で見つかった DSL の穴は pasta の側で直す原則）
  - テスト（3.4 のシステム画面の総当たりほか）、`novel/system-screens.md` ほかの作例を同じ変更で直し、references を作り直す
  - 完了の状態: `cargo test -p pasta_sample_ghost`、`pasta_check validate`（hello-novel 誤り 0・注意 0）、マニュアルの検査一式が通る。SSP で、タイトルから読み方を開いて設定を変え、タイトルへ戻れる（`manual-verification.md` に 1 行）
  - _Depends: 2.5, 2.13_
  - _Dispatch: standard — 見本の画面の道を 1 本足す_
  - _Requirements: 8.1, 8.2, 10.1, 10.2_

- [x] 2.13 選択肢で選んだ枝へ、選択肢を出したシーンのローカル変数を引き継ぐ
  - 開発者の決定（2026-12-11、2.12 で見つかった DSL の穴）: 選択肢で選んだローカルシーンは新しいイベントで空の変数から走る（`pasta/choice_route.lua` の `CHOICE_ROUTE.route`）ので、画面の頭で入れた `＄開いた所＝＄０` が、選んだ `・オートにする` の中の `＞戻る` の条件に届かない。pasta の側で直し、見本は回り道を書かない
  - 決める振る舞い: 選択肢で選んだ枝は、選択肢を出したシーンの続きとして走る。選択肢を出した時のそのシーンのローカル変数（`＄名前`・`＄０` などの引数を含む）を、選んだ枝へ引き継ぐ。グローバル変数・スロット変数・保存は変えない。どの走り方（トーク・演劇・設定）の選択肢でも同じ。引き継ぐ値を保存ファイルへ書かない
  - 直す前に落ちるテストを pasta_lua に足す。2.12 の作業ツリーの辞書とテスト（`every_mode_screen_item_returns_to_the_title_from_the_title`）がそのまま通ること。マニュアルの「ローカル変数は 1 回のイベント処理ごとに空の状態から始まる」の文と選択肢行の章に、選択肢の枝の決まりを 1 行で書き足し、references を作り直す
  - 完了の状態: 足したテストと、`cargo test` の pasta_lua・pasta_shiori・pasta_sample_ghost・pasta_check、`cargo clippy --all-targets --workspace -- -D warnings`、luacheck、マニュアルの検査一式が通る
  - _Depends: 2.8_
  - _Dispatch: judgment — 選択肢の枝の変数の見え方を、取り決めを崩さずに広げる_
  - _Requirements: 8.2, 14.3_

- [x] 2.14 pasta の組み込みの命令には、書いた引数だけを渡す
  - 開発者の決定（2026-12-11、SSP の 4 回目で見つかった）: タイトルから開いた読み方画面で「押して進むようにする」を選ぶと、枝の `＞クリック待ちモード（クリック）` が、2.13 で引き継いだ `＄０`（タイトル）を付け足されて `（クリック、タイトル）` で呼ばれ、使い方の誤りが出てモードが変わらない。Call が呼び出し元の引数を付け足す決まりと、組み込みの命令の引数の数の検査がぶつかる。pasta の側で直す
  - 決める振る舞い: pasta の組み込みの命令（`pasta_scripts` が定める `＞クリック待ちモード`・`＞既読スキップモード` などの GLOBAL の命令）は、呼び出し元の引数を付け足さず、書いた引数だけを受け取る。シーンへの Call と、ゴーストが自分で定めた Lua の関数への Call は、今までどおり付け足す
  - 直す前に落ちるテストを足す。見本では、タイトルから開いた読み方画面で「押して進むようにする」を選ぶと、使い方の誤りが出ずにクリック待ちモードがクリックになることを確かめる。文法の章の「引数リスト」に 1 文足し、references を作り直す
  - 完了の状態: 足したテストと、`cargo test` の pasta_lua・pasta_shiori・pasta_sample_ghost・pasta_check・pasta_dsl、clippy、fmt、luacheck、validate、マニュアルの検査一式が通る
  - _Depends: 2.13_
  - _Dispatch: judgment — Call の引数の渡し方を、組み込みの命令に限って変える_
  - _Requirements: 10.1, 10.2, 14.3_

- [ ] 2.15 設定まわりの用語をそろえる
  - 開発者の決定（2026-12-11）: 下の Implementation Notes の「設定まわりの用語の決定」(1)〜(4) のとおりに、見本の辞書（`＊タイトル`・`＊メニュー`・`＊読み方画面`→`＊設定画面`・`＊読込画面`・`＊保存画面`）を直す
  - 辞書を引くテスト（pasta_sample_ghost の novel_* テスト）、マニュアルのノベルの部（system-screens.md ほか辞書を引く章と、画面の名前を書く章）、用語表 `.kiro/steering/novel-terms.md`、この spec の requirements.md・design.md・manual-verification.md の画面と項目の名前を、同じ言葉にそろえる。references を作り直す
  - 直した後に、独立の突き合わせ（安いモデルの読むだけのエージェント）で、選択肢の字・今の状態の行・選んだ後の台詞・命令・用語表・マニュアルの言葉が一致していることを確かめる
  - 完了の状態: `cargo test -p pasta_sample_ghost`、validate、novel-check・link-check・verify-content・gen-skill-refs --check が通り、突き合わせでずれが 0
  - _Depends: 2.14_
  - _Dispatch: standard — 決まった言葉で書き換える_
  - _Requirements: 8.1, 8.2, 10.1, 10.2, 10.3_

- [x] 3. 見本のテスト
- [x] 3.1 見本のテストの手助けを作る
  - `tests/novel_common/mod.rs` に、設計の手助けの契約の関数（写し・読み込み・要求・200 の値・204 の判定・続きの ID・選択肢・選ぶ・走り方と取っておいた演劇・見張り・辞書の走査）を置く。頭に `#![allow(dead_code)]` を付け、`PASTA_DEBUG` を外す `#[ctor]` を自分で持つ
  - 写しは `profile/` と `pasta.dll` を除く。`watchdog` は筋書きを別のスレッドで走らせ、秒を超えたら筋書きの名前を付けて panic する（runtime と一時フォルダは筋書きの中で作る）
  - `play_state` は `pasta.store` の `play.mode`・`play.held` を読むだけ。`scan_dic` は辞書 4 枚から、グローバルシーン・ローカルシーン・そこからの `＞` の飛び先を並べる
  - `tests/common/mod.rs` と hello-pasta のテストに触れず、依存を足さない
  - `novel_static_test.rs` を作り、手助けの自己テスト（見本を読み込み `OnBoot` が 200 を返す・`watchdog` が時間切れで筋書きの名前を付けて panic する・わざと壊した小さな辞書で `scan_dic` がローカルと同名の飛び先を拾う）を置く
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_static_test` が通り、`cargo clippy -p pasta_sample_ghost --all-targets -- -D warnings` が警告 0
  - _Depends: 2.2, 2.5, 2.6_
  - _Dispatch: standard — 見張りのスレッドと辞書の走査を書く_
  - _Requirements: 13.2, 16.2, 16.8_

- [x] 3.2 (P) 起動とタイトル・つづきからのテストを書く
  - `OnBoot`・`OnFirstBoot`・`OnGhostChanged` のどれでもタイトルの 1 本が返り、走り方が設定であることを確かめる
  - 保存の無い時、タイトルに「つづきから」が無い。「はじめから」→ `＊放課後` の自動保存 → runtime を落として同じフォルダから読み直す → `OnBoot` のタイトルに「つづきから」がある
  - 「つづきから」で読込画面が出て、保存の在るスロットだけが項目に出る
  - このタスクで辞書の不具合を見つけても、辞書をここで直さない（境界はテストのファイルだけ）。見つけた不具合は tasks.md の Implementation Notes に 1 行で書いて報告し、3.7 で 1 つずつ、影響するテストの期待と一緒に直す
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_boot_title_test` が通る（辞書の不具合で通らない物は、報告した上で 3.7 に回す）
  - _Boundary: NovelTests（novel_boot_title_test.rs）_
  - _Depends: 3.1_
  - _Dispatch: mechanical — 設計のテストの表が期待を与える_
  - _Requirements: 8.7, 9.1, 9.3, 9.4, 9.5, 9.6, 16.2, 16.6_

- [x] 3.3 (P) 物語のテストを書く（通し・分岐・待つ場面・保存と読込・既読スキップ）
  - `＊放課後` の 1 本目が `\![sound,loop,sound/day.ogg]`・台詞の一部・末尾 `\x\![raise,OnPlayNext,ID]` を持ち、`OnPlayNext` で次の行の 1 本が返る
  - 結末 A と結末 B に選択肢の道で着き、時間切れ（`OnChoiceTimeout`）の道で結末 B に着く。好感度 0 の時に `お礼` の選択肢が出ない。あとがきの後、走り方がトークになる
  - 待つ場面で `OnMouseClick`（Reference3・4・5）を送るとその場面の反応が返り、当たり判定の外を押すと進め、その後も反応が当たる
  - メニューからスロット 1 へ保存し、`＊廊下` まで進めてから読み込むと、保存した行の台詞と `＄＊スロット好感度` の値へ戻る
  - 1 周目で `・寄り道` を通った後、2 周目に既読スキップモードを入にすると、`＊廊下` の `・まっすぐ` の未読の行で止まる
  - 期待は、さくらスクリプトの全文でなく、要所のタグと台詞の一部で見る
  - このタスクで辞書の不具合を見つけても、辞書をここで直さない（境界はテストのファイルだけ）。見つけた不具合は tasks.md の Implementation Notes に 1 行で書いて報告し、3.7 で 1 つずつ、影響するテストの期待と一緒に直す
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_story_test` が通る（辞書の不具合で通らない物は、報告した上で 3.7 に回す）
  - _Boundary: NovelTests（novel_story_test.rs）_
  - _Depends: 3.1_
  - _Dispatch: standard — 2 周と保存と読込の筋書きを組む_
  - _Requirements: 2.2, 3.1, 3.2, 3.4, 4.1, 5.1, 5.2, 5.3, 5.4, 5.7, 6.1, 6.3, 6.5, 7.3, 8.4, 8.5, 10.4, 16.3, 16.4, 16.5, 16.7, 16.10_

- [x] 3.4 (P) システム画面のテストを書く（総当たり・入口・演劇再開・読み方）
  - 総当たり: タイトル・メニュー・保存画面・読込画面・読み方画面の全項目を、1 つずつ新しい一時フォルダで選び、4 回以内の応答で「演劇の 1 本」「別の画面の 1 本」「トーク」「`\-` を含む 1 本」のどれかになる。筋書きごとに `watchdog`（30 秒）
  - 演劇の行の間に、ボタン（`OnMouseClick` Reference4 `Menu`）と Escape（`OnKeyPress` Reference1 `27`）でメニューが開き、走り方が設定で演劇を取っている。「演劇へ戻る」で待っていた行が出し直される
  - メニュー → 保存画面 → 保存の後の `＞演劇再開` で、待っていた行へ戻る
  - 設定の走り方の 1 本に `\__v[disable]` があり、既読の印が増えない
  - 読み方画面で、今の値と違う値へ切り替える項目だけが出て、選ぶと `＄＊クリック待ちモード`・`＄＊既読スキップモード` が変わる。保存画面に、保存の在るスロットの表題（`＆表題` の値）と、無いスロットの「空き」が出る
  - このタスクで辞書の不具合を見つけても、辞書をここで直さない（境界はテストのファイルだけ）。見つけた不具合は tasks.md の Implementation Notes に 1 行で書いて報告し、3.7 で 1 つずつ、影響するテストの期待と一緒に直す
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_system_test` が通る（辞書の不具合で通らない物は、報告した上で 3.7 に回す）
  - _Boundary: NovelTests（novel_system_test.rs）_
  - _Depends: 3.1_
  - _Dispatch: standard — 全項目の総当たりを見張り付きで回す_
  - _Requirements: 7.4, 8.3, 8.4, 8.6, 8.9, 8.11, 10.1, 10.2, 10.3, 11.2, 11.3, 16.8_

- [x] 3.5 (P) いつもの反応と別れのテストを書く
  - 演劇の間、当たり判定の無い `OnMouseClick` は次の行を返し、`OnMouseDoubleClick`・近道・`OnTalk`（ランダムトーク）はいつもの反応を返さない
  - トークの走り方の間、いつもの反応とランダムトークが返る。ボタンと Escape では、何度送ってもタイトルが返る
  - 結末 A を見た後のランダムトークで、見た結末を話す `＊会話` が選ばれうる（決まった回数のうちに 1 回は出る）
  - 演劇の間とトークの走り方の間の `OnClose` が、挨拶と `\-` を同じ 1 本で返す。`OnGhostChanging` が挨拶の 1 本を返す
  - このタスクで辞書の不具合を見つけても、辞書をここで直さない（境界はテストのファイルだけ）。見つけた不具合は tasks.md の Implementation Notes に 1 行で書いて報告し、3.7 で 1 つずつ、影響するテストの期待と一緒に直す
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_desktop_test` が通る（辞書の不具合で通らない物は、報告した上で 3.7 に回す）
  - _Boundary: NovelTests（novel_desktop_test.rs）_
  - _Depends: 3.1_
  - _Dispatch: standard — ランダムトークの選ばれ方を筋書きで確かめる_
  - _Requirements: 5.6, 11.5, 12.2, 12.3, 12.4, 12.5, 12.6, 16.9_

- [x] 3.6 (P) 静的な検査と validate のテストを書き、hello-pasta が変わらないことを確かめる
  - `novel_static_test.rs` に足す: `scan_dic` で、ローカルシーンの名前が同じグローバルシーンの中の `＞` の飛び先と同じでなく、どのシーンの名前も組み込みの名前で始まらない。辞書に Lua のブロックが無く、`ghost/master/scripts/` が無い
  - 同じく: `install.txt` の 1 行目が `charset,UTF-8`、`pasta.toml` に `match = "exact"`、`descript.txt` に `homeurl` が無く、名前が hello-pasta と違う。`shell/master` と `ghost/master/sound` の全ファイルが素材の記録の表に載り、音は `OggS` で始まり合計 3 MiB 以下、ボタンの PNG が読め、`surfaces.txt` に `Menu` の当たり判定がある
  - `crates/pasta_check/tests/validate_cli_test.rs` に `test_validate_hello_novel_clean` を、hello-pasta の試験と同じ形で 1 本足す（誤り 0・注意 0・終了コード 0・対象を書き換えない）
  - 辞書の不具合を見つけたら、3.2〜3.5 と同じく、ここで直さずに tasks.md の Implementation Notes に 1 行で書いて 3.7 に回す
  - 完了の状態: `cargo test -p pasta_sample_ghost --test novel_static_test` と `cargo test -p pasta_check --test validate_cli_test test_validate_hello_novel_clean` が通る。hello-pasta の今のテスト（`integration_test`・`self_deploy_integration_test`・`shell_assets_test`・`starter_test`・`touch_shortcuts_test`・`tutorial_stages_test`）が、変えずに通る。hello-pasta の辞書・シェル・テスト、`tests/common/mod.rs`、ルートの `Cargo.toml`・`Cargo.lock`、`release.ps1`・`release.yml` に差分が無い
  - _Boundary: StaticTests, ValidateTest_
  - _Depends: 3.1_
  - _Dispatch: mechanical — 期待を設計が与え、validate のテストは今の 1 本を写す_
  - _Requirements: 1.1, 1.2, 1.5, 13.1, 13.2, 13.3, 14.1, 15.1, 15.2, 16.1, 16.11, 16.12_

- [x] 3.7 3.2〜3.6 で見つかった辞書の不具合を直し、クレートとワークスペースの関門を通す
  - 3.2〜3.6 が報告した辞書の不具合を、1 つずつ別の変更で直す。各変更で、影響するテストの期待を同じ変更で直し、`pasta_check validate` を見本に当てる
  - 直しで物語やシステム画面の形が変わる時は、設計の契約の表（筋・待つ場面・画面）から外れていないことを確かめる。外れるなら止めて開発者に伝える
  - 完了の状態: `cargo test -p pasta_sample_ghost` と `cargo test -p pasta_check` が全部通り、`cargo clippy --all-targets --workspace -- -D warnings` が警告 0。報告された不具合が、全部直ったか送り先が tasks.md の Implementation Notes に書かれている
  - _Depends: 3.2, 3.3, 3.4, 3.5, 3.6_
  - _Dispatch: standard — 報告された不具合を 1 つずつ直して関門を通す_
  - _Requirements: 1.2, 16.1, 16.12_

- [x] 4. ノベルゲームの作り方の部
- [x] 4.1 (P) 部の作例を見本の辞書と照らす道具と、その自己テストを作る
  - `tutorial-check.mjs` の `findIndentedFences` に `export` を付けるだけにする（中身と入門の照合は変えない）
  - `novel-check.mjs`: 部の章のどの ```` ```pasta ```` ブロックも、見本のどれかの辞書の全体か連続した抜き出しであることを照らす（片方向。名前の対を持たない）。直前の行が `<!-- novel-check: 説明用 -->` のブロックは照らさずに数え、印の直後が開きでなければ失敗にする。字下げ・引用の中のフェンスと、飾りの付いたフェンスは失敗にする。正規化と判定は `tutorial-check.mjs` の関数を使う
  - 失敗の表示に、章・ブロックの番号・先頭行・理由・近い辞書と最初に違う行を出す。終了コードは 0（通る）・1（問題）・2（予期しない例外）。読むだけで書かない。npm の依存を足さない
  - `novel-check-test.mjs`: 一時のリポジトリに章と辞書を作り、全体・抜き出し・ずれ・飛び飛びの行・説明用の印・宙に浮いた印・字下げのフェンス・飾りのフェンス・章のフォルダが無い・辞書が無いの各場合を確かめる
  - 完了の状態: `node book/tools/novel-check-test.mjs`・`node book/tools/tutorial-check-test.mjs`・`node book/tools/tutorial-check.mjs` が通る
  - _Boundary: NovelCheck_
  - _Dispatch: standard — 照合の規則と失敗の表示を新しく書く_
  - _Requirements: 21.1, 21.2, 21.4, 21.5_

- [x] 4.2 (P) 部の見出しを目次に置き、入口と見本の章を書く
  - `SUMMARY.md` の「入門 / チュートリアル」の後、「Pasta DSL 文法」の前に `# ノベルゲームの作り方` を置き、`index.md` と、その下に字下げした `sample.md` を載せる（残りの章は 4.3〜4.5 が、設計の章の表の順で足す）
  - `verify-content.mjs` の `VOICE_DIRS` に `'novel'` を足す
  - `index.md`: この部で作る物。今の SSP で動くこと。舞台（areka）とバックログの行へ戻ることは、この部の外（後の spec）であることを、この 1 か所で示す
  - `sample.md`: リポジトリの見本のフォルダを写し、Release の `pasta.dll.zip` の `pasta.dll` を `ghost/master/` に入れて SSP に置く手順
  - 前提: `book/node_modules` が無ければ、先に `book` で `npm ci` を行う
  - 章の形は「H1 → 導入の台詞 → `---` → 本文 → `---` → 締めの台詞」（配役 claudia）。用語表の言葉で書き、「セーブ」「ロード」「スキップ」「オート」を単独の名前に使わない。SSP の画面の絵を載せない
  - 完了の状態: CI の `manual-light` と同じ検査（目次・リンクと見出し・口調・台詞の部品・検索）が通り、入門ガイドの章に差分が無い
  - _Boundary: ManualWiring, NovelChapters（index.md・sample.md）_
  - _Dispatch: standard — 部の入口の文を書き起こす_
  - _Requirements: 19.1, 19.2, 19.3, 19.4, 19.5, 19.6, 20.1, 20.6, 20.8_

- [x] 4.3 演劇の走り方・柱・ト書き・台詞の 4 章を書く
  - `stage-lines.md`: `＆再生モード：演劇`・1 行ずつ・区切り・最後の行の `＞`。`＆再生モード` を書いていないイベントのシーンは 1 行ずつの走り方の間は選ばれない（いつもの反応が止まる訳）。シーンの名前の前方一致と `[scene] match = "exact"` の使い方
  - `pillars.md`: 曲・`＆曲：なし`・表題。柱はグローバル → ローカルで重なるが、選ぶための属性は重ならない。途中の `＞` で呼んだシーンの柱は打たれない
  - `stage-directions.md`（効果音・待つ・クリック待ち・透明度・ト書きの束）と `dialogue.md`（話者と表情・パラレルの印・字の無い行で待たせない）
  - 見本の辞書を写す作例は、辞書の全体か連続した抜き出しにする。説明用の作例は印を置き、本文で説明用と書く。機能の挙動は定義せず、文法とリファレンスの章の見出しへリンクで送る。この 4 章には `crates/`・`book/src` の字を書かない。目次に 4 章を足す
  - 完了の状態: `node book/tools/novel-check.mjs` が通り、マニュアルの検査一式が通る
  - _Depends: 2.1, 2.2, 3.7, 4.1, 4.2_
  - _Dispatch: standard — 見本の抜き出しを引いて章を書き起こす_
  - _Requirements: 19.4, 19.6, 20.1, 20.2, 20.5, 21.1, 21.5, 22.3_

- [x] 4.4 分岐・待つ場面・戻る物と戻らない物の 3 章を書く
  - `branching.md`: 選択肢・選択肢の行の条件・`！select（ミリ秒、飛び先）`・場面の側の条件と `＆優先`・スロット変数とそうでない変数
  - `waiting-scene.md`: その場面だけの反応をローカルシーンで書く。一本道の場面の途中には反応を置けない（飛ぶ先はシーンの頭だけ）。どのシーンも拾わないクリックは進めるになる。当たり判定の名前を変えれば物を調べる場面にも使える
  - `restore.md`: 読込で戻る物（スロット変数・ローカル変数・再生位置・アクター状態）と戻らない物（スロット変数でないグローバル変数・柱から決まる曲など）を作者の言葉で書く
  - 作例と書き方の縛りは 4.3 と同じ（`crates/`・`book/src` の字を書かない）。目次に 3 章を足す（4.3・4.5 と同じ目次の所に足すので (P) にしない）
  - 完了の状態: `node book/tools/novel-check.mjs` が通り、マニュアルの検査一式が通る
  - _Depends: 2.2, 3.7_
  - _Dispatch: standard — 見本の抜き出しを引いて章を書き起こす_
  - _Requirements: 19.4, 19.6, 20.1, 20.2, 20.4, 21.1, 21.5, 22.3_

- [x] 4.5 システム画面・配布・画面を組む人への 3 章を書く
  - `system-screens.md`: `20-system.pasta` の全体を「写して使う部品」として載せる。演劇中断と `＞演劇再開`。記録の要らない反応は設定の走り方のローカルシーンで書き `＞演劇再開` で戻る。演劇の間に閉じた時の別れの挨拶。回りくどい 5 か所を技として教えず、回避の書き方と Lua の回避関数を載せない。`crates/`・`book/src` の字を書かない
  - `distribution.md`: 入門 14 段目（`getting-started/14-nar.md`）の SSP の道を案内し、`pasta_check release` は `debug/validate.md` へリンクで送る（新しい章を書かない）
  - `screen-builder.md`: 当たり判定の名前が `＄ｒ４` に入ること・アクターの名前とスポット・メニューのボタンのアクター（`メニュー`・スポット 2・`Menu`）を 1 か所にまとめる。シェルの仕様は `reference/shell.md`、言葉と命令は `reference/baseware-contract.md` へリンクで送り、写さない
  - 目次に 3 章を足す（部の 12 章がそろう。4.3・4.4 と同じ目次の所に足すので (P) にしない）
  - 完了の状態: 目次に部の 12 章が設計の順で並び、`node book/tools/novel-check.mjs` とマニュアルの検査一式が通る
  - _Depends: 2.5, 3.7_
  - _Dispatch: standard — 写して使う部品の章と案内の章を書き起こす_
  - _Requirements: 19.4, 19.6, 20.1, 20.2, 20.3, 20.7, 21.1, 22.1, 22.2, 22.3, 22.4_

- [x] 4.6 CI に照合の段を足す
  - `build.yml` の `manual-light` に、`tutorial-check` の段に並べて `node book/tools/novel-check.mjs` の段を足す（paths を絞らないので、見本の辞書だけの変更でも走る）
  - `manual.yml` の paths（push と pull_request の両方）に `crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/dic/**` を足し、`tutorial-check` の後に照合の段を足し、頭の注記を合わせる。自己テストは今の段が拾う
  - 完了の状態: 差分が 2 つの段と paths の 2 行と注記だけで、足した段のコマンドを手元で走らせると通る
  - 部の 12 章がそろってから照合の段を入れる（章の途中で CI を止めないため）。4.5 の後に置くので (P) にしない
  - _Boundary: ManualWiring（.github/workflows）_
  - _Depends: 4.1, 4.5_
  - _Dispatch: mechanical — 今の tutorial-check の段に並べて足す_
  - _Requirements: 21.3, 21.4_

- [x] 4.7 (P) 検査の章の組み込みの名前の一覧に、スロットの 8 個を足す
  - `book/src/debug/validate.md` の組み込みの飛び先の一覧に、`スロット保存`・`slot_save`・`スロット読込`・`slot_load`・`スロット消去`・`slot_clear`・`スロット情報`・`slot_info` を足す
  - `grammar/call-jump.md` は直さない（クリック待ちモードの最初の値 `クリック` は正しい）
  - 完了の状態: 一覧に 8 個があり、マニュアルの検査一式が通る。`grammar/call-jump.md` に差分が無い
  - _Boundary: ManualFixes_
  - _Dispatch: mechanical — 足す名前を設計が与える_
  - _Requirements: 22.5_

- [x] 4.8 生成の表に部の 8 章を足し、スキルの references と表を作る
  - `gen-skill-refs.mjs` の `GENERATION_MAP` の末尾に、`novel/` の `stage-lines`・`pillars`・`stage-directions`・`dialogue`・`branching`・`waiting-scene`・`system-screens`・`restore` を `pasta-ghost-authoring` で足す
  - `gen-skill-refs-test.mjs`: 数の決め打ちは A-5 の `GENERATION_MAP.length === 33` の 1 か所だけにする。H-1・H-3・H-6・H-10・J-2・E の見出しと判定、合成の砂場、ファイルの頭の注記は、`GENERATION_MAP.length` から数えるか、数を書かない形にする
  - `.claude/skills/pasta-ghost-authoring/` を書き換える前に、開発者の許可を取る。許可が出なければ止めて伝える
  - `node book/tools/gen-skill-refs.mjs` で references 8 枚を生成してコミットする（手で書かない）。`SKILL.md` の references の表に 8 行と、ノベルの台本への道案内の短い節を足す
  - 完了の状態: `node book/tools/gen-skill-refs-test.mjs`・`node book/tools/gen-skill-refs.mjs --check`・`node book/tools/link-check.mjs` が通る
  - _Depends: 4.3, 4.4, 4.5_
  - _Dispatch: standard — テストの数を表の長さから数える形に直す_
  - _Requirements: 23.1, 23.2, 23.3_

- [ ] 5. 仕上げ: 実機の通し・配布・穴の起票
- [ ] 5.1 SSP で見本を通しで遊び、結果を記録する
  - 見本をタイトル画面から 2 つの結末まで通しで遊ぶ。進める（吹き出しのクリック・拾わないシェルのクリック・Enter とスペース）・ボタンとキー・保存と読込・自動保存・つづきから・クリック待ちモードのオート・既読スキップモード・曲と効果音・透明度を見る
  - `novel-talk-flow` の 4 つ（`\x` で待つ間の `OnSecondChange` の Status に talking が入る・演劇の間のスリープ明け・設定の 1 本の `\__v[disable]` の区間がバックログに残らず閉じる・`OnKeyPress` の Enter とスペースで進む）を見る
  - 右クリックのメニューがいつものまま出ること、ゴーストの切り替えで挨拶が出て切り替わること、ボタンが演劇の間ずっと出ていることを見る
  - 既読スキップモードはどの入力のイベントでも切に戻るので、それを見る間はシェルとキーに触らない
  - テストと違う動きは、見本で直せる物は直し（同じ変更でテストの期待と部の作例を直し、作例を直したら冒頭の決まりどおり同じ変更で `node book/tools/gen-skill-refs.mjs` を走らせて references を作り直す。開発者の許可を取る）、エンジンか取り決めの物は持ち主の spec へ送るか取り決めの章の手順で直し、記録に残す。areka の実機の確かめは完了の条件にしない
  - 完了の状態: `manual-verification.md` の「最後の通し」に、全項目の結果と、違った所の直しか送り先が書かれている
  - _Depends: 2.6, 3.7, 4.8_
  - _Dispatch: standard — 実機の通しの結果を見本と送り先に振り分ける_
  - _Requirements: 11.1, 11.4, 12.6, 14.3, 17.1, 17.2, 17.3, 17.4, 17.5_

- [ ] 5.2 `pasta_check release` で配布物を作り、SSP へ落として確かめる
  - 2.4 で用意した `pasta.dll` と `THIRD_PARTY_LICENSES.txt` を、上書きのフォルダ `release/hello-novel-overlay/ghost/master/` に写す（ルートの `/release/` は `.gitignore` 済み）
  - リポジトリのルートで `pasta_check release --target crates/pasta_sample_ghost/ghosts/hello-novel --release release/hello-novel --nar release/hello-novel.nar --copy release/hello-novel-overlay` を走らせ、`type,ghost` の `release/hello-novel.nar` を作る（`--copy` は配布フォルダのルートに重ねるフォルダ。旗は `.claude/skills/pasta-check/SKILL.md` の `release` の節のとおり）
  - `.nar` を SSP へ落として入れ、起動してタイトル画面が出ることを見る
  - 見本の配布物を、リリースの CI・`release.ps1`・Release の添付に足さない。`.nar` をコミットしない
  - 5.1 と同じ `manual-verification.md` に書くので (P) にしない
  - 完了の状態: `manual-verification.md` の「配布」に、使ったコマンド・`pasta.dll` の出どころ・`.nar` の大きさ・SSP で起動した結果が書かれ、`release.ps1`・`release.yml` に差分が無い
  - _Dispatch: mechanical — 設計がコマンドと確かめる所を与える_
  - _Requirements: 1.3, 18.1, 18.2, 18.3_

- [ ] 5.3 DSL の穴 5 か所を `/kiro-discovery` で 1 本に起票する
  - 回りくどい 5 か所の表（保存があるかの判定・「空き」と今の値の表示・演劇を取っておいているかを読めない・1 行ずつの走り方で閉じる時の挨拶と終了・エンジンが書く変数を条件に書くと validate が注意を出す）を、`/kiro-discovery` で 1 本の起票にする
  - 起票の brief に、「穴を埋める spec は、同じ変更で見本の辞書とノベルの部の作例を直す」を書く。実装と実機の確かめ（2.4・5.1）で新しく見つかった DSL の穴があれば、同じ起票に足す
  - 完了の状態: `.kiro/specs/` に起票の新しいフォルダと `brief.md` があり、5 か所と直し方の約束が書かれている。起票した名前を tasks.md の Implementation Notes に書く
  - _Boundary: GapReport_
  - _Depends: 5.1, 5.2_
  - _Dispatch: mechanical — 設計の表を起票に写す_
  - _Requirements: 14.2, 14.3, 14.5_

## Implementation Notes

- さくらスクリプトのコマンドが 2 つ以上続く単語の値や、カンマを含む単語の値は「」で囲む（例 `＠びくっ：「\![parallel,1]\s[3]\_w[300]」`）。設計と 2.1 の例は囲みが無く、そのままでは読み込みエラーになる。
- エンジンの不具合（持ち主は完了済みの novel-talk-flow）: 同じアクターの続く行を 1 本に合わせた後（`pasta/act.lua` の `merge_consecutive_talks`）に `FRAME.strip_parallel(tokens, true)` がパラレルの区間を縮めるので、`＠びくっ` の行と次の行がまとまった 1 本を演劇再開（と、コードを読む限り既読スキップ）で出し直すと台詞が消え `\s[3]` だけになる。辞書は約束どおり。開発者の決定で、この spec の 2.7 で pasta の側で直す。
- 3 つ目の窓（メニューのボタン）は、台本で `\p[2]` を出すまで SSP が作らない（2.4 の実機）。`％メニュー` に `＠ボタン：「\![parallel,1]\s[20]」` を足し、`＊タイトル` と `＊放課後` の頭で出す。design.md の ActorDic の「メニューのアクターの単語は置かない」は、完了までに実態に合わせる。
- 時間切れの飛び先の無い選択肢には、引数なしの `！select`（時間切れにしない）を置く。SSP の既定の時間で吹き出しが消え、戻す手が無くなる（2.4 の実機）。2.5 の 3 つの画面と 2.6 の `＊会話` も同じ。
- 音は 3 つとも fal で生成した（曲 2 つは Stable Audio 3、効果音は ElevenLabs の効果音）。開発者が聞いて選んだ。R15.2・tasks 1.4 の「CC0 か自作」は、AI で生成し Unlicense で公開する物を「自作」と読む（ボタンの絵と同じ前例）。ElevenLabs の曲は Eleven Music の規約が Music Library を禁じるので使わない。完了までに spec の文言を実態に合わせる。
- メニューのボタンの入口は左クリックだけにする（`＆＄ｒ５＝０`）。右クリック（Reference5 `1`）は SSP のいつものメニューの役で、条件が無いと二重に出る（2.4 の実機）。2.6 の入口と左クリックの一言も同じ。design.md の入口の表は、完了までに実態に合わせる。
- いつもの反応の近道は `＊つっつき反応男の子その他` にする。アクターを問わない `＊つっつき反応その他` は、近道の候補の最後に必ず当たり、`＊OnMouseDoubleClick` を隠す（2.6 のレビュー）。design.md の DesktopDic の近道の名前は、完了までに実態に合わせる。
- 読込画面は戻り先を引数で受ける（`＞読込画面（「タイトル」）`・`（「メニュー」）`）。演劇の無いままメニューへ入ると、場所の無いスロットで本物の保存を上書きできるため（2.5 のレビュー）。読込画面は、どこから開いてもボタンと Escape をローカルで拾う（開いた所はローカル変数で、次の押下に残らないため）。読み方画面の既読スキップは、押す度と未読の行で切れるので、1 回ずつの「読んだ所を飛ばす」にした。R10.2・R10.3・design.md SystemDic（読込画面の「やめる」の注を含む）は、完了までに実態に合わせる。
- 2.7 で文法の章 `book/src/grammar/block-structure.md` の「待ち方」を直したので、`.claude/skills/pasta-ghost-authoring/references/block-structure.md` の作り直し（`node book/tools/gen-skill-refs.mjs`）が要る。`.claude/skills` を書き換えるので開発者の許可を待つ。完了までに済ませる。
- 3.7 へ（エンジン）: `GLOBAL.stage_resume`（`pasta/shiori/event/play.lua`）が作る出し直しの 1 本に `read` が無く、`confirm_read` が未読と数えて、既読スキップモードを入にした直後に切へ戻す。読み方画面の「読んだ所を飛ばす」→ `＞演劇再開` が効かない。開発者の決定（2.7 と同じ）で pasta の側で直す。影響: `novel_story_test::second_lap_read_skip_stops_at_unread_straight_branch`（ignore 中）。
- R13.2 の名前の決まりは「ローカルの名前を、同じグローバルの中から `＞` で呼ぶグローバルシーンの名前と同じにしない」（影になるのを防ぐ）。自分のローカルを `＞欄` で呼ぶのは正しい使い方。design.md の 554・685 行目と tasks 3.6 の「`＞` の飛び先と同じでない」は、完了までに R13.2 の言い方へ揃える（3.6 のレビュー）。
- 3.7 へ（開発者の判断）: 物語の分かれ道（`・まっすぐ`・`・寄り道` など）はどれも選択肢の直後の 1 行だけで、既読スキップは選択肢の 1 本で必ず切れるので、R16.10 の「未読の行で止まる」が「選択肢で止まる」と見分けられない（3.3 のレビュー）。案: (a) 選択肢での停止で足りるとしてテストの名前を合わせる／(b) 分かれ道を 2 行にして未読・既読の対を見る。`GLOBAL.stage_resume` と `FRAME.reshow` の 1 本に `read` が無い件も一緒に直す。
- 開発者の決定（2026-12-11）: 物語の分かれ道（`・寄り道`・`・お礼`・`・まっすぐ`・`・迷う`、と `・手伝う`/`・しかたない` も同じ形なら）を 2 行にし、2 周目の既読スキップが既読の 2 行目を飛ばし、未読の 2 行目で止まるのを見本とテストで見せる。3.7 で辞書・テスト・待つ場面の契約の表の文言を揃える。
- 4.5 のレビュー: (1) 目次の残り 7 章は、設計の順に sample と system-screens の間（4.3 の 4 章・4.4 の branching・waiting-scene）と、system-screens と distribution の間（restore）に挟む。(2) `lua/shiori-events.md#onclose` の作例は `＆再生モード：演劇`＋`＞ゴースト終了` の形で、見本が避けている回りくどい 4 の形を見せている。5.3 の起票にマニュアル側の食い違いとして書き添える。
- 3.7 の済み（2026-12-11）: 出し直しと演劇再開の 1 本を既読に数える直し（716ce5f4）、戻る時の 1 本目を待つ間の演劇再開を形 return で組み直す直し（b30242a2）、分かれ道 5 つを 2 行にした（開発者が台詞を承認）。完了の時に、`.kiro/specs/completed/novel-talk-flow/tasks.md` の「出し直しの確定は未読扱い」のメモが古くなったことを直す。
- 2.8 の済み（2026-12-11）: 選択肢の表示の字は台詞と同じ部品で読み、条件を満たした後に組み立てる。表示の字の中の `＠`・`＄` は参照になり、単独の `＠`・`＄` は構文エラーになる（字として出すなら `＠＠`・`＄＄`）。公開済みの書き方の意味が変わるので、次のリリースノートに 1 行書く。SSP で読込画面の行を押して読込ができることは 5.1 で確かめる。
- 2.9 の済み（2026-12-11）: 待っている 1 本がどのローカルシーンの行でも（反応の答えも、選択肢の枝も）、今のシーンのローカルのイベントを選ばない（`PLAY.event_scene`）。完了済み `novel-talk-flow` の要件 8.7（同じローカルのイベントがもう一度届くと頭から走らせる）と逆になる。完了の時に、その要件の文に申し送りを書く。SSP での確かめは 5.1 の 2 回目で。
- 2.10 の済み（2026-12-11）: 出し直しと演劇再開の 1 本は、今のモードで待ち方を決め直す（既読スキップ入なら押さずに進む・オートなら時間・クリックならクリック待ち。1 本自身の `！クリック待ち` は先に効く。設定の 1 本はクリック待ちのまま）。設定の走り方の間の押下は既読スキップを切らない。完了済み `novel-talk-flow` の requirements 9.4・design 435・696 行の「もとと同じ待ち方」は古い。完了の時に申し送る。SSP での確かめは 5.1 の 2 回目で。
- 2.11 の済み（2026-12-11）: 既読スキップは選択肢で止まっても入のまま（`confirm_read` は未読の演劇の 1 本だけで切）。演劇で待つ 1 本が無い間の押下（待つ場面の反応を選ぶ押下）は切にしない（`PLAY_EVENT.observe`）。完了の時に直す古い文: `.kiro/steering/novel-terms.md` 88 行、この spec の design.md 577 行、完了済み `novel-talk-flow` の requirements 13.3・13.5、design 356 行、tasks 103・106・133 行。SSP で、選択肢をマウスとキーの両方で選んで飛ばし続けるか、待つ場面で人物をダブルクリックした時の体感を、5.1 の 3 回目で見る。
- 2.13 の済み（2026-12-11）: 選択肢で選んだ枝と時間切れの飛び先は、選択肢を出したシーンのローカル変数（浅い写し）と引数を引き継ぐ。Reference と日時の変数は選んだ時のイベントの値。`＊OnChoiceSelectEx` のシーンには引き継がない。引き継いだ値は枝が別のグローバルシーンへ移っても残る（同じイベントの中の Call・Jump と同じ）ので、演劇の控えとスロットの `var` に前の画面のローカル変数が入る。ローカル変数が選択肢をまたぐ変更は、次のリリースノートに 1 行書く。
- 設定まわりの用語の決定（2026-12-11、開発者。独立の突き合わせで見つかったずれを 1 つずつ決める）: (1) タイトルとメニューの項目「読み方」を「設定」、シーン `＊読み方画面` を `＊設定画面` にする（再生モード「設定」で走る画面に同じ名を付ける。用語表 155 行の決まりと合う）。名前の直しは残りの議題（クリック待ちモードの言い方・既読スキップの言い方と対・戻る項目）が決まってから、辞書・テスト・マニュアル・用語表・要件と設計の文言をまとめて直す。
  (2) クリック待ちモードの言い方は命令の値にそろえる: 今の状態の行「クリック待ちは「＄待ち」だよ。」、選択肢 `＠？オートにする`・`＠？クリックにする`（表示の字は名前のまま）、選んだ後「オートにしたよ。」「クリックにしたよ。」。`＞待ちの欄` と `＄待ちの表示` は消す。
  (3) 既読スキップは議題 2 と同じ形で入と切の対にする: 今の状態の行に「既読スキップは「＄飛ばし」だよ。」を足し（クリック待ちと 1 行で）、選択肢 `＠？既読スキップを入にする　＆＄飛ばし≠「入」`・`＠？既読スキップを切にする　＆＄飛ばし＝「入」`、選んだ後「既読スキップを入にしたよ。」「既読スキップを切にしたよ。」。R10.3 の対を満たす。
  (4) 何もせずに出る項目は、設定画面・読込画面・保存画面とも `＠？やめる` 1 つにそろえる。戻り先は選んだ枝の条件で分ける（`・やめる　＆優先：１　＆＄開いた所＝「タイトル」` → `＞タイトル`、`・やめる` → `＞メニュー`）。戻り先は今と変えない。メニューの「演劇へ戻る」は別の意味なので変えない。
- 2.14 の済み（2026-12-11）: 生成コードは Call の attrs に書いた引数の数（`written`）を入れ、pasta の組み込みの命令（`pasta/builtin.lua` の印が付いた GLOBAL の関数）はその数だけを受け取る。`written` の無い手書きの呼び出し・シーン・ゴーストの GLOBAL の関数は今までどおり全部受け取る。生成キャッシュの版は「クレートの版＋内蔵スクリプトの MD5」。次のリリースノートに 1 行（組み込みの命令は呼び出し元の引数を受け取らなくなった・既存のキャッシュは 1 回作り直される）。
