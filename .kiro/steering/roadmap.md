# Roadmap

## 概要

pasta は、日本語 DSL（Pasta DSL）で書いた辞書を Lua へトランスパイルし、組込 LuaJIT で実行する「伺か」の SHIORI（`pasta.dll`）と、その周辺ツール（`pasta_check`・LSP・VSCode 拡張・利用者マニュアル）からなる。Phase 1〜11 で、プロパティアクセス・監査・マニュアル・ソースレベルデバッグ・アクターモデル駆動・配布物の形・現行実装の不具合の一掃までを完了した。2026-10-09 までに、リリースの CI 化、シーン名の別名、式の中の値なしの扱い、マニュアルの着せ替え、段階ごとに学べる hello-pasta の辞書も入った（下の「完了フェーズ」）。2026-10-11 までに、hello-pasta の新しいシェル、9 段目の選択肢の表示の直し、マニュアルの見出しへのリンクの検査も入った。2026-10-15 に、リリースの本文を見どころの紹介にした。2026-10-17 までに、撫で・つつきの反応のショートカット、実行時の失敗の出力の一本化、SSP を起動しない辞書の検査、シェルの説明の章、印刷用のページの廃止、結合テストの古いランタイムの写しの撤去も入った。同じ日に、止まる実行時エラーのバルーン表示と入門ガイドの絵 16 枚が入り、v0.4.0（主題「入門者にやさしく」）を出した。2026-10-18 に、辞書の検査の端のケース、入門ガイドと SSP のずれ（SSP の仮想の時刻を時報に効かせる）、窓際のぱすたさん（ghost_dev）からの要望の 2 本（アクターごとの表示の装い・縦書きのバルーンの列の扱い）が入り、v0.4.1 を出した。2026-10-19 までに、ゴーストから DLL の関数を LuaJIT の FFI で呼ぶ仕組み（`[loader] ffi`）、デバッグのポートが取れないときにデバッグなしで起動を続ける直し、pasta.dll のアイコンが入った。2026-10-23 までに、`pasta_check` を GitHub Release から単体で落とせるようにする直し（`pasta_check.zip`）、シーンからランダムトークと時報を止めたり再開したりする関数（`自動トーク停止`／`自動トーク再開`）、MCP から名前か位置で指名したシーンを再生するイベント（`OnPastaScene`・`OnPastaSceneAt`）が入った。同じ日に、外から `＞名前` の呼び出しとグローバル変数の代入ができるイベント（`OnPastaCallFunction`・`OnPastaSetSaveVariable`）、`REG:register` で 1 つのイベントにハンドラを重ねる仕組み、台詞を出さないイベントでチェイントークの続きが消えない直し、台詞の自動ウェイトと budoux の改行を書記素クラスタ単位にする直しも入った。同じ日に、pasta のスキル 3 本を `pasta-skills.zip` にしてリリースに添える直しが入り、v0.4.2 を出した。2026-10-24 に依存を更新した（PR#187）。同じ日に、0.4.3 の 4 本（セーブ・ログの表・サイドカーの TOML 化、mlua-stdlib の撤去と `@toml`、おすすめメニューをシーンで書く仕組み、`pasta_check release` が作者のフォルダを消す不具合の直し）と mlua 0.12 が入り、2026-10-25 に shiori4 の SHIORI3 互換モード（Windows 以外でも動く）が入って、v0.4.3 を出した。2026-10-31 に、日時変数の `＄季節`・`＄節句` を緊急の v0.4.4 として出した。2026-11-02 に、ponytail の 1 本目（`ponytail-lua-loader`）が入った。同じ日に 0.4.5 を廃止し、ponytail の残りを 0.5.0 へまとめた（開発者の決定）。2026-11-03 までに、ponytail の残りの 7 本（DSL のパーサ・シーン表と単語表・Lua のトランスパイラ・Lua のランタイム・エディタの道具・マニュアルの CI・SHIORI）が入り、ponytail は全部済んだ。同じ日に、シーンの属性を書いた順・型のまま実行時まで運んで Lua から読む仕組み（`SCENE.attrs`）、シーン名にぶら下がるシーンの数を読む関数（`シーン数`・`シーン数完全一致`）、DAP とキックの撤去（開発用のイベントとシーンマップに縮めた）、VSCode 拡張の開発の道具の SSP・areka の MCP への移行が入った。2026-11-04〜05 に、属性の残りの 2 本（場面の側の条件と `＆優先`・同名シーンの `＆重み`・`＆順番` と単語の値の重み）が入って v0.5.0 を、2026-11-06 に同じ話し手が続く行の前の改行を入れて v0.5.1 を、2026-11-07 に VSCode の着色の直しで v0.5.2 を出した。2026-11-12 に、VS Code を使わないエディタ `pasta-recipe` を 0.5.3 に決め（2026-11-14 に 0.6.0 へ上げた）、その前に要る 2 本（見出しの上の「▶ シーンを実行」とシーンのアウトライン・シーンを再生するイベントにローカル変数を渡す口）が入った。2026-11-14 に、VSCode 拡張の公開の道具 `@vscode/vsce` を 4.1.1 へ上げた（`vsce-4-upgrade`・PR #258。公開の道は main の `release-setup-check.yml` で確かめた）。

現在の主題は次のとおり。

- **0.6.0〜0.6.2**: VS Code を使わないエディタ `pasta-recipe`（x64・arm64）を v0.6.0（2026-11-14）で、時報の後のトーク時刻の直しと祝日・行事の日時変数を v0.6.1（2026-11-15）で、hello-pasta のネットワーク更新を v0.6.2（2026-11-15）で出した。v0.6.2 の後に、マニュアルを読む人の側から書き直す `manual-reader-first`（入門用のスターター `pasta-starter.nar`）と `hello-pasta-book-sync` が入った（まだリリースしていない）。2026-11-21 に `hello-pasta-book-sync` の仕組みを戻し、ネットワーク更新の置き場所を最新 Release の nar そのままにした（更新が届くのはリリースのときだけ。開発者の方針の変更）。
- **0.6.3〜0.6.6**: スターターの nar と保存変数 `＄＊デバッグ` のデバッグの入れ切り（`shiori-debug-toggle`）を v0.6.3（2026-11-21）で、「ゴーストをリロード」を v0.6.4（2026-11-23）で、行末の待ち（`line-end-wait`）を v0.6.5（2026-11-26）で、▶ の前にゴーストが落ち着くのを待つ直しとベースウェアとの取り決めの章（`novel-areka-contract`）を v0.6.6（2026-12-04）で出した。
- **0.7.0: ノベルゲームの、今の SSP で動く分（2026-11-20 棚卸の推奨・開発者の承認待ち）**。2026-11-19 の深掘りで Phase 13 を 0.7.0 から外し、残す物を棚卸で決めることにした。推奨は、骨子のフェーズ 1 の 10 本と `shiori-debug-toggle`（下の「0.7.0 の範囲」）。そのうち `novel-areka-contract` と `shiori-debug-toggle` は入って v0.6.6・v0.6.3 で出したので、残りはフェーズ 1 の 9 本だった。2026-12-08 までに 4 本（ト書き・柱・完全一致の場面選び・選択肢の条件と時間切れ）が入り、同じ日の棚卸で 2 組をまとめたので、残りは 3 本（`novel-talk-flow`・`novel-checkpoint-rollback`・`hello-novel-sample`）だった。この 3 本も 2026-12-11 までに入った。2026-12-18 に、組み立てを Rust へ移す `appearance-in-rust`・`sakura-build-in-rust` と `save-variable-defaults` を 0.7.0 に足した（開発者の決定）。
- **版がまだ決まっていないもの**: `scene-anchor-link`・`shiori4-v4-host`・`shiori4-v4-lua-api`・`novel-backlog-rollback`（フェーズ 2）・`novel-areka-output`（フェーズ 3）・`novel-state-reads`・`actor-enter-contract`。0.7.0 の次のゴールは、まだ決めていない。まとめは下の「版がまだ決まっていないもの」にある。2026-12-08 から、今のゴールの着地を遅らせない範囲で割り込ませてよい（版に縛らない）。
- **Phase 13: areka でノベルゲーム**。2026-10-10 の discovery で、合格ライン・通り道・台本の書き方・巻き戻しの方式を決め、spec を起こした。2026-11-19 の深掘りで骨子を決め、pasta の側を 3 つのフェーズ（今の SSP・SSP の対応待ち・areka 待ち）に分けた（下の Phase 13 の頭）。
- **Phase 11 の残り**: 文中のシーンリンク（`scene-anchor-link`）。どの版に入れるかは、まだ決めていない（下の棚卸の「開発者の判断が要るもの」）。

Phase 12（初心者向けの入門ガイド）は、2026-10-17 の入門ガイドの絵で完了した（「完了フェーズ」）。

このほか、リリース手順（spec `release-workflow`）の CI に合わせた書き換えと、CI での初回のリリース（v0.3.8）は済んだ（2026-10-10）。リリース手順は `release` スキル（`/release`）へ移し、spec `release-workflow` は完了にした（2026-10-11）。

**優先順位（開発者の方針）**: 0.4.0（主題「入門者にやさしく」）は 2026-10-17 に、0.4.1（致命的でない不具合と、窓際のぱすたさんからの要望の 2 本）は 2026-10-18 に出した。0.4.2（致命的でない不具合。2026-10-18 に範囲を決めた）は 2026-10-23 に出した。0.4.3（セーブの TOML 化・mlua 0.12・おすすめメニュー・SHIORI3 互換モード）は 2026-10-25 に、0.4.4（日時変数の `＄季節`・`＄節句`。緊急）は 2026-10-31 に出した。0.5.0（ponytail 監査の指摘の修正と属性関係の整備。2026-11-02 に 0.4.5 を廃止してまとめた）は 2026-11-05 に、0.5.1（同じ話し手が続く行の改行。即時の版）は 2026-11-06 に、0.5.2（着色の直し）は 2026-11-07 に出した。次の節目は 0.6.0（VS Code を使わないエディタ `pasta-recipe`。最優先）、0.7.0 の目標は、areka でノベルゲームが作れるようになること（2026-10-10。2026-10-29 に 0.5.0 から 0.6.0 へ、2026-11-14 に 0.7.0 へ順延）。ponytail 監査の指摘の修正は、2026-10-22 に版に縛らない隙間の spec にしたが、2026-10-23 に 0.4.3 に入れると決め直した。2026-10-24 に、0.4.3 をセーブの TOML 化（致命的な不具合）と mlua 0.12 の版に組み替え、ponytail は 0.4.5 へ移した（`ponytail-check-release` だけ 0.4.3 に残す）。ウェーブは、今のゴールの範囲の spec だけで組む（2026-10-16）。致命的な不具合は、見つかりしだい割り込ませる。致命的でない不具合は、次の 0.4.x に入れるかを開発者が決める（2026-10-17 に 0.4.1 へ回した方針の続き。2026-10-18 に `lua-cmodule-robustness` を 0.4.2 に入れた）。2026-10-29 に、0.4.5（ponytail）の次の 0.5.0 を「属性関係の整備」にし、ノベルゲームを 0.6.0 へ順延した（開発者の決定。属性は窓際のぱすたさんの「開示の階段」とノベルの分岐の両方の土台で、早めに仕上げておきたい）。2026-11-14 に、0.5.2 の次の版を 0.6.0 にした（開発者の決定。pasta-recipe の版。0.5.3 は出さない）。ノベルゲームは 0.7.0 へ送った。同じ日に、時報の直後にランダムトークが続けて出る不具合の直し（`onhour-talk-recount`）を、即時の版 0.6.1 にした（開発者の決定）。2026-12-08 に、版が決まっていない spec を、今のゴールの着地を遅らせない範囲で、ウェーブの空いた席に割り込ませてよいと決めた（開発者の決定。下の「版がまだ決まっていないもの」が、版に縛らない割り込みの候補）。

## 運用ルール

- `## Specs (dependency order)` は未完了の spec 専用（`/kiro-spec-batch`・`/kiro-spec-status` が読む）。完了したら `[x]` にし、次の棚卸で「完了フェーズ」へ畳む。
- Dependencies は論理的な依存に加え、**同じソースファイル（関数・領域）を触る spec を同じウェーブに置かない**ための順序を含む。同じウェーブの spec は、互いのソースを触らずに並走できる。マニュアルの同じページの別の節を触ることと、Lua のテストの一覧（`crates/pasta_lua/tests/lua_specs/init.lua`）に 1 行ずつ足すことは許し、後から入る側が rebase で合わせる（テストの一覧は 2026-10-22 の棚卸で足した）。
- 個々の経緯・決定は各 spec（`.kiro/specs/completed/<name>/`）と git 履歴が持つ。ここには要約だけを置く。
- **規模の上限は 1 spec 30 タスク**。超えるものは要件の段で切る。一度切り出した spec を、上限を少しまたぐ理由でさらに削らない。**30 タスクを超えない範囲で、同じ場所を直すバグなどの小さい spec は 1 本にまとめてよい**（まとめた spec は相手の brief の「件 N」になる。手順の正本は `/kiro-next` のスキルの Step 5「Fold」）。

## 前提として確定している方針

後続の spec が前提にするもの。詳細は各完了 spec とマニュアルの内部設計パートにある。

