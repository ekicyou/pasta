# 設計: hello-novel-sample

## 概要

**目的**: 今の SSP で最初から最後まで遊べる、短いノベルの見本 `hello-novel` を置く（件 1）。あわせて、マニュアルに、この見本を題材にした「ノベルゲームの作り方」の部を足す（件 2）。作者は、見本のシステム画面の辞書を写して、絵と文を差し替えるだけで、自分のノベルを始められる。

**使う人**: pasta でノベルを書き始めたいゴースト作者。画面を組む人（シェルを作る人）。0.7.0 の合格を確かめたい開発者。

**実装の場所**: 実装は、すべて開発者の手元の Windows の機械で行う（SSP の実機・fal.ai・音の素材・`pasta_check release` が手元にあるため）。

**変わる所**: `crates/pasta_sample_ghost` に 2 つ目のゴースト `ghosts/hello-novel/` と、そのテストを足す。マニュアルに新しい部 `book/src/novel/` と、章の作例を見本の辞書と照らす道具 `book/tools/novel-check.mjs` を足す。エンジン（Rust と Lua の源）は変えない。ただし、見本の実装と実機で見つかったエンジンと DSL の穴は、開発者の決定（2026-12-11）で、この spec が pasta の側で直した（tasks 2.7〜2.17。下の「この spec が持つ物」）。

### ゴール

- 見本が、物語 1 本（背景なし・段に分けない）・システム画面の場面一式・いつもの反応を、役ごとに別のファイルで持つ。
- 見本の要所を、SSP を起動せずにテストで確かめる。システム画面の全項目を、止まらずに抜けることも確かめる。
- 見本を SSP の実機で通しで遊び、結果を記録する。`pasta_check release` で配布物を作れることを手で確かめる。
- マニュアルの部の作例が見本の辞書とずれたら、CI が止まる。
- 生成スキルが、部の章から作った references で、ノベルの台本の書き方を持つ。

### ゴールでない物

- エンジンの機能を変えること。DSL で書けない所は、Lua で塞がず、穴として送る（R14）。例外は、開発者の決定（2026-12-11）でこの spec が直した穴（tasks 2.7〜2.17）。
- 舞台（areka）を使う見本と章。バックログの行へ戻る巻き戻し。areka の実機の確かめ。
- hello-pasta（辞書・シェル・テスト・入門の章）と、`tests/common/mod.rs` を変えること。
- リリースの CI・`release.ps1` に見本の配布物を足すこと。ルートの `Cargo.toml`・`Cargo.lock` を触ること。
- 部の章に SSP の画面の絵を載せること（A-21）。`pasta_check release` の章を新しく書くこと（A-23）。

## 境界の約束

### この spec が持つ物

- 見本のゴースト一式 `crates/pasta_sample_ghost/ghosts/hello-novel/`（辞書 4 枚・`pasta.toml`・`descript.txt`・`install.txt`・シェル・音）。
- 素材の記録 `crates/pasta_sample_ghost/art/hello-novel/README.md`。
- 見本のテスト `crates/pasta_sample_ghost/tests/novel_*.rs` と、その手助け `tests/novel_common/mod.rs`。`pasta_check` の側の validate のテスト 1 本。
- 実機の確かめと配布の確かめの記録 `.kiro/specs/completed/hello-novel-sample/manual-verification.md`。
- マニュアルの部 `book/src/novel/`（12 章）と、目次の部の見出し。
- 照合の道具 `book/tools/novel-check.mjs` とその自己テスト。外す印 `<!-- novel-check: 説明用 -->` の決まり。
- 生成の表に足す 8 章と、`gen-skill-refs-test.mjs` の数の決め打ちの直し。生成した references 8 枚と、`pasta-ghost-authoring` の `SKILL.md` の表の行。
- CI の照合の段（`build.yml` の `manual-light`・`manual.yml`）と、`manual.yml` の paths の 1 行。
- マニュアルの食い違いの直し（R22.5。`debug/validate.md` の組み込みの名前の一覧）。
- DSL の穴の起票（R14.5）。回りくどい 5 か所のうち 2・4・5 はこの spec で直したので、残りの 1・3 を `novel-state-reads` に起票した。セーブ変数の既定値の口は `save-variable-defaults` として別に起票した。起票の brief は新しい spec のフォルダに置き、中身の持ち主はその spec になる。
- 開発者の決定（2026-12-11）で直したエンジンと DSL の穴（tasks 2.7〜2.17）: `pasta_dsl`・`pasta_lua`・`pasta_check`・`pasta_lsp`・VS Code の TextMate 文法とそのテスト。直した振る舞いに合わせた文法とリファレンスの章の文（`grammar/call-jump.md` ほか）。

### この spec の外

- 走り方・ト書き・柱・控え・スロット・表の記法・選択肢の条件と時間切れの実装（先に入った spec の物）。見本の都合でエンジンを直さない（例外は上の 2.7〜2.17）。
- 文法とリファレンスの章の中身（部はリンクで送る）。シェルの章・取り決めの章の中身。
- `tutorial-check.mjs` の照合の規則（関数 1 つを export するだけ）。`verify-content.mjs` の検査の規則（`VOICE_DIRS` に 1 つ足すだけ）。
- 見本の配布物を Release に添えること。見本のサイトを作ること。
- steering の `roadmap.md`・`structure.md` の直し（完了の時に行う）。

### 使ってよい依存

- 今の Pasta DSL と、`pasta.dll` の組み込みの呼び出し（`＞演劇再開`・`＞スロット保存`・`＞スロット読込`・`＞スロット消去`・`＠スロット情報`・`＞クリック待ちモード`・`＞既読スキップモード`・`＞ゴースト終了`）。
- テストは `pasta_sample_ghost` の今の dev-dependencies だけ（`pasta_lua`・`tempfile`・`png`・`ctor`）。依存を足さない。
- `book/tools` の道具は Node 標準と、同じフォルダの道具の export だけ。npm の依存を足さない。
- 依存の向き: 辞書 → `pasta.dll` の組み込み。テスト → 辞書（読むだけ）。部の章 → 見本の辞書（写すだけ）。照合の道具 → 章と辞書（読むだけ）。生成スキル → 部の章（生成で写すだけ）。逆向きは置かない。

### 見直しが要る時

- 先に入った spec が、作者が書く名前・出すさくらスクリプトの形・選び方の規則を変えた時（見本の辞書とテストの期待を直す）。
- 見本の辞書を変えた時（同じ変更で、部の作例を直す。照合が止める）。
- DSL の穴を埋める spec が入った時（同じ変更で、見本のシステム画面の辞書と部の作例を直す。A-22）。
- `GENERATION_MAP` に章を足す・消す時（`gen-skill-refs-test.mjs` の A-5 の数を直す）。
- SSP の実機の確かめで、3 つ目の窓・音のパス・キーの値・閉じ方が設計の仮定と違った時。

## 構成

### 今の仕組みとの関係

- `crates/pasta_sample_ghost` は、コミットした素材と、それを読むテストだけを持つ。テストは `ghost/master` を一時フォルダへ写し、`PastaLoader::load` で読み込み、`SHIORI.request` を呼ぶ。見本も同じ形にする。
- `tests/common/mod.rs` は hello-pasta に決め打ちである。CI は `cargo clippy --all-targets -D warnings` を走らせるので、使わない関数を共有の手助けに足すと、hello-pasta のテストの側で注意になる。見本は自分の手助けを持つ。
- 1 行ずつの走り方の間のイベントは、今のシーンのローカル → 再生モードが演劇か設定のグローバルの順に探す。`＆再生モード` の無いシーンは選ばれない。いつもの反応は、これに乗るだけで演劇の間に止まる。
- `＄＊クリック待ちモード` は最初から `クリック` である（`pasta/save.lua` が読み込みのたびに入れる）。`＄＊既読スキップモード` は読み込みのたびに `切` が入る（2.15）。
- エンジンが書く変数（`＄＊クリック待ちモード`・`＄＊既読スキップモード`）は読み込みで値を持つので、条件に直に書いても `pasta_check validate` は注意を出さない（2.15）。見本は条件に直に書く（R16.1）。
- `.gitattributes` が `ghosts/**` を CRLF にする。音と絵はバイナリのまま。
- マニュアルの道具: `tutorial-check.mjs` は入門だけを照らす。`build.yml` の `manual-light` は paths を絞らずに走る。`manual.yml` は paths で絞る。`book/tools/*-test.mjs` は `manual.yml` が全部走らせる。

### 構成の図と境界

```mermaid
graph TB
    subgraph Sample[見本 hello-novel]
        Toml[pasta toml]
        Actors[01 actors]
        Story[10 story 演劇]
        System[20 system 設定]
        Desktop[30 desktop トーク]
        Shell[シェル]
        Sound[音]
    end
    Engine[pasta dll の組み込み]
    Story --> Engine
    System --> Engine
    Desktop --> System
    System --> Story
    subgraph Tests[見本のテスト]
        Helper[novel common]
        TestFiles[novel tests]
    end
    TestFiles --> Helper
    Helper --> Sample
    Validate[pasta check validate test] --> Sample
    subgraph Manual[マニュアル]
        Chapters[novel の部 12 章]
        Check[novel check]
        Gen[gen skill refs]
    end
    Chapters --> Story
    Chapters --> System
    Check --> Chapters
    Check --> Sample
    Gen --> Chapters
    Gen --> Skill[pasta ghost authoring references]
```

