# ギャップ分析: save-variable-defaults

- 調べた日: 2026-12-18（ブランチ `claude/kiro-start-save-variable-defaults-513232`、main `dedc71b8` の上）
- 入力: `requirements.md`（仮定 A1〜A5 の下書き）、`brief.md`、steering（`product.md`・`grammar.md`・`roadmap.md` の 2026-12-18 の棚卸）
- この文書は案と事実を並べる。決めるのは要件の議論である。

## 1. 要点

- **値を入れる場所は 1 か所に決まっている**: グローバル変数の読み書きは、どれも `require("pasta.save")` の 1 つの表を通る（生成コードの `save.名前`、`act.save`、Lua の `SAVE`）。`pasta/save.lua` の本体は最初の `require` で 1 回だけ走り、ここで 6 つの変数に値を入れている。作者の既定値もここで入れれば、誰が最初に読んでも既定値が見える（要件 2.4・4.3）。
- **`pasta.save` を最初に読む時点は遅い**: `pasta_scripts` の中に `pasta.save` を最上位で `require` する所は無く、最初の読み込みは最初の SHIORI のイベント（`SHIORI_ACT.new` → `ACT.new`）か、作者の `scripts/` か、終了の自動保存である。そのため、既定値の誤りを `save.lua` の中で見つけても「読み込みエラー」にならない。誤りの検査は Rust の `PastaConfig::parse`（ローダの Phase 1）に置く必要がある。Phase 1 で止まればランタイムを作らないので、終了の自動保存も走らず、保存ファイルは変わらない（要件 3.7）。
- **pasta.toml の表（案 A）は今の部品だけでできる**: `[save.default]` は今は「この頁に無いセクション」として `@pasta_config` にそのまま渡っている。`save.lua` が `pcall(require, "@pasta_config")` で読めば、`runtime/module_registry.rs` を触らない。検査は `loader/config/line_end_wait.rs` と `pasta_check` の `validate/config.rs` の対の形（行つきの誤り・検査を省かない種類の誤り）をそのまま使える。
- **DSL の書き方（案 B）は新しい文法と、読み込みの順番の手当てが要る**: 今の文法には、ファイルの頭に `＄＊名前＝値` を書く口も、属性で変数の初期値を宣言する口も無い。DSL から集めた既定値を `main.lua` より前に入れるには、ローダがトランスパイルの時に全ファイルから集め直す仕組みが要る（今のトランスパイルは変わったファイルだけ）。
- **調べ物**: TOML 1.1 の引用符なしの日本語キー（`好感度 = 0`）が通るか、`[save]` の表のほかのキーをどう扱うか、Lua の予約語の一覧をどこに置くか、スロット変数の既定値と `＞スロット消去` の関係。

## 2. 今の作り

### 2.1 保存変数の読み込みと保存

| 何 | どこ | 事実 |
| -- | ---- | ---- |
| 保存の表 | `crates/pasta_lua/pasta_scripts/pasta/save.lua:11-24` | `persistence.load()` の表に、`既読スキップモード` は毎回 `切`、ほかの 5 つは `save[key] == nil` の時だけ値を入れて返す |
| 生成コード | `crates/pasta_lua/src/code_gen/element_gen.rs:35` | `＄＊名前` は `save.名前` になる。名前は Lua の識別子としてそのまま出る |
| act から | `crates/pasta_lua/pasta_scripts/pasta/act.lua:209` | `ACT.new` が `save = require("pasta.save")` を持つ |
| 最初の require | `pasta_scripts` 全体 | 最上位で `pasta.save` を `require` するモジュールは無い（関数の中だけ）。`event/init.lua:105` の `SHIORI_ACT.new` がイベントごとに `ACT.new` を呼ぶ |
| 起動の順番 | `crates/pasta_lua/src/runtime/factory.rs:69-96` | `@pasta_config`（70 行）→ `@pasta_persistence`（72 行）を登録 → `main` → `pasta.shiori.entry` → `pasta.scene_dic` |
| ローダの順番 | `crates/pasta_lua/src/loader/mod.rs:118,222-229,246` | Phase 1 で `PastaConfig::load`（誤りはここで止まる）。Phase 5.5 で `＄＊デバッグ` を保存ファイルから Rust で読む。Phase 6 でランタイムを作る |
| 読み込み | `crates/pasta_lua/src/runtime/persistence.rs:187-196,649-690` | ファイルが無い・読めない（退避する）ときは空の表。`load()` は保存した中身だけを返す |
| 終了の保存 | `crates/pasta_lua/src/runtime/lifecycle.rs:12-55` | `Drop` で `require("pasta.save")` して保存する。起動の途中で失敗してランタイムを捨てるときも走る |
| 数の型 | `module_registry.rs:249`・`persistence.rs:597-600,417` | `@pasta_config` は TOML の整数を Lua の浮動小数の数にする。保存は整数として読める数を整数で書く。`0` の既定値は保存で `0` になる。`1.0` は `1` になる |