- **マニュアルが権威**: mdBook（`book/`）が利用者向け情報と内部設計の唯一の権威。挙動を変えたら同じ変更でマニュアルを直し、`node book/tools/gen-skill-refs.mjs` でスキル `references/` を再生成する（CI の `--check`・`link-check.mjs` が鮮度とリンクを見る）。
- **現行実装を正とする**: 旧仕様・吸収台帳の記述は材料であり規範ではない。
- **デバッグ**: Rust ホスト型 DAP バックエンドを `pasta_lua` に内蔵。単一 DLL・opt-in・127.0.0.1 固定。ポートが取れなければ、警告を出してデバッグなしで起動を続ける。
- **Lua と Rust の分担**（2026-12-11 の discovery で開発者が決めた）: コルーチンに関わる所（場面の進行）は Lua に置く。静的な計算と組み立てが主で大きくなってきたロジックから Rust へ移す。新しい仕組みは Lua で試作し、複雑になってコンパイラの助けが欲しくなったら Rust へ移す。移すときも Lua の同じ名前のモジュールを薄い殻として残し、`scripts/` での差し替えと Lua のテストを生かす。最初の 2 本は `appearance-in-rust` → `sakura-build-in-rust`。出力を 1 バイトも変えないことを合否にし、速さは測って記録するだけにする。
- **FFI**: pasta.toml の `[loader] ffi = true`（既定は無効）で LuaJIT の FFI を開く。`ffi.load` は `pasta_lua` の `runtime/ffi_load/` の置き換えが受け、深いパス・ANSI に無い文字のフォルダ・隣の依存 DLL でも DLL を読む。C モジュールの `require` は使えない。
- **エンジン**: コアは宿主非依存でアクタースレッドに pin。シーンキックは即時再生のみ。
- **LuaJIT 2.1**: `coroutine.close`・`<close>` が無い。中断したコルーチンは参照を外して GC に任せる。
- **シーン名の別名**: pasta.toml の `[scene.alias]` で定義する。既定の表は 7 件（`会話 → OnTalk`・おすすめメニューのシーン 3 件・ボタンの名前 3 件）で、書いたキーだけ既定を置き換える（空の配列で消す・見出しだけなら既定のまま・既定とぶつかれば読み込みエラー。2026-10-24 `recommend-menu-scenes`）。完全一致の 1 段だけで、キー正規化の前段で登録・検索の両側に効く。
- **式の中の値なし**: 式の中の nil は、算術なら 0、連結なら空文字列とみなし、ログを出さない。
- **リリース**: タグ `vX.Y.Z` の push で `.github/workflows/release.yml` が検証・ビルド・公開まで行う。ビルドした成果物は git で追跡しない。シェルの画像は追跡を続ける。配布物は `pasta.dll.zip`・`hello-pasta.nar`・`pasta-starter.nar`・VSIX・`pasta_check.zip`・`pasta-skills.zip`・`pasta-recipe.x64.zip`・`pasta-recipe.arm64.zip` の 8 つで、GitHub Release には、それにリリースの全件の一覧を足した 9 つを添える（`pasta-skills.zip` は 0.4.2 で `pasta-skills-release-asset` が、pasta-recipe の zip は `pasta-recipe` が足し、`pasta-recipe-multiarch` が x64・arm64 の 2 つに分けた）。
- **hello-pasta の辞書**: 1 段 1 ファイル（`dic/01-boot.pasta`〜`13-calendar.pasta`）で、段階表は `crates/pasta_sample_ghost/STAGES.md`。全段が起動することをテストが確かめる。
- **入門ガイド**: Claudia が全編を語る（`getting-started` に限った執筆規約の例外）。段の章と段階辞書を逐語で照合する（`book/tools/tutorial-check.mjs`）。辞書を変える spec は、同じ変更で入門の章の作例を直す。絵は `book/SCREENSHOTS.md` の手順で撮り直す。
- **マニュアルの見た目**: mdBook のまま「Claudia のマニュアル」。台詞は顔アイコン付きの部品で書く（記法は `book/AUTHORING.md`）。案内役は Claudia とアンソニーで、デバッグの部（`book/src/debug/`）だけは emo2 の 2 人（むらさき・エモ）、hello-pasta の紹介ページだけは見本ゴーストの 2 人（女の子・男の子）である（章ごとの配役は `book/tools/talk/talk.mjs`）。印刷用のページ（`print.html`）は作らず、章の印刷はテーマが受け持つ。
- **実行時の失敗**: シーンが生きている間の失敗は、`pasta/failure.lua` の `FAILURE.report` が、その場所に `【種類：対象（説明）】` の表記とログ 1 行を出す。切り替えは pasta.toml の `[logging] balloon_warning`。新しい種類は `FAILURE.LABEL` に足す。スクリプトが止まるエラーは `pasta/shiori/stop.lua` が受け、`【スクリプトのエラー：…】`・`【時間切れ：…】` の表記を `200 OK` と `X-Error-Reason` の行で返す（`balloon_warning = false` なら、これまでどおり 500）。
- **辞書の検査**: `pasta_check validate` が pasta.dll と同じ規則で辞書を検査し、`pasta_check release` の段 4 の関門と VSCode 拡張の保存のときの診断にもなる。検査を足すときは報告の種類 `FindingKind` に足す。
- **マニュアルの章の数**: 章の総数を数える 3 つの検査（`book/tools/verify-scripts-test.mjs`・`talk/talk-test.mjs`・`gen-skill-refs-test.mjs`）は、`SUMMARY.md` の章と突き合わせる（2026-11-03 `ponytail-manual-ci`）。章を足す spec が総数を合わせる手間は無い。部ごとの決め打ち（`verify-scripts-test.mjs` の入門の章・内部設計の章の数、`verify-content.mjs` の `INTERNALS_CHAPTERS` など）は残るので、その部に章を足す spec は合わせる。マニュアルの検査は、全部の PR とリリースの関門で走る。
- **解析の上限**: 1 行の括弧の深さは 64 段まで、1 つの式の演算子は 256 個までで、超えると構文の誤り。大きな数も構文の誤りにする（2026-11-02 `ponytail-dsl-parser`）。新しい書き方を足す spec は、この上限の中に置く。
- **エディタの道具**: `pasta_lsp` は VSCode 拡張の WASM の解析器だけ（tower-lsp は撤去）。TextMate の文法は `grammar.pest` を写し、`tmGrammar.test.ts` が照合する。文法を足す spec は、両方を同じ変更で直す（2026-11-03 `ponytail-editor-tooling`）。
- **辞書の検査の順**: 飛び先などの検査（`pasta_check` の `validate/references.rs`）は、読めない辞書が無いとき（`skip_reasons` が空のとき）だけ走る。検査を足す spec は、この順を保つ。
- **アクターの装い**: アクターごとの表示の装いは pasta.toml の `[actor."名前"].font` に書き、タグ列（`\f[…]`・`\f[default]`）は `pasta_core` の `ActorFont` が作る。出し入れは `pasta/shiori/actor_style.lua` が受け持つ。1 つのスポットを複数のアクターで共有できる。
- **SSP の仮想の時刻**: `pasta/shiori/clock.lua` が受け持つ。SSP 2.9.18 の TimeMachine は pasta.dll の読む OS の時計まで仮想にするので、時刻の飛びで次の正時を決め直し、間隔は飛びを差し引いて数える。
- **budoux の列**: budoux は、列を動かすタグ（`\n`・`\n[…]`・`\c`・`\_l[…]`）の所で数え直し、列の字数を吹き出しごとに持ち越す（1 つの応答の中だけ）。
- **自動トークの停止**: `GLOBAL.pause_auto_talk`／`resume_auto_talk`（別名 `自動トーク停止`／`自動トーク再開`）。印は `STORE.auto_talk_paused` で、セッションの間だけ効く。止めている間は `virtual_dispatcher.lua` が OnTalk・OnHour・止まっている場面の続き（キックと `OnPastaScene` の 2 ビート目からも）を出さない。1 ビート目は流す。止めている間にシーンが `yield` で続きを作ると、警告して再開する（`act.lua` の `ACT_IMPL.yield`）。
- **シーンを再生するイベント**: `OnPastaScene`（大域・ローカルの名前の完全一致）と `OnPastaSceneAt`（ファイルと行）を `pasta/shiori/event/scene_play.lua` が受ける。デバッグの有効は設定の値で判断し、ポートは要らない（`@pasta_debug`）。見つからないときは `FAILURE.report` の表記を出す。外からのイベントの口を足す spec は、この置き方に揃える。
- **外からのイベント**: `OnPastaCallFunction`（`＞名前` の呼び出し）と `OnPastaSetSaveVariable`（グローバル変数の代入。値は Reference1 の文字列、型は Reference2 の `number`・`string`・`boolean`・`delete`。省けば `string`）を `pasta/shiori/event/external_control.lua` が受ける。いつでも有効。見つからないときは `OnPastaScene` と同じ失敗の表記を出す。
- **ハンドラの重ね**: `REG:register(id, fn)` で 1 つのイベントにハンドラを重ねる（`pasta/shiori/event/register.lua`。`REG` のメタテーブルの関数で、表のキーではない）。新しく登録したものから呼び、`nil`・`false` なら次へ、`true` なら 204、文字列・コルーチンならその応答にする。全部が見送ったら `REG[id]`、それも無ければイベントと同じ名前のシーン。ハンドラごとに新しい act を渡す。
- **チェイントークの続き**: 台詞（`talk`・`choice`）を出さなかったシーンは、待っている続き（`STORE.co_scene`）に触れない（判定は `sakura_builder.lua` の `BUILDER.speaks`）。台詞を出したシーンが割り込むと続きを捨て、`＊チェイントーク中断` があれば、割り込んだシーンの台詞をその台詞で置き換える。キック・`OnPastaScene`・`OnPastaSceneAt`・エラーは、`STORE.co_preempt` の印で黙って捨てる。外からクリックやイベントを受ける口を足す spec は、どちらの扱いにするかを決める。
- **シリアライズは TOML**: pasta が読み書きする値・ファイル・Lua の部品の書式は TOML にする。JSON は、作者の要望で求められるまで入れない（2026-10-24 開発者の方針）。型つきの値を 1 つ受けるだけなら、書式でなく Reference で型を渡す。DAP・LSP の JSON はプロトコルが決めているので対象外。残っていた JSON は、2026-10-24 に `mlua-stdlib-removal`・`toml-serialization` が追い出した。`@pasta_persistence` のセーブファイルは `save.toml` で、読めないものは `save.toml.broken` へ退避して空から始める。
- **台詞の 1 文字**: 自動ウェイト・`chars_*` の判定・budoux の改行は、拡張書記素クラスタを 1 文字として数える（`unicode-segmentation`。`sakura_script/tokenizer.rs`・`line_breaker.rs`）。

## 完了フェーズ（要約）