- 選んだ形: 役ごとのファイル分け（物語・システム画面・いつもの反応・アクター辞書）。再生モードはファイル属性で決まるので、ファイルを分けることが、そのまま走り方の境界になる。
- システム画面は、物語のシーンの名前を 1 か所（「はじめから」の飛び先 `＞放課後`）だけ知る（R8.2）。物語はシステム画面を知らない。いつもの反応は、タイトル画面の名前（`＞タイトル`）だけを知る。
- 新しい部品の理由: `novel-check.mjs` は入門の照合と規則が違う（片方向・名前の対なし・外す印）。`tests/novel_common/` は hello-pasta の手助けに触れないため。
- steering: 見本はコミットした素材で、配布物を作る段に生成を置かない（`hello-pasta-shell-art` の前例）。Lua を辞書に出さない。言葉は用語表に従う。

### 技術

| 層 | 使う物 | 役目 | 注記 |
| -- | ------ | ---- | ---- |
| 辞書 | Pasta DSL | 物語・システム画面・いつもの反応 | Lua なし（R14.1） |
| 設定 | `pasta.toml` | アクター 3 人とスポット・`[scene] match = "exact"` | hello-pasta の `[loader]`・`[logging]`・`[talk]`・`[persistence]`・`[debug]` を写す |
| シェル | `surfaces.txt`・PNG | 立ち絵の写し 18 枚・ボタン 1 枚・当たり判定 | ボタンだけ fal.ai で作る（A-6） |
| 音 | Ogg Vorbis（`.ogg`） | 曲 2 つ・効果音 1 つ | fal で生成し Unlicense で公開する物を「自作」と読む（ボタンの絵と同じ前例）。合計 3 MiB まで（A-12） |
| テスト | Rust の統合テスト | 読み込み・応答の要所・総当たり・静的な走査 | 依存を足さない |
| 道具 | Node 22（標準だけ） | 章と辞書の照合 | `tutorial-check.mjs` の関数を import |
| CI | GitHub Actions | `manual-light` と `manual.yml` に照合の段 | 新しい job は作らない |
| 実機 | SSP 2.9.34 以降 | 通しの確かめ | 開発者の Windows の機械で手で行う |

## ファイルの計画

### 新しいファイル

```
crates/pasta_sample_ghost/
├── ghosts/hello-novel/
│   ├── install.txt                 type,ghost・name,hello-novel・directory,hello-novel
│   ├── ghost/master/
│   │   ├── descript.txt            name,hello-novel・sakura.name 女の子・kero.name 男の子・char2.name メニュー・shiori pasta.dll。homeurl を書かない
│   │   ├── pasta.toml              アクター 3 人・[scene] match = "exact"
│   │   ├── dic/
│   │   │   ├── 01-actors.pasta     アクター辞書（表情・パラレルの印の単語・メニューのボタン）
│   │   │   ├── 10-story.pasta      物語（ファイル属性 ＆再生モード：演劇）
│   │   │   ├── 20-system.pasta     システム画面（ファイル属性 ＆再生モード：設定）
│   │   │   └── 30-desktop.pasta    いつもの反応（＆再生モード を書かない）
│   │   └── sound/
│   │       ├── day.ogg             曲（昼）
│   │       ├── dusk.ogg            曲（夕方）
│   │       └── key.ogg             効果音（鍵）
│   └── shell/master/
│       ├── descript.txt            hello-pasta の写し＋char2.seriko.defaultsurface,20
│       ├── surfaces.txt            0〜8・10〜18（写し）と 20（ボタン・当たり判定 Menu）
│       └── surface0〜8・10〜18・20.png
├── art/hello-novel/README.md       素材ごとの作り方か入手先・利用条件・費用（配布物の外）
└── tests/
    ├── novel_common/mod.rs         見本のテストの手助け（写し・要求・選択・見張り・辞書の走査）
    ├── novel_boot_title_test.rs    起動とタイトル・つづきから
    ├── novel_story_test.rs         物語の通し・分岐・待つ場面・保存と読込・既読スキップ
    ├── novel_system_test.rs        システム画面の総当たり・入口・演劇再開・設定
    ├── novel_desktop_test.rs       いつもの反応の絞り込み・閉じる時と切り替える時
    └── novel_static_test.rs        名前の走査・Lua なし・設定・素材の記録と形式と大きさ

book/src/novel/
├── index.md              部の入口。今の SSP で動くこと。舞台とバックログの巻き戻しは外（R20.6 の 1 か所）
├── sample.md             見本を置いて動かす（フォルダを写して pasta.dll を入れる）
├── stage-lines.md        演劇の走り方（1 行ずつ・区切り・最後の行の ＞・名前の完全一致・いつもの反応が止まる訳）
├── pillars.md            柱（曲・表題・重なる物と重ならない物・途中の ＞ では打たれない）
├── stage-directions.md   ト書き（効果音・待つ・クリック待ち・透明度・ト書きの束）
├── dialogue.md           台詞（話者と表情・パラレルの印・字の無い行で待たせない）
├── branching.md          分岐（選択肢・条件・時間切れ・場面の側の条件・スロット変数とそうでない変数）
├── waiting-scene.md      待つ場面（その場面だけの反応・拾わないクリックは進める・一本道の途中に置けない）
├── system-screens.md     システム画面（写して使う部品・演劇中断と演劇再開・記録の要らない反応・閉じる時）
├── restore.md            戻る物と戻らない物
├── distribution.md       配布（入門 14 段目の道・validate の章へのリンク）
└── screen-builder.md     画面を組む人へ（当たり判定の名前と ＄ｒ４・アクターとスポット・ボタンのアクター）

book/tools/
├── novel-check.mjs       部の作例 → 見本の辞書の片方向の照合
└── novel-check-test.mjs  自己テスト（manual.yml が拾う）

.kiro/specs/completed/hello-novel-sample/manual-verification.md   実機と配布の確かめの手順と結果
.kiro/specs/completed/novel-state-reads/brief.md                 DSL の穴の起票（回りくどい 1・3。2・4・5 はこの spec で直した）
.kiro/specs/save-variable-defaults/brief.md            セーブ変数の既定値の口の起票（別の件）
```

### 変えるファイル

- `crates/pasta_sample_ghost/src/lib.rs` — モジュールの説明（`//!`）に hello-novel を 1 行足す。コードは変えない。
- `crates/pasta_sample_ghost/README.md` — 2 つ目の見本の段落を足す。
- `crates/pasta_sample_ghost/Cargo.toml` — `description` の字だけを、2 つの見本を言う形にする（依存は変えない。`Cargo.lock` は動かない）。
- `.gitignore` — hello-novel の `ghost/master/pasta.dll`・`THIRD_PARTY_LICENSES.txt` の 2 行（実機と配布の確かめで置く物）。
- `crates/pasta_check/tests/validate_cli_test.rs` — `test_validate_hello_novel_clean` を 1 本足す（hello-pasta の試験と同じ形）。
- `book/src/SUMMARY.md` — 「入門 / チュートリアル」の後に、部の見出し `# ノベルゲームの作り方` と 12 章。
- `book/tools/verify-content.mjs` — `VOICE_DIRS` に `'novel'` を足す。
- `book/tools/tutorial-check.mjs` — `findIndentedFences` に `export` を付けるだけ（中身と入門の照合は変えない）。
- `book/tools/gen-skill-refs.mjs` — `GENERATION_MAP` に部の 8 章（`pasta-ghost-authoring`）。
- `book/tools/gen-skill-refs-test.mjs` — 数の決め打ちを A-5 の 1 か所（33）にし、ほかは `GENERATION_MAP.length` から数える。
- `.github/workflows/build.yml` — `manual-light` に `node book/tools/novel-check.mjs` の段。
- `.github/workflows/manual.yml` — paths に hello-novel の `ghost/master/dic/**`（push と pull_request の両方）。照合の段を `tutorial-check` の後に足す。頭の注記を合わせる。
- `book/src/debug/validate.md` — 組み込みの飛び先の一覧に、スロットの 8 個（`スロット保存`・`slot_save`・`スロット読込`・`slot_load`・`スロット消去`・`slot_clear`・`スロット情報`・`slot_info`）。
- `.claude/skills/pasta-ghost-authoring/SKILL.md` — references の表に 8 行と、ノベルの台本への道案内を数行。
- `.claude/skills/pasta-ghost-authoring/references/*.md` — 生成で 8 枚増える（手で書かない）。

## システムの流れ

### 走り方の移り（見本の画面の並び）

```mermaid
stateDiagram-v2
    [*] --> Title: 起動の 3 イベント
    Title --> Stage: はじめから
    Title --> Load: つづきから
    Title --> Mode: 設定
    Title --> Desktop: デスクトップで過ごす
    Title --> Closed: 終わる
    Stage --> Menu: ボタンか Escape
    Menu --> Stage: 演劇へ戻る
    Menu --> Save: 保存
    Menu --> Load: 読込
    Menu --> Mode: 設定
    Menu --> Title: タイトルへ
    Menu --> Closed: 終わる
    Save --> Stage: 保存して演劇再開
    Load --> Stage: スロット読込
    Mode --> Stage: 切り替えて演劇再開
    Save --> Menu: やめる
    Load --> Menu: やめる
    Mode --> Menu: やめる
    Load --> Title: やめる（タイトルから）
    Mode --> Title: 切り替えるかやめる（タイトルから）
    Stage --> Desktop: あとがき
    Desktop --> Title: ボタンか Escape か会話の選択肢
    Desktop --> Closed: 閉じる
    Stage --> Closed: 閉じる
```