### 2.2 pasta.toml の読み方

| 何 | どこ | 事実 |
| -- | ---- | ---- |
| 読み込み | `crates/pasta_lua/src/loader/config/mod.rs:75-114` | `[loader]` を外した残りを `custom_fields` に置き、別名・ト書き・装い・行末の待ちを確かめる。誤りは `toml::de::Error` で読み込みエラーになる |
| 型の決まり | `loader/config/mod.rs:282-296`・`sections.rs:72-101` | `[persistence]`・`[logging]`・`[talk]`・`[debug]` は `try_into().ok()` で読み、型の誤りはセクションごと既定に戻る（`book/src/reference/pasta-toml.md:1135`） |
| 行つきの誤りの例 | `loader/config/line_end_wait.rs` | `DeTable` の span から行を取り、`… ; at [talk] (line N)` の形で返す |
| 既定を埋める例 | `loader/config/mod.rs:227-276` | `apply_shiori_defaults` が `[ghost]` の書いていないキーだけを `custom_fields` に埋める（書いた値は上書きしない） |
| Lua へ | `module_registry.rs:71-78` | `custom_fields` 全体を `@pasta_config` にする。知らないセクションも Lua から読める（`pasta-toml.md:1164-1166`） |
| 読み手の例 | `pasta/config.lua:13`・`store.lua:126`・`virtual_dispatcher.lua:61` | `pcall(require, "@pasta_config")` で読み、無ければ空の表 |
| TOML の版 | `Cargo.lock:1190` | `toml 1.2.1+spec-1.1.0`。TOML 1.1 は引用符なしのキーに Unicode を許す。マニュアルの例は日本語のキーを引用符で囲んでいる（`pasta-toml.md:334,885`） |

### 2.3 検査（pasta_check validate）

| 何 | どこ | 事実 |
| -- | ---- | ---- |
| 設定の段 | `crates/pasta_check/src/validate/config.rs:39-101` | pasta.dll と同じ厳しさで読み、誤りの `Finding` を返す。誤りがあっても既定値で検査を続ける |
| 省く理由 | `validate/report.rs:169-186` | `ConfigSyntax`・`ConfigLoaderType`・`ConfigSceneAlias` などは飛び先と条件の検査を省く理由になる。`ConfigActorFont`・`ConfigLineEndWait` はならない（要件 5.4 の前例） |
| 未代入の注意 | `validate/conditions.rs:22-73` | 辞書の `＄＊名前＝…`（シーンの中とアクター辞書の中）と `ENGINE_SAVE_VARS` を代入済みとして数える。`check(model, parsed)` は設定を受け取らない（`validate/mod.rs:141`） |
| 6 つの変数 | `validate/builtins.rs:101-109` | `ENGINE_SAVE_VARS`。`save.lua` と同じ名前を手で写している |
| 一致テスト | `crates/pasta_check/tests/validate_parity_test.rs:1096-1111` | `PastaLoader::load` の後に 6 つの変数に値が在ることを確かめる。pasta.dll と検査の一致を見るテストの置き場がある |
| 使う側 | `crates/pasta_lsp/src/transport.rs:46`・`editors/recipe/src-tauri/src/check.rs:10` | VS Code 拡張（wasm）と pasta-recipe も `validate_ghost` に pasta.toml を渡す。検査を直せば両方に届く |
| 共有の型の前例 | `crates/pasta_core/src/registry/cue_alias.rs:105-108` | `CueAliasTable::from_written(rows, is_name)` を pasta.dll と検査の両方が呼ぶ。名前の判定は呼び出し側の `pasta_dsl::parser::is_id` を渡す |

### 2.4 名前の決まり

- `id` は `!(reserved_id) ~ identifier`、`reserved_id` は `__名前__` だけ（`crates/pasta_dsl/src/parser/grammar.pest:21-22`）。Lua の予約語（`end` など）は文法も生成コードも弾かない。マニュアルは「パースとトランスパイルは通るが、生成された Lua が構文エラーになる」と書く（`book/src/grammar/variables.md:553-555`）。Lua の予約語の一覧はリポジトリのどこにも無い。
- `pasta_dsl::parser::is_id(s)`（`parser/mod.rs:190-194`）で、文字列の全体が `id` に当たるかを判定できる。
- 予約の名前は `pasta_` で始まる名前と `デバッグ`・`debug`（`variables.md:518-534`）。6 つの変数のうち `pasta_volume_*` の 3 つは `pasta_` の決まりに入る。残りは `既読スキップモード`・`クリック待ちモード`・`クリック待ち時間` の 3 つ。
- 外からの代入 `OnPastaSetSaveVariable` は、文字列・数値・真偽値と削除を受け、予約の名前も弾かない（`pasta/shiori/event/external_control.lua:97-130`）。保存変数は真偽値も持つ（`＄＊デバッグ`）。

### 2.5 スロット（novel-checkpoint-rollback）