| Phase | 主題 | spec |
| ----- | ---- | ---- |
| 1–2 | SSP プロパティの読み書きと DSL 統合（`act:set_property`・`get_property`・`＄％`） | property-write-helpers, shiori-event-test-framework, shiori-async-talk, property-dsl-extension |
| 3 | 全クレートの脆弱性監査・コード簡素化（外部挙動不変） | audit-pasta-core, audit-pasta-dsl, audit-pasta-lua, audit-pasta-shiori, audit-pasta-check, audit-pasta-lsp, audit-pasta-sample-ghost, audit-dependency-supply-chain, audit-workspace-patterns |
| 4 | 利用者マニュアル（mdBook・静的サイト・GitHub Pages）と権威化・内部設計パート | pasta-user-manual, pasta-manual-syntax-highlight, pasta-manual-debugging, manual-ssot-authority, pasta-runtime-internals-doc |
| 5 | VSCode からの `.pasta` ソースレベルデバッグ | pasta-lua-debug-feasibility, pasta-vscode-lua-debug, pasta-source-map, debug-startup-logging, pasta-debug-break-coalesce, pasta-debug-lua-view-toggle |
| 6 | 移植可能・再実行型のコード総合レビュー＆改善ループ | review-improvement-loop（常駐・初回完走 2026-06-12） |
| 7 | 宿主非依存エンジンコア（アクタースレッド）とシーン再生キック | pasta-actor-feasibility, pasta-actor-runtime, pasta-scene-kick, pasta-scene-kick-from-cursor |
| 8 | バルーン表示品質（段落区切り改行・立ち絵の復旧） | sakura-script-newline, actor-surface-restore |
| 9 | 起動堅牢性（長パス・非 ANSI パスのモジュール解決、ロード失敗の可視化） | lua-require-robustness |
| 10 | 配布物の形（同梱バルーンの `updates.txt`） | pasta-check-bundled-balloon（v0.3.7 で公開） |
| 11 | 現行実装の不具合の一掃（文字列リテラル・生成コードの安全性・コールバックの再開・検索キー・設定とログ・シーンの内部名・アクタープロキシ・グループ化・セレクター・連結演算子・Call の文脈・段落区切り） | dsl-literal-fixes, dsl-codegen-runtime-safety, callback-resume-unification, scene-search-key-normalization, pasta-toml-logging-consistency, scene-identity-format, actor-proxy-act-delegation, act-token-grouping-fix, search-selector-indices, string-concat-operator, call-execution-correctness, paragraph-break-tag-only-talk |
| 11 | シーン名の別名（`＊会話` を OnTalk の既定の別名にする）、式の中の値なしの扱い（算術なら 0・連結なら空文字列） | scene-name-alias, expr-nil-coercion |
| 12（前半） | 段階ごとに起動できる hello-pasta の辞書と段階表、マニュアルの「Claudia のマニュアル」への着せ替えと台詞の部品 | hello-pasta-tutorial-stages, manual-claudia-theme |
| 12（本文） | 入門ガイドの本文を、段階表に沿った 16 章（入口・準備 2・段の章 13）の物語に書き直した。段の章と辞書の逐語の照合、本文の検査、目次の開閉の持ち越しを足した | getting-started-story-guide |
| 12（シェル） | hello-pasta の立ち絵をイラストにして当たり判定を足した。9 段目の選択肢を 1 行に 1 つずつ出す（設定 `choice_newlines`）。マニュアルのリンク検証が見出しの実在まで見る | hello-pasta-shell-art, choice-line-layout, manual-link-anchor-check |
| 11 | 実行時の失敗の出力の一本化（`【種類：対象（説明）】`・`pasta/failure.lua`・`[logging] balloon_warning`）、結合テストの古いランタイムの写しの撤去、止まるエラーのバルーン表示（`pasta/shiori/stop.lua`・`200 OK` と `X-Error-Reason`） | failure-output-unification, shiori-test-support-runtime, runtime-error-balloon |
| 12（仕上げ） | 撫で・つつきの反応を決まった名前のシーンで書けるようにし、入門の 8・9 段目を書き直した。マニュアルにシェルを自分の絵にする章を足した。入門ガイドに実機の絵 16 枚を載せ、撮り直しの手順（`book/SCREENSHOTS.md`）を置いた | touch-poke-shortcuts, manual-shell-guide, getting-started-screenshots |
| — | SSP を起動しない辞書の検査（`pasta_check validate`・`release` の段 4 の関門・VSCode 拡張の保存のときの診断） | pasta-check-dic-validate |
| — | 印刷用ページの動画の参照の直しと、印刷用ページの廃止（章の印刷はテーマの `@media print`） | manual-print-media-refs, manual-print-page-removal |
| — | リリースの CI 化（タグの push で crates.io・Marketplace・GitHub Release へ公開。認証は OIDC、成果物の git 追跡を解除） | release-ci |
| — | リリース手順（版の決定 → 版の更新の PR → リリースタグの push → リリース CI の結果の確認）。リリース CI に合わせて書き換え、CI での初回のリリース（v0.3.8）を済ませ、手順を `release` スキル（`.claude/skills/release/`）へ移した | release-workflow |
| — | リリースの本文を、見どころの紹介（Claudia の口調）にし、全件の一覧を Assets に添える | release-notes-highlights |
| — | 動的単語参照 `＠＄`（旧文法仕様の将来項目 B2） | dynamic-word-reference |
| —（0.4.1） | 辞書の検査の端のケースと代用品の置き換え、SSP の仮想の時刻を時報に効かせる（入門ガイドと SSP のずれ）、アクターごとの表示の装い（`[actor."名前"].font`）、縦書きのバルーンの列の扱い（budoux の数え直しと列の持ち越し） | pasta-check-validate-edges, tutorial-ssp-gaps, actor-display-style, vertical-balloon-lines |
| —（0.4.3） | セーブファイル・`@pasta_log` の表・ソースマップのサイドカーを TOML にする（読めないセーブは `.broken` へ退避）、mlua-stdlib の 6 つのモジュールを外して `@toml` を足す（`OnPastaSetSaveVariable` の型は Reference2）、おすすめメニューを辞書のシーンで書く（`[scene.alias]` は書いたキーだけ置き換える）、`pasta_check release` の危ない引数の組み合わせを段 1 の前に断る、mlua を 0.12 に上げる、shiori4 の SHIORI3 互換モード（`shiori_get_api(3)`・エンジンをインスタンスごとに持つ・Linux・macOS でビルドとテスト）（2026-10-25 リリース） | toml-serialization, mlua-stdlib-removal, recommend-menu-scenes, ponytail-check-release, mlua-0-12-upgrade, shiori4-v3-portable |
| —（0.4.4） | 日時変数の `＄季節`・`＄節句`（緊急。2026-10-31 リリース） | date-var-season-sekku |
| —（0.5.0） | ponytail 監査（2026-10-19。8 つの領域を正しさ・安全・負荷・テスト・速さ・無駄の順に見た）の指摘の修正。ローダのキャッシュと同じモジュール名、解析を辞書の大きさに比例させて括弧と演算子に上限、シーン表・単語表の死んだ API と `fast_radix_trie` の撤去、Lua ブロックを書いたとおりに出す、Lua のランタイムの不具合と写し、構文の誤りを本当の位置に 1 件・tower-lsp の撤去、マニュアルの検査を全部の PR とリリースの関門に、unload なしの FreeLibrary・`Key:` の行（2026-11-02〜11-03。2026-11-05 リリース。`ponytail-check-release` は 0.4.3、`ponytail-lua-debug` は DAP を捨てるので閉じた） | ponytail-lua-loader, ponytail-shiori, ponytail-dsl-parser, ponytail-editor-tooling, ponytail-lua-scripts, ponytail-lua-transpiler, ponytail-core-registry, ponytail-manual-ci |
| —（0.5.0） | シーンの属性を書いた順・型のまま実行時まで運び、Lua から `SCENE.attrs` で読む（宣言・条件・フラグを 1 つの倉に。受け継ぎは `merge_attrs` の 1 か所）。場面の側の条件（`＆＄＊経験値≧500`）と `＆優先` で、名前で選ぶ候補をそのときの変数の値で絞る（選ぶ前に Reference と日時を自動で転記）。同名シーンを `＆重み`・`＆順番` で選び、単語の値に `＠数` の重みを付ける。シーン名にぶら下がるシーンの数を読む `シーン数`・`シーン数完全一致`。DAP とキックを撤去し、`[debug] enabled` を開発用のイベント（`OnPastaSceneAt`・`OnPastaDumpVariables`）を許す旗とシーンマップに縮めた。VSCode 拡張の開発の道具を SSP・areka の MCP へ移した（2026-11-05 リリース） | scene-attribute-store, scene-count, debug-mcp-runtime, vscode-mcp-client, scene-condition-attributes, scene-pick-modes |
| —（0.5.1・0.5.2） | 同じ話し手が続く行（継続行と、同じアクターを書き直した行）の前に `[actor."名前"] line_newlines` の幅の改行を入れる（2026-11-06 リリース）。0.5.2 は spec なしの VSCode の着色の直し（2026-11-07 リリース） | actor-line-newlines |
| —（0.6.0） | VS Code を使わないエディタ `pasta-recipe`（Tauri 2 ＋ Vite ＋ Monaco。x64・arm64 の 2 つの zip）と、そこからゴーストを動かす操作（シーンの ▶・リロード・保存変数の表と書き換え・値を入れて実行。実行の流れは `editors/shared/` で VSCode 拡張と共有）。VSCode 拡張の「▶ シーンを実行」と 2 階層のアウトライン、`OnPastaScene`・`OnPastaSceneAt` でローカル変数に値を入れて始める再生、`@vscode/vsce` 4.1.1（2026-11-14 リリース） | vscode-scene-outline-play, scene-play-locals, pasta-recipe, pasta-recipe-dev-actions, pasta-recipe-multiarch, vsce-4-upgrade |
| —（0.6.1・0.6.2） | 時報のシーンを出したら次のトークの時刻を数え直し、`OnSysResume` でスリープ明けのおしゃべりを出す。日時変数の `＄祝日`・`＄行事`（`calendar.csv`）。マニュアルのダウンロードのページ（2026-11-15 リリース）。0.6.2 は、hello-pasta が SSP のネットワーク更新で最新になる仕組みと、pasta-recipe の窓の並びの覚えと説明動画（2026-11-15 リリース） | onhour-talk-recount, date-var-calendar, manual-download-page, hello-pasta-network-update, recipe-demo-video |
| —（0.6.3〜0.6.6） | マニュアルを読む人の側から書き直した（入門は「まず会ってみる」から・入門用のスターター `pasta-starter.nar`・hello-pasta の台詞と絵・文法の部の並び・デバッグの部を「編集ツールとデバッグ」に）。hello-pasta のネットワーク更新の置き場所は、最新 Release の nar そのまま（2026-11-21 に方針を改めて、main から組み立てる仕組みを戻した）。保存変数 `＄＊デバッグ` でデバッグを入れ切りし、VSCode 拡張と pasta-recipe にトグルを足した（v0.6.3、2026-11-21 リリース）。「SHIORI をリロード」を「ゴーストをリロード」に（v0.6.4、2026-11-23）。行末の待ちを行の途中と別に字の種類ごとに設定する（v0.6.5、2026-11-26）。▶ の前に `get_status` でゴーストが落ち着くのを待つ直しと、ベースウェアとの取り決めの章 `book/src/reference/baseware-contract.md`（取り決めの版 1）と areka への依頼書 7 通 `doc/areka-requests/`（v0.6.6、2026-12-04） | manual-reader-first, hello-pasta-book-sync, shiori-debug-toggle, line-end-wait, novel-areka-contract |
| —（0.7.0 の分・未リリース） | ト書きの行を実行時にさくらスクリプトへ流す（日本語の名前の別名表 `[cue.alias]`・ベースウェアの判定 `pasta.baseware`・覚えた値は返した応答に入った物だけ確定）。柱の `＆名前：値` を、場面に着いたときのト書きとして差し込む（`pasta/pillar.lua`・着いた時の知らせ・ロードの口）。完全一致の Call `＞＞` と `[scene] match = "exact"`。選択肢の行の条件と時間切れの飛び先（`pasta/choice_route.lua` に振り分けを取り出した）、`！select` のミリ秒化（互換の無い変更）。柱 `＆再生モード` で演劇と設定を 1 行ずつ返して待つ走り方（`pasta/play.lua`・`OnPlayNext`・クリック待ちモードと既読スキップ）。演劇の 1 本ごとの控えと、読込で一番新しい控えから再開する仕組み・スロットの保存と読込。見本のノベル `hello-novel`（SSP の物語。タイトル・保存・読込・設定の場面）とマニュアルのノベルの部（`book/src/novel/`。見本の辞書と逐語で照合する `novel-check.mjs`）（2026-12-06〜12-11） | cue-command-runtime, scene-stage-attributes, scene-exact-match, choice-condition-timeout, novel-talk-flow, novel-checkpoint-rollback, hello-novel-sample |
| —（版に縛らない・未リリース） | main の CI（`build.yml` の job `build`）に arm64 の pasta.dll のビルドの行を足し、壊れたことに PR とリリースの関門で気づけるようにした（配布物は変えない。2026-12-08） | pasta-dll-multiarch |
| —（0.4.2） | ゴーストから DLL の関数を LuaJIT の FFI で呼ぶ（`[loader] ffi`・`ffi.load` の置き換え。深いパス・ANSI に無い文字のフォルダ・隣の依存 DLL）、`pasta_check` を GitHub Release から単体で配る（`pasta_check.zip`）、シーンから自動トークを止める・再開する（`自動トーク停止`／`自動トーク再開`）、MCP から指名したシーンを再生する（`OnPastaScene`・`OnPastaSceneAt`）、外から `＞名前` を呼ぶ・変数を書く（`OnPastaCallFunction`・`OnPastaSetSaveVariable`）、`REG:register` でハンドラを重ねる、台詞を出さないイベントでチェイントークの続きを捨てない（割り込みには `＊チェイントーク中断`）、台詞の自動ウェイトと改行を書記素クラスタ単位にする、pasta のスキル 3 本を `pasta-skills.zip` で配る（2026-10-23 リリース） | lua-cmodule-robustness, pasta-check-release-asset, ontalk-suppression, scene-play-event, external-control-events, reg-handler-chain, chain-talk-interrupt, talk-grapheme-clusters, pasta-skills-release-asset |

ロードマップを置く前の初期開発（DSL・トランスパイラ・ランタイム・SHIORI・alpha リリースなど）の spec も `.kiro/specs/completed/` にある。

### 常駐 spec（再実行型・`completed/` へ移さない）

- `review-improvement-loop` — レビュー領域 × 7 次元の改善ループ

### 却下（2026-10-01）

- `pasta-sstp-live-output`（SSTP/`\![raise]` による push 出力）— 目的はシーンキックで達成済み。新しい動機が生じたら、その動機から新規に起票する。
- `pasta-authoring-window`（`*.pasta` 編集・プレビュー専用ウィンドウ）— VSCode で実現済み。VSCode 非依存のオーサリング環境が必要になったら再検討する。

### 統合して閉じたもの（2026-10-29）

- `call-attribute-filter`（呼ぶ側の `＞シーン＆k＝v`）— 2026-10-29 の discovery（ghost_dev「ぱすた開発」の要件メモ。窓際のぱすたさん「開示の階段」）で、条件は場面の側に書く（`＊雑談_今の部屋　＆＄＊経験値≧500`）と決め、新しい spec `scene-condition-attributes` に統合した（開発者の決定）。2 つは役目が重なる。呼ぶ前にローカル変数を入れれば（`＄気分＝「高」` → `＞告白`、受ける側は `＊告白　＆＄気分＝「高」`）、場面の側の条件だけで呼ぶ場所ごとに絞れるので、呼ぶ側に条件を書く書き方は、ローカル変数では書けない事例が出るまで作らない。旧 brief は git の `1c88e1e5` で読める。この roadmap の古い節に残る `call-attribute-filter` は、`scene-condition-attributes` と読み替える（Call の文法・`parse_action.rs`・`element_gen.rs` の Call は触らない見込みなので、ファイルの重なりは減る）。

### 統合して閉じたもの（2026-11-02）

- `ponytail-lua-debug`（`pasta_lua/src/debug` の監査の指摘。Lua 表示で `.pasta` のブレークポイントが死ぬ・ステップが抜けない・数の表示・DAP の無応答・行ごとの費用・死んだコード）— 2026-11-02 の要件ディスカッションの後に閉じた（開発者の決定）。VSCode デバッガー（DAP）の連携を捨て、SSP・areka の MCP 経由に移す方針が出たためである（セッション「Pasta DSL MCP移行検討」の discovery。版は同じ日に 0.5.1 から 0.5.0 に改めた）。直す対象の大半（`dap/`・`session/`・`transport/`・`wiring/`・`breakpoints`・`hook`・`inspect` など、約 6.2k 行）は、DAP と一緒に消える。残る部品（`source_map/`・`playscene.rs` の `resolve_position`・設定で有効かの判定。約 1.6k 行）への指摘は、DAP 撤去の `debug-mcp-runtime`（0.5.0）が受け継ぐ。受け継ぐ指摘は 6 つある。
  - `playscene.rs`・`scene_index.rs` の `#![allow(dead_code)]`
  - 働きの無い `insert_file`
  - テストだけが使う対応表の問い合わせ
  - `canonicalize_pasta_file`
  - `DebugConfig::resolve` の引数と `from_file`
  - UNC の `file://` でホスト名が消えること

  `book/src/debug/source-level.md` の「切り替えても `.pasta` のブレークポイントは有効」は事実と違うが、`vscode-mcp-client` がその頁ごと消すので、0.5.0 の外へは出ない。`ponytail-editor-tooling` が範囲から外した DAP の側の直し（`host` の廃止など）は、`vscode-mcp-client` が受け継ぐ。この spec の brief は git の `ae04a28b` で読める。

### 統合して閉じたもの（2026-11-19）

- `novel-variable-scope`（変数の保存の範囲を、セーブごとと全セーブ共通に書き分ける文法）— 2026-11-19 の discovery（ノベルゲームの深掘り）で閉じた（開発者の決定）。変数はローカルとグローバルの 2 種類のままにし、文法を足さない。**名前が「スロット」か `slot_` で始まるグローバル変数（`＄＊スロット好感度`）だけが、セーブのスロットに出し入れされ、ロードと巻き戻しで戻る。** ほかのグローバル変数は今のまま（終了しても残り、ロードしても戻らない。これが全セーブ共通の変数になる）。エンジン予約の `pasta_` で始まる名前も、戻らない側に入る。今のゴーストの辞書と `save.toml` は、そのまま動く。「スロット」は、作者向けの言葉としては初出である（マニュアルに無い。立ち位置の「スポット」と 1 字違い）。残った仕事（「スロット」で始まる変数を写し取る・表を取り替えずに戻す口。1〜2 タスク）は `novel-checkpoint-rollback` が持つ。2 つの頭は印が 2 種類あるだけで、`スロット好感度` と `slot_好感度` は別の変数である。英字の頭は下線まで含める。スロットの出し入れは、場面から呼ぶ関数で行う（`スロット保存`／`slot_save` など 4 つ。日本語と英字の名前を対で持つ。`novel-save-slots` の「決定（2026-11-19）」。開発者の決定）。保存できない値は `toml-serialization` の決まり（キーごとに外して警告）のままで、控えにも同じ物差しを当てる。スロットは `save.toml` の中の予約の表（仮に `pasta_slots`）に持ち、別ファイルを作らない。`スロット保存` のときだけ、その場で `save.toml` を書く（ほかの保存の時機は変えない）。スロットに入れる「続きの場所」は、何らかのマーキング文字列を保存するとだけ決め、中身はバックログの取り方と一緒に決める。旧 brief は git の `ecf45714` で読める。この roadmap と各 brief の古い節に残る `novel-variable-scope` は、この節と読み替える（文法・`element_gen.rs`・LSP・VSCode の着色とのファイルの重なりは無くなった）。

### 統合して閉じたもの（2026-11-20）