- Title・Menu・Save・Load・Mode は設定の走り方、Stage は演劇、Desktop はトークの走り方である。
- Save・Load・Mode の「やめる」は、メニューから開いた時は Menu へ、タイトルから開いた時（Load・Mode）は Title へ戻る。どの項目も、4 回以内の応答で次の画面か演劇かトークへ移る（R8.11）。
- 演劇を取っていない時の Menu の「演劇へ戻る」は、`＞演劇再開` の決まりどおり、前の走り方（トーク）へ戻るだけで何も出さない。総当たりのテストは、これを「トークへ移った」と数える。
- Title の中では、ボタンと Escape をタイトルのローカルで拾い、何も出さない（演劇の無いメニューを開かない）。Load と Mode も、同じローカルで拾う（2.17）。

### メニューから保存して戻る

```mermaid
sequenceDiagram
    participant R as 読み手
    participant S as SSP
    participant P as pasta
    R->>S: 演劇の行の間にボタンを押す
    S->>P: OnMouseClick Reference4 Menu
    P-->>S: メニューの 1 本 演劇中断
    R->>S: 保存を選ぶ
    S->>P: OnChoiceSelectEx
    P-->>S: 保存画面の 1 本 スロットごとの表題と日時
    R->>S: 1 に保存を選ぶ
    S->>P: OnChoiceSelectEx
    P->>P: スロット保存 1 で save toml を書く
    P-->>S: 保存したよの 1 本
    R->>S: 押す
    S->>P: OnPlayNext
    P-->>S: 演劇再開 待っていた行を出し直す
```

- 設定 → 設定の移り（メニュー → 保存画面）でも、取っておいた演劇は残る（ギャップ分析 6 章の 6）。見本のテストが、この道を通して確かめる。

## 要件の対応表

| 要件 | 要約 | 部品 | 契約 | 流れ |
| ---- | ---- | ---- | ---- | ---- |
| 1.1, 1.2, 1.3, 1.5 | 別のゴースト・hello-pasta を変えない・一式・homeurl なし | GhostPackage | ゴーストの定義 | — |
| 1.4 | 立ち絵を写して持つ | ShellAssets | シェルの契約 | — |
| 2.1, 2.2, 2.3, 2.4, 2.5 | 物語 1 本・結末 2 つ・背景なし・コツを作り込まない・数分 | StoryDic | 物語の筋の契約 | 走り方の移り |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 演劇の走り方・区切り・最後の行の ＞・あとがきでトーク・字の無い行で待たせない | StoryDic, ActorDic | 物語の筋の契約 | 走り方の移り |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6 | 柱の曲・ト書き・表情とパラレル・束・読込で戻る柱・表題 | StoryDic, ActorDic, SoundAssets | 物語の筋の契約 | — |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7 | 選択肢・条件・時間切れ・場面の側の条件・変数の書き分け・見た結末を読む・どの結末にも着ける | StoryDic, DesktopDic | 物語の筋の契約・変数の表 | — |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6 | 待つ場面とローカルの反応 | StoryDic | 待つ場面の契約 | — |
| 7.1, 7.2, 7.3, 7.4 | 章の頭の自動保存と表題 | StoryDic | 物語の筋の契約 | — |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 8.9, 8.10, 8.11 | システム画面一式 | SystemDic | 画面の契約 | 走り方の移り・保存して戻る |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6 | タイトルとつづきから | SystemDic | 画面の契約 | 走り方の移り |
| 10.1, 10.2, 10.3, 10.4, 10.5 | 設定画面 | SystemDic | 画面の契約 | 走り方の移り |
| 11.1, 11.2, 11.3, 11.4, 11.5 | ボタンとキーの入口 | SystemDic, DesktopDic, ShellAssets | 入口の契約 | 走り方の移り |
| 12.1, 12.2, 12.3, 12.4, 12.5, 12.6 | いつもの反応・閉じる時・切り替える時 | DesktopDic, SystemDic | 入口の契約・別れの契約 | 走り方の移り |
| 13.1, 13.2, 13.3 | 完全一致・名前の決まり・validate | GhostPackage, 全辞書, StaticTests, ValidateTest | 名前の決まり | — |
| 14.1, 14.2, 14.3, 14.4, 14.5 | Lua なし・穴を送る・回りくどい 5 か所 | SystemDic, DesktopDic, GapReport | 回りくどい 5 か所の表 | — |
| 15.1, 15.2, 15.3, 15.4, 15.5 | シェルと音と記録 | ShellAssets, SoundAssets, AssetRecord | 素材の契約 | — |
| 16.1, 16.2, 16.3, 16.4, 16.5, 16.6, 16.7, 16.8, 16.9, 16.10, 16.11, 16.12 | 見本のテスト | NovelTestHelper, NovelTests, StaticTests, ValidateTest | 手助けの契約・テストの表 | 走り方の移り |
| 17.1, 17.2, 17.3, 17.4, 17.5 | SSP の実機の確かめ | ManualVerification | 確かめの項目表 | — |
| 18.1, 18.2, 18.3 | 配布の確かめ | ManualVerification, GhostPackage | 確かめの項目表 | — |
| 19.1, 19.2, 19.3, 19.4, 19.5, 19.6 | 部の置き場所と形 | NovelChapters, ManualWiring | 章の契約 | — |
| 20.1, 20.2, 20.3, 20.4, 20.5, 20.6, 20.7, 20.8 | 章立てと中身 | NovelChapters | 章の契約 | — |
| 21.1, 21.2, 21.3, 21.4, 21.5 | 作例と辞書の照合 | NovelCheck, ManualWiring | 照合の契約 | — |
| 22.1, 22.2, 22.3, 22.4, 22.5 | 画面を組む人・リンクで送る・食い違いの直し | NovelChapters, ManualFixes | 章の契約 | — |
| 23.1, 23.2, 23.3 | 生成スキル | SkillRefs | 生成の表の契約 | — |

## 部品とつなぎ目

| 部品 | 層 | 役目 | 要件 | 主な依存 | 契約 |
| ---- | -- | ---- | ---- | -------- | ---- |
| GhostPackage | 見本 | ゴーストの定義と設定 | 1.1, 1.2, 1.3, 1.5, 13.1, 18.1 | pasta.dll（P0） | State |
| ActorDic | 見本の辞書 | 表情とパラレルの印 | 3.5, 4.3 | シェルのサーフェス（P0） | State |
| StoryDic | 見本の辞書 | 物語 1 本 | 2.x, 3.x, 4.x, 5.1〜5.5, 5.7, 6.x, 7.x | 組み込みの呼び出し（P0）・SoundAssets（P1） | State |
| SystemDic | 見本の辞書 | タイトル・メニュー・保存・読込・設定・別れ | 8.x, 9.x, 10.x, 11.2, 11.3, 12.5, 12.6, 14.4 | 組み込みの呼び出し（P0）・StoryDic の最初のシーンの名前（P1） | State |
| DesktopDic | 見本の辞書 | いつもの反応・トークの間の入口 | 5.6, 11.5, 12.1〜12.4 | SystemDic のタイトルの名前（P1） | State |
| ShellAssets | 見本の素材 | 立ち絵の写し・ボタン・当たり判定 | 1.4, 11.1, 15.1 | hello-pasta の絵（写しの元、P2） | State |
| SoundAssets | 見本の素材 | 曲 2・効果音 1 | 4.1, 4.2, 15.2 | — | State |
| AssetRecord | 記録 | 素材の出どころと利用条件 | 15.3, 15.4, 15.5 | — | — |
| NovelTestHelper | テスト | 写し・要求・選択・見張り・走査 | 16.x | pasta_lua（P0） | Service |
| NovelTests | テスト | 要所の確かめ | 16.2〜16.10, 16.12 | NovelTestHelper（P0） | Batch |
| StaticTests | テスト | 名前・Lua なし・素材 | 13.2, 14.1, 16.11 | NovelTestHelper（P0）・png（P1） | Batch |
| ValidateTest | テスト | validate 0 件 | 13.3, 16.1 | pasta_check（P0） | Batch |
| ManualVerification | 記録 | 実機と配布の手順と結果 | 17.x, 18.x | SSP・Windows（外、P0） | — |
| GapReport | 起票 | 残った DSL の穴（`novel-state-reads`）とセーブ変数の既定値（`save-variable-defaults`） | 14.2, 14.3, 14.5 | `/kiro-discovery`（P1） | — |
| NovelChapters | マニュアル | 部の 12 章 | 19.x, 20.x, 21.1, 21.5, 22.1〜22.4 | StoryDic・SystemDic（写し、P0） | — |
| NovelCheck | 道具 | 作例の照合 | 21.1〜21.5 | tutorial-check.mjs の export（P0） | Service, Batch |
| ManualWiring | マニュアルと CI | 目次・VOICE_DIRS・CI の段と paths | 19.1, 19.4, 21.3 | build.yml・manual.yml（P0） | — |
| ManualFixes | マニュアル | 食い違い 2 つ | 22.5 | — | — |
| SkillRefs | 生成スキル | 生成の表・数・references・表 | 23.1, 23.2, 23.3 | gen-skill-refs.mjs（P0）・link-check.mjs（P0） | Batch |

### 見本の層

#### GhostPackage

| 項目 | 内容 |
| ---- | ---- |
| 役目 | SSP にそのまま入れて起動できる、hello-pasta と名前のぶつからないゴーストの定義 |
| 要件 | 1.1, 1.2, 1.3, 1.5, 13.1, 18.1 |

**責任と縛り**
- 名前・フォルダ・配布物の名前は `hello-novel`。`homeurl` を書かない。
- `pasta.toml` は hello-pasta の `[loader]`・`[logging]`・`[talk]`・`[persistence]`・`[debug]` を写し、次を書く。`[ghost]` は書かない（ランダムトークの間隔は既定）。