- `＞スロット消去` は `SLOT_VARS.restore({})` で、スロット変数（`スロット`・`slot_` で始まる名前）を全部 `nil` にする（`pasta/shiori/event/slot.lua:149-153`、`pasta/slot_vars.lua:159-167`）。用語表では「はじめから」の命令である（`.kiro/steering/novel-terms.md:109`）。見本のノベルも「はじめから」で `＞スロット消去` を呼ぶ（`hello-novel/ghost/master/dic/20-system.pasta` の `・はじめから`）。
- `＞スロット読込` も、スロットに無い名前のスロット変数を `nil` にする（`slot_vars.lua:161-166`、`slot.lua:131-133`）。前の版で保存したスロットには、版を上げて足したスロット変数が無い。
- 頭出しの戻し（`SLOT_VARS.restore_shared`、`slot_vars.lua:181-191`）は、写しに無い共通の変数を消す。写しは読み込みの後に取るので、読み込みで入れた既定値は写しに入っている。

### 2.6 DSL の書ける場所

- ファイルの頭（`file_scope`）に置けるのは、ファイル属性の行・単語の行・空行だけ（`grammar.pest:296-297`）。変数代入行は置けない。
- 属性（`grammar.pest:192-204`）は `＆名前：値`・`＆＄…比較…`・`＆＄…`（フラグ）の 3 つで、`＆＄＊好感度：０` はパースエラーになる。ファイル属性は次のグローバルシーンまでのシーンに受け継がれる（シーンの属性であって、変数の宣言ではない）。
- アクター辞書の中の `＄＊x＝…` は構文として通るが何も起きない（`book/src/grammar/actor-dictionary.md:40`）。`pasta_check` はこれを代入として数えている（`conditions.rs:47`）。
- トランスパイルは変わったファイルだけ行う（`loader/mod.rs:183-184`）。生成した Lua のシーンは `pasta.scene_dic` で読むので、`main` と `pasta.shiori.entry` より後になる（`factory.rs:91-96`）。

## 3. 要件と今の部品の対応

| 要件 | 使える部品 | 足りないもの | 印 |
| ---- | ---------- | ------------ | -- |
| 1.1-1.2 書く口・キーの名前 | `custom_fields`・`@pasta_config` | `[save.default]` を読む口（案 A）か、新しい文法（案 B） | Missing |
| 1.3 数値と文字列 | `toml::Value` の型 | 型の検査 | Missing |
| 1.4-1.5 無い・空 | `pcall(require, "@pasta_config")` の形 | なし | — |
| 2.1-2.3 値の無い時だけ | `save.lua` の `if save[key] == nil` | 作者の表を回すループ | Missing（数行） |
| 2.4 最初に読む前 | `save.lua` の本体が最初の `require` で 1 回走る | 案 A ではなし。案 B では `main` より前に既定値を渡す仕組み | Constraint |
| 2.5 失敗を出さない | 値が在れば失敗は出ない | なし | — |
| 2.6 読み込みのときだけ | `save.lua` は 1 ランタイムに 1 回。再読込はランタイムを作り直す | なし | — |
| 2.7 終了で保存 | `lifecycle.rs` の自動保存 | なし | — |
| 3.1-3.2, 3.6 型の誤り・行 | `line_end_wait.rs` の span と文言の形 | `[save.default]` の検査 | Missing |
| 3.3-3.4 6 つ・予約の名前 | `ENGINE_SAVE_VARS`（pasta_check だけ） | pasta.dll 側でも使える置き場（pasta_core など） | Constraint |
| 3.5 書けない名前 | `is_id` | Lua の予約語の一覧 | Missing |
| 3.7 保存ファイルを変えない | Phase 1 の失敗はランタイムを作らない | 検査を Rust の `PastaConfig::parse` に置くこと | Constraint |
| 3.8 黙って既定に戻さない | `[persistence]` と分ける（A1） | なし | — |
| 4.1-4.3 6 つの変数 | `save.lua` | 同じファイルで作者の既定値を入れる | — |
| 5.1-5.2 未代入の注意 | `conditions.rs` の `assigned` | 設定の既定値を `conditions::check` へ渡す口 | Missing |
| 5.3-5.5 誤りと一致 | `config.rs` の段、`report.rs` の分類、`validate_parity_test.rs` | 新しい `FindingKind`、共有の検査、一致テスト | Missing |
| 6 マニュアル・references | `book/tools/gen-skill-refs.mjs:32,35`（`variables.md`・`pasta-toml.md` は pasta-ghost-authoring へ） | 文章 | Missing |
| 7 テスト | `persistence_tests.rs`、`validate_parity_test.rs`、`config_tests.rs` | 新しいテスト | Missing |

## 4. 書く口の案

### 案 A: pasta.toml の表 `[save.default]`（既存の部品を広げる）