- `shell-element-click`（絵の中の当たり判定のクリックを、選択肢と同じ振り分けで場面へ届ける）— `novel-talk-flow` に入れて閉じた（開発者の承認。2026-11-19 の暫定設計の議論の議題 14）。暫定の設計に降りたら、中身のほとんど（今の場面のローカルシーンを先に探す・どのシーンも拾わないクリックは進める・画面の場面の決め方）が、`novel-talk-flow` と、今の条件の属性（`＆＄ｒ４＝「…」`）に吸収されていた。残る物（イベントのシーンを探す所を 1 つの関数にする・選択肢の振り分けを関数として取り出す）は、`novel-talk-flow` が持つ。元の brief と暫定の設計は、`.kiro/specs/completed/novel-talk-flow/merged-shell-element-click/` に移した。

## 0.7.0 の範囲：ノベルゲームの、今の SSP で動く分（2026-11-20 棚卸の推奨・開発者の承認待ち）

2026-11-19 の深掘りで、ノベルゲーム（Phase 13）を 0.7.0 から外し、「0.7.0 に残す物は、次の棚卸で決める」とした（下の Phase 13 の頭）。この棚卸の推奨は、**骨子のフェーズ 1（今の SSP で動く物）を 0.7.0 にする**ことである。areka を待たずに作れて、SSP の実機で確かめられる。見本のノベルも、背景と舞台を使わない SSP の物語にすると決めてある（2026-11-19。骨子の 8 章の 13）ので、入門の文章まで 0.7.0 で閉じる。フェーズ 2（SSP の対応待ち）とフェーズ 3（areka 待ち）の spec は、版を決めない。開発者が頼んだ `shiori-debug-toggle` も、ほかの spec とファイルを共有しないので、0.7.0 に入れる推奨にした。開発者が承認するまで、この範囲は推奨である。

- **ウェーブの数**: `act.lua` を持てるのは 1 つのウェーブに 1 本なので、`act.lua` を触る 4 本（`cue-command-runtime`・`scene-stage-attributes`・`scene-exact-match`・`choice-condition-timeout`）は 1 本ずつ入れ、2026-12-08 までに全部入った。同じ日の棚卸で、`novel-save-slots` を `novel-checkpoint-rollback` へ、`manual-novel-guide` を `hello-novel-sample` へまとめた（どちらも 30 タスクの上限の内）。残る 3 本は前の spec の後にしか入れないので、spec のウェーブが 3 つと、リリースで 4。2026-12-11 までに 3 本とも入り、残りはリリースのウェーブだけである。
- **入った物**: `novel-areka-contract`（2026-11-29）は v0.6.6 で、`shiori-debug-toggle`（2026-11-21）は v0.6.3 で出した。0.7.0 に残ったのは、ノベルのフェーズ 1 の 9 本だった。2 本をまとめて 7 本になり、2026-12-11 までに全部入った（`novel-talk-flow` 12-09・`novel-checkpoint-rollback` 12-10・`hello-novel-sample` 12-11）。ノベルの SSP の実機の確かめも、`hello-novel-sample` の `manual-verification.md` に済んだと記録してある。
- **足した物（2026-12-18 開発者の決定）**: さくらスクリプトの組み立てを Rust へ移す `appearance-in-rust`・`sakura-build-in-rust` と、セーブ変数の既定値の `save-variable-defaults` を 0.7.0 に入れた。ノベルの 7 本が入った後の棚卸で決めた。
- **範囲の外**: `novel-backlog-rollback`（フェーズ 2）、`novel-areka-output`（フェーズ 3）、`shiori4-v4-host`・`shiori4-v4-lua-api`（ノベルに依らない。版は未定）、`scene-anchor-link`（下の「版がまだ決まっていないもの」）。割り込みの `pasta-dll-multiarch` は 2026-12-08 に入った（0.7.0 の範囲には入れていないが、次のリリースで出る）。

| 順 | spec | 要件定義 | 規模 | 始められる時期 |
| -- | ---- | -------- | ---- | -------------- |
| 1 | novel-areka-contract | Opus | 8〜10（文書だけ） | **完了（2026-11-29。v0.6.6 で出した）**。取り決めの章 `book/src/reference/baseware-contract.md`（取り決めの版 1）と、依頼書 7 通・対応表 `doc/areka-requests/`。依頼は areka#527 で受けられた |
| 2 | cue-command-runtime | Opus | 15〜17（ト書き） | **完了（2026-12-06）**。ウェーブ 1（2026-12-05）。2026-11-20 に柱を `scene-stage-attributes` へ分けた。SSP のウィンドウモードの外の重ね順で 1 増えた |
| 3 | shiori-debug-toggle | Opus | 12〜15 | **完了（2026-11-21。v0.6.3 で出した）** |
| 4 | scene-stage-attributes | Opus | 7〜9（柱） | **完了（2026-12-06）**。ウェーブ 2。`cue-command-runtime`（`act.lua`・`sakura_builder.lua`・`shiori/act.lua`・`scope_gen.rs` を共有する。別名表も引く）の後 |
| 5 | scene-exact-match | Opus | 9〜11 | **完了（2026-12-07）**。ウェーブ 3（`act.lua`・文法を共有する。`scene-stage-attributes` とは `act.lua` の別の関数だけを共有する） |
| 6 | choice-condition-timeout | Opus | 6〜8 | **完了（2026-12-08）**。ウェーブ 4（`act.lua`・文法・`scope_gen.rs` を共有する）。2026-11-20 に `novel-talk-flow` から分けた |
| 7 | novel-talk-flow | Opus | 15〜18 | **完了（2026-12-09）**。先の 4 本は全部入った。話者の名前を `novel-areka-output` へ移せば 14〜17 |
| 8 | novel-checkpoint-rollback | Opus | 16〜20（控えと再開・スロット） | **完了（2026-12-10）**。`novel-talk-flow` の後。2026-11-20 に巻き戻しの行の分を `novel-backlog-rollback` へ分けた。2026-12-08 に `novel-save-slots` を件 2 としてまとめた |
| 9 | hello-novel-sample | Opus | 23〜29（見本とノベルの章） | **完了（2026-12-11）**。2026-12-08 に `manual-novel-guide` を件 2 としてまとめた。SSP の実機の確かめと、`.nar` を SSP に落とす配布の確かめも済んだ |
| 10 | appearance-in-rust | Opus | 16〜20（見た目の記録・装い・タグを Rust へ） | **ウェーブ 1（2026-12-18）**。2026-12-18 に開発者が 0.7.0 に入れた |
| 11 | sakura-build-in-rust | Opus | 22〜27（組み立て本体を Rust へ） | ウェーブ 2 の見込み。`appearance-in-rust` の後（`sakura_script/`・`talk-output.md` を共有する） |
| 12 | save-variable-defaults | Opus | 8〜11（pasta.toml の表）・13〜17（DSL） | **ウェーブ 1（2026-12-18）**。`appearance-in-rust` とソースを共有しない |
| 13 | 0.7.0 のリリース（`release` スキル） | Opus | — | ウェーブ 3 の見込み。上の全部の後 |

## 棚卸（2026-12-18・main `f25b5489`）

前回（2026-12-08・main `84352c7c`）の後に、0.7.0 の残りの 3 本が入った。`novel-talk-flow`（2026-12-09）、`novel-checkpoint-rollback`（2026-12-10）、`hello-novel-sample`（2026-12-11）。前回のウェーブ 1 と、見込みのウェーブ 2・3 が全部入った。spec のほかに、`pasta.log` の日ごとのローテート（PR#332）、`/kiro-impl` の最初の既定ブランチの取り込み（PR#331）、日本語の書き方のスキル `japanese-writing`（PR#334）が入った。起票は 2 回あった。2026-12-11 の discovery「Lua から Rust へ移す所」で `appearance-in-rust`・`sakura-build-in-rust`（PR#329）、2026-12-15 の discovery「アクターの登場の命令」で `actor-enter-contract`（PR#333）。`hello-novel-sample` の 5.3 で `novel-state-reads`・`save-variable-defaults` も起票した。リリースはしていない（最新は v0.6.6）。未完了は 10 本（常駐の `review-improvement-loop` を除く）、完了は 230 本。作業中のブランチは無い。

- 今のゴールは 0.7.0 である（v0.7.0 のタグはまだ無い）。ノベルの 7 本は全部入り、ノベルの SSP の実機の確かめも、`hello-novel-sample` の `manual-verification.md` に済んだと記録してある。
- 同じ日に、開発者の決定で `appearance-in-rust`・`sakura-build-in-rust`・`save-variable-defaults` を 0.7.0 に足した。最初はリリースだけのウェーブを組んだが、この 3 本を入れて組み直した。
- 測り直したのは、足した 3 本（どれも初めての測り。brief の最後に「2026-12-18 棚卸の再測定」を書いた）。

### 即時修正（spec なし・本棚卸で実施して閉じた）

- この roadmap — 足した 3 本を「0.7.0 の範囲」の表と台帳に置き、「版がまだ決まっていないもの」から外した。入った 3 本を「完了フェーズ」の 0.7.0 の分の行に畳み、台帳から消した（`novel-checkpoint-rollback` の行は `[ ]` のまま残っていた）。「0.7.0 の範囲」と Phase 13 の順番の表を完了に直し、残る spec の Dependencies から入った spec を外した（`novel-state-reads`・`save-variable-defaults` は頭になった）。`act.lua`（950 行）と `sakura_builder.lua`（966 行）の行の数を今に直した。概要の「版がまだ決まっていないもの」に、前回の後に起票した 5 本を足した。
- `steering/product.md` — 完了の数（230）、最終更新、現在地（ノベルの 7 本が入り、3 本を足した）。`steering/structure.md` — 見本のノベル `hello-novel` の置き場所とテスト、マニュアルの部の並び（ノベルの部）、照合の道具 `novel-check`。`steering/tech.md` — マニュアルの CI の `novel-check` と、起動の条件の hello-novel の辞書。ルートの `README.md` — マニュアルの部の表にノベルの部、`pasta_sample_ghost` の行に hello-novel。`crates/pasta_sample_ghost/README.md` — 頭の 1 行と木の図に hello-novel。
- `hello-novel-sample` の `manual-verification.md` の「残り」（右クリックの「終了」は最後の通しで済んだ）と、`design.md`・`tasks.md` の自分の記録の古いパス（`completed/` を足した）。
- 確かめて閉じたもの: 入った 3 本の申し送りは、後の brief（`novel-areka-output`・`novel-backlog-rollback`・`novel-state-reads`・`save-variable-defaults`）と、完了した spec の頭の申し送りの節に入っている。見どころに載せる変更は、下の「次のリリースへの申し送り」に 3 項目ある。マニュアルの `debug/validate.md` の組み込みの名前の一覧は、スロットの 4 つを含む 30 個そろっている。マニュアルの章の数の決め打ち（入門 18・内部設計 10・スキルの生成の表 33）は合っている。入った spec の古いパスは、完了の記録の中のほかには残っていない。
- spec へ預けたもの: `novel-checkpoint-rollback` の 6.1 の「戻る時の 1 本目に字の無い `\p` の行き来が出る」件（完了の棚卸で扱うはずが、どこにも申し送られていなかった）を、組み立てを Rust へ移す `sakura-build-in-rust` の brief に書いた。取り決めの章の「SSP の実機で確かめていない物」に残る音のタグ（`hello-novel-sample` と `novel-checkpoint-rollback` で確かめた）は、取り決めを版 2 に上げる `actor-enter-contract` の brief に書いた。

### 統合・分割・改名

- なし。

### 起票と、バックログに残したもの

- 起票: なし（この棚卸の間には無い。前回の後の起票は上の 5 本）。バックログは前回のまま。

### 要件定義のモデル

3 本とも Opus。いちばん Fable に近いのは `save-variable-defaults`（既定値を書く口は pasta.toml の表か、DSL の書き方か）だが、案は 2 つに絞れていて、絡み合う問いが 3 つに満たない。組み立てを Rust へ移す 2 本は、出力を 1 バイトも変えないことが合否で、公開の口を変えない。

### ウェーブ（2026-12-18）

0.7.0 の頭は `appearance-in-rust` と `save-variable-defaults` の 2 本で、ソースを共有しないので並べる。`sakura-build-in-rust` は `appearance-in-rust` の後にしか入れない。

| spec | 子孫 | 種別 | 規模 | 要件定義 |
| ---- | ---- | ---- | ---- | -------- |
| appearance-in-rust | 約 4（`sakura-build-in-rust`。ゴールの後の `scene-anchor-link`・`novel-areka-output`・`novel-backlog-rollback` も） | 基盤（Lua の見た目の記録・装い・タグを Rust へ移す。開発者が 0.7.0 に入れた） | 16〜20 | Opus |
| save-variable-defaults | 0 | 機能（セーブ変数の既定値を書く口が無い。開発者の頼み） | 8〜11（pasta.toml の表）・13〜17（DSL の書き方） | Opus |

開始コマンド（`/kiro-next` の報告と同じ形。俯瞰の頁が、この塊をコピーのボタンつきで出す）:

```
Wave 2本
Opus
/kiro-start appearance-in-rust
/kiro-start save-variable-defaults
```

同じウェーブの約束:

- どちらも、組み込みのモジュールの登録（`crates/pasta_lua/src/runtime/module_registry.rs`）に新しいモジュールを足さない。`appearance-in-rust` は今の `@pasta_sakura_script` に足す。`save-variable-defaults` は既定値を `PersistenceConfig`（`loader/config/sections.rs` → `persistence.rs`）か `@pasta_config` で渡す。
- `appearance-in-rust` は、`pasta/save.lua`・`loader/config/`・`pasta_check` の検査（`validate/`）を触らない。
- `save-variable-defaults` は、`sakura_script/`・`appearance.lua`・`actor_style.lua`・`tag.lua`・`talk-output.md` を触らない。
- どちらも、リリースの席（`release.yml`・`release.ps1`・`.claude/skills/release/`）と `Cargo.lock` の依存の追加に触れない（新しいクレートは要らない）。

ゴールに入っていて取らなかった頭: なし。ゴールの後の頭: `actor-enter-contract`・`novel-state-reads`・`shiori4-v4-host`。

### その先のウェーブ（2026-12-18 の見込み）

次の棚卸で測り直して確かめる見込みである。ウェーブ 2 で 0.7.0 の spec が尽き、ウェーブ 3 がリリースになる。

| ウェーブ | spec | 入る条件 | 要件定義 |
| -------- | ---- | -------- | -------- |
| 2 | sakura-build-in-rust | `appearance-in-rust` が入る（`sakura_script/`・`talk-output.md` を共有し、見た目の記録の Rust の口を使う） | Opus |
| 3 | 0.7.0 のリリース | `sakura-build-in-rust`・`save-variable-defaults` が入る | — |

```
Wave 2（見込み）1本
Opus
/kiro-start sakura-build-in-rust
```

```
Wave 3（見込み）リリース（0.7.0 の spec は 0 本）
/release 0.7.0
```

### 見つけた穴