```toml
[scene]
match = "exact"

[actor."女の子"]
spot = 0

[actor."男の子"]
spot = 1

[actor."メニュー"]
spot = 2
```

- `descript.txt`: `charset,UTF-8`・`type,ghost`・`name,hello-novel`・`sakura.name,女の子`・`kero.name,男の子`・`char2.name,メニュー`・`craftman` の 3 行・`shiori,pasta.dll`。`craftmanurl` と `homeurl` は書かない。
- `pasta.dll`・`THIRD_PARTY_LICENSES.txt` はコミットしない（`.gitignore`）。`scripts/` は作らない（R14.1）。

**契約**: State（ファイルの形）。`pasta_check validate` と `pasta_check release --target …/hello-novel` が受け付ける形であること。

#### ActorDic（`dic/01-actors.pasta`）

- 女の子（サーフェス 0〜8）・男の子（10〜18）の表情の単語は、hello-pasta の `03-face.pasta` と同じ名前と番号にする（写した立ち絵と合う）。
- パラレルの印の単語を 1 つ持つ。例: 女の子の `＠びくっ：「\![parallel,1]\s[3]\_w[300]」`（さくらスクリプトのコマンドが 2 つ以上続く値は「」で囲む）。字の無い行に書いても、次の行と同じ 1 本になる（R3.5・4.3）。
- メニューのアクター（`％メニュー`）に、パラレルの印の単語 `＠ボタン：「\![parallel,1]\s[20]」` を置く。SSP は台本で `\p[2]` を出すまで 3 つ目の窓を作らないので、`＊タイトル` と `＊放課後` の頭の `メニュー：＠ボタン` で出す（2.4 の実機）。

#### StoryDic（`dic/10-story.pasta`）

**責任と縛り**
- ファイル属性の行は `＆再生モード：演劇` の 1 行だけ。作者の `\x` を書かない（R3.1）。
- 柱は、曲を鳴らすグローバルシーン全部に `＆曲` を書く（読込で戻る。R4.5）。表題は物語のグローバルシーンの `＆表題` で書く（R4.6・7.4）。
- 章の頭（グローバルシーンの頭）に `＞スロット保存（「自動保存」）`（R7.1）。
- 場面の移り目は、最後の行の `＞`（R3.3）。
- 背景のアクター・`！舞台`・`！転換` を書かない（R2.3）。
- 台詞は筋に要る所だけ。表情と掛け合いのコツに当たる書き方は、実装の時に開発者に確かめた物だけにする（R2.4）。

**物語の筋の契約**

| シーン | 柱 | 中身 | 出口 |
| ------ | -- | ---- | ---- |
| `＊放課後` | `＆表題：放課後　＆曲：sound/day.ogg` | 自動保存。女の子が鍵を無くしたと言う。`＞消えて現れる（男の子、３０）` で男の子が来る。選択肢 1（`・手伝う` で好感度＋1／`・しかたない`）。 | `＞鍵さがし` |
| `＊鍵さがし`（待つ場面） | `＆表題：鍵さがし　＆曲：sound/day.ogg` | 自動保存。最後の 1 本は「二人のどこかを押して聞いてみて」と促す台詞（R6.5） | 反応のローカルから |
| `＊廊下` | `＆表題：廊下　＆曲：sound/dusk.ogg` | 自動保存。曲が替わる（R4.1）。`！select（１００００、迷う）`。選択肢 2: `・寄り道`（好感度＋1）・`・お礼`（条件 `＆＄＊スロット好感度≧１`、好感度＋1）・`・まっすぐ`。時間切れで `・迷う` | `＞結末` |
| `＊結末`（優先） | `＆優先：１　＆＄＊スロット好感度≧２　＆表題：結末　＆曲：sound/dusk.ogg` | 結末 A。`＄＊見た結末Ａ＝１` | `＞あとがき` |
| `＊結末` | `＆表題：結末　＆曲：sound/dusk.ogg` | 結末 B。`＄＊見た結末Ｂ＝１` | `＞あとがき` |
| `＊あとがき` | `＆再生モード：トーク　＆曲：なし` | 読み終えたお礼の台詞（字のある行。R3.4・A-20） | なし（トークの走り方で次のイベントを待つ） |
| `＊消えて現れる`（ト書きの束） | なし | `！透明度＠＄０（０）`・`！待つ（３００）`・`！透明度＠＄０（＄１）`・`！待つ（３００）`・`！透明度＠＄０（１００）` | 呼んだ側へ戻る（R4.4） |

- 結末 A は「選択肢 1 で手伝う」と「選択肢 2 で寄り道かお礼」でだけ着く。好感度を上げるのは選択肢だけで、待つ場面の反応は上げない（R5.7）。時間切れの道は結末 B へ着く（R16.4）。
- ト書きを、それぞれ 1 回以上使う（R4.2）: `！効果音（sound/key.ogg）`（鍵が見つかった所）・`！待つ（５００）`・`！クリック待ち（２０００）`（引数あり）・`！クリック待ち`（引数なし）・`！透明度`（束の中）。
- パラレルの印の単語 `＠びくっ` を 1 回以上使う（R4.3）。字の無い行は、パラレルの印の単語の行だけにする（R3.5）。
- 変数の表（R5.5）:

| 変数 | 種類 | 読込で | 使う所 |
| ---- | ---- | ------ | ------ |
| `＄＊スロット好感度` | スロット変数 | 戻る | 選択肢の条件・結末の場面の側の条件 |
| `＄＊見た結末Ａ`・`＄＊見た結末Ｂ` | スロット変数でないグローバル変数 | 戻らない | いつもの反応の `＊会話` の出し分け（R5.6） |

**待つ場面の契約**（`＊鍵さがし`。R6）

```pasta
＊鍵さがし　＆表題：鍵さがし　＆曲：sound/day.ogg
    ＞スロット保存（「自動保存」）
    女の子：＠困惑　どこで落としたのかな。二人のどこかを押して、聞いてみて。

    ・OnMouseClick　＆＄ｒ３＝０　＆＄ｒ４＝Head　＆＄ｒ５＝０
        女の子：＠照れ　頭の上には無いよ。
        ＞鍵さがし

    ・OnMouseClick　＆＄ｒ３＝１　＆＄ｒ４＝Body　＆＄ｒ５＝０
        ！効果音（sound/key.ogg）
        男の子：＠驚き　ぼくのポケットに入ってた。
        ＞廊下
```

- 上は形の見本で、台詞と反応の数（4〜6 個）は実装で決める。各反応のローカルは、当たり判定の条件付きにする（条件の無い `・OnMouseClick` を置かない。ボタンの押下を先に拾わないため）。
- 外れの反応は、最後の行の `＞鍵さがし` で待つ場面の頭へ戻る（R6.4）。頭の自動保存は、そのたびに書き直される（R6.6。意図した動き）。
- 当たり判定の外を押すと「進める」になり、促す 1 本の先へ進んでシーンが終わる。今のシーンは `＊鍵さがし` のままなので、反応は続けて当たる（R6.5・A-4）。

#### SystemDic（`dic/20-system.pasta`）

**責任と縛り**
- ファイル属性の行は `＆再生モード：設定` の 1 行だけ（R8.1）。
- 物語のシーンの名前は、`・はじめから` の `＞放課後` の 1 か所だけ（R8.2）。スロット変数の名前は書かない。
- どのローカルシーンの名前も、そこから `＞` で呼ぶグローバルシーンの名前と同じにしない（`・タイトルへ` と `＞タイトル`）。組み込みの名前で始めない（R13.2・13.3）。

**画面の契約**