**流れ**: Phase 1 の `PastaConfig::parse` で `[save.default]` を確かめる（誤りは読み込みエラー）→ 表は `custom_fields` に残る → `@pasta_config.save.default` として Lua に渡る → `save.lua` が 6 つの変数の後に、値の無いキーにだけ入れる。

触るファイル:

- `crates/pasta_lua/src/loader/config/mod.rs`（検査の呼び出し 1 行）と、新しい `loader/config/save_default.rs`（`line_end_wait.rs` と同じ形）
- `crates/pasta_lua/pasta_scripts/pasta/save.lua`（数行）
- 検査の規則を共有するなら `crates/pasta_core/src/` に新しいモジュール（名前の決まり・型の決まり・Lua の予約語の一覧・6 つの変数）
- `crates/pasta_check/src/validate/config.rs`（`GhostConfig` に既定値の名前の集まりを足し、誤りを返す）・`report.rs`（`FindingKind` と code の文字列。省く理由にはしない）・`conditions.rs`（既定値の名前を代入済みに数える）・`mod.rs:141`（設定を渡す）・`builtins.rs`（`ENGINE_SAVE_VARS` を pasta_core へ移すなら）
- 文書: `book/src/grammar/variables.md`・`book/src/reference/pasta-toml.md`・`book/src/debug/validate.md`・`book/src/internals/loader.md`（設定の誤りの一覧）、references の生成

Lua への渡し方の小さな分かれ道:

| 渡し方 | 中身 | 長所 | 短所 |
| ------ | ---- | ---- | ---- |
| A-1 `@pasta_config` を `save.lua` で読む | `pcall(require, "@pasta_config")` の `save.default` を回す | `module_registry.rs`・`persistence.rs` を触らない。今の読み手と同じ形 | `@pasta_config` は書き換えられる表なので、`scripts/main.lua` が先に書き換えると効く（害は小さい） |
| A-2 `persistence.load()` が既定値を入れる | `PersistenceConfig` に既定値の欄を足し、`load_impl` で埋める | Rust だけで済む | 公開の `@pasta_persistence.load()` の意味が変わる（作者が直に呼んでも既定値が混ざる）。`[persistence]` は型の誤りで黙って既定に戻るので、欄は `persistence()` の後から埋める細工が要る |

- ✅ ギャップが小さい（brief の見積もり 8〜11 タスク）。検査と pasta.dll の対の作りに前例がある。
- ✅ 誤りが Phase 1 で止まるので、要件 3.7 が作りから守られる。
- ❌ 作者の書く口は DSL を先に考える方針（brief の Approach）と向きが違う。
- ❌ `[save]` は今「この頁に無いセクション」で、作者が Lua 用に自由に使える。`[save]` を pasta のものにすると、`[save]` を自分で使っているゴーストが読み込みエラーになりうる（リポジトリの見本には `[save]` は無い）。

### 案 B: DSL の書き方（新しく作る）

候補の形:

| 形 | 例 | 足すもの | 問題 |
| -- | -- | -------- | ---- |
| B-1 ファイルの頭の代入行 | ファイルの頭（字下げなし）に `＄＊好感度＝０` | `file_scope_item` に行を足す、AST、検査、生成 | シーンの中の同じ見た目の行は毎回上書きし、ファイルの頭の行は値が無い時だけ入れる。同じ字面で意味が 2 つになる |
| B-2 属性 | `＆＄＊好感度：０` | `attr` に宣言の形を足す | ファイル属性はシーンに受け継がれる属性で、変数の宣言ではない。属性の倉（`SCENE.attrs`）と意味がぶつかる |
| B-3 新しい代入の演算子 | シーンの中で `＄＊好感度？＝０` | `set` に演算子を足す、生成（`if save.x == nil then`） | その行が走るまで値が無い。`＊OnBoot` の候補の条件（`＆＄＊好感度≧１０`）はシーンが走る前に評価するので届かない。`scripts/` の Lua にも届かない。1 か所にまとまらない |

どの形でも要るもの:

- 文法（`grammar.pest`）・AST・部分パース（`crates/pasta_dsl/src/partial.rs`）・LSP・tmGrammar（`editors/vscode/syntaxes/pasta.tmLanguage.json`）・pasta-recipe の着色（`editors/recipe/src/editor.ts`）・マニュアルの着色の自己テスト
- B-1・B-2 で要件 2.4（`main` より前）を守るには、ローダがトランスパイルの時に全ファイルから既定値を集め直す（変わっていないファイルも読む）か、ファイルごとのキャッシュに既定値の写しを持つ。集めた表を `custom_fields` の `save.default` に入れれば、Lua の側は案 A-1 と同じ道を通る。
- 既定値の誤りの検査は、パースエラーか、トランスパイルの段の誤りになる。行は `.pasta` の行になる（要件 3.6 の「`pasta.toml` の行」を書き直す）。