- `novel-checkpoint-rollback`: 止まるエラーの見出し「止まるエラーの控えと応答」と STOP の「控え」の語を、要件 16.8 の字のとおりには改めずに残した（完了のときに「開発者に確かめる」とした件。どこにも記録されていなかった）。改めるなら、`book/src/internals/shiori.md` の見出しの名前が変わり、`execution-model.md`・`internal-modules.md`・`loader.md`・`debug.md` の言及とスキルの references の生成し直しが要る（小さい）。
- 舞台（areka）を使う見本は、起票していない（`novel-areka-output` の brief に「別の spec。areka の実装の後」とあるだけ）。バックログの行へ戻る巻き戻しと areka の実機の確かめは、`novel-backlog-rollback`・`novel-areka-output` が持つ。
- `appearance-in-rust`: brief の今の状態に、控えの `pasta/checkpoint.lua`（`CHECKPOINT.push_screen`）が `APPEARANCE.write_all` を呼ぶことが抜けていた。`sakura_builder.lua` は `APPEARANCE.tag_at` を 6 か所で呼ぶので、Lua の写しを消すとタグごとに Rust を呼ぶ。写しを `sakura-build-in-rust` まで残すか、測って決めるかを要件で決める。
- `sakura-build-in-rust`: `hello-novel-sample` の後、まとめ（`merge_consecutive_talks`）が `close_parallel` を呼び、選択肢の印に Lua の表（`var`）が付くようになった。まとめた表は Lua が読み書きする（`play_frame.lua`・`shiori/act.lua`）ので、まとめは同じ形の Lua の表を返し、`BUILDER.build` は別の呼び出しのまま残す。殻は `BUILDER.speaks`・`BUILDER.last_choice_timeout` と、Lua のテスト 4 つが使う `BUILDER._internal` の 9 つも残す。`\p` の行き来をまとめるのは出力を変えるので、移した後の別の段にする（規模 22〜27、まとめを入れると ＋2）。
- `save-variable-defaults`: `[persistence]` は型の誤りを黙って既定に戻す（`pasta-toml.md`）ので、壊れた既定値で読み込みを止めるなら別の表にする。`＄＊既読スキップモード` は起動のたびに `切` を入れるので、「値が無いときだけ入れる」既定値にはならない。
- 1,000 行に近いソース: `act.lua`（950 行）・`sakura_builder.lua`（966 行。`sakura-build-in-rust` が Rust へ移す）。テストの大きいファイル（`validate_parity_test.rs` 1,538 行・`play_event_test.lua` 1,934 行など）は、ソースでないので分けない。

### 開発者の判断が要るもの（ウェーブは止めない）

- **0.7.0 の次のゴール**（未設定）: 版の決まっていない 7 本のどれを次の版にするかを決める。リリースの後の棚卸は、ゴールが無いと全部を候補にして測る。頭は `actor-enter-contract`（取り決め版 2。`novel-areka-output` の前）・`novel-state-reads`（見本の DSL の穴）・`shiori4-v4-host`。
- **0.7.0 の範囲**: ノベルの 7 本は推奨のまま全部入り、2026-12-18 に 3 本を足した（開発者の決定）。表の見出しの「承認待ち」は、リリースのときに外す。
- 前回からの持ち越し: 話者の名前と曲のフェードの持ち主（推奨: `novel-areka-output`）、`parse_speed_test` の揺らぎの直し方、`shiori4-v4-host`・`shiori4-v4-lua-api` の版、会えた日数を数える spec を起票するか（推奨: 起票する）、`SOUL.md` §2・§5 の記述、`steering/structure.md` の作り直し、ghost_dev の emo2 開発のフォルダに残る撮影の保存データとログ。
- **止まるエラーの「控え」の語**（`novel-checkpoint-rollback` の完了で「開発者に確かめる」とした件）: 要件 16.8 の字のとおりに見出しと語を改めるか、今のまま残すか。推奨: 今のまま残す（ノベルの控えと取り違える読み手が出たら改める）。
- `review-improvement-loop`（常駐）が次に回るときは、v0.6.6 の後のコードを基準にする。

### 人手の確認が残っている項目