| シーン | 中身 | 項目と飛び先 |
| ------ | ---- | ------------ |
| `＊OnBoot`・`＊OnFirstBoot`・`＊OnGhostChanged` | `＞タイトル` の 1 行 | — （R9.1） |
| `＊タイトル` | `＄有り` を作る（下の表の 1）。メニューのボタンを出す行（`メニュー：＠ボタン`）と挨拶の 1 本 | `はじめから` → `＞スロット消去`・`＞放課後`（R9.5）／`つづきから`（`＆＄有り≠「」`）→ `＞読込画面（「タイトル」）`（R9.3・9.4・9.6）／`設定` → `＞設定画面（「タイトル」）`／`デスクトップで過ごす` → `＞デスクトップ`（R9.2）／`終わる` → `＞お別れ`（R8.10）。ローカル `・OnMouseClick　＆＄ｒ４＝Menu` と `・OnKeyPress　＆＄ｒ１＝２７` は何も出さない（表の 3） |
| `＊デスクトップ` | `＆再生モード：トーク`。台詞のある 1 本 | なし（トークの走り方へ出る。R9.2） |
| `＊OnMouseClick　＆＄ｒ４＝Menu　＆＄ｒ５＝０`・`＊OnKeyPress　＆＄ｒ１＝２７` | `＞メニュー` の 1 行。ボタンは左クリックだけ（右クリックは SSP のいつものメニュー。2.4 の実機） | — （R11.2・11.3） |
| `＊メニュー` | 「どうする？」の 1 本 | `保存` → `＞保存画面`／`読込` → `＞読込画面（「メニュー」）`／`設定` → `＞設定画面`／`演劇へ戻る` → `＞演劇再開`（R8.3）／`タイトルへ` → `＞タイトル`／`終わる` → `＞お別れ`（R8.10） |
| `＊保存画面` | スロット 1〜3 を、表示の字に表題と日時（`１　表題（日時）`）か `１　空き` を出す選択肢で並べる（R8.6。表の 2） | `スロット１`〜`スロット３` → `＞スロット保存（Ｎ）`・「保存したよ」の 1 本・`＞演劇再開`（R8.4）／`やめる` → `＞メニュー` |
| `＊読込画面` | 保存の在るスロットだけを、表示の字に表題と日時を出す選択肢で並べる | `自動保存`・`スロット１`〜`スロット３`（`＆＄自動`・`＆＄一`…）→ `＞スロット読込（…）`。読めなかった時だけ次の `＞タイトル` へ来る（R8.5・8.7）／`やめる` → 開いた所（`・やめる　＆優先：１　＆＄開いた所＝「タイトル」` は `＞タイトル`、`・やめる` は `＞メニュー`）（下の注） |
| `＊設定画面` | `＄開いた所＝＄０`。今のクリック待ちモードと既読スキップモードを「クリック待ちは「＄＊クリック待ちモード」、既読スキップは「＄＊既読スキップモード」だよ。」の 1 本で出す（R10.3。2 つの変数は読み込みで必ず値を持つ） | `オートにする`（`＆＄＊クリック待ちモード≠「オート」`）→ `＞クリック待ちモード（オート、３０００）`・「オートにしたよ。」／`クリックにする`（`＆＄＊クリック待ちモード＝「オート」`）→ `＞クリック待ちモード（クリック）`・「クリックにしたよ。」／`既読スキップを入にする`（`＆＄＊既読スキップモード≠「入」`）→ `＞既読スキップモード（入）`・「既読スキップを入にしたよ。」／`既読スキップを切にする`（`＆＄＊既読スキップモード＝「入」`）→ `＞既読スキップモード（切）`・「既読スキップを切にしたよ。」。切り替えた後は `＞戻る` で、タイトルから開いた時は `＞タイトル`、メニューから開いた時は `＞演劇再開`（R10.1・10.2）／`やめる` → 開いた所（読込画面と同じ形）。ローカル `・OnMouseClick　＆＄ｒ４＝Menu` と `・OnKeyPress　＆＄ｒ１＝２７` は何も出さない（表の 3。読込画面も同じ） |
| `＊OnClose`・`＊OnGhostChanging` | `＞お別れ`・`＞切り替えの挨拶` | — （R12.5・12.6） |
| `＊お別れ` | 挨拶の 1 本（`女の子：＠笑顔　またね。`）と `＞ゴースト終了（１５００）`。挨拶の 1 本の末尾で 1.5 秒待って終わる | 終わる（クリックを待たない） |
| `＊切り替えの挨拶` | `！クリック待ち（１５００）` と挨拶の 1 本 | 押されなくても 1.5 秒で次へ。SSP が切り替える |

- 番号のスロットは 1〜3、自動保存のスロットは `「自動保存」`（R8.8）。曲の音量の項目は置かない（R10.5・A-8）。
- 読込画面と設定画面は、開いた所を引数で受け（`＄開いた所＝＄０`）、「やめる」でそこへ戻る。選んだ枝は、選択肢を出したシーンのローカル変数と引数を引き継ぐので、枝の条件 `＆＄開いた所＝「タイトル」` で戻り先を分ける。保存画面はメニューからだけ開くので、`・やめる` → `＞メニュー` の 1 つ。
- タイトル・読込画面・設定画面のローカルの `・OnMouseClick`・`・OnKeyPress` は、字を出さない 1 行（ローカル変数の代入）だけを持つ。拾って何も出さないので、待っている選択肢の 1 本はそのまま残る。
- 設定の走り方の行は記録しない（R8.9）。これは走り方の決まりで、辞書は何も書かない。

**回りくどい 5 か所の表**（R14.4・A-22。2・4・5 はこの spec で直し、残りの 1・3 を `novel-state-reads` に起票した）

| 番号 | 回りくどい所 | 見本の書き方（Lua なし） | 置く所 |
| ---- | ------------ | ------------------------ | ------ |
| 1 | どれかのスロットに保存があるか | `＄有り＝＠スロット情報（１）＾日時＆＠スロット情報（２）＾日時＆＠スロット情報（３）＾日時＆＠スロット情報（「自動保存」）＾日時`。選択肢の条件 `＆＄有り≠「」` | `＊タイトル` |
| 2 | 保存の無いスロットを「空き」と出す | 直した（2.8）: 選択肢の表示の字に `＄変数`・`＠単語`・表の記法を書けるようにした。条件つきの選択肢 `＠？スロット１「１　空き」　＆＄一＝０` で書き分け、`・欄`・`＞欄` の回り道は消した | `＊保存画面`・`＊読込画面` |
| 3 | 設定の場面から、演劇を取っておいているかを読めない | トークの走り方の間の入口は `30-desktop.pasta` の `＆優先：１` の入口でタイトルへ送る。タイトルの中のボタンと Escape は、タイトルのローカルで拾って何も出さない。タイトルから開いた読込画面と設定画面も、同じローカルで拾う（設定画面は 2.17 で足した） | `＊タイトル`・`＊読込画面`・`＊設定画面`・`30-desktop.pasta` |
| 5 | エンジンが書く変数（`＄＊クリック待ちモード`・`＄＊既読スキップモード`）を条件に直接書くと、`pasta_check validate` が `cond-var-unassigned` の注意を出していた | 直した（2.15）: 読み込みで pasta が値を入れ（既読スキップモードは `切`）、validate はその変数を注意しない。条件に直に書く | `＊設定画面` |
| 4 | 1 行ずつの走り方で閉じる時の挨拶と終了 | 直した（2.16）: 1 行ずつの走り方の区切りが、`GLOBAL.close_ghost` の積む `\-` を、書いた所の 1 本の中身に数える（ほかのアクターなしの生のスクリプトは今までどおり次の 1 本へ回る）。挨拶の行の後に `＞ゴースト終了（１５００）` を書く。切り替えは `！クリック待ち（１５００）` | `＊お別れ`・`＊切り替えの挨拶` |

#### DesktopDic（`dic/30-desktop.pasta`）

- ファイル属性の行を書かない。どのシーンにも `＆再生モード` を書かない（R12.1）。1 行ずつの走り方の間は、絞り込みで選ばれない（R12.2・12.4）。
- 入口（決定 1）: `＊OnMouseClick　＆優先：１　＆＄ｒ４＝Menu　＆＄ｒ５＝０`（左クリックだけ）と `＊OnKeyPress　＆優先：１　＆＄ｒ１＝２７` が `＞タイトル`（R11.5・12.3）。
- いつもの反応: 左クリックの一言 `＊OnMouseClick　＆＄ｒ３＝０　＆＄ｒ５＝０`（女の子）と `＊OnMouseClick　＆＄ｒ３＝１　＆＄ｒ５＝０`（男の子）・`＊OnMouseDoubleClick`・近道 `＊つっつき反応男の子その他`（R12.4 の確かめのために 1 つ置く。アクターを問わない `＊つっつき反応その他` は近道の候補の最後に必ず当たり、`＊OnMouseDoubleClick` を隠すので使わない）。
- ランダムトーク `＊会話`: 条件の無い物（「また読む？」の選択肢で `・読む` → `＞タイトル`）と、`＆優先：１　＆＄＊見た結末Ａ＝１`・`＆優先：１　＆＄＊見た結末Ｂ＝１` の物（見た結末を話す。R5.6）。
- 時報は置かない（置かなくても R12.2 は満たす）。

#### ShellAssets と SoundAssets

**シェルの契約**（R1.4・11.1・15.1）

| サーフェス | 元 | 当たり判定（`collisionex`） |
| ---------- | -- | --------------------------- |
| 0〜8（女の子） | hello-pasta の写し（バイトごと同じ） | `Face`・`Head`・`Body`（写し） |
| 10〜18（男の子） | 同上 | 同上 |
| 20（メニューのボタン） | 新しく作る（fal.ai。A-6） | `Menu`（ボタンの全体） |

- シェルの `descript.txt` は hello-pasta の写しに `char2.seriko.defaultsurface,20` を足す。これだけでは SSP は 3 つ目の窓を作らず、台本で `\p[2]` を出すまで出ない（2.4 の実機）。ボタンは ActorDic の `メニュー：＠ボタン` で、タイトルと物語の頭から出す（R11.1）。
- 右クリックのメニューの設定（`sakura.popupmenu.*` など）は書かない（R11.4）。
- 写しは共有でなく、別のファイルとして持つ（R1.4）。hello-pasta の側のファイルは変えない。

**素材の契約**（R15.2・15.3）
- `ghost/master/sound/` に `day.ogg`・`dusk.ogg`（短いループの曲）・`key.ogg`（効果音）。形式は Ogg（頭の 4 バイトが `OggS`）。合計 3 MiB まで。
- 3 つとも fal で生成し（曲 2 つは Stable Audio 3、効果音は ElevenLabs の効果音）、開発者が聞いて選んだ。Unlicense で公開し、A-12 の「自作」と読む（ボタンの絵と同じ前例）。記録は `art/hello-novel/README.md`。
- 配布物を作る手順に、絵と音を作る段を置かない（コミットした素材）。

#### AssetRecord（`art/hello-novel/README.md`）

- 1 素材 1 行の表: ファイルのパス（`shell/master/…`・`ghost/master/sound/…`）・作り方か入手先（サービス・モデル・手順・費用）・利用条件（ライセンス）・写しの元（立ち絵は hello-pasta の `art/README.md` を指す）。
- 再配布か、作者が写して使うことを許さない素材は、表に載せず見本にも入れない（R15.5）。
- `art/` は `ghosts/` の外なので、配布物に入らない（R15.4）。