- ✅ 作者は辞書の中だけで書ける（DSL を先に考える方針に合う）。
- ❌ 文法・着色・LSP・ローダの全部に手が入る（brief の見積もり 13〜17 タスク）。
- ❌ B-1・B-2 は、今の文法の約束（同じ字面は同じ意味、属性はシーンの属性）と合わない所がある。B-3 は要件 2.4 を満たさない。

### 案 C: 両方（DSL を書く口にし、中の道は pasta.toml と共有）

- DSL で書いた既定値を、ローダが `custom_fields` の `save.default` と同じ形の表にまとめる。`pasta.toml` の `[save.default]` も受ける（どちらか、または両方）。
- ✅ Lua の側と検査の多くを共有できる。最初は案 A を入れ、DSL の口を後の spec にできる。
- ❌ 書く口が 2 つになると、同じ名前を両方に書いたときの決まりが要る。今回の範囲を広げる。

### 6 つの変数を同じ口に寄せるか（brief の議題 2）

- `既読スキップモード` は起動のたびに `切` を入れるので、「値が無い時だけ」の既定値にならない（`save.lua:13`）。寄せられるのは 5 つだけ。
- 寄せ方の案: (a) `save.lua` の今の表のまま置き、作者の表を後に回す（いちばん小さい）。(b) 5 つを pasta_core の定数にし、`save.lua` に渡す道と `ENGINE_SAVE_VARS` を同じ定数から作る。(b) は `save.lua` へ定数を渡すのに `@pasta_config` に埋める（`apply_shiori_defaults` と同じ形）などの手が要る。今の一致テスト（`validate_parity_test.rs:1096-1111`）が (a) のずれを見張っている。

## 5. 未決の問い 8 つに関わる事実

1. **pasta.toml か DSL か**: 案 A は今の部品で足りる（`custom_fields` → `@pasta_config` → `save.lua`、検査は `line_end_wait.rs` の対の形）。案 B は文法・着色・LSP に加え、`main` より前に値を入れるためにローダの集め直しが要る（`factory.rs:91-96`、`loader/mod.rs:183-184`）。B-3（シーンの中の演算子）は `＊OnBoot` の候補の条件と `scripts/` に届かない。
2. **表の名前**: `[save]` は今、pasta が読まないセクションで、Lua から `@pasta_config.save` で読める（`pasta-toml.md:1164-1166`）。`[save.default]` にすると、`[save]` の `default` 以外のキーを誤りにするか、通すかを決める必要がある。`[persistence]` の中に置くと、型の誤りでセクションごと既定に戻る（`pasta-toml.md:1135`）ので、A1 のとおり別の表にするか、そのキーだけ別の決まりにする。
3. **値の型**: DSL に真偽値のリテラルは無い（`variables.md:22`）が、保存変数は真偽値を持てる（`＄＊デバッグ`、`OnPastaSetSaveVariable` の `boolean`、`external_control.lua:88-93`）。TOML の整数は Lua の数になり、`1.0` と `1` は保存で同じになる（`persistence.rs:417`）。2^53 を超える整数は `@pasta_config` の変換（`module_registry.rs:249`）で丸まる。表・配列は A2 で誤り。
4. **6 つの変数**: `既読スキップモード` は毎回 `切`（`save.lua:13`）。残りの 5 つは値の無い時だけ（`save.lua:14-22`）。`ENGINE_SAVE_VARS` は pasta_check にしか無く（`builtins.rs:101-109`）、pasta.dll が読み込みエラーに使うには pasta_core などへ移すか写す必要がある。
5. **予約の名前と書けない名前**: `is_id` は `__名前__` だけを弾き、Lua の予約語は弾かない（`grammar.pest:21-22`）。DSL で `＄＊end` は書けるが、生成した Lua が構文エラーになる（`variables.md:553-555`）。要件 3.5 のための予約語の一覧は新しく作る（LuaJIT 2.1 では `goto` も予約語）。予約の名前は `pasta_` で始まる名前と `デバッグ`・`debug`（`variables.md:518-534`）。`＄＊デバッグ` はローダが Lua より前に保存ファイルから読む（`loader/mod.rs:222-229`）ので、既定値にできても効かない。
6. **既定値を保存するか**: 今の `save.lua` の形で入れると、終了の自動保存（`lifecycle.rs`）でそのまま保存される（A3）。保存すると、後の版で作者が既定値を変えても、前からの利用者には前の既定値が残る。保存しない案（`save` の表にメタ表の `__index` で既定値を見せる）は、保存（`persistence.rs:370-373` の `pairs`）・スロットの写し（`slot_vars.lua:139-145` の `next`）・変数の書き出しから既定値が見えなくなり、要件 2.6（値なしを代入したら入れ直さない）とも合わない。起動の途中の失敗でランタイムを捨てるときも `Drop` で保存するので、今も 6 つの変数は保存される。作者の既定値も同じになる。
7. **スロット変数**: `＞スロット消去`（はじめから）はスロット変数を全部 `nil` にし（`slot.lua:149-153`）、`＞スロット読込` はスロットに無いスロット変数を `nil` にする（`slot_vars.lua:161-166`）。A5（既定値は起動の読み込みのときだけ）のままだと、「はじめから」の後と、前の版のスロットを読んだ後に、既定値を書いたスロット変数が値なしになる。算術では値なしは 0（`variables.md:196`）なので `＄＊スロット好感度＝＄＊スロット好感度＋１` は動くが、アクション行で読むと「値の無い変数」の失敗が出る。スロット変数に既定値を書けなくするか、`＞スロット消去` と `＞スロット読込` でも既定値を入れるかは、`novel-checkpoint-rollback` の振る舞いを変えるかどうかの問いになる。
8. **用語**: マニュアルは「グローバル変数」（`variables.md:49`）と「保存変数」（`book/src/debug/dev-actions.md:17-19`）を使う。brief は「セーブ変数」、開発者の言葉は「SAVE変数」。`.kiro/steering/novel-terms.md` には「スロット変数」（136 行）はあるが、グローバル変数・保存変数・既定値の行は無い。