- `manual-reader-first` の実機の確かめの残り: pasta-recipe の画面での操作（入門の「▶ シーンを実行」「値を入れて実行…」「新しいファイル」と、`calendar.csv` の `Ctrl+S` の保存）。nar を SSP にドロップして入れる経路での、hello-pasta とスターター（`my-ghost`）の初回の起動。スターターの nar は v0.6.3 から配っている。
- `shiori-debug-toggle` の実機の確かめ: 環境変数 `PASTA_DEBUG` を外した機械で、保存変数 `＄＊デバッグ` と `pasta.toml` の `[debug] enabled` で ▶ が働き・止まること、道具のトグルの「無効にする」が効くこと（開発者の機械には `PASTA_DEBUG=1` が入っていて、外さないと「無効にする」が必ず効かない）。
- `manual-reader-first` の後の判断待ち: emo2 の顔アイコン（`book/src/img/emo2/`）は、フリーシェル「コンフィズリー」（ゆゆぴか さん）の絵から作った。伺か関連物として使い、作者への確認は開発者が事後に行う。
- 気づき（`manual-reader-first` の実機の確かめ）: 変数の値に `\` が入っていると、台詞に出すときにさくらスクリプトとして読まれる（Windows のパスを入れた `＄ｒ０` の文字が欠ける）。値にさくらスクリプトを入れる使い方もあるので、直すかどうか・どう直すかは開発者の裁定が要る。
- 取り決めの章が「SSP の実機で確かめていない物」として挙げる物のうち、SSP のウインドウモードと早送りキーを有効にした設定は、見本のノベルが使わないので確かめていない（0.7.0 のリリースは止めない）。音のタグは、`hello-novel-sample` の実機の確かめで鳴った（章から外すのは `actor-enter-contract`）。
- `onhour-talk-recount` の実機の確かめ（ghost_dev の「ぱすた開発」に頼む）: 仮想の時刻で年をまたいだ時報の後の間隔、復帰の種類ごとの `OnSysResume` の回数と Reference0、短いスリープでの `OnSysSuspend` と最初の秒の順番。崩れたら起票する。
- リリースの失敗した job の再実行の読み方は、まだ確かめていない（下の「リリース」。v0.6.4 の失敗はタグの打ち直しで済ませた）。
- 手元の `release.bat`（Windows PowerShell 5.1）で、`pasta_check.zip` と `pasta-skills.zip` の段を含めて通しで走ることを確かめる（`pasta-check-release-asset`・`pasta-skills-release-asset`）。`release.bat` は PR#249 で `crates/pasta_sample_ghost/` へ移った。
- 3 人以上のシェルで `char*` のおすすめメニュー（Reference4・Reference5）を実機で確かめる（`recommend-menu-scenes` が公開の後に回した）。
- `ponytail-shiori` の DllMain の道（ゴーストの切り替えと SSP の終了が今と同じに見えること）は、SSP の実機で確かめられれば確かめる（任意）。
- `vscode-mcp-client` の実機の確かめの残り: 「保存変数を表示」を、`debug-mcp-runtime` の入った pasta.dll で SSP の実機に通す。areka でも 3 つのコマンドを通す（pasta.dll の側と共有の MCP クライアントは `pasta-recipe-dev-actions` の実機の確かめで通ったので、VS Code の画面の操作だけに絞るかは開発者が決める）。
- `scene-pick-modes` の動きが変わる点（囲まない単語の値の最後の `＠数` が重みになる）が、外のゴースト（emo2・窓際のぱすたさん）の辞書に当たらないかを確かめる（リポジトリの辞書には無かった）。

## Phase 11 の残り: 属性セマンティクスとシーンリンク

### 境界戦略

- **分割理由**: シーン属性を 2 つに分けた（2026-10-04）。保持・継承・読み出し（`scene-attribute-store`）と、Call の属性フィルター（`call-attribute-filter`）。どちらも 0.5.0 で済んだ（`call-attribute-filter` は 2026-10-29 に `scene-condition-attributes` へ統合し、2026-11-05 に入った）。実行時の失敗の出力の 2 本（`failure-output-unification`・`runtime-error-balloon`）は、2026-10-17 までに完了した。
- **共有接点**: `crates/pasta_lua/pasta_scripts/pasta/act.lua`（950 行。2026-12-18）と `crates/pasta_lua/src/code_gen/element_gen.rs` は、1 ウェーブに 1 spec だけが持つ。`scene-anchor-link` が触り、`scene-exact-match`・`cue-command-runtime`・`novel-talk-flow` も触る。選択肢の出力（`pasta_scripts/pasta/shiori/sakura_builder.lua`）と選択肢の振り分け（`shiori/event/choice_select.lua`）は、`scene-anchor-link`・`scene-exact-match` と Phase 13 の spec が共有する。辞書の検査に検査を足す spec は、`scene-anchor-link`・`scene-exact-match` が飛び先の検査（`validate/references.rs`）を、`cue-command-runtime`・`novel-talk-flow` が設定の検査（`validate/config.rs`）を共有する。
- **シーン名の別名との関係**: 別名の解決は検索の入口（`search/context.rs`）でキー正規化の前に行う。属性の倉と条件（0.5.0）は、別名を当てた後の名前で属性を扱う。
- **結合テスト**: `pasta_shiori` の結合テストは、自己展開した本物のランタイムで動き、回避を書かない（`shiori-test-support-runtime`）。

### ウェーブ構成

| Wave | spec（並走可） | 種別 | ソースの持ち場 |
| ---- | -------------- | ---- | -------------- |
| 版は未定 | scene-anchor-link | 機能 | 文法・生成・`act.lua`・エディタのファイル（`scene-exact-match`・`novel-variable-scope` と共有する）に加え、`sakura_builder.lua`、`shiori/event/choice_select.lua`、`sakura_script/`（表示名を Lua の側で台詞として通してから `\_a` で包む案なら触らない）、VSCode 拡張の `wordRefDecorator.ts`（2026-11-03 の再測定で、箱が文法から規則を読むようになり、要らない見込み）、`pasta_check validate`（`references.rs`） |

`scene-attribute-store` は 2026-11-03 に、`scene-condition-attributes` は 2026-11-05 に入った（0.5.0）。Wave 1〜3 の 12 本と、先行させた `scene-name-alias`・`expr-nil-coercion`、失敗の出力の 3 本（`failure-output-unification`・`shiori-test-support-runtime`・`runtime-error-balloon`）は完了した（「完了フェーズ」の Phase 11）。

### 文中のシーンリンク（2026-10-08 起票）

台詞の中の語を Wikipedia のリンクのようにし、クリックでそのシーンへ飛べるようにする（`scene-anchor-link`）。

- **方式**:
  - 記法は `＠？シーン名`（`＠単語　` と同じく、空白か改行で終える）と `＠？シーン名「表示名」`。
  - 出力はさくらスクリプトの `\_a`（アンカー）で、`\q` ではない。`\q` だと、トーク全体が選択肢待ちになるため。
  - クリックは `OnAnchorSelectEx` を、選択肢の振り分け（`choice_select.lua`）と同じ規則で受ける。
  - `【】` で囲む案は、文法として唐突なので採らなかった。
- **飛び先が無いとき**: 選択肢と同じく 204 を返す。失敗の見せ方は `pasta/failure.lua` の出口に乗せる。飛び先の無いリンクの検査は、この spec が `pasta_check validate` に足す（選択肢の飛び先の検査 `validate/references.rs` を使える）。
- **ウェーブ**: `grammar.pest`・`parse_action.rs`・`element_gen.rs`・`act.lua`・`choice_select.lua`・`references.rs` を、`scene-exact-match` と共有する。そのため 1 本ずつ入れる。名前が当たって条件に合わないとき（今の選択肢は止まるエラー `SCENE_UNMET` を出す）に、それを受け継ぐか、決めてあった 204 にするかは、要件の議題（2026-11-12 の再測定）。

## Phase 13: areka でノベルゲーム（今の SSP で動く分と、ベースウェアを待つ分）

> **版の読み替え（2026-10-29 開発者の決定）**: ノベルゲームは 0.6.0 へ順延した（2026-11-14 に 0.7.0 へ送った）。この節で「0.5.0」と書いてあるのは、ノベルゲームの版のことで、今は 0.7.0 と読む。0.5.0 は「属性関係の整備」になった（上の「0.5.0 の範囲」）。`scene-attribute-store`・`scene-condition-attributes` は 0.5.0 へ移したので、下の順番の 2 番と 7 番は、0.7.0 の時点では入っている前提で読む。

> **2026-11-19 の深掘りで決めたこと（開発者の決定・承認）**: 骨子を先に決める discovery を行い、議題を全部閉じた。**骨子の全体は `.kiro/specs/completed/novel-areka-contract/final-model-2026-11-19.md` に在る（要件定義は、これを正として始める）。** spec ごとの決定は、brief 5 本（`novel-areka-contract`・`cue-command-runtime`・`novel-talk-flow`・`novel-checkpoint-rollback`・`novel-save-slots`）の「決定（2026-11-19。最終形）」の節に在る。台本を書く人の目線のまとめは同じ場所の `play-script-guide.md`、経緯は `discovery-2026-11-19.md`。この節の下の記述と食い違う所は、骨子と brief が正しい。最後の洗い直しで出た整理 5 件（骨子の 4 章）も、開発者との議論で閉じた。走り方は、呼び出しの対でなく、柱 `＆再生モード`（トーク・演劇・設定）で書く形に決まった。
>
> - **版**: Phase 13 を 0.7.0 から外す。「areka の準備待ち。版は未定」とする。0.7.0 に残す物は、次の棚卸（`/kiro-next`）で決める。**2026-11-20 の棚卸は、フェーズ 1 の 10 本を 0.7.0 にする推奨を出した（上の「0.7.0 の範囲」。開発者の承認待ち）。** フェーズ 2・3 の spec（`novel-backlog-rollback`・`novel-areka-output`）は版が未定。
> - **フェーズ**: pasta の側を 3 つに分ける。フェーズ 1 ＝今の SSP で動く物、フェーズ 2 ＝ SSP が対応すれば動く物、フェーズ 3 ＝ areka（合成した舞台）が要る物（前半は最低限、後半は重い物）。フェーズ 1（`cue-command-runtime`・`novel-talk-flow`・`novel-checkpoint-rollback` の控えと再開・`novel-save-slots`）は、areka を待たずに作れて、SSP の実機で測れる。どの版に置くかは、棚卸で決める。同じ台本を、SSP でも areka でも動かす（pasta が、ベースウェアを見てタグを直す）。
> - **モデル**: `cue-command-runtime`・`novel-talk-flow`・`novel-checkpoint-rollback` の要件定義は、Fable から Opus へ替える（絡み合う問いは、この discovery で決まった）。細かい決めごと（見本の置き場所・物語の長さ・Lua の範囲・マニュアルの章の割り方）は、要件定義に任せる。
> - **先に始められる物**: `novel-areka-contract`（文書だけ）は、areka を待たずに作れる。
> - **実機**: フェーズ 1 の芯（`\x` と `\![raise]` で 1 行ずつ渡す・待ちの間のクリック・貯めない区間・透明度と大きさの時間）は、SSP 2.9.34 で確かめた（`research-ssp-capabilities.md` の D 節）。ウインドウモードと音は、まだ見ていない。

2026-10-10 の `/kiro-discovery` で起こした（main `88c4bc0e`）。国産 10 系統・欧米 9 系統のノベルゲームのスクリプト仕様を調べ、pasta と areka の現在地と照らした。調査ノートは `.kiro/specs/completed/novel-areka-contract/` の `research-jp-engines.md` と `research-western-engines.md` にある。0.5.0 の目標（2026-10-10 開発者の決定）は、別リポジトリで開発中の areka で、ノベルゲームが作れるようになること。

### 決めたこと（開発者の決定）

| 論点 | 決定 |
| ---- | ---- |
| 合格ライン | 市販品の体裁。遊ぶ人は、クリック送り・セーブとロード・バックログと巻き戻し・既読スキップ・オート・設定・タイトル画面を使える |
| 通り道 | SHIORI とさくらスクリプトのまま。演出は `\![名前,引数…]` に載せる。pasta 専用の通り道（`pasta_novel` アダプタ・presentation event stream）は作らない |
| 画面 | 複数のシェルの組み合わせで作る。背景・登場人物・トークの出る場所が、それぞれシェル。普通の窓と全画面は areka に依頼する |
| アクター | 背景もトークの場所も、キャラと同じくアクターとして扱う。状態はサーフェス（例: `教室と窓：＠稲光`） |
| 台本の書き方 | 脚本の 3 層に当てる。柱＝`＊` と `＆属性`、ト書き＝`！` 行、台詞＝アクション行。新しい文法は作らない |
| ト書き | `！` 行を、実行時に `\![…]` として流す。dola が AST を直に読む構想から切り替えた。pasta は命令の名前を知らない |
| 柱 | 柱に書いた `＆名前：値` は、場面に入ったときに自動で打たれる `！名前（値）` である。流すのは、語彙の表にある名前だけ |
| フラグによる分岐 | Call の属性の絞り込みで書く。属性の倉は 1 つで、読み手は演出と絞り込みの 2 人。モードの切り替えは作らない |
| バックログと巻き戻し | 一覧は areka が持つ（pasta.dll に依らないベースウェアの機能）。pasta はさくらスクリプトに目印を埋める。目印はイベントの名前と ID を運ぶ（`\![play,mark,OnRollback,12]`。名前は仮）。areka は、選ばれた行の直近の目印のイベントを GET で送る。**2026-11-19 に方式を改めた**: 目印は、演劇の 1 本（アクション行）ごとに付ける。pasta は 1 本ごとに、再生位置（シーンの名前と行の番号）・変数・アクター状態を控え、戻るときは、シーンを頭から早回しして位置を合わせ、控えの状態を置く（さくらスクリプトは控えない）。セーブとロードも、同じ仕組みである。詳しくは `novel-checkpoint-rollback` の brief |
| 表示の進み具合に関わる機能 | **2026-11-19 に改めた**: pasta が、アクション行ごとにさくらスクリプトを 1 本返すので、どの行まで読んだかは pasta が知る。待つのはベースウェア（`\x`）。オートと高速再生の入切は、pasta が覚える。既読も pasta が覚える案が、承認待ちである（骨子 4 章の D） |
| システム画面 | areka が出すのは部品だけ（エレメント単位のクリック・シェルの中のバルーン・サーフェスの階層）。タイトル・セーブ・ロード・設定は、シェルとして組み、pasta の場面が動かす。見本を同梱する |
| 0.5.0 の外 | CG 鑑賞・回想・音楽室。全セーブ共通の変数があれば作者が組めるので、専用の仕組みは作らない |

### 境界戦略

- **分割理由**: 持ち場で分けた。areka との取り決め（文書だけ）、ト書きと柱を流す仕組み（2026-10-17 に 1 本にまとめた）、ノベル向けの出力、変数の保存の範囲（2026-10-17 に巻き戻しから分けた）、巻き戻しのための控え、セーブのスロット、エレメントのクリック、見本、入門の文章。pasta の中だけで作れてテストできる物（2〜9 番）と、areka の実装が無いと確かめられない物（10・11 番）を分けた。
- **areka との接点**: 語彙・イベント・設定の値の名前は、取り決めの章 `book/src/reference/baseware-contract.md` が 1 か所で持つ（`novel-areka-contract` で作った）。後続の spec は、名前をそこから引く。依頼を足す・変えるときは、文書を直してから、areka のセッションへ知らせる。areka のリポジトリを、pasta のセッションから書き換えない。
- **共有接点**:
  - `crates/pasta_lua/pasta_scripts/pasta/act.lua` は、1 つのウェーブに 1 つの spec だけが持つ。`cue-command-runtime`・`novel-talk-flow` が触る。Phase 11 の `scene-anchor-link`・`scene-exact-match` も触る。
  - 出力の組み立て（`pasta_scripts/pasta/shiori/sakura_builder.lua`）は、`cue-command-runtime`・`novel-talk-flow`・`novel-checkpoint-rollback` が触る。`scene-anchor-link` も触る。966 行あり（2026-12-18。ト書き・柱・選択肢の条件・ノベルの走り方が足した）、1,000 行に近い。組み立ては `sakura-build-in-rust` が Rust へ移す。その前に足す spec は、足す分を別のモジュールに分ける。`BUILDER.build` は込み入っているので、クリック待ちや `\x` の処理は、`actor_style.lua` のように別のモジュールに分ける。
  - 台詞の切り出し・自動ウェイト・budoux（`sakura_script/` の `tokenizer.rs`・`wait_inserter.rs`・`line_breaker.rs`）は、`novel-talk-flow` が触る（2026-10-23 の再測定では、`\x` で列を動かす `line_breaker.rs` の `column_move` だけ）。`scene-anchor-link` も、Rust の側を触るなら加わる。`line_breaker.rs` は 1,155 行だが、本体は 310 行までで、残りはファイルの中のテストである。テストを足す spec は `tests/sakura_script/` に置く。
  - 選択肢の振り分け（`shiori/event/choice_select.lua`）は、`novel-talk-flow`（2026-11-20 に `shell-element-click` を入れた）・`scene-anchor-link`・`scene-exact-match`・`cue-command-runtime`・`choice-condition-timeout` が共有する。振り分けは `choice-condition-timeout` が `pasta/choice_route.lua` の `CHOICE_ROUTE.route` に取り出した（2026-12-08）。後の spec はこれを呼ぶ。
  - 場面の関数を出すコード生成（`code_gen/scope_gen.rs`）は、`scene-attribute-store`・`cue-command-runtime`（2026-10-17 に `scene-stage-attributes` をまとめた）が触る。この順に置く。場面の関数の頭は `act:init_scene(SCENE, 書いたグローバル名, 書いたローカル名, 登録名, args, 行の表)` で、行の表は最後の引数である（`runtime-error-balloon` が入れた。`transpiler.rs` の `fill_line_maps` が後から差し込む）。引数を足す spec は、この形を保つ。
  - `act.lua` は 950 行あり（2026-12-18）、1,000 行に近い。`group_by_actor`・`merge_consecutive_talks` は `sakura-build-in-rust` が Rust へ移す。残る `scene-anchor-link` が足すなら、新しい入口を別のファイルに分ける。
  - 変数の書き方（`grammar.pest`・`code_gen/element_gen.rs` の `save.x`）は、どの spec も触らない（2026-11-19 に `novel-variable-scope` を閉じた。文法を足さない）。
  - 設定の読み込み（`loader/config/`）は、`cue-command-runtime`（別名表）と `novel-talk-flow`（ノベル向けの切り替え）が触る。
- **検証で分かった制約**（2026-10-10。詳しくは各 brief の「検証で見つかった穴」）:
  - NOTIFY のイベントにはさくらスクリプトを返せない。ノベル用のイベントは、すべて GET で送ってもらう。GET の応答は 5 秒以内に返す。
  - 場面の検索は既定で前方一致である（`＞第1章` は `第10章` にも当たる）。完全一致は `scene-exact-match` が入れた（`[scene] match = "exact"`・`＞＞`。2026-12-07）。見本が `match = "exact"` を使うかは、`hello-novel-sample` の要件で決める。
  - 出力の組み立ては `\x`（クリック待ち）をほとんど知らない（装いの出し入れ `actor_style.lua` だけは知っている。2026-10-18）。`\x` の後で、段落の区切り・列の持ち越し・サーフェスの復旧・budoux の数え方がずれる（`novel-talk-flow`）。
  - 時刻の問い合わせ（`clock.lua` の `\![get,property,OnPastaClock,…]`）は、暇な `OnSecondChange` の応答に載る。ノベルの吹き出しを読む間にも返りうるので、巻き戻しの区切りにしない（`novel-checkpoint-rollback`。2026-10-18）。
  - 走りかけのコルーチンは控えられない。区切りにできるのは、場面が最後まで走った応答だけである（`novel-checkpoint-rollback`）。
  - 宣言行に書いた属性（`＊名前＆k：v`）は、`scene-attribute-store` で倉に入るようになった（Lua からは `SCENE.attrs` で読む）。
  - 柱に書いた `＆名前：値` のうち、`＄` で始まる条件と、選び方の予約の 6 つ（`優先`・`priority`・`重み`・`weight`・`順番`・`index`。`pasta_core` の `scene_types.rs`）は、演出として流さない（`cue-command-runtime`。2026-11-12 の再測定）。

### 順番

版ごとの並びは上の「0.7.0 の範囲」の表にある。ここには、フェーズの割り当てを置く（2026-11-20 の棚卸の再測定。分けた 4 本を含む）。

| spec | フェーズ | 規模 | 先に要るもの |
| ---- | -------- | ---- | ------------ |
| novel-areka-contract | 文書（3 つのフェーズを通して 1 本） | 8〜10 | 完了（2026-11-29） |
| cue-command-runtime | 1（ト書き） | 15〜17 | 完了（2026-12-06） |
| scene-stage-attributes | 1（柱） | 7〜9 | 完了（2026-12-06） |
| scene-exact-match | 1（ノベルに限らない） | 9〜11 | 完了（2026-12-07） |
| choice-condition-timeout | 1 | 6〜8 | 完了（2026-12-08） |
| novel-talk-flow | 1（話者の名前は 2） | 15〜18 | 完了（2026-12-09） |
| novel-checkpoint-rollback | 1（控えと再開・スロットを選ぶセーブとロード。2026-12-08 に `novel-save-slots` をまとめた） | 16〜20 | 完了（2026-12-10） |
| hello-novel-sample | 1（SSP の物語。背景と舞台を使わない。2026-12-08 に `manual-novel-guide` のノベルの章をまとめた） | 23〜29 | 完了（2026-12-11） |
| novel-backlog-rollback | 2（バックログの行へ戻る） | 4〜6 | `sakura-build-in-rust`（`novel-checkpoint-rollback`・`novel-areka-contract` は入った） |
| novel-areka-output | 3（舞台・並び・転換・ウインドウモードの位置・スポットの座標・`next`・`fastmode`・`fastforward`） | 11〜14 | `sakura-build-in-rust`・`actor-enter-contract`（`scene-stage-attributes`・`novel-talk-flow`・`novel-areka-contract` は入った） |

`shiori4-v4-host`・`shiori4-v4-lua-api` は、2026-11-20 の再測定で、ノベルに依らないと分かった（areka はさくらスクリプトのプレイヤーのままで、ノベルは版 4 を使わない）。版は未定。

並べられる組み合わせ（2026-10-17 と 2026-10-18 の棚卸で測った）: `novel-areka-contract`・`scene-attribute-store`・`novel-variable-scope` は、0.4.3 の `shiori4-v3-portable` とソースを共有しない見込み（2026-10-23）。`novel-areka-contract` と `scene-attribute-store` は、互いにも共有しない。`shell-element-click` は、2026-11-20 に `novel-talk-flow` に入れて閉じた。`novel-variable-scope` は `scene-attribute-store` と並べられる（`scene-attribute-store` が `partial.rs` と VSCode の文法定義を触らない約束で）。`cue-command-runtime` → `novel-talk-flow` → `novel-checkpoint-rollback` は、`act.lua` と `sakura_builder.lua` を共有するので 1 本ずつ入れる。

### areka の進み具合との関係

- 1〜9 番は、areka を待たずに、pasta だけで作れてテストできる。10・11 番は、areka が画面と音を出せるようになってからでないと、実機で確かめられない。
- areka には、音の層・複数のシェルを 1 つの窓に並べる仕組み・場面転換の演出・スクリプトへ届くキーボード入力が、まだ無い（2026-10-10・areka main `b3650b68`）。areka の側の作業が一番重い。**1 番を一番先に出して、areka の側が早く動けるようにする。**

### areka への依頼の出し方（開発者の指示）

- `novel-areka-contract` の最後のタスクで、areka のリポジトリのセッションへ依頼書を渡す。areka の側の `/kiro-discovery` が、それを areka の brief にする。
- 後続の spec が、要件定義や実装の途中で依頼を足す・変えるときも、同じ手順を踏む。そのとき、areka のセッションを立てて、同時に説明してもよい。各 brief の「areka への依頼」の節が、その入口である。

### spec の要件へ送った未定の項目

- 変数の保存の範囲の書き方 — 2026-11-19 に決めた。文法は足さず、名前が「スロット」か `slot_` で始まるグローバル変数だけがスロットに入る（上の「統合して閉じたもの（2026-11-19）」）。
- 条件つきの選択肢（フラグが立っているときだけ出す）— 2026-11-19 に決めた。選択肢の行に、シーンの宣言と同じ形の条件を書けるようにする（文法に足す。`novel-talk-flow` の brief）。
- 背景を柱にどう書くか（アクター指定行に並べるか、属性にするか）— `cue-command-runtime` の要件（柱の分）。
- ノベルを 1 本の配布物としてどう起動するか、動画が要るか — `novel-areka-contract` の要件。
- 数のしきい値（好感度が 50 以上、など）の書き方 — 2026-10-29 に決めた。場面の側に `＆＄＊好感度≧50` と書く（`scene-condition-attributes`）。

## 版がまだ決まっていないもの

どの版に入れるかを、開発者がまだ決めていない spec（2026-10-24 の棚卸で、出した 0.4.2 の節から移してまとめた）。**版に縛らない割り込みの候補**（2026-12-08 開発者の決定）: 今のゴールの着地を遅らせない範囲でだけ、ウェーブの空いた席に入れる。入れるのは、頭であり、ゴールの spec とソースを共有せず、ゴールが使う単独の席を取らず、そのウェーブの中で終わる見込み（上の見積もりが、ゴールの一番大きい spec の下の見積もり以下）で、人や外を待たない spec だけ。推奨は、上の棚卸の「開発者の判断が要るもの」にある。

- `scene-anchor-link`（2026-10-08 起票）: 中身は上の「Phase 11 の残り」の「文中のシーンリンク」にある。先に置いた `scene-condition-attributes` は入った。
- `shiori4-v4-host`・`shiori4-v4-lua-api`（2026-10-23 起票）: 中身は台帳の行にある。ノベルと同じリリースにする理由は無くなった（2026-11-20 の再測定）。`shiori4-v4-host` が `build.yml` を共有していた `pasta-dll-multiarch` は、2026-12-08 に入った。
- `novel-backlog-rollback`（2026-11-20 に `novel-checkpoint-rollback` から分けた）: フェーズ 2（SSP の対応待ち）。
- `novel-areka-output`（2026-11-20 に `cue-command-runtime`・`novel-talk-flow` から分けた）: フェーズ 3（areka 待ち）。
- `novel-state-reads`（2026-12-11、`hello-novel-sample` の 5.3 で起票）: 見本で見つかった DSL の穴のうち、pasta の側で直しきれなかった 2 つ（どれかのスロットに保存があるか・設定の場面から演劇を取っておいているかを読む）。書く口は要件の議論で決める。同じ日に起票した `save-variable-defaults` と、組み立てを Rust へ移す `appearance-in-rust`・`sakura-build-in-rust` は、2026-12-18 に 0.7.0 に入れた（上の「0.7.0 の範囲」）。
- `actor-enter-contract`（2026-12-15 の discovery で起票）: 取り決めを版 2 に上げ、並びの命令 `play,cast` をデスクトップでも使える `\![actor,enter|leave,…]` に揃える。出し直しと読込で、並びに居ないアクターの外見の記録が巻き戻らない問題も直す。`enter` を出す所は `novel-areka-output` に送った。

## 依存の更新（2026-10-24 起票）

2026-10-24 の `/update`（PR #187）で、互換の範囲の更新と、直しの小さい互換の無い更新（esbuild・ctor・socket2・wintf-winmsg-executor・jsdom）は入れた。直しが大きいか、確かめ方が要る 3 件を spec にした（開発者の依頼）。同じ日に、mlua 0.12 を止めている mlua-stdlib を外す spec と、JSON を追い出す `toml-serialization` を足して 5 本にした。同じ日の開発者の決定で、`toml-serialization`・`mlua-stdlib-removal`・`mlua-0-12-upgrade` を 0.4.3 に入れた（「次のリリースのタイミングで、mlua 上げちゃいたい」）。`vsce-4-upgrade`・`pest-2-9-4-upgrade` は 0.4.3 に入れない（版は未定）。

- **`mlua-stdlib-removal`・`toml-serialization`・`mlua-0-12-upgrade`**: 0.4.3 で入った（「完了フェーズ」）。経緯と決定は各 spec の `.kiro/specs/completed/<name>/` にある。
- **`vsce-4-upgrade`**: 2026-11-14 に入った（PR #258 で lock の vsce を 4.1.1 に。`glob` GHSA-3g3m は消え、`minimatch` GHSA-g3hv は eslint・typescript-eslint も `^10` を要るので残る）。公開の道（`verify-pat --azure-credential`・`show`）は main の `release-setup-check.yml` で 3.9.2 と 4.1.1 の両方で通った。本当の公開も v0.6.0 の `publish-vsce`（run 43570912709）で通った。記録は `.kiro/specs/completed/vsce-4-upgrade/research.md`。
- **`pest-2-9-4-upgrade`（2026-11-13 取り下げ）**: 上流の側で片付いた。pest 2.9.6 では stacker・psm が `pest_stack_guard` に移り、引き込むのはネイティブの 6 ターゲット（x86_64-pc-windows-msvc など）だけになった。wasm32 には入らないので clang は要らない。2026-11-13 の `/update` の互換の更新で pest 一式を 2.9.6 にし（`build-wasm.ps1 -Release` が通ることを確かめた）、spec を取り下げた。括弧の走査が pest の守りより先に走るので、64 段までの辞書の結果は変わらない（`ponytail-dsl-parser` の申し送り）。

## リリース（`release` スキル）

リリースの CI 化（`release-ci`）、リリース手順（spec `release-workflow`）の書き換え、CI での初回のリリース（v0.3.8）とその後片付けは、2026-10-10 までにすべて済んだ。タグ `vX.Y.Z` の push だけで公開まで進む。記録は `.kiro/specs/completed/release-workflow/first-ci-release.md` と、同じフォルダの `design.md` にある。手順は 2026-10-11 に `release` スキル（`.claude/skills/release/`）へ移し、spec は完了にした。手順を直すときは、スキルを直す。**残るのは、失敗した job の再実行の読み方の確認である**（v0.3.8 も v0.4.0（2026-10-17、run 39024925990）も v0.4.1（2026-10-18、run 39123004799）も v0.4.2（2026-10-23、run 39963557454）も失敗が起きなかった。v0.4.3 は最初の run 40173976849 が失敗したが、直したコミットでタグを打ち直した新しい run 40174683724 で出したので、job の再実行は使っていない。v0.4.4（run 41209054904）・v0.5.0（run 41927189136）・v0.5.1（run 42126080308）・v0.5.2（run 42354018129）・v0.6.0（run 43570912709）・v0.6.1（run 43654094444）・v0.6.2（run 43708163106）は失敗が起きなかった。v0.6.3（run 44877254332）も失敗が起きなかった。v0.6.4 は最初の run 45162060059 が関門の `cargo-deny` で落ちたが、v0.4.3 と同じく直してタグを打ち直した run 45167051222 で出したので、job の再実行は使っていない。v0.6.5（run 45844310838）・v0.6.6（run 47334392761）は失敗が起きなかった。失敗が起きたリリースで確かめる）。

- **以後のリリース**: 新しい作業ブランチ（ハーネスのワークツリー）で `/release` を実行する（版を指定するときは `/release 0.4.0`）。失敗した job の再実行の読み方（スキルの `procedure.md`「まだ実地で確かめていない読み方」）を確かめるまでは Opus で実行し、確かめたら Sonnet で実行する（開発者決定 2026-10-10）。
- **席**: リリースの実行中は、`release.ps1`・`release.yml` を触る spec を main へ入れない。
- **リリースの本文の作り直し**（2026-10-11 起票 `release-notes-highlights`）: 今の本文は、コミットの件名を全件並べた一覧で、何が良くなったのかを読み取れない（v0.3.8 は 57 行）。本文を、注目に値するいくつかの内容を Claudia（令嬢）の口調で紹介する文章にし、全件の一覧は Assets に添付する。spec 名は載せない。見どころは、版を上げるコミットでリポジトリのファイルとして書き、リリース CI が本文に使う（開発者の決定。公開の後で書き換える案と、機械だけで短くする案は採らない）。この spec は、`release` スキルの段 4 の「5 ファイルだけ」を変える。見出しには元になった PR の番号を付ける。公開済みの v0.3.8 の 1 本も、同じ形に直す（それより前は触らない）。areka のリポジトリの `areka-P0-release-notes-highlights` と、決定と議題をそろえてある。
- **運用の注意**（一回限りのセットアップで分かったこと）:
  - Azure のリソースを `az` で作る・変えるには MFA が要る。WAM（Windows のサインイン窓）でログインすると `RequestDisallowedByAzure` で弾かれる。`az config set core.enable_broker_on_windows=false` にしてからブラウザーで `az login` し直す。ワークフローのマネージド ID には関係ない。
  - Marketplace の Members の管理には、公式の CLI が無い（vsce・az・gh のどれも扱えない）。画面から行う。
  - setup-check の `verify-pat` が失敗すると、vsce のエラー文にマネージド ID の識別子が含まれ、ジョブのログに出る。秘密の値ではないので直さない（2026-10-10 決定）。

### 次のリリースへの申し送り

スキル `/release` が段 3 の手順 0 で読む（`.claude/skills/release/procedure.md`）。「次の版の更新のときに」と申し送る事は、ここへ 1 項目で足す。項目の頭に、書いたときの最新の版を「`v{その版}` の後」の形で書く（その版より後のリリースが済んだら、済んだものとして読み飛ばされる。消すのは、次に roadmap を触る PR）。版の更新の 7 ファイルの外を触る仕事は、ここへ書かずに、リリースの前に別の PR で片づける（残っていると `/release` は段 3 で止まる）。

- `v0.6.6` の後: `choice-condition-timeout`（PR #320）は互換の無い変更。見どころの「動きが変わる点」に、`！select` の時間が秒からミリ秒に変わったことを前後の例で載せる（`！select（１０）` → `！select（１００００）`、`act:choice_timeout(10)` → `act:choice_timeout(10000)`）。見どころの候補は、選択肢の行の条件（`＠？手を振る「手を振ってみる」　＆＄＊数≧３`）と時間切れの飛び先（`！select（１００００、時間切れ）`）。
- `v0.6.6` の後: `hello-novel-sample` で変わった点を見どころの「動きが変わる点」に載せる。選択肢の表示の字の中の `＠`・`＄` は参照になる（字として出すなら `＠＠`・`＄＄`）。ローカル変数と引数が、選択肢をまたいで枝と時間切れの飛び先へ引き継がれる。組み込みの命令は呼び出し元の引数を受け取らない（生成キャッシュは 1 回作り直される）。`＄＊既読スキップモード` は読み込みで `切` になり、クリック待ちモード・クリック待ち時間・音量は値が無ければ既定値を持つ。既読スキップは選択肢で切れない。見どころの候補は、見本ゴースト `hello-novel` とマニュアルのノベルの部。
- `v0.6.6` の後: ログのローテートを見どころの「動きが変わる点」に載せる。`pasta.log` は日付が変わると `pasta.log.1`・`pasta.log.2`… と番号が付き、`[logging] rotation_days`（既定 7、動かした日で数える）からあふれた古いログは自動で消える。前の版までに育った大きな `pasta.log` も、7 日分からあふれたときに消える。公開 API の `LoggingConfig` に `rotation_days` が増えた。
- `v0.6.6` の後: `save-variable-defaults` を見どころに載せる。`pasta.toml` の `[save.default]` に `＄＊` の変数の既定値を書くと、読み込みで値の無い変数にだけ入り、版を上げて足した変数にも届く（`[save.default]` の次の行に `"好感度" = 0`）。スロットの消去と読込の後にも入る。数値と文字列のほかの値、`既読スキップモード`、`pasta_` で始まる名前などは読み込みを止める（`pasta_check validate` の `config-save-default`）。既定値を書いた変数は `cond-var-unassigned` の注意にならない。

## Specs (dependency order)

- [ ] shiori4-v4-host -- 版 4 に本格対応する Rust の土台。ホストのテーブルを受け、アクタースレッドからの `host->request` を SHIORI のスレッドへ中継する。post（SSTP に揃えた `SEND`＋`Script`・`Option: nobreak`、`NOTIFY`）と `Tag` の Rust の側、unload での無効化、ホストの `log` への転送、Lua への低い入口と「版 4 で読まれた」の印（キックの即時化は、0.5.0 の `debug-mcp-runtime` がキックを消したので要らない）。取り決めの正本は shiori4 の `abi-conventions`・`host-protocol`（2026-10-23 起票。2 段の 2 段目。同じ日の棚卸で、Lua と DSL の口を `shiori4-v4-lua-api` へ分けた）。版は未定（ノベルと同じリリースにする理由は、2026-11-20 の再測定で無くなった）。`debug-mcp-runtime` と同じウェーブに置かない（`actor/`・`shiori.rs` のキックの道を共有する。あちらは 2026-11-03 に入った）。Dependencies: none（`shiori4-v3-portable`・`ponytail-shiori`・`debug-mcp-runtime` は入った）
- [ ] shiori4-v4-lua-api -- 版 4 のホストの機能を Lua と DSL から使う口。ホストのプロパティの読み出し（今の `act:get_property` と `CALLBACK.pending` の上に作る）、シーンからの SEND・NOTIFY、終わりを待って `OnHostComplete` で待っているシーンを再開する書き方（`REG:register` との並び・チェイントークの `STORE.co_preempt` との関係・待っている間の unload）、SHIORI3 だけのときの扱い、`pasta_check` の組み込みの名前、マニュアル（2026-10-23 の棚卸で `shiori4-v4-host` から分けた）。版は未定。要件定義は Opus（2026-11-20 に Fable から替えた）。Dependencies: shiori4-v4-host
- [ ] appearance-in-rust -- 見た目の記録と復旧（`appearance.lua`）・装い（`actor_style.lua`）・タグの値の書き方とタグの読み取り（`tag.lua`・`tag_at`）を Rust へ移す。Lua は同じ名前の薄い殻として残し、出力は 1 バイトも変えない。組み立て 1 回の計測を最初に作る（2026-12-11 の discovery で起票）。版は未定。Dependencies: none
- [ ] sakura-build-in-rust -- さくらスクリプトの組み立て本体（`sakura_builder.lua` の `BUILDER.build`・`act.lua` の `group_by_actor`・`merge_consecutive_talks`）を Rust へ移し、Lua からは 1 回呼ぶだけにする。列の計算と表示の判定を Rust の 1 か所にする。cue の描画関数は Lua のまま呼び返す（2026-12-11 の discovery で起票）。版は未定。Dependencies: appearance-in-rust
- [ ] actor-enter-contract -- 取り決めを版 2 に上げ、並びの命令 `\![play,cast,set|clear,…]` を、デスクトップでも舞台でも使える `\![actor,enter,名前,スコープ]`・`\![actor,leave[,名前]]` に揃える（areka はアクターを着せ替えのしまい先の名札としてだけ持つ）。依頼書の追いと対応表、用語表も直す。出し直しと読込で、並びに居ないアクターの外見の記録を控えの値へ戻す（2026-12-15 の discovery で起票）。版は未定。Dependencies: none
- [ ] scene-anchor-link -- 台詞の中の `＠？シーン名`（`「表示名」` も付けられる）を、さくらスクリプトのアンカー `\_a` として出す。クリックで、`OnAnchorSelectEx` からそのシーンへ飛ぶ。選択肢の振り分けを共有し、LSP・VSCode の着色とマニュアル、`pasta_check validate` の飛び先の検査まで揃える（2026-10-08 起票）。版は未定。Dependencies: sakura-build-in-rust（先に置いた `scene-condition-attributes` は 2026-11-05 に入った。`novel-talk-flow` とは `act.lua`・`sakura_builder.lua`・`choice_route.lua`・`element_gen.rs` を共有するので、同じウェーブに置かない。`sakura_builder.lua` を Rust へ移す `sakura-build-in-rust` の後に置く（2026-12-11））
- [ ] novel-areka-output -- areka にしか無い出力（舞台・並び・転換・ウインドウモードの位置と重ね順・スポットの座標・続きの在る 1 本 `next`・高速再生の入切 `fastmode`・並走で返す早送り `fastforward`）。フェーズ 3（areka の実装を待つ）。版は未定（2026-11-20 の棚卸で `cue-command-runtime`・`novel-talk-flow` から分けた）。Dependencies: sakura-build-in-rust, actor-enter-contract（`scene-stage-attributes`・`novel-areka-contract`・`novel-talk-flow` は入った）
- [ ] novel-backlog-rollback -- さくらスクリプトに目印を埋め、控えの輪を持ち、ベースウェアが知らせた目印の時点へ戻す（後の控えを捨てる・バックログを消す合図・戻れない行）。フェーズ 2（SSP の対応待ち）。版は未定（2026-11-20 の棚卸で `novel-checkpoint-rollback` から分けた）。Dependencies: sakura-build-in-rust（`novel-checkpoint-rollback`・`novel-areka-contract` は入った）
- [ ] novel-state-reads -- 場面から、どれかのスロットに保存があるかと、演劇を取っておいているかを DSL で読めるようにする。見本の辞書とノベルの部の作例を同じ変更で直す。Dependencies: none（`hello-novel-sample` は 2026-12-11 に入った）
- [x] save-variable-defaults -- セーブ変数の既定値を 1 か所に書き、load で値の無い物にだけ入れる。validate は値の在る変数として扱う。Dependencies: none（`hello-novel-sample` は 2026-12-11 に入った）

## Existing Spec Updates

2026-10-10 の discovery で 0.5.0 の道筋に乗せた既存の spec（`scene-attribute-store`）は、2026-11-03 に入った。

2026-10-21 の discovery「PastaDSL機能ヒアリング」（ghost_dev の「emo2 開発」「ぱすた開発」セッションへの聞き取り）で、次の brief に「申し送り（2026-10-21 の discovery「PastaDSL機能ヒアリング」より）」の節を足した。

- `cue-command-runtime`（外見として記録させない生のさくらスクリプトの実例）は、2026-12-06 に入った。

2026-12-15 の discovery「アクターの登場の命令」で、次の brief に申し送りを足した。

- [ ] novel-areka-output -- 話者の交代で `\![actor,enter,…]` を出す所・areka 向けに着せ替えの復旧を止める枝・`enter` の後に `\s` を必ず出すこと。Dependencies: actor-enter-contract

## Direct Implementation Candidates

- なし（最後の 1 件は、2026-10-29 に `scene-condition-attributes` へ取り込んだ）。


## バックログ（brief なし・保留）

動機（作者が困った事例・計測した性能問題）が生じたら、その動機から brief を起票する。

### 文法の将来項目（旧文法仕様の申し送り）

- シーンのパラメータ（R1）— シーン宣言での名前付きパラメータ。Call の位置引数とシーン引数 `＄０`… で代替できる。
- アクタースコープ内コードブロックの用途（R2）— アクター固有のイベントハンドラ・状態管理関数。現行は `lua` ブロックの値・関数がアクター付きの単語参照から使えるだけ。
- Call の戻り値と変数代入（R3）— `＄x＝＞シーン`。DSL では定義せず、ランタイム設計の領域。`＄x＝＠＊関数（）` で代替できる。
- さくらスクリプトの `\]`・`\%`（R4）— 角括弧内の `]` と `\%` を DSL から書けるようにするか。現行は `\]` を特別扱いせず、`\%` はパースエラー。
- 継続行内の空行の糖衣構文（R6）— 行継続の途中の空行を改行として出力する。現行は何も出力しない。
- 単語参照への属性フィルター（`＠単語名＆category＝food`）— 単語に属性を付ける構文が無い。`scene-condition-attributes` は 2026-11-05 に入った。作者の事例が出たら検討する。
- 既定の別名の追加（`時報 → OnHour` など。2026-10-10 棚卸、`scene-name-alias` の範囲外）— 既定は `会話 → OnTalk` の 1 件だけにした。

### トランスパイラ最適化の候補

いずれも未実装で、計測された性能問題は無い。現行の生成時最適化はマニュアルの [内部設計: トランスパイルパイプライン](https://ekicyou.github.io/pasta/internals/transpiler.html#生成時最適化) が書く。

- 定数畳み込み — トランスパイル時に定数式を評価する。
- デッドコード削除 — 到達不能コードを生成しない。
- インライン展開 — 小さなローカルシーンを呼び出し元に展開する（ソースマップ・デバッグの忠実さと衝突する）。
- 単語プリフェッチ — 単語辞書を先読みする。

### その他

- `pasta_novel` アダプタ（ノベルゲーム宿主）— ノベルゲーム（0.7.0。2026-10-29 に 0.5.0 から 0.6.0 へ、2026-11-14 に 0.7.0 へ順延）は、SHIORI とさくらスクリプトのまま作ると決めた（2026-10-10。上の「Phase 13」）。SHIORI を通さない宿主が必要になったら、その動機から起票する。Phase 7 の宿主非依存コアと presentation event stream 契約が土台になる。
- デバッグポートの他プロセスによる奪取（即時修正で判明）— 相手が `SO_REUSEADDR` を立てて bind する場合まで防ぐには、Windows の `SO_EXCLUSIVEADDRUSE` が要る。ゴースト同士の二重 bind は防いだ。取れなかった側は、デバッグなしで起動を続ける（2026-10-19）。
- 式の木の優先順位（2026-10-07 棚卸、`dsl-codegen-runtime-safety` の調査）— `pasta_dsl` の `parse_action.rs` の `build_left_assoc_expr` は優先順位なしで木を作り、コード生成（`expr_gen.rs`）が組み直している。AST を直接使う別の利用者が出たら直す。
- 別ファイルの同名シーンのデバッガ索引（2026-10-07 棚卸、`scene-identity-format` の範囲外）— ファイルをまたぐ同名シーンの索引と通し番号は、既存の制約として残した。
- タグの読み取りの制約（2026-10-07 棚卸、`paragraph-break-tag-only-talk` の範囲外）— `\nHello` をタグとして読む、引数の中の `\]` を扱わない、BudouX の行幅にエスケープと囲みを数えない。囲み（`\_?…\_?`・`\_!…\_!`）とエスケープ `\\` は、`vertical-balloon-lines` から 1 つのタグとして扱い、列を動かさない（2026-10-18）。上の R4 と一部重なる。
- 閉じていない 1 行の引用（2026-10-07 棚卸、`dsl-literal-fixes` の範囲外）— `＠w：「abc` と、行をまたげる `sakura_body` の規則はそのままにした。
- 辞書の検査の広げ方（2026-10-17 棚卸、`pasta-check-dic-validate` の範囲外）— 単語参照の検査と、Lua の中身の検査。使う人の事例が出たら起票する。
- areka が撫で・つつきのイベント（`OnMouseMove`・`OnMouseDoubleClick` など）を SSP と同じ形で送るか（2026-10-17 棚卸、`touch-poke-shortcuts` の範囲外）— 確かめていない。0.5.0 で `novel-areka-contract` の依頼に要るなら、そこで確かめる。
- 止まるエラーの表記の粗さ（2026-10-17 棚卸、`runtime-error-balloon` の実装メモ「既知の粗さ」）— 同じ場面の中で `restore_scene` の後に止まると（アクターの単語の処理など）、`＊グローバル名` だけが出て、場所とローカル名が出ない。作者が `pcall` で失敗を飲み込み、同じ要求の中で止まると、古い場面の名前が出ることがある。困った事例が出たら起票する。
- SHIORI の応答に `ErrorLevel`・`ErrorDescription` を載せない件（2026-10-23 棚卸、`scene-play-event` の設計メモ）— pasta の警告が SSP の MCP の `get_log` に出ないので、AI エージェントは pasta のログファイルを読む。MCP からの調べ物で困った事例が出たら起票する。
- 外から変数の値を読み出すイベント（2026-10-23 棚卸、`external-control-events` の範囲の外）— MCP からの試験で値を確かめたい事例が出たら起票する。
- 捨てたチェイントークの続きを後で再開する仕組み（`＊チェイントーク再開` など）と、イベントの種類ごとの中断の台詞（2026-10-23 棚卸、`chain-talk-interrupt` の範囲の外）— 作者の事例が出たら起票する。
- 書記素クラスタの残り（2026-10-23 棚卸、`talk-grapheme-clusters` の範囲の外）— 正規化（NFC・NFKC）をしない。タグの直後の結合文字（`\n` の後の U+0301 など）は、それだけで 1 つのクラスタになる。`talk_to_script` の呼び出しをまたぐクラスタはつながない。困った事例が出たら起票する。
- 「話していない秒が N 秒続いたら」（Reference3 の静かな秒）のイベントの要望（2026-10-21 のヒアリング）— 窓際のぱすたさんは `pose.pasta` で自分で数えている。同じヒアリングで出た「`REG` に 1 つのイベントのハンドラを重ねる仕組み」は、2026-10-22 に `reg-handler-chain` として起票し、2026-10-23 に入った。2 つ目のゴーストで同じ要望が出たら起票する。
- 単語の値の中の単語参照（2026-10-21 のヒアリング）— `＠通常：「\s[1000]＠腕A」` の `＠腕A` は展開されず、文字のまま出る。表情を部品から組む要望の一部だが、表情の 5 軸のコードの表は Lua に残すと両ゴーストの作者が答えた。作者が DSL で書きたいと言い出したら起票する。
- 着せ替えの復旧の出力の膨らみ（2026-10-18、`dressup-restore-stale-parts` を取り下げたときの残り）。見た目は壊れない。2026-10-21 に作者の事例（同じ軸の OFF の列を毎回出している）から `dressup-category-exclusive` を起票したが、同日に SSP の実機で確かめて取り下げた（開発者の決定）。
  - 窓際のぱすたさんの複製（`mustselect` のカテゴリ）で、OFF の列を抜いても、話者が戻ったあとの見た目は腕も目も正しかった。最後に来るのはいつもいちばん新しく着けたパーツである。
  - 出力は膨らむ。話者が戻るたびに `\![bind-noevent,…]` が 14 個ほど並んだ（`うで` だけで 3 つ）。
  - 一瞬のちらつきの見込みがある。次の台詞の頭に表情の単語があると、復旧はその bind と同じパーツを出さない（`leading_explicit_binds` → skip）。そのため復旧の並びが古いパーツで終わり、直後に上書きされる。間にウェイトが無いので、dump には写らなかった。目で見えるという報告が出たら起票する。カテゴリを排他として記録すれば、ちらつきと膨らみが同時に直る。
  - `raw_script` で戻した表情は記録に残らない。そのため、前のトークのパーツが復旧で戻る（`cue-command-runtime` へ申し送った）。
  - `shiori/appearance.lua` は、アクターが着けたことのあるパーツの ON を、カテゴリごとに全部記録する。復旧のたびに、それを記録の順に出し直す（複数選択できないカテゴリでは、最後の 1 つが残る）。
  - 次の行の先頭の bind はパーツ単位で省くので、復旧の途中の見た目は古いパーツになる。間にウェイトは入らない。
  - 直すなら、着けたときに同じカテゴリのほかの ON を記録から外し、`multiple` のカテゴリだけを宣言で外す。作者が困った事例が出たら起票する。
- `pasta_check validate` が `[talk]`・`[ghost]` の budoux のキー（`budoux`・`spot_newlines`・`budoux_newlines`・`budoux_jump`・`after_choice_newlines`）を確かめない（2026-10-18 棚卸、`vertical-balloon-lines` の範囲外）。`[actor."名前"].font` は確かめる（`validate/config.rs`）ので、揃っていない。書き間違えた作者の事例が出たら起票する。
- 縦書きの列の扱いの残り（2026-10-18 棚卸、`vertical-balloon-lines` の範囲外）— 列の幅より長い 1 語は分けないので、SSP が自分で折り返した分を数えない。作者が書いたスコープの切り替え（`\0`・`\1`・`\p`・`\h`・`\u`）と `\b[…]` の後で数え直さない。`raw_script`・`act:set_property` は、ひとつだけの `\` の守りの外にある。
- スリープの印が残る件（2026-10-18 棚卸、`tutorial-ssp-gaps` の調査メモ）— `OnSysSuspend` が来て `OnSysResume` が来ず、PC が眠らなかったとき、印は次に立て直すまで残る。害が無いので受け入れた。
- バルーンが画面の左端で折り返るとき・縦に長いときの見え方（2026-10-17 棚卸、`getting-started-screenshots` の調査メモ。`hello-pasta-shell-art` からの持ち越し）— 実機で確かめていない。
- 並列負荷で時々落ちる TCP のテスト（2026-10-07 棚卸、`act-token-grouping-fix`・`scene-identity-format` の実装メモ）— `runtime_toggle_e2e_*`・`hook_panic_*`。
- マニュアルのメニューのテストが持つ mdBook の写し（2026-10-10 棚卸、`manual-claudia-theme` の実装メモ）— `book/tools/theme-menu-test.mjs` は、mdBook 0.5.4 の `book.js` のキー操作の処理を写して持つ。mdBook の版を上げるときに合わせる（CI も 0.5.4。`ponytail-manual-ci` が 2026-11-03 に揃えた）。
- 配布版の hello-pasta に会話の変化を足すときの指針（2026-10-10 棚卸、`hello-pasta-tutorial-stages` の実装メモ）— emo2 開発からの知見「1 つの場面に 3 通り」は、段階の形を固定した辞書では満たせない。配布版に変化を足すことになったら、その動機から起票する。
- pasta.dll が C の実行時ライブラリの入出力の関数を約 170 個書き出している（2026-10-22 棚卸、`lua-cmodule-robustness` の調査の範囲外）— LuaJIT の `msvcbuild.bat` の組み立ての設定（`_CRT_STDIO_INLINE` を `dllexport` にする）から来る。pasta のコードではなく、LuaJIT の組み立ての側にある。害は見つかっていない。ほかの DLL とぶつかる事例が出たら起票する。
- budoux の自動改行の禁則（2026-10-05、ghost_dev「emo2 開発」からの申し送り）— `line_breaker.rs` の `break_lines_impl` は禁則を見ない。BudouX の語の区切りの直前で改行するだけである。
  - 方針は JIS X 4051 どおりとする。リーダー（`‥…`）は行頭に置いてよい。並びの途中では分けない。
  - この方針では、申し送りの実例「イイジャン！／‥‥ええと、」は正しい組版になる。
  - 句読点・`！？`・閉じ括弧の前、開き括弧の後ろでは、BudouX の既定の日本語モデルは区切らない（手元で確認）。
  - BudouX が行頭禁則の字の直前（または行末禁則の字の直後）で区切る実例が出たら、その実例から起票する。その場合は、既存の `[talk]` の `chars_*` を使った追い出しを第一候補とする。