### テストの層

#### NovelTestHelper（`tests/novel_common/mod.rs`）

| 項目 | 内容 |
| ---- | ---- |
| 役目 | 見本のテストが共有する手助け。hello-pasta の手助けに触れない |
| 要件 | 16.2〜16.12 |

**責任と縛り**
- 頭に `#![allow(dead_code)]`（テストの実行ファイルごとに使う関数が違うため。ほかのクレートの手助けと同じ流儀）。
- `PASTA_DEBUG` を外す `#[ctor]` を自分で持つ（`tests/common/mod.rs` を `mod` すると、hello-pasta 用の関数が使われずに注意になるため）。

**Service Interface**（Rust の形。名前は実装で整えてよい）

```rust
/// hello-novel の ghost/master を profile/ と pasta.dll を除いて一時フォルダへ写す
pub fn novel_master_copy() -> TempDir;
/// 写したフォルダを読み込む（同じフォルダを読み直せば、起動し直しになる）
pub fn load(dir: &Path) -> PastaLuaRuntime;
/// SHIORI.request に GET を渡し、応答の全文を返す
pub fn request(rt: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String;
/// 200 の Value を返す。200 でなければ panic
pub fn value(rt: &PastaLuaRuntime, id: &str, refs: &[&str]) -> String;
/// 応答が 204 か
pub fn is_no_content(response: &str) -> bool;
/// 1 本の末尾の \![raise,OnPlayNext,ID] の ID
pub fn next_id(script: &str) -> Option<String>;
/// 1 本の \q[字,ID,シーン] を全部返す
pub fn choices(script: &str) -> Vec<Choice>;
/// 字が label の選択肢を OnChoiceSelectEx で選ぶ。無ければ panic
pub fn choose(rt: &PastaLuaRuntime, script: &str, label: &str) -> String;
/// 確定した走り方（"トーク"・"演劇"・"設定"）と、演劇を取っておいているか
pub fn play_state(rt: &PastaLuaRuntime) -> PlayState;
/// 筋書きを別のスレッドで走らせ、secs 秒を超えたら name を付けて panic する
pub fn watchdog<T: Send + 'static>(name: &str, secs: u64, f: impl FnOnce() -> T + Send + 'static) -> T;
/// 辞書 4 枚の行を読み、グローバルシーン・ローカルシーン・そこからの ＞ の飛び先を並べる
pub fn scan_dic(dir: &Path) -> Vec<SceneEntry>;

pub struct Choice { pub label: String, pub id: String, pub scene: String }
pub struct PlayState { pub mode: String, pub held: bool }
pub struct SceneEntry { pub file: String, pub global: String, pub local: Option<String>, pub calls: Vec<String> }
```

- 事前条件: `watchdog` の筋書きは、runtime と一時フォルダを自分の中で作る（スレッドをまたいで渡さない）。
- 事後条件: `watchdog` は筋書きの戻り値か、筋書きの panic をそのまま返す。時間切れの時、止まらないスレッドは残るが、テストの実行ファイルの終わりで消える。
- `play_state` は `pasta.store` の `play.mode`・`play.held` を Lua で読む（読むだけ）。

#### NovelTests と StaticTests と ValidateTest

**テストの表**（期待は、さくらスクリプトの全文でなく、要所のタグと台詞の一部で見る。上流の細かい出力の変更で壊れないため）

| ファイル | 確かめること | 要件 |
| -------- | ------------ | ---- |
| `novel_boot_title_test.rs` | `OnBoot`・`OnFirstBoot`・`OnGhostChanged` のどれでもタイトルの 1 本が返り、走り方が設定である | 9.1, 16.2 |
| 同上 | 保存の無い時、タイトルに「つづきから」が無い。「はじめから」→ `＊放課後` の自動保存 → runtime を落として同じフォルダから読み直す → `OnBoot` のタイトルに「つづきから」がある | 9.3, 9.4, 9.5, 16.6 |
| 同上 | 「つづきから」で読込画面、保存の在るスロットだけが項目に出る | 8.7, 9.6 |
| `novel_story_test.rs` | `＊放課後` の 1 本目が `\![sound,loop,sound/day.ogg]`・台詞の一部・末尾 `\x\![raise,OnPlayNext,ID]` を持ち、`OnPlayNext` で次の行の 1 本が返る | 3.1, 3.2, 4.1, 16.3 |
| 同上 | 結末 A と結末 B に、選択肢の道で着く。時間切れ（`OnChoiceTimeout`）の道で結末 B に着く。好感度 0 の時、`お礼` の選択肢が出ない。あとがきの後、走り方がトークになる | 2.2, 3.4, 5.1, 5.2, 5.3, 5.4, 16.4 |
| 同上 | 待つ場面で `OnMouseClick`（Reference3・4・5）を送ると、その場面の反応が返る。当たり判定の外を押すと進め、その後も反応が当たる | 6.1, 6.3, 6.5, 16.5 |
| 同上 | メニューからスロット 1 へ保存し、`＊廊下` まで進めてから読み込むと、保存した行の台詞と `＄＊スロット好感度` の値へ戻る | 7.3, 8.4, 8.5, 16.7 |
| 同上 | 1 周目で `・寄り道` を通った後、2 周目に既読スキップモードを入にすると、`＊廊下・まっすぐ` の未読の行で止まる | 10.4, 16.10 |
| `novel_system_test.rs` | 総当たり: タイトル・メニュー・保存画面・読込画面・設定画面の全項目を、1 つずつ新しい一時フォルダで選び、4 回以内の応答で「演劇の 1 本」「別の画面の 1 本」「トーク」「`\-` を含む 1 本」のどれかになる。筋書きごとに `watchdog`（30 秒） | 8.11, 16.8 |
| 同上 | 演劇の行の間に、ボタン（`OnMouseClick` Reference4 `Menu`）と Escape（`OnKeyPress` Reference1 `27`）でメニューが開き、走り方が設定で演劇を取っている。「演劇へ戻る」で待っていた行が出し直される | 8.3, 11.2, 11.3 |
| 同上 | メニュー → 保存画面 → 保存の後の `＞演劇再開` で、待っていた行へ戻る（設定 → 設定の移りの後） | 8.4 |
| 同上 | 設定の走り方の 1 本に `\__v[disable]` があり、既読の印が増えない | 8.9 |
| 同上 | 設定画面で、今の値を出し、今の値と違う値へ切り替える項目だけが出て（既読スキップは入と切の対）、選ぶと `＄＊クリック待ちモード`・`＄＊既読スキップモード` が変わる。「やめる」は開いた所へ戻る | 8.11, 10.1, 10.2, 10.3 |
| 同上 | 保存画面に、保存の在るスロットの表題（`＆表題` の値）と、無いスロットの「空き」が出る | 7.4, 8.6 |
| `novel_desktop_test.rs` | 演劇の間、`OnMouseClick`（当たり判定なし）は次の行を返し、`OnMouseDoubleClick`・`OnTalk`（ランダムトーク）はいつもの反応を返さない | 12.2, 12.4, 16.9 |
| 同上 | トークの走り方の間、いつもの反応とランダムトークが返る。ボタンと Escape でタイトルが返る（何度送っても、いつもの反応にならない） | 11.5, 12.3 |
| 同上 | 結末 A を見た後のランダムトークで、見た結末を話す `＊会話` が選ばれうる | 5.6 |
| 同上 | 演劇の間とトークの走り方の間の `OnClose` が、挨拶と `\-` を同じ 1 本で返す。`OnGhostChanging` が挨拶の 1 本を返す | 12.5, 12.6 |
| `novel_static_test.rs` | `scan_dic` で、ローカルシーンの名前が、同じグローバルシーンの中から `＞` で呼ぶグローバルシーンの名前と同じでない。シーンの名前が組み込みの名前で始まらない | 13.2 |
| 同上 | 辞書に Lua のブロックが無い。`ghost/master/scripts/` が無い | 14.1 |
| 同上 | `pasta.toml` に `match = "exact"`、`descript.txt` に `homeurl` が無く、名前が hello-pasta と違う | 1.1, 1.5, 13.1 |
| 同上 | `shell/master` と `ghost/master/sound` の全ファイルが、`art/hello-novel/README.md` の表に載っている。音は `OggS` で始まり合計 3 MiB 以下。ボタンの PNG が読め、`surfaces.txt` に `Menu` の当たり判定がある | 15.1, 15.2, 16.11 |
| `pasta_check/tests/validate_cli_test.rs` | `test_validate_hello_novel_clean`: 誤り 0・注意 0・終了コード 0・対象を書き換えない | 13.3, 16.1 |
| 既存のテスト | hello-pasta の全テストを、変えずに通す | 1.2, 16.12 |

**Batch Contract**: 起動は `cargo test -p pasta_sample_ghost` と `cargo test -p pasta_check`。入力はコミットした見本（一時フォルダへ写してから読む）。書き込みは一時フォルダだけ。

### 記録と起票の層

#### ManualVerification（`.kiro/specs/completed/hello-novel-sample/manual-verification.md`）

**確かめの項目表**（開発者の Windows の機械で、SSP 2.9.34 以降を使って手で行う）