## 6. 同じウェーブの約束（`roadmap.md:208-212`）との突き合わせ

- 案 A-1 は `runtime/module_registry.rs` を触らない（`@pasta_config` は今のまま渡る）。案 A-2 も `PersistenceConfig` に欄を足すだけなら触らない（`module_registry.rs:126-133` が `persistence()` をそのまま渡す）。
- `appearance-in-rust` が触らないと約束したファイル（`pasta/save.lua`・`loader/config/`・`validate/`）は、この spec が触る所と同じで、ぶつからない。この spec は `sakura_script/`・`appearance.lua`・`actor_style.lua`・`tag.lua`・`talk-output.md` を触らない。
- ぶつかりうる所:
  - 案 B（DSL）は tmGrammar を触る。`appearance-in-rust` の brief はタグの切り出しの写しとして tmGrammar を挙げている（`.kiro/specs/appearance-in-rust/brief.md:7`）。案 B を選ぶなら持ち場を分ける必要がある。
  - 規則を pasta_core に置くと `crates/pasta_core/src/lib.rs` の `pub use` に行を足す。`appearance-in-rust` が pasta_core を触るなら、同じ行の近くで小さな衝突が起きうる。
  - references の生成ファイル: この spec は `variables.md`・`pasta-toml.md`（pasta-ghost-authoring）、`appearance-in-rust` は `pasta-sakura-script.md`（pasta-lua-coding）を作り直す（`book/tools/gen-skill-refs.mjs:32,35,41`）。生成元が別なので、後に入る方が生成し直せば済む。

## 7. 規模と危うさ

| 案 | 規模 | 理由 | 危うさ | 理由 |
| -- | ---- | ---- | ------ | ---- |
| A（pasta.toml） | M（3〜7 日） | 部品は前例どおりだが、pasta.dll と検査の両方、マニュアル 3〜4 頁、x86・x64 のテストがある | 低 | 前例（`line_end_wait`・`cue_alias`）を広げるだけ。`[save]` を使っているゴーストの互換だけが気がかり |
| B（DSL） | L（1〜2 週） | 文法・AST・部分パース・LSP・着色 3 つ・ローダの集め直し・検査 | 中〜高 | 今の文法の約束と合わない所があり、読み込みの順番の手当てが新しい |
| C（両方） | L | 案 A に案 B の口を足す | 中 | 2 つの口の決まりが増える |

## 8. 設計に持ち越す調べ物（Research Needed）

- TOML 1.1 の引用符なしの日本語キー（`好感度 = 0`）を `toml 1.2.1` が受けるか。受けても、ほかのエディタ（TOML 1.0 の検査）が誤りと示すことがある。マニュアルの例を引用符つきにするか。
- Lua の予約語の一覧の置き場（pasta_core に置いて、DSL の `＄＊end` の検査にも使うか）。
- `ENGINE_SAVE_VARS` を pasta_core へ移すか、pasta.dll 側に写しを持つか。
- `[save]` の `default` 以外のキー（`[save] foo = 1`）の扱いと、すでに `[save]` を自分で使っているゴーストへの影響。
- 誤りのあるキーを、検査の `cond-var-unassigned` で代入済みに数えるか（読み込みが止まるので、どちらでも起動はしない）。
- `@pasta_config` の 2^53 を超える整数の丸め（`[ghost]` も同じ）。
- 案 B を選ぶ場合: 変わっていないファイルからも既定値を集める方法（全部をパースし直すか、キャッシュの写しか）と、その時間。

## 設計フェーズへの申し送り（要件の議論で設計に回した事項）