| 段 | 項目 | 要件 |
| -- | ---- | ---- |
| 早い段（辞書の骨組みができた時） | 3 つ目の窓のボタンが起動から出るか。ボタンの当たり判定が `OnMouseClick` の Reference3 `2`・Reference4 `Menu` で届くか。Escape の Reference0 の値（記録だけ）。`\![sound,loop,sound/day.ogg]` が鳴るか。挨拶の行の後の `＞ゴースト終了（１５００）` で、挨拶の後に閉じるか（実機の時は `\_w[1500]\-` を直に書いていた。2.16 で改めた） | 11.1, 11.3, 12.5, 15.2 |
| 最後の通し | タイトルから 2 つの結末まで通しで遊ぶ。進める（吹き出しのクリック・拾わないシェルのクリック・Enter とスペース）・ボタンとキー・保存と読込・自動保存・つづきから・クリック待ちモードのオート・既読スキップモード・曲と効果音・透明度 | 17.1, 17.2 |
| 最後の通し | `novel-talk-flow` の 4 項目: `\x` で待つ間の `OnSecondChange` の Status に talking が入る・演劇の間のスリープ明け・設定の 1 本の `\__v[disable]` の区間がバックログに残らず閉じる・Enter とスペースで進む | 17.3 |
| 最後の通し | 右クリックのメニューが、いつものまま出る。ゴーストの切り替えで挨拶が出て切り替わる | 11.4, 12.6 |
| 配布 | `pasta_check release --target crates/pasta_sample_ghost/ghosts/hello-novel`（`--copy` で `pasta.dll` を重ねる）で `type,ghost` の `.nar` を作り、SSP へ落として起動する。手順と結果を書く | 18.1, 18.2 |

- 既読スキップモードは、未読の演劇の 1 本と、演劇の間の入力で切に戻る。選択肢では止まって入のまま残り、設定の走り方の間と、待つ 1 本の無い間の入力では切れない（2.10・2.11。`grammar/call-jump.md` の既読スキップ）。通しの確かめで既読スキップを見る時は、演劇の行の間にシェルやキーに触らない。
- テストと違う動きは、見本の中で直せる物は直し、エンジンか取り決めの物は持ち主の spec へ送り、記録に残す（R17.4・14.3）。areka の確かめは完了の条件にしない（R17.5）。
- 見本の配布物を Release の添付と CI に足さない（R18.3）。

#### GapReport

- 回りくどい 5 か所（上の表）のうち、この spec で直さなかった 1・3 を `novel-state-reads` に起票した（R14.5）。セーブ変数の既定値の口は `save-variable-defaults` として別に起票した。brief に「穴を埋める spec は、同じ変更で見本の辞書とノベルの部の作例を直す」を書いた。
- 実装と実機の確かめで、DSL で書けない所か取り決めに足りない物が新しく見つかったら、同じ起票に足すか、取り決めの章の「版の表と取り決めを変える手順」で直す（R14.2・14.3）。

### マニュアルの層

#### NovelChapters（`book/src/novel/`）

**章の契約**
- 各章は「H1 → 導入の台詞 → `---` → 本文 → `---` → 締めの台詞」の形（台詞の部品の決まり。配役は claudia。R19.4・A-17）。入門ガイドの C-prose の決まりは当てない。
- 本文は、用語表の言葉で書く。「セーブ」「ロード」「スキップ」「オート」を単独の名前に使わない（R19.6）。
- 見本の辞書を写す作例は、```` ```pasta ```` の開きで、見本の辞書の全体か連続した抜き出しにする（R21.1）。説明用の作例は、開きの直前の行に `<!-- novel-check: 説明用 -->` を置き、本文で説明用と書く（R21.5）。
- 機能の挙動は定義しない。文法とリファレンスの章の見出しへリンクで送る（R22.3）。回避の書き方を技として教えない。システム画面のファイルは「写して使う部品」として載せる（R22.4）。
- 生成の表に載せる 8 章（`stage-lines`・`pillars`・`stage-directions`・`dialogue`・`branching`・`waiting-scene`・`system-screens`・`restore`）には、`crates/`・`book/src` の字を書かない（`link-check.mjs` のスキルの検査。見本の置き場所は `sample.md` だけに書く）。

| 章 | 中身 | 要件 |
| -- | ---- | ---- |
| `index.md` | この部で作る物。今の SSP で動くこと。舞台（areka）とバックログの行へ戻ることは、この部の外（後の spec）であること（1 か所） | 19.1, 19.2, 20.6 |
| `sample.md` | リポジトリの `crates/pasta_sample_ghost/ghosts/hello-novel/` を写し、Release の `pasta.dll.zip` の `pasta.dll` を `ghost/master/` に入れて、SSP に置く手順 | 20.1, 20.8 |
| `stage-lines.md` | `＆再生モード：演劇`・1 行ずつ・区切り・最後の行の `＞`。`＆再生モード` の無いイベントのシーンは 1 行ずつの走り方の間は選ばれない。シーンの名前の前方一致と `[scene] match = "exact"` | 20.1, 20.2, 20.5 |
| `pillars.md` | 曲・`＆曲：なし`・表題。柱はグローバル → ローカルで重なるが、選ぶための属性は重ならない。途中の `＞` で呼んだシーンの柱は打たれない | 20.1, 20.2 |
| `stage-directions.md` | 効果音・待つ・クリック待ち・透明度・ト書きの束 | 20.1 |
| `dialogue.md` | 話者と表情・パラレルの印・字の無い行で待たせない | 20.1 |
| `branching.md` | 選択肢・条件・時間切れ・場面の側の条件と `＆優先`・スロット変数とそうでない変数 | 20.1 |
| `waiting-scene.md` | その場面だけの反応。一本道の場面の途中には反応を置けない。どのシーンも拾わないクリックは進める | 20.1, 20.2 |
| `system-screens.md` | `20-system.pasta` の全体を写して使う部品として載せる。演劇中断と `＞演劇再開`。記録の要らない反応は設定の走り方のローカルで書き `＞演劇再開` で戻る。閉じる時の別れの挨拶 | 20.1, 20.2, 20.3 |
| `restore.md` | 戻る物（スロット変数・ローカル変数・再生位置・アクター状態）と戻らない物（スロット変数でないグローバル変数・柱から決まる曲など） | 20.1, 20.4 |
| `distribution.md` | 入門 14 段目（`getting-started/14-nar.md`）の SSP の道を案内し、`pasta_check release` は `debug/validate.md` へリンク | 20.1, 20.7 |
| `screen-builder.md` | 当たり判定の名前が `＄ｒ４` に入ること・アクターの名前とスポット・ボタンのアクター `メニュー`（スポット 2・`Menu`）。シェルの仕様は `reference/shell.md`、言葉と命令は `reference/baseware-contract.md` へリンク | 22.1, 22.2 |

- 入門ガイドの章は変えない（R19.3）。章に SSP の画面の絵を載せない（R19.5・A-21）。

#### NovelCheck（`book/tools/novel-check.mjs`）

**Service Interface**（JS。型は JSDoc で書く）

```typescript
type NovelProblemReason =
  | 'not-in-dic'          // どの辞書の全体でも連続した抜き出しでもない
  | 'indented-fence'      // 字下げ・引用の中の ```pasta
  | 'attributed-fence'    // ```pasta の後ろに飾り
  | 'orphan-skip-marker'; // 印の直後の行が ```pasta の開きでない

interface NovelProblem {
  chapter: string;        // book/src/novel/X.md
  block: number;          // 章の中の何番目の pasta ブロックか（1 から）
  head: string;           // ブロックの先頭行
  reason: NovelProblemReason;
  nearest: string | null; // 先頭行を含む辞書のファイル名。無ければ null
  firstDiff: number | null; // nearest と比べて最初に違うブロックの行（1 から）
}

interface NovelCheckResult {
  ok: boolean;
  fatal: string | null;   // 章のフォルダが無い・辞書が 1 枚も無い
  chapters: number;
  blocks: number;         // 照らしたブロック
  skipped: number;        // 説明用の印で外したブロック
  problems: NovelProblem[];
}

export const NOVEL_GUIDE_REL: 'book/src/novel';
export const NOVEL_DIC_REL: 'crates/pasta_sample_ghost/ghosts/hello-novel/ghost/master/dic';
export const SKIP_MARKER: '<!-- novel-check: 説明用 -->';
export function runNovelCheck(repoRoot?: string): NovelCheckResult;
export function reportNovelCheck(result: NovelCheckResult): string;
```

- 規則: 部の章のどの ```` ```pasta ```` ブロックも、見本のどれかの辞書の全体か連続した抜き出しである（片方向。名前の対を持たない）。直前の行が `SKIP_MARKER` のブロックは照らさず数える。
- 正規化と判定は `tutorial-check.mjs` の `extractPastaBlocks`・`normalizeForCompare`・`isExcerptOf`・`findIndentedFences`（export を足す）を使う。辞書の CRLF と章の LF の差は正規化で消える。
- 失敗の表示（R21.2）: `PROBLEM  book/src/novel/X.md  ブロック N「先頭行」 [not-in-dic]  近い辞書: 10-story.pasta（ブロックの M 行目から違う）`。
- CLI: `node book/tools/novel-check.mjs`。0＝通る・1＝問題・2＝予期しない例外。読むだけで書かない。
- 自己テスト `novel-check-test.mjs`: 一時のリポジトリに章と辞書を作り、全体・抜き出し・ずれ・飛び飛びの行・説明用の印・宙に浮いた印・字下げのフェンス・飾りのフェンス・章のフォルダが無い・辞書が無いの各場合を確かめる。

**Batch Contract**
- 起動: `build.yml` の `manual-light`（push と PR のすべて。見本の辞書だけの変更でも走る。R21.3）と、`manual.yml`（paths に hello-novel の `dic/**` を足す）。
- 入門の照合（`tutorial-check.mjs`）は、今のまま別の段で走る（R21.4）。

#### ManualWiring・ManualFixes

- `SUMMARY.md`: 「入門 / チュートリアル」の部の後、「Pasta DSL 文法」の前に `# ノベルゲームの作り方` と 12 章（上の表の順。`index.md` の下に字下げ）を置く（R19.1）。目次から数える検査（`verify-scripts-test.mjs`・`talk/talk-test.mjs`）は、数を直さずに合う。
- `verify-content.mjs` の `VOICE_DIRS` に `'novel'` を足す。口調・台詞の部品・検索の検査が部の章に効く（R19.4）。
- ManualFixes（R22.5）: `debug/validate.md` の組み込みの名前の一覧にスロットの 8 個。`grammar/call-jump.md` のクリック待ちモードの最初の値（`クリック`）は正しいので直さない。`grammar/call-jump.md` は、エンジンの直し（2.11・2.13・2.14・2.15・2.16）の振る舞いを書くために、それぞれの変更で直した。

#### SkillRefs

**生成の表の契約**（R23）
- `GENERATION_MAP` の末尾に `novel/stage-lines.md`・`novel/pillars.md`・`novel/stage-directions.md`・`novel/dialogue.md`・`novel/branching.md`・`novel/waiting-scene.md`・`novel/system-screens.md`・`novel/restore.md` を `pasta-ghost-authoring` で足す。出力の名前は章のファイル名のままで、今の生成物とぶつからない。
- `gen-skill-refs-test.mjs`: A-5 だけが `GENERATION_MAP.length === 33` を見る（数の決め打ちはここ 1 か所）。H-1・H-3・H-6・H-10・J-2・E の見出しと合成の砂場、ファイルの頭の注記は `GENERATION_MAP.length` から数えるか、数を書かない形にする（R23.3）。
- `node book/tools/gen-skill-refs.mjs` で references を生成してコミットする。`--check` が通る（R23.2）。
- `SKILL.md` の references の表に 8 行（生成・公開 URL・中身）と、「ノベルの台本」の道案内の短い節を足す（R23.1。`link-check.mjs` の skill-unlisted を満たす）。

## データの形

### 保存の形（読むだけ。持ち主は `novel-checkpoint-rollback`）

- `profile/pasta/save/save.toml` の `[pasta_slots."1"]`〜`."3"`・`[pasta_slots."自動保存"]`。テストはこの節の有無だけを見る。中身の形は持ち主の物で、見本は依らない。
- `＄＊見た結末Ａ`・`＄＊見た結末Ｂ` は、スロット変数でないグローバル変数として、同じファイルのグローバル変数の所に残る。
- 既読の印 `pasta_read` の鍵は「グローバルシーンの名前」か「グローバル・ローカル」。R16.10 の確かめは、選択肢のローカル `廊下・寄り道` と `廊下・まっすぐ` で行う。

### 名前の決まり（R13）

- `[scene] match = "exact"` なので、`＞`・選択肢の飛び先・イベントの受け口は完全一致で探す。
- ローカルシーンの名前は、同じグローバルシーンの中から `＞` で呼ぶグローバルシーンの名前と同じにしない（影になるのを防ぐ。自分のローカルを `＞` で呼ぶのは正しい使い方）。
- どのシーンの名前も、組み込みの名前（`builtins.rs` の 30 個）で始めない。画面の名前は `保存画面`・`読込画面`（`スロット保存画面` にしない）。

## 誤りの扱い

- 見本の辞書の書き間違い: `pasta_check validate`（ValidateTest）と、見本のテストの読み込みで止まる。
- 止まらないループ: `watchdog` が筋書きの名前を付けて落とす。名前の重なりは StaticTests が先に落とす。
- 章の作例のずれ: `novel-check.mjs` が章・ブロック・近い辞書・違う行を出して止まる。直すのは章の側（辞書を正とする）。
- 上流の変更で見本が壊れた時: 上流の spec の同じ変更の中で、見本の辞書と部の作例を直す（見直しが要る時）。
- 実機で違う動きが見つかった時: ManualVerification に書き、見本で直すか、持ち主へ送る（R17.4）。
- DSL で書けない所: Lua で塞がず、GapReport に足す（R14.2）。

## テストの方針

- **単体**: `novel-check-test.mjs`（照合の規則）。`gen-skill-refs-test.mjs`（数の 1 か所化）。`scan_dic` の走査は StaticTests の中で、わざと壊した小さな辞書の文字列でも確かめる。
- **結合（見本）**: テストの表の `novel_*_test.rs`。要所の期待は、タグと台詞の一部で見る。
- **通しの道**: 「はじめから → 自動保存 → 起動し直す → つづきから」「メニュー → 保存 → 演劇再開」「保存 → 先へ進む → 読込」「1 周目 → 2 周目の既読スキップで未読に止まる」。
- **総当たり**: システム画面の全項目を 1 つずつ、見張り付きで選ぶ。
- **静的**: 名前・Lua なし・設定・素材の記録と形式と大きさ。
- **既存の通し**: `cargo test --workspace`・`cargo clippy --all-targets --workspace -- -D warnings`・`node book/tools/tutorial-check.mjs`・`gen-skill-refs.mjs --check`・`link-check.mjs`・`verify-content.mjs`。
- **手で**: ManualVerification の項目表。

## 規模の見込み

- 件 1: 17 タスクの見込み（骨組み・シェル・音と記録・辞書 5・手助け・静的と validate・テスト 4・起票・実機・配布）。
- 件 2: 8 タスクの見込み（目次と入口と見本の章・章 3 束・照合の道具と自己テスト・CI の段・生成の表とスキル・食い違いの直し）。
- 合わせて 25。上限 30 の内で、件 2 を分ける必要は無い（A-13）。

## 設計の議論で確定した所（2026-12-10）

開発者の指示（タスク分解まで進める）で、下の 12 項と設計の議論の議題 10 件を、推奨案で確定した。要点:

- 議題 2: トークの走り方の間のボタンと Escape はタイトル画面を開く。要件 R11.5 の文も揃えた。
- 実装の場所（開発者の指示）: 実装は、すべて開発者の手元の Windows の機械で行う。SSP・fal.ai・音の素材・`pasta_check release` は手元にそろう。クラウドとの切り分けは置かない。
- 議題 4: 実機でしか決まらない 4 つの仮定（3 つ目の窓のボタン・Escape の `＄ｒ１＝２７`・切り替えの `！クリック待ち（１５００）`・柱の `＆曲：sound/day.ogg`）は、仮定のまま実装し、辞書の骨組みとシェルと音がそろった所で、手元の SSP で 1 回まとめて確かめる。関係するタスクの中で、SSP で軽く確かめてもよい。
- 議題 9: ボタンの絵（fal.ai）と音の素材選びは、実装の早い順に置く。素材に依らない辞書とテストは並べて進めてよい。最後の通しと配布の確かめは、それぞれ自分のタスクにする。`.claude/skills` の書き換えは、その段で開発者の許可を取る。
- 議題 10: validate の注意（エンジンが書く変数）を、起票する穴の表の 5 つ目に足した（R14.4・14.5・A-22 も 5 か所に直した）。
- そのほか（外す印は HTML の注釈・待つ場面は Face／Head／Body・読み方画面は切り替えて演劇再開・読込画面のやめるはメニューへ・生成の表は 8 章で 33・章の配役は claudia）は、下の項のとおり。

下は、確定した各項の元の記述である。実装で改めた所（4・5・7・8 と議題 10 の 5 か所の起票）は、本文の各節と tasks.md の Implementation Notes が正（2026-12-11）。

1. 照合から外す印は、HTML の注釈 `<!-- novel-check: 説明用 -->` にした。情報文字列の飾り（```` ```pasta,説明用 ````）も候補。
2. トークの走り方の間、ボタンと Escape はタイトル画面を開く（決定 1）。R11.5 の「メニュー」をこう読んでよいか。
3. 待つ場面の当たり判定は、写した立ち絵の `Face`・`Head`・`Body` を使い、「二人に聞く」形にした（新しい物の絵を作らない）。
4. ボタンは、シェルの `char2.seriko.defaultsurface,20` で起動から常に出す。出なければ、物語の頭とタイトルで、パラレルの印の単語 `\p[2]\s[20]` を出す形に替える。
5. 閉じる時は挨拶の行の `\_w[1500]\-`、切り替える時は `！クリック待ち（１５００）` で、クリックを待たずに抜ける。実機で確かめる。
6. Escape は仮想キーコード `＄ｒ１＝２７` で見る（Reference0 の値は記録だけ）。
7. 読み方画面で切り替えた後は、知らせの 1 本と `＞演劇再開` で演劇へ戻す（読み方画面へは戻さない）。
8. 読込画面の「やめる」は、どこから開いても `＞メニュー` へ戻す（開いた所を読む口が無い）。タイトルから開いた時は、メニューの「タイトルへ」で戻る 2 手になる。
9. 生成の表に載せる章は 8 章（入口・見本の置き方・配布・画面を組む人へは載せない）。数の決め打ちは A-5 の 1 か所（33）。
10. 音のファイルのパスは `sound/day.ogg` の形で柱に書く。読めなければ「」で囲む。合計 3 MiB まで。
11. 部の章の配役は claudia（今の決まり）。hello-pasta の紹介ページの配役（女の子・男の子）にする案もある。
12. ボタンの絵（fal.ai）と音の素材の入手は、実装と同じく開発者の手元の機械で行う（実装はすべて手元。設計の議論で確定）。`.claude/skills` の編集は、その段で開発者の許可を取る。