- Lua への渡し方: A-1（`save.lua` が `@pasta_config` を読む）か A-2（`@pasta_persistence.load()` が埋める）か。
- 検査の規則（型・名前・予約の名前・pasta が既定値を持つ変数）の置き場。pasta_core に置いて pasta.dll と検査で共有するか。`ENGINE_SAVE_VARS` を移すか。
- Lua の予約語の一覧（LuaJIT 2.1 の `goto` を含む）の置き場。DSL の `＄＊end` の検査に使うのは、この spec の範囲の外。
- 引用符なしの日本語キー（`好感度 = 0`）を `toml 1.2.1` が受けるか。マニュアルの例を引用符つきにするか。
- 検査の誤りの code の名前（例 `config-save-default`）。飛び先・条件の検査を省く理由にしない（`ConfigLineEndWait` と同じ）。
- `conditions::check` へ既定値の名前を渡す口。誤りのあるキーを代入済みに数えるか。
- `@pasta_config` で 2^53 を超える整数が丸まること。

## 9. 要件の議論に出す論点

1. 書く口: 案 A（`pasta.toml` の `[save.default]`）・案 B（DSL。B-1〜B-3 のどれか）・案 C（両方）のどれにするか。
2. 表の名前と `[save]` の扱い: `[save.default]` のままか。`[save]` の `default` 以外のキーを誤りにするか、通すか。
3. Lua への渡し方: A-1（`save.lua` が `@pasta_config` を読む）か A-2（`@pasta_persistence.load()` が埋める）か。
4. 値の型: 数値と文字列だけか（A2）、真偽値も許すか。
5. 6 つの変数: `save.lua` の今の表のまま置くか、5 つを同じ口（共有の定数）に寄せるか。`ENGINE_SAVE_VARS` の置き場。
6. 書けない名前: Lua の予約語の一覧を新しく持つか。持つなら、DSL の `＄＊end` の検査にも使うか（この spec の範囲か）。
7. 既定値を保存するか（A3）。保存すると、後の版で既定値を変えても前からの利用者には届かない。
8. スロット変数（A5）: 既定値を書けるようにするか。書けるなら、`＞スロット消去`（はじめから）と `＞スロット読込` の後に値なしになることを受け入れるか、そこでも既定値を入れるか。
9. 用語: 「グローバル変数」「保存変数」「セーブ変数」のどれをこの機能の名前に使うか。既定値の呼び方を用語表に足すか。
10. 検査の誤りの種類: 新しい code の名前（例 `config-save-default`）と、飛び先・条件の検査を省く理由にしないこと（`ConfigLineEndWait` と同じ）。

## 10. 設計フェーズの調べ物と決定（2026-12-18）

- 調べ方: light discovery（今の部品を広げる機能）。外部の新しい依存は無い。
- 使ったスキル: `japanese-writing`（design.md と この節の文章）。DSL の文法は変えないので `pasta-ghost-authoring` の文法は使っていない。

### 10.1 調べた事実

| 問い | 調べ方 | 結果 | 設計への影響 |
| ---- | ------ | ---- | ------------ |
| `toml 1.2.1` は引用符なしの日本語キーを受けるか | スクラッチの crate で `toml = "=1.2.1"` を `--offline` でビルドし、`[save.default]` の下の `好感度 = 0` を `toml::Table` と `DeTable::parse` で読んだ | **受けない**。`invalid unquoted key, expected letters, numbers, '-', '_'`（2 行 1 列）。`"好感度" = 0` は通り、`Integer(0)` になる | マニュアルの例は引用符つきで書く。requirements.md の「Introduction」の例（`好感度 = 0`）はそのままでは読み込みエラーになる（OPEN QUESTION 1） |
| 引用符なしで書いたときの扱い | 同上 | TOML の構文エラー（今の `config-syntax`、pasta.dll は読み込みエラー） | 新しい扱いは足さない。行と列は今の構文エラーが示す |
| スロット読込の 2 つの道 | `slot.lua:120-145`・`checkpoint.lua:296-345` | 控えの無いスロット（`here == nil`）は `SLOT_VARS.restore(entry.slot)` で終わる。控えの在るスロットは `SLOT_VARS.writable(entry, …)` の写し `cp` を `CHECKPOINT.restore` に渡し、頭出しの前（329 行）と `settle`（297 行）で `cp.slot` を 2 回戻す。成功すると yield して戻らない。`CHECKPOINT.restore` を呼ぶのは `slot.lua` だけ | 控えの在る道は、`cp.slot`（写し）に既定値を足してから渡す。2 回の戻しの両方に既定値が入り、保存したスロットは変わらない（要件 2.11）。失敗の時は前の値に戻るので、既定値も残らない |
| `SLOT_VARS.restore` に既定値を入れる案 | 呼び出し元 | `checkpoint.lua` の失敗の戻し（332 行）も通る | 採らない。読込・消去の 2 か所で入れる |
| 新しい Lua モジュールの登録 | `pasta_scripts` の読み方 | `pasta_scripts` は探索パスから読む。モジュールの一覧を持つ Rust のファイルは無い | `pasta/save_default.lua` を足しても `module_registry.rs` は触らない |
| 再読込のとき | `pasta_shiori/src/shiori.rs:58` | 前のランタイムを放してから読み込む。前のランタイムは `Drop` で今の値を保存する | 新しい読み込みが既定値の誤りで止まっても、書くのは前のランタイムの終了の保存だけ（今の振る舞い）。止まった読み込みは何も書かない（要件 3.7） |
| 予約の名前の置き場 | `pasta_lua/src/debug/config.rs:8`（`SAVE_SWITCH_NAMES`）・`slot_vars.lua:30`（`pasta_`） | `デバッグ`・`debug` は pasta_lua の中、`pasta_` は Lua の中にある。pasta_core には無い | 規則は pasta_core に新しく置く（名前の写しは 1 つ増える。今の 2 か所は変えない） |
| `ENGINE_SAVE_VARS` | `pasta_check/src/validate/builtins.rs:101-109` | pasta_check だけにある。一致テスト（`validate_parity_test.rs:1097`）が `save.lua` とのずれを見張る | pasta_core へ移し、pasta_check は `pub use` で同じ道に出す。既定値の検査が使う |

### 10.2 設計の決定（申し送りの 7 項目）

| 項目 | 決定 | 理由 |
| ---- | ---- | ---- |
| Lua への渡し方 | A-1。新しい `pasta/save_default.lua` が `@pasta_config` の `save.default` を読み、pasta の 5 つの既定値に重ねる。`save.lua` と `slot.lua` がこれを呼ぶ | `module_registry.rs`・`persistence.rs` を触らない（同じウェーブの約束）。`@pasta_persistence.load()` の意味を変えない。`[persistence]` の「型の誤りでセクションごと既定」の決まりに巻き込まれない |
| 規則の置き場 | `crates/pasta_core/src/save_default.rs`。型・名前・予約の名前・毎回 `切` の変数・Lua の予約語・`ENGINE_SAVE_VARS` を持つ | `cue_alias.rs` と同じ形で、pasta.dll と検査が同じ関数を呼ぶ（要件 5.5）。名前の判定は呼び出し側の `pasta_dsl::parser::is_id` を渡す（pasta_core は pasta_dsl に頼らない） |
| Lua の予約語の一覧 | `save_default.rs` の中の非公開の定数（LuaJIT 2.1 の 22 語。`goto` を含む） | 使うのは既定値の名前の検査だけ。DSL の `＄＊end` の検査は範囲の外 |
| 引用符なしの日本語キー | マニュアルの例は引用符つき。引用符なしは今の構文エラーのまま | 10.1 の結果 |
| 検査の code | `config-save-default`（`FindingKind::ConfigSaveDefault`、誤り）。飛び先・条件の検査を省く理由にしない | `config-line-end-wait` と同じ。既定値の誤りはシーンの集まりを変えない |
| `conditions::check` へ渡す口 | `GhostConfig` に `save_defaults: BTreeSet<String>`（`[save.default]` に書いたキー全部）を足し、`conditions::check` の引数に渡す | 誤りのあるキーも数える（仮定。OPEN QUESTION 3）。誤りは `config-save-default` が別に示すので、同じキーに注意を重ねない |
| 2^53 を超える整数 | 手当てしない | `@pasta_config` の変換（`[ghost]` と同じ）。範囲の外 |

### 10.3 まとめの 3 つの見方（design-synthesis）

- **一般化**: 「起動の読み込み」「スロット消去」「スロット読込」の 3 つは、どれも「値の無い変数にだけ既定値を入れる」同じ操作である。`SAVE_DEFAULT.fill(target, pred)` を 1 つ作り、入れ先（`pasta.save` の表か、スロットの写し `cp.slot`）と、対象の名前の絞り（全部か、スロット変数だけか）を引数にする。pasta の 5 つの既定値は、この表の最初から在る行にする（D3）。
- **作るか使うか**: TOML の読み・行の取り出しは今の `toml`（`DeTable` の span）を使う。Lua へは今の `@pasta_config` を使う。共有の規則は `cue_alias.rs` の形を写す。新しい crate・新しい Rust 製モジュールは足さない。
- **減らしたもの**: `PersistenceConfig` に欄を足す案（A-2）、Rust から Lua へ既定値を渡す新しいモジュール、`SLOT_VARS.restore` の中での手当て、検査の文言を pasta_check で作り直すこと（pasta_core のエラーの文言をそのまま使う）。

### 10.4 危うさ

- `@pasta_config` は書き換えられる表なので、`scripts/main.lua` が `save.default` を先に書き換えると効く。害は小さく、手当てしない。
- `pasta_core/src/lib.rs` の `pub mod`・`pub use` に行を足す。`appearance-in-rust` が同じ所に行を足すと、小さな衝突が起きうる（後に入る方が直す）。
- references の作り直しは `.claude/skills/` の下へ書く。分類器が拒むことがある（メモリ「.claude/skills 編集は分類器が拒否」）。拒まれたら、開発者の許可を得てから書く。
