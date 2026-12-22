# シーン・単語レジストリとシーン検索

> 【アンソニー】同じ名前のシーンがいくつもございましたら、私ならくじ引きで決めてしまいそうでございます。

> 【驚き】案外いい線を突いていますわね！ pasta も、同じ名前の候補から乱数に従って 1 つを選びますのよ。

> 【クローディア】ただし、くじを引く前の段取りが肝心ですの。レジストリへの登録から辞書の確定、前方一致での候補集めまで、手際よくお連れいたしますわ。

---

この章では、シーン・単語のレジストリと、実行時のシーン検索・単語検索を扱う。

## 目的と責務

レジストリは、シーンと単語を名前で引ける形に集め、検索表へ変換する。検索表は名前の比べ方（既定は前方一致）で候補を集め、名前に合う候補から 1 つを乱数に従って選ぶ。

この章が責務を持つのは次の事項である。

- `pasta_core` のレジストリ（`SceneRegistry`・`WordDefRegistry`）と検索表（`SceneTable`・`WordTable`）、乱数の抽象（`RandomSelector`）
- 検索キーの形式と、登録と検索が共有する照合規則（サニタイズ）、前方一致の索引（`BTreeMap`）による候補の収集
- 候補が複数あるときの選択（シャッフルと順次消費）と、その状態の持ち方
- ローカル優先の検索順を、Lua 側の検索手順が `@pasta_search` の呼び出しでどう組み立てているか
- 実行時の辞書確定のうち Rust 側の処理（`finalize_scene` による Lua 側の収集とレジストリの再構築）と、Lua 側との受け渡し
- `@pasta_search` の実装（`SearchContext`）

辞書確定がトランスパイルからどうつながるか（2 段の段階構成）は [トランスパイルパイプライン](transpiler.md#段階構成) が権威を持ち、この章では再記述しない。Lua 側でシーン・単語を収集するテーブルの構造とモジュールの関数は [Lua ランタイム内部モジュール](internal-modules.md#finalize_scene) で扱う。利用者から観測できる検索の挙動（スコープの優先順位・前方一致・シャッフル＆順次消費）は、[単語定義](../grammar/words.md#スコープと優先順位)・[Call](../grammar/call-jump.md#スコープ解決アルゴリズム)・[アクター辞書](../grammar/actor-dictionary.md#アクタースコープと単語参照の統合)・[@pasta_search](../lua/modules/pasta-search.md) が正である。

## 構成要素

### pasta_core のレジストリと検索表

`pasta_core` は Lua に依存しないレジストリ層である。依存は `thiserror`・`rand` だけである。

| 型 | 所在 | 役割 |
| -- | ---- | ---- |
| `SceneRegistry`・`SceneEntry` | `crates/pasta_core/src/registry/scene_registry.rs` | シーンを登録順の `Vec` に集め、1 始まりの ID を振る。トランスパイル時の登録は `register_global`・`register_local`、辞書確定での登録は `register_global_raw` である。登録名を作る `registered_name` と分ける `split_registered_name` は [登録名の構成](#登録名の構成)、`sanitize_name` は [照合規則の共有](#照合規則の共有) で扱う |
| `SceneAliasTable` | `crates/pasta_core/src/registry/scene_alias.rs` | グローバルシーン名の別名表（別名 → 置き換え先）。`resolve` は書いた名前が別名に完全一致したときだけ置き換え先を返す（1 段だけ）。`fingerprint` はキャッシュの判定に使う正準な文字列を返す（[トランスパイル結果キャッシュ](transpiler.md#トランスパイル結果キャッシュ)）。`builtin_default` は内蔵の既定表（`DEFAULT_ENTRIES` の 7 件）を返し、`with_written` は `[scene.alias]` に書いた行をキーごとに既定表へ重ねる（書いた行だけを先に検証し、次に残った既定と合わせて検証する。既定とのぶつかりは `ConflictsWithDefault`・`TargetIsDefaultAlias`）。規則は [シーン名の別名](../grammar/call-jump.md#シーン名の別名) が正である |
| `ActorFont`・`FontInput`・`FontValue`・`FONT_ATTRIBUTES` | `crates/pasta_core/src/actor_font.rs` | `pasta.toml` のアクターの装い（`font`）の検査と、`\f[属性名,値]` を書いた順に連ねたタグ列への変換。レジストリと検索表からは使わない。誤りは `crates/pasta_core/src/error.rs` の `ActorFontError`・`FontValueProblem` で返す。使う側は [設定読込](loader.md#設定読込) で扱う |
| `CueAliasTable`・`CueAlias`・`WrittenCueAlias`・`CueAliasError`・`KNOWN_CUES`・`check_literal` | `crates/pasta_core/src/registry/cue_alias.rs` | ト書きの別名表（ト書きの名前 → タグの頭の並びと残る命令か）と、pasta が意味を知るト書き 12 個の決まり。`from_written` は `[cue.alias]` に書いた行（`WrittenCueAlias`）を検証して表にする。誤りの文言は `CueAliasError` だけが作り、`at_line` が名前と行番号を足す。`KNOWN_CUES`・`check_literal` は字面の引数を 12 個の決まりと照らす。レジストリと検索表からは使わない。使う側は [設定読込](loader.md#設定読込) と `pasta_check` の検査。規則は [[cue]](../reference/pasta-toml.md#cueト書き) が正である |
| `LINE_END_WAIT_KEYS` | `crates/pasta_core/src/line_end_wait.rs` | 行末の待ちのキー 5 つの名前（字の種類の順）。レジストリと検索表からは使わない。使う側は [設定読込](loader.md#設定読込) と `pasta_check` の検査 |
| `SceneId`・`SceneScope`・`SceneInfo` | `crates/pasta_core/src/registry/scene_types.rs` | 検索表が持つシーン情報。`SceneId` は `SceneTable` 内の 0 始まりの添字である。`SceneInfo.attributes` はシーンの属性の書いた順の並びで、項目は `SceneAttr`（宣言・条件・フラグ）、値は `SceneAttrValue`（整数・小数・文字列）、条件の演算子は `CmpOp` である（同じファイル）。`scene_play_mode` は並びから `再生モード`・`play_mode` の最後の宣言の値（`PLAY_MODE_VALUES` の `トーク`・`演劇`・`設定`）を読み、無いかほかの値なら `None` を返す |
| `SceneTable` | `crates/pasta_core/src/registry/scene_table.rs` | シーンの検索表。`SceneInfo` の `Vec`、前方一致の索引（`BTreeMap<String, Vec<SceneId>>`）、選択状態のキャッシュ、`RandomSelector` を持つ。前方一致の `resolve_scene_id_unified` と完全一致の `resolve_scene_id_exact` の 2 つの解決と、指定したローカルシーンを持つグローバルシーンだけから選ぶ `resolve_global_owning_local_exact` を持つ。3 つとも条件の述語（`CondFn`。`None` なら条件を見ない）を受け、条件漏れは `NoMatchingScene` で返す |
| `WordDefRegistry`・`WordEntry` | `crates/pasta_core/src/registry/word_registry.rs` | 単語の定義を、検索キーと値のリストの組（`WordEntry`）として登録順に集める。グローバル・ローカル・アクターの 3 種の登録関数がキーの形式を決める |
| `WordTable`・`WordCacheKey` | `crates/pasta_core/src/registry/word_table.rs` | 単語の検索表。`WordEntry` の `Vec`、前方一致の索引（`BTreeMap<String, Vec<usize>>`）、選択状態のキャッシュ、`RandomSelector` を持つ |
| `RandomSelector`・`DefaultRandomSelector`・`MockRandomSelector` | `crates/pasta_core/src/registry/random.rs` | 乱数の抽象。トレイトが持つのは配列の並べ替え（`shuffle_usize`）1 つだけである。既定の実装はシステムの乱数で種を決めた `StdRng` でシャッフルし、モックは `shuffle_usize` で、渡された配列を指定列（位置の並び）に従って並べ替える |
| `SceneTableError`・`WordTableError` | `crates/pasta_core/src/error.rs` | 検索の失敗。シーンは `SceneNotFound`・`NoMatchingScene`・`InvalidScene` の 3 つを返し、単語は `WordNotFound` だけを返す |

レジストリは登録を集める側、検索表は検索する側である。`SceneTable::from_scene_registry`・`WordTable::from_word_def_registry` がレジストリを消費して検索表を作り、作った後の検索表は選択状態のキャッシュと `RandomSelector` 以外を変更しない。

### @pasta_search の実装

| 要素 | 所在 | 役割 |
| ---- | ---- | ---- |
| `register`・`loader` | `crates/pasta_lua/src/search/mod.rs` | 2 つのレジストリから `SearchContext` を作り、Lua のユーザーデータとして `package.loaded["@pasta_search"]` に置く |
| `SearchContext` | `crates/pasta_lua/src/search/context.rs` | `SceneTable`・`WordTable`・別名表（`SceneAliasTable`）を 1 つずつ所有し、Lua へ 10 メソッドを公開する（下の箇条書き） |
| `SearchError` | `crates/pasta_lua/src/search/error.rs` | `pasta_core` のエラーを包み、Lua の `RuntimeError` に変換する |

`SearchContext` の 10 メソッドは次のとおりである。引数ごとの呼び分けは [前方一致による候補の収集](#前方一致による候補の収集) で扱う。

- 検索: `search_scene`・`search_scene_exact`・`search_local_scene_exact`・`search_word`。`search_scene` と `search_scene_exact` は本体（`search_scene_by`）を共有し、比べ方（`SceneMatch`）だけが異なる。
- 数える: `count_scene`・`count_scene_exact`。
- 乱数の差し替え: `set_scene_selector`・`set_word_selector`。
- 別名表の読み出し: `scene_aliases`。別名表を「置き換え先 → 別名の配列（辞書順）」の新しい表で返す（読み取り専用）。
- 選択肢の条件: `choice_conds_met(conds, target, var, save)`。選択肢行の条件とフラグを、シーンの条件と同じ比べ方で評価して真偽を返す。`act:choice` が生成の渡す条件で呼び、偽なら選択肢を積まない。`target` はログに出す飛び先である。

`SearchContext` は Lua VM ごとに 1 つであり、複数のランタイムの間で共有しない。

### 辞書確定（Rust 側）

`crates/pasta_lua/src/runtime/finalize.rs` が実行時の辞書確定を担う。

| 関数 | 役割 |
| ---- | ---- |
| `register_finalize_scene` | Lua の `pasta` モジュールにあるスタブの `finalize_scene` を、Rust の関数で上書きする |
| `finalize_scene_impl` | 収集・レジストリの構築・`@pasta_search` の登録を順に行い、`true` を返す |
| `collect_scenes` | `pasta.scene` の `get_all_scenes()` から `(グローバル名, ローカル名)` の組を集める |
| `collect_words` | `pasta.word` の `get_all_words()` から、値のリスト 1 つにつき 1 つの `WordCollectionEntry` を作る |
| `build_scene_registry`・`build_word_registry` | 集めた組から `SceneRegistry`・`WordDefRegistry` を作る。`build_scene_registry` は登録の前に `scene_order_key` で（名前, 通し番号）の昇順に並べる |

### Lua 側の登録と検索の入口

| モジュール | 所在 | この章に関わる役割 |
| ---------- | ---- | ------------------ |
| `pasta.scene` | `crates/pasta_lua/pasta_scripts/pasta/scene.lua` | 生成コードの `create_scene` でシーン関数を登録し、グローバル名の番号を振る。`SCENE.search` は `search_scene` の結果を、`SCENE.co_exec_exact` は `search_scene_exact`・`search_local_scene_exact` の結果をシーン関数に結び付ける |
| `pasta.word` | `crates/pasta_lua/pasta_scripts/pasta/word.lua` | 生成コードの `create_word` などで単語の値を登録する |
| `pasta` | `crates/pasta_lua/pasta_scripts/pasta/init.lua` | `finalize_scene` のスタブを持つ（Rust が上書きする） |
| `pasta.act` | `crates/pasta_lua/pasta_scripts/pasta/act.lua` | `find_act_handler` がローカル優先の検索順を組み立てる |
| `pasta.actor` | `crates/pasta_lua/pasta_scripts/pasta/actor.lua` | アクタープロキシの `find_actor_handler` がアクター単語を検索する |

これらのモジュールのフィールド・関数・データ構造は [Lua ランタイム内部モジュール](internal-modules.md#scene-モジュール) で扱う。

## 処理とデータの流れ

### 辞書確定

`@pasta_search` は Lua VM の構築時（`crates/pasta_lua/src/runtime/mod.rs`）に空で登録され、ここで述べる辞書確定が作り直す（[段階構成](transpiler.md#段階構成)）。どちらの登録も、`RuntimeConfig.scene_aliases` の同じ別名表を `SearchContext` に渡す。辞書確定へは、`register_finalize_scene` が受け取った表をクロージャに保持して渡す。ランタイムの構築（`crates/pasta_lua/src/runtime/factory.rs`）は、VM の構築とモジュールの登録の後に `register_finalize_scene` を呼び、`main`・`pasta.shiori.entry` を読み込んでから `pasta.scene_dic` を読み込む。`scene_dic.lua` は全シーンモジュールを `require` した後に `require("pasta").finalize_scene()` を呼び、ここで Rust の `finalize_scene_impl` が動く。

```text
pasta.scene_dic
 ├ require("pasta.scene.…") × 全モジュール
 │   生成コードの実行 → pasta.scene / pasta.word が Lua 側のテーブルに登録
 │                     PASTA.set_scene_attrs が STORE.scene_attrs に属性を書く
 └ require("pasta").finalize_scene()          … Rust: finalize_scene_impl
     1. collect_scenes: get_all_scenes() を走査
          {グローバル名: {__global_name__, ローカル名: 関数, …}}
          → __global_name__ を除く全キーを (グローバル名, ローカル名) の組に
          （1 件も無ければ警告ログ）
     2. collect_scene_attrs: STORE.scene_attrs を走査（読むだけ）
          {グローバル名: {ローカル名: {項目…}}} → (グローバル名, ローカル名) ごとの SceneAttr の並び
          （写せない項目は警告ログを出して飛ばす。項目数はデバッグログ）
     3. collect_words: get_all_words() の global / local / actor を走査
          {キー: {{値…}, {値…}}} → 値のリスト 1 つにつき WordCollectionEntry 1 つ
     4. build_scene_registry: グローバル名ごとにまとめ、グローバル名・ローカル名とも
                             （名前, 通し番号）の昇順に並べて register_global_raw
                             （属性は 2 の並び。無いシーンは空の並び）
        build_word_registry: アクター → register_actor、ローカル → register_local、
                             それ以外 → register_global
     5. search::register: SearchContext::with_aliases（両検索表を既定の乱数で構築し、別名表を持たせる）
          → package.loaded["@pasta_search"] を置き換える
```

`register_global_raw` は、グローバル名（`メイン_1` のように通し番号を含む登録名）から `メイン_1::__start__` を作ってグローバルシーンとして登録し、`__start__` 以外のローカル名ごとに `メイン_1::選択肢_1` の形でローカルシーンを登録する。カウンタは使わず、名前を作り直さない。グローバル名の通し番号は Lua 側の `create_scene` が全モジュールを通して振ったものであり、ローカル名はトランスパイラが生成したシーン関数名（`選択肢_1` の形）と、Lua ブロックで定義した関数の名前である。

シーンの属性は、生成コードが倉（`STORE.scene_attrs`）に書いた並びを、辞書確定が Rust の登録へ運ぶ（倉への書き方は [属性の文](transpiler.md#属性の文)）。トランスパイル時の `TranspileContext` の登録は VM へ渡らないため、実行時の `SceneInfo.attributes` はこの運搬だけで決まる。

- `collect_scene_attrs`（`crates/pasta_lua/src/runtime/finalize.rs`）は、倉の項目を `SceneAttr` の 3 種に写す。`op` があれば条件、`key` が `＄` で始まり `op` が無ければフラグ、それ以外は宣言である。数は、整数の値で `i64` に収まれば整数、それ以外は小数になる（`SceneAttrValue::from_f64`）。`key` が文字列でない・値が数でも文字列でもない・`op` が正規形でない項目は、警告ログを出して飛ばす。
- `build_scene_registry` は、各シーンの属性を（グローバル名, ローカル名）のキーで引いて `register_global_raw` に渡す。グローバルシーンはキー `__start__` の並び、ローカルシーンはその関数名の並びで、ローカルシーンに親の属性は足さない。倉に無いシーン（属性の無いシーン・Lua ブロックで定義した関数）は空の並びになる。属性の有無で登録するシーンの数と順は変わらない。
- 倉は読むだけで書き換えない。そのため Lua の `SCENE.attrs`（[SCENE.attrs](../lua/script-api.md#sceneattrsglobal_name-local_name)）と Rust の登録は、項目ごとに同じ並びを持つ。

登録の順序は `build_scene_registry` が決める。グローバル名を `scene_order_key` で並べ、同じグローバルシーンの中のローカル名も同じキーで並べてから登録する。`scene_order_key` は、`split_registered_name` で分けた（名前, 通し番号）と登録名そのものの組である。通し番号は数値で比べ、通し番号の無い名前（`__start__`・`加算ループ` など）は同じ名前の通し番号のある名前より前になる。（名前, 通し番号）が同じになる名前（`_01` と `_1` など）は登録名の文字列の順で決まる。この順序は `HashMap` の走査順や Lua の `pairs` の順に依存せず、同じ入力から同じ登録順になる。同じ検索キーに入る同名シーンが通し番号の小さい順に並ぶのはこの登録順による（`メイン_2` は `メイン_10` より前。[前方一致による候補の収集](#前方一致による候補の収集)）。

辞書確定は `@pasta_search` を置き換えた後に `SearchContext::check_scene_orders` を呼ぶ。同じ検索キーに入る同名シーン（グローバルシーンは別名で畳んだ後の照合用の名前、ローカルシーンは親ごと）で `＆順番` の番号が重なれば（`SceneTable::duplicate_orders`）、`SceneTableError::DuplicateOrder` を `finalize_scene` の Lua エラーにして起動を止める。

収集の失敗（Lua のエラー）は `finalize_scene` の Lua エラーになり、`pasta.scene_dic` の読み込みの失敗として起動を止める。起動モジュールの失敗の扱いは [ローダ自己展開とモジュール解決](loader.md) で扱う。

### 登録名の構成

シーンの登録名は、照合用の名前（`sanitize_name` でサニタイズした名前）・区切りの `_`・通し番号（1 から）の 3 つからなる。作る規則は Rust の `SceneRegistry::registered_name` と Lua の `SCENE.create_scene`（`base_name .. "_" .. 番号`）の 2 か所にあり、同じ文字列を作る（[シーンテーブル](internal-modules.md#シーンテーブル)）。

| シーン | 照合用の名前 | 通し番号の数え方 | 登録名の例 |
| ------ | ------------ | ---------------- | ---------- |
| グローバルシーン | 宣言名（別名を置き換えた後のシーン名）をサニタイズしたもの | 照合用の名前ごとに全ファイルを通して数える（実行時は `create_scene`） | 1 つ目の `＊メイン` は `メイン_1`、1 つ目の `＊挨拶・朝` は `挨拶_朝_1`。別名で宣言したシーンは置き換え後の名前から作る（既定の表のもとで `＊OnTalk` の無いゴーストの 1 つ目の `＊会話` は `OnTalk_1`） |
| 名前付きローカルシーン | ローカルシーン名をサニタイズしたもの | 同じグローバルシーンの中で、照合用の名前ごとに数える | `・選択肢` の 1 つ目は `選択肢_1`。`・挨拶・1` と `・挨拶_1` は `挨拶_1_1` と `挨拶_1_2` |

- 無名の開始シーンは登録名を持たず、関数名は `__start__` である。
- ローカルシーンの通し番号は、`crates/pasta_lua/src/context.rs` の `local_scene_counters` だけが数える。生成器（`crates/pasta_lua/src/code_gen/scope_gen.rs`）の関数名と、トランスパイル時のレジストリの `register_local`（`crates/pasta_lua/src/transpiler.rs`）の両方がこの番号を使うため、トランスパイル時のレジストリのローカルシーンの登録名は生成コードの関数名と一致する。名前付きのローカルシーンは 1 から、開始シーンは 0 で、0 は名前に使わない。
- 登録名を分ける規則は Rust の `SceneRegistry::split_registered_name` の 1 か所だけである。最後の `_` の後ろが 1 文字以上の半角数字（`0`〜`9`）で、`_` の前が空でないときだけ（名前, 通し番号）に分ける。それ以外（`__start__`・`加算ループ`・`_1`・全角数字で終わる名前・`usize` に収まらない数字列）は、全体を通し番号の無い名前として扱う。
- 生成された名前と Lua ブロックで直接定義した関数の名前は見分けない。`SCENE.step_2` は（`step`, 2）に分かれ、`SCENE.加算ループ` は分かれない。
- 区切りがあるため、`＊A1` の 1 つ目（`A1_1`）と `＊A` の 11 個目（`A_11`）は別の登録名になり、`split_registered_name` も（`A1`, 1）と（`A`, 11）に分ける。

### 検索キーの形式

検索表は、レジストリの各項目から次の形式の検索キーを作り、前方一致の索引（`BTreeMap`）に入れる。シーンは `SceneTable::from_scene_registry` が関数名（`fn_name`）から `fn_name_to_search_key` で変換し、単語は `WordDefRegistry` の登録時にキーが決まる。辞書確定後の例を示す。

| 種類 | 関数名（シーン） | 検索キー | 登録 |
| ---- | ---------------- | -------- | ---- |
| グローバルシーン | `メイン_1::__start__` | `メイン`（`::` より前の登録名から通し番号を除いた名前） | `register_global_raw` |
| ローカルシーン | `メイン_1::選択肢_1` | `:メイン_1:選択肢`（`:`＋親の登録名＋`:`＋ローカルの登録名から通し番号を除いた名前） | `register_global_raw` |
| Lua ブロックで定義したシーン関数 | `メイン_1::加算ループ`・`メイン_1::step_2` | `:メイン_1:加算ループ`・`:メイン_1:step` | `register_global_raw` |
| グローバル単語 | — | `挨拶`（単語名） | `register_global` |
| ローカル単語 | — | `:メイン_1:場所`（`:`＋サニタイズしたシーンの登録名＋`:`＋単語名） | `register_local` |
| アクター単語 | — | `:__actor_さくら__:通常`（`:__actor_`＋サニタイズしたアクター名＋`__:`＋単語名） | `register_actor` |

- シーンの検索キーの名前の部分は、`split_registered_name` で登録名から通し番号を除いた照合用の名前である。分けられない名前は全体がキーになる。親の部分は登録名のままである（検索側は親の登録名で引くため）。
- 同名のシーンは同じ検索キーに入る。`＊メイン` が 10 個あれば、`メイン_1`〜`メイン_10` はすべて検索キー `メイン` の項目になる。

ローカルとアクターのキーは `:` で始まり、グローバルのキーは `:` で始まらない。前方一致の範囲は、この先頭の `:` とスコープ名の後ろの `:` で区切られる。たとえば `:メイン_1:` で始まるキーに `:メイン_10:…` は含まれない。同じ単語キーに `entry` を複数回呼ぶと、同じキーの `WordEntry` が複数でき、索引の同じキーに登録順で並ぶ。

### 照合規則の共有

登録と検索は、同じ照合規則 `SceneRegistry::sanitize_name` を共有する。`sanitize_name` は、Unicode の英字・数字（`char::is_alphanumeric`。かな・漢字を含む）と `_` 以外の文字を 1 文字ずつ `_` に置き換える（`WordDefRegistry` の登録も同じ関数を呼ぶ）。利用者向けの章が「照合用の名前」と呼ぶものは、この関数でサニタイズした名前である（[シーン名の照合](../grammar/call-jump.md#シーン名の照合)）。

| 側 | サニタイズする名前 | サニタイズする所 |
| -- | ------------------ | ---------------- |
| 登録 | グローバルシーンの基本名、名前付きローカルシーンの名前（`_番号` を付ける前） | 生成器（`crates/pasta_lua/src/code_gen/scope_gen.rs`）。トランスパイル時の `register_global`・`register_local` も同じ |
| 登録 | ローカル単語・アクター単語のスコープ名 | `WordDefRegistry::register_local`・`register_actor` |
| 検索 | `search_scene` の第 1 引数（シーン名） | `SearchContext::search_scene` の入口 |
| 検索 | `search_word` の第 2 引数（スコープ） | `SearchContext::search_word` の入口 |

- サニタイズしないのは、`search_scene` の第 2 引数（親のグローバル名）、単語キー（`search_word` の第 1 引数と、登録の単語名）、`register_global_raw` が受け取る番号付きの名前である。第 2 引数と `register_global_raw` には、サニタイズ済みの基本名から作った登録名（`メイン_1`）が渡る。
- サニタイズは何度かけても結果が変わらない。そのため、登録名（`メイン_1`）をスコープとして `search_word` に渡しても、照合する名前は変わらない（`_` はサニタイズで置き換わらない）。
- A2 のスコープ名（`"__actor_" .. アクター名 .. "__"`）は元のアクター名から作られるが、`search_word` の入口でサニタイズされて `__actor_`＋サニタイズしたアクター名＋`__` になり、`register_actor` のキーのスコープと一致する。
- サニタイズ後の名前が同じになるグローバルシーン名・アクター名は、同じ名前として扱われる。グローバルシーンは同じ基本名のもとで通し番号が振られて同じ名前の候補になり、アクター単語は同じスコープのキーに入る。

### 前方一致による候補の収集

`SearchContext` の検索メソッドは、第 2 引数（親のグローバル名）の有無で検索表の呼び分けを変える。

シーンの比べ方（`SceneMatch`）は、次の 3 つである。

- `Prefix`: キーが検索キーで始まる。
- `Exact`: キーが検索キーと等しい。
- `PrefixNoUpper`: `Prefix` から、検索キーのすぐ後ろが半角英大文字のキーを除く。

`SearchContext::scene_match` が、`search_scene` の第 5 引数 `how` と `[scene] match` のモード（`SceneMatchMode`）から決める。

| `how` | `"prefix"`（既定） | `"exact"` |
| ----- | ------------------ | --------- |
| `nil` | `Prefix` | `Exact` |
| `"exact"` | `Exact` | `Exact` |
| `"event"` | `PrefixNoUpper` | `Exact` |

- `how` がこの 3 つ以外（文字列でない値を含む）なら、`invalid scene match kind` の `InvalidArgument` を返し、検索しない。
- `search_scene_exact` は `"exact"` と、`count_scene` は `nil` と、`count_scene_exact` は `"exact"` と同じ決め方である。
- `PrefixNoUpper` で 1 つも除かなかったときは、`Prefix` と同じ候補であるため、順次消費の記録も `Prefix` と共有する。
- `search_scene` の第 6 引数と `search_scene_exact` の第 5 引数 `staged` が真で、第 2 引数が無ければ、再生モード（`scene_play_mode`）が `演劇` か `設定` のシーンだけを選ぶ。候補は減らさず、選択の述語に足す（[候補の選択と乱数](#候補の選択と乱数)）。第 2 引数があれば `staged` は効かない。

| 呼び出し | 検索表の処理 | 候補 |
| -------- | ------------ | ---- |
| `search_scene(名前, nil, …, how)` | 別名表で `名前` を置き換え → `SceneTable::resolve_scene_id_by("", サニタイズした名前, 比べ方)` | サニタイズした（置き換えた後の）`名前` に比べ方で合うキーのうち `:` で始まらないもののシーン |
| `search_scene(名前, 親, …, how)` | `SceneTable::resolve_scene_id_by(親, サニタイズした名前, 比べ方)` | `:親:サニタイズした名前` に比べ方で合うローカルシーンだけ |
| `search_scene_exact(名前, nil)` | 別名表で `名前` を置き換え → `SceneTable::resolve_scene_id_by("", サニタイズした名前, Exact)` | キーがサニタイズした（置き換えた後の）`名前` と等しいシーン。`:` で始まるキーは候補にしない |
| `search_scene_exact(名前, 親)` | `SceneTable::resolve_scene_id_by(親, サニタイズした名前, Exact)` | キーが `:親:サニタイズした名前` と等しいローカルシーンだけ |
| `search_local_scene_exact(グローバル名, ローカル名)` | 別名表で `グローバル名` を置き換え → `SceneTable::resolve_global_owning_local_exact(サニタイズしたグローバル名, サニタイズしたローカル名)` で親を 1 つ選ぶ → `search_scene_exact(サニタイズしたローカル名, 選んだ親)` | 1 段目はその名前のローカルシーンを持つグローバルシーンだけ。2 段目はそのグローバルシーンの中の、その名前のローカルシーンだけ |
| `count_scene(名前)`・`count_scene_exact(名前)` | 別名表で `名前` を置き換え → `SceneTable::collect_candidates_by("", サニタイズした名前, 比べ方)` の候補を数える | `search_scene(名前, nil)`（`count_scene`。モードどおり）・`search_scene_exact(名前, nil)`（`count_scene_exact`）が選べる候補と同じ |
| `search_word(名前, nil)` | `WordTable::search_word("", 名前)` → `collect_word_candidates` | `名前` で前方一致したキーのうち `:` で始まらないものの値すべて |
| `search_word(名前, 親)` | `WordTable::search_word(サニタイズした親, 名前)` → `collect_word_candidates` | `:サニタイズした親:名前` で前方一致したキーの値すべて |

- 第 2 引数なしの `search_scene` は、サニタイズの前に、第 1 引数が別名表の別名に完全一致すれば置き換え先の名前にする（`SceneAliasTable::resolve`）。置き換えた後の名前で見つからなければ、書いた名前と置き換えた後の名前の両方を記した警告ログ（`Scene not found (alias applied)`）を出す。候補のキャッシュのキーは置き換えた後の名前であるため、既定の表のもとで `search_scene("会話")` と `search_scene("OnTalk")` は同じ順次消費の記録を進める。第 2 引数ありの `search_scene` と `search_word` は置き換えない。
- `search_scene` の第 1 引数は、サニタイズしてからそのまま検索キーとし、比べ方で照合する。登録名から通し番号を除くことはしない。検索キーは通し番号を含まないため、登録名を渡してもその登録名のシーンは指さない。`search_scene("メイン_1")` は 1 つ目の `＊メイン`（検索キー `メイン`）ではなく、検索キーが `メイン_1` で始まるシーン（`＊メイン・1` など）を探す。第 2 引数を指定したときの第 1 引数（ローカルシーン名）も同じである。
- `search_scene_exact` は、`Exact` の比べ方で、検索キーと等しいキーの項目だけを候補にする。`＊つっつき反応胸` と `＊つっつき反応胸右` があるとき、既定のモードの `search_scene("つっつき反応胸")` は両方を候補にするが、`search_scene_exact("つっつき反応胸")` は `＊つっつき反応胸` だけを候補にする。同じキーの中の順・条件の評価・優先の並び・選択の方式は前方一致と同じである。`[scene] match = "exact"` のときは、`search_scene` も同じ候補になる。利用者向けの規則は [search_scene_exact](../lua/modules/pasta-search.md#search_scene_exactname-global_scene_name) が正である。
- `search_local_scene_exact` の 2 つの引数は、どちらも作者が書く名前としてサニタイズする（第 2 引数ありの `search_scene_exact` のように、親を登録名で受けることはしない）。別名表で置き換えるのはグローバル名だけである。1 段目の候補は、キーがサニタイズした（置き換えた後の）グローバル名と等しいグローバルシーンである。そのうちローカルシーンを持つかの判定は、各候補の関数名から登録名（最初の `::` の前）を取り出し、索引に `:登録名:ローカル名` のキーがあるかを `prefix_index.get` で見る。グローバルシーンが無ければ `SceneNotFound` を返し、`SearchContext` は Lua へ `nil, "global"` を返す（置き換えたときは `search_scene` と同じ警告ログも出す）。グローバルシーンはあるが、どれもローカルシーンを持たなければ `Ok(None)` を返し、`SearchContext` は `nil, "local"` を返す。利用者向けの規則は [search_local_scene_exact](../lua/modules/pasta-search.md#search_local_scene_exactglobal_name-local_name) が正である。
- `count_scene_exact` は、候補のうち関数名の登録名から通し番号を除いた名前がサニタイズした名前と等しいものだけを数える。`count_scene`・`count_scene_exact` とも、`SceneNotFound` は `0` にし、警告ログは出さない。
- `count_scene`・`count_scene_exact` は `&self` で読むだけで、候補のキャッシュ（順次消費の記録）に触らず、条件・フラグ・優先も見ない。数えても次の `search_scene` の選びは変わらない。利用者向けの規則は [count_scene](../lua/modules/pasta-search.md#count_scenename--count_scene_exactname) が正である。
- どの経路も、ローカルに候補が無いときにグローバルへ移ることはない。ローカルからグローバルへの順序は Lua 側の検索手順が組み立てる（後述「ローカル優先の検索順」）。
- 候補は、索引を検索キーから順に、キーが検索キーで始まる間だけ読む順に集まる。`BTreeMap` はキーのバイト列の辞書順で並ぶ。同じキーに複数の項目があれば、その中は登録順である。辞書確定の登録順は（名前, 通し番号）の昇順であるため（[辞書確定](#辞書確定)）、同名シーンは通し番号の小さい順に並ぶ。
- 単語の候補は項目ではなく値である。前方一致したすべての項目の値のリストを、上の順で 1 本につなげたものが候補になる。
- シーンでは、集めた候補を減らさずに選択へ渡す。条件は候補を減らすのでなく、選択のときに候補 1 つずつ述語（`CondFn`）で評価する（[候補の選択と乱数](#候補の選択と乱数)）。
- シーン名が空文字列なら `InvalidScene` になる。単語名は空文字列を検査しない。

`search_scene` は、選ばれたシーンの関数名を最初の `::` で分け、`(グローバル名, ローカル名)` の 2 値を Lua へ返す。第 2 引数なしの検索ではローカル名を常に `__start__` にする。結果は `SceneLookup` の 3 つで、見つかった（`Found`）は上の 2 値、名前に合う候補が無い（`SceneNotFound` から `NotFound`）は何も返さない形（受け取る側は `nil`）、条件を満たす候補が無い（`NoMatchingScene` から `Unmet`）は `nil, "unmet"` の 2 値になる。それ以外のエラー（空の名前など）は `Scene search error: …` の Lua エラーになる。`search_word` は見つかれば値の文字列、見つからなければ何も返さない。

### 候補の選択と乱数

候補が複数ある場合の選択は、シャッフルした候補を先頭から 1 つずつ使う方式（シャッフルと順次消費）である。選択の状態は検索表の中のキャッシュに持つ。

| | シーン（`SceneTable::select_from_cache`） | 単語（`WordTable::search_word`） |
| - | ---------------------------------------- | -------------------------------- |
| キャッシュのキー | `SceneCacheKey`（親のグローバル名・サニタイズした検索キー・比べ方（`how`。`PrefixNoUpper` は 1 つでも除いたときだけで、除かなければ `Prefix`）・ローカルシーンを持つかの判定に使ったローカル名（`owning_local`。`resolve_global_owning_local_exact` だけが持ち、ほかは `None`）。第 2 引数なしは親を空文字列。変数の値（述語）は含めない） | `WordCacheKey`（サニタイズしたスコープ名・検索キー。第 2 引数なしは空文字列） |
| 初回 | 候補の ID をシャッフルし、優先の降順に安定に並べ替えた並びと次の位置 0 をキャッシュし、先頭から選ぶ | 候補を集めてシャッフルし、先頭を返して残りをキャッシュする |
| 2 回目以降 | 次の位置から選ぶ | 候補を集め直さず、キャッシュの次の値を返す |
| 一巡した後 | その呼び出しで集めた候補（収集した順）をシャッフルし直し、優先の降順に並べ替えて先頭から使う | 候補を集め直してシャッフルし、新しいキャッシュで置き換える |

#### 基本の巡回

- 一巡するまで同じ候補は選ばれない。一巡の境目では、前の巡の最後と次の巡の最初が同じになりうる。
- キャッシュは `SearchContext` の寿命の間、イベントをまたいで保たれる。辞書確定で `SearchContext` が作り直されると消える。
- キャッシュのキーが違えば、選択状態は独立に進む。`Prefix`・`Exact`・除いた `PrefixNoUpper` は `how` で、`resolve_global_owning_local_exact` は `owning_local` で、第 2 引数あり・なしは親の名前でキーが異なる。同じ名前を `search_scene` と `search_scene_exact` で引いたとき、比べ方が同じ（`[scene] match = "exact"`）なら同じ巡を進め、違えば互いの巡は進まない。ローカル名の違う `search_local_scene_exact` で引いても、ローカル優先の検索順でローカル・グローバルの順に引いても、互いの巡は進まない。

#### 条件と優先の段

シーンの選択（`select_from_cache`）は、述語（`cond: Option<CondFn>`）を受ける。

- 述語があれば、全候補を 1 回だけ評価し、満たす候補の最高の優先（`scene_priority`）を今の段とする。満たす候補が無ければ次の位置を末尾にして `NoMatchingScene` を返す（次の選択は新しい巡で始まる）。
- 続けて、次の位置から並びを見て、満たす候補を返す。満たさない候補は見ただけで使ったものにする。段より低い候補か末尾に来たら、1 回だけ巡を始め直す。始め直した巡には段の候補が必ずあるので、空回りしない。
- 述語が無ければ（`None`）、段を見ず、どの候補も満たすとする。名指しの再生と、表も `staged` も渡さない Lua の `search_scene` がこの形である。並びは優先の降順のままなので、優先の高い候補が巡の前のほうに来るが、低い候補も同じ巡の中で選ばれる。
- 述語は `SearchContext` が `crates/pasta_lua/src/search/scene_cond.rs` の `cond_predicate` で作る。条件もフラグも無い候補は評価せずに満たすとし、宣言は見ない。条件とフラグは全部を満たすときだけ満たす（かつ）。`＄＊名前` は `save`、`＄名前` は `var` の表から読む。比べ方の規則は [比べ方](../grammar/block-structure.md#比べ方) が正である。
- 条件のキーは欄の道筋を持てる（`＄一覧＾1＾表題`）。`split_cond_key`（`crates/pasta_core/src/registry/scene_types.rs`。`pasta_lua::search` からも使える）がキーを頭の変数と段の並びに割り、`scene_cond.rs` の `lookup_value` が頭の変数を引いてから段を辿る。途中が表でなければ値なし（`nil`）になる。`＄` で始まる段はキーの変数で、その値で引く（`field_step`）。
  - 数のキーは、数のまま引き、無ければ Lua の `tostring`（`%.14g`）と同じ字（`number_text`）で引く。
  - 文字列のキーは、全部が半角の数字なら数で引き、無ければ書いた字のまま引く（`field_step_text`）。名前の段もこの規則で引く。
  - それ以外の型のキーは値なしになる。メタテーブルは通さない（`raw_get`）。
  - 引き方は `PASTA.field`（[表の記法](../grammar/variables.md#表の記法)）と同じである。
- `staged` が効く検索では、`search_scene_lua` が上の述語に「再生モードが `演劇` か `設定`」をかつで重ねる。表を渡さなければ、再生モードだけを見る述語になる。

#### 重み

巡の始まりの並びは、候補の ID を重み（`scene_weight`。`＆重み`・`weight` の値、無ければ 1）の数だけ並べてから `shuffle_usize` に渡す。重みが全部 1 なら、渡す配列も乱数の消費も重みの無いときと同じである。

#### 順番

並びを使う前に、順番の分かれを見る。述語を満たし今の段にある候補の `scene_order`（`＆順番`・`index` の値）を集め、次のように決める。

| 集めた番号 | 選び方 |
| ---------- | ------ |
| 全部の候補にあり、重ならない | キャッシュのキーごとの控え（`last_orders`）の番号より大きい最小の番号の候補を返し、控えを書き換える（無ければ最小の番号へ戻る）。乱数は使わない |
| ある候補と無い候補が混ざる | 控えに理由（`PickWarning::OrderMixed`）を残して、シャッフルの並びで選ぶ |
| 番号が重なる | 控えに理由（`PickWarning::OrderDuplicate`）を残して、シャッフルの並びで選ぶ |
| どの候補にも無い | 並びで選ぶ |

- `SearchContext` は選んだ後に `take_pick_warning` で理由を取り出し、target `pasta_lua::search` の warn に出す（`warn_pick_fallback`）。
- 番号の控えも、`replace_selector` の差し替えで消える。

#### 選び方の例

同名のシーン `＊話` が登録順に ID 0・1・2 で並ぶとする。シャッフルは並びを変えないものとし（指定列の無いモック）、述語は渡さない。

```text
重み   ID 0 に ＆重み：3、ID 1 に ＆重み：2、ID 2 は属性なし
       シャッフルに渡す並び   [0, 0, 0, 1, 1, 2]
       6 回選ぶと 0 が 3 回・1 が 2 回・2 が 1 回。7 回目で巡を始め直す

優先   ID 0 に ＆重み：2、ID 1 に ＆優先：1（候補はこの 2 つ）
       重みで並べる [0, 0, 1] → シャッフル → 優先の降順に並べ替える [1, 0, 0]
       選ぶ順   1 → 0 → 0

順番   ID 0・1・2 に ＆順番：10・20・30
       選ぶ順   0 → 1 → 2 → 0（シャッフルを呼ばない）
```

#### 乱数の差し替え

乱数は `RandomSelector` の `shuffle_usize` だけを通して使う。

- 検索表は巡の始まり（初回と一巡した後）ごとに、候補を収集した順に並べた配列を `shuffle_usize` に渡し、並べ替えた結果をその巡の順にする。シーンは候補の ID の配列を、単語は候補の値の添字（0 から候補数 − 1）の配列を渡す。
- `SearchContext` の構築（`with_aliases`。`new` は空の別名表で `with_aliases` を呼ぶ）は、シーンと単語にそれぞれ別の `DefaultRandomSelector` を与える。
- Lua の `set_scene_selector(n1, …)`・`set_word_selector(n1, …)` は、引数があれば `MockRandomSelector`、無ければ新しい `DefaultRandomSelector` を作り、検索表の `replace_selector` で差し替える。差し替えはキャッシュを消す。
- 引数は差し替えの前に `parse_selector_args` が検査し、負の整数は `expected non-negative integer argument`、整数でない引数は `expected integer argument` の Lua エラーにする。エラーのときは差し替えず、キャッシュも消さない。

`MockRandomSelector` は Lua に渡された整数の列（指定列）を持つ。`shuffle_usize` は指定列の整数を、渡された配列の 0 始まりの位置として読む（配列の値としては読まない）。有効な位置の値を指定列の順に先に置き、残りを元の順（収集した順）に並べる。配列の長さ以上の位置と、その呼び出しですでに置いた位置は読み飛ばす。

```text
set_scene_selector(2, 0)   候補 [A, B, C] → [C, A, B]
set_scene_selector(7, 1)   候補 [A, B, C] → [B, A, C]   （7 は範囲の外なので読み飛ばす）
```

並べ替えは呼び出しごとに指定列の先頭から始まり、モックは指定列のほかに状態を持たない。そのため、キャッシュのキーごと（検索ごと）にも巡ごとにも同じ順が当てはまる。これが利用者向け章の、候補の並びの位置による指定（[set_scene_selector(...) / set_word_selector(...)](../lua/modules/pasta-search.md#set_scene_selector--set_word_selector)）の仕組みである。

### 条件のログ

述語は、候補が条件で外れるたびに、target `pasta_lua::search` の trace のログに、探した名前・候補の関数名・外れた条件・そのときの値を 1 行出す（`Scene candidate excluded by condition`）。`SearchContext` は、条件漏れ（`NoMatchingScene`）のときに探した名前を同じ target の trace に出す（`No scene candidate meets the conditions`）。数でない値を大小で比べたときだけは、同じ target の warn になる。

ふだんの `info` ではどれも出ない。しきい値を調整するときは、`pasta.toml` の `[logging]` に次のように書くと、このログだけを足して読める（[\[logging\]](../reference/pasta-toml.md#loggingログ出力)）。

```toml
[logging]
filter = "info,pasta_lua::search=trace"
```

### ローカル優先の検索順

Rust 側は 1 回の呼び出しで 1 つのスコープしか検索しないため、利用者向け章が定める検索順は Lua 側の検索手順が組み立てる。単語参照・Call・式関数の呼び出しは、いずれも `ACT_IMPL.find_act_handler(mode, key, skip_methods, how)` を通る（`mode` は `"word"`・`"scene"`・`"expr"`。`skip_methods` は後述「動的参照の検索」。`how` は L2・L5 のシーンの検索へ渡す比べ方で、`nil`・`"exact"`・`"event"`）。

```text
ACT_IMPL.find_act_handler(mode, key, skip_methods, how)
  L1  current_scene[key]                             完全一致
  L2  ローカル辞書の検索                             @pasta_search があり、実行中のシーンがあるとき
        word        → SEARCH:search_word(key, グローバル名)
        scene/expr  → SCENE.search(key, グローバル名, self, how) → .func
  L3  self[key] が関数なら採用                       ACT のメソッド
  L4  GLOBAL[key]                                    完全一致
  L5  グローバル辞書の検索                           @pasta_search があるとき
        word        → SEARCH:search_word(key, nil)
        scene/expr  → SCENE.search(key, nil, self, how) → .func

PROXY_IMPL.find_handler(mode, key, skip_methods, how) act:actor_proxy("アクター"):word(…) など
  A1  actor[key]                                     word モードだけ。完全一致
  A2  SEARCH:search_word(key, "__actor_" .. アクター名 .. "__")
                                                     word モードだけ
  →   act:find_act_handler(mode, key, skip_methods, how)  L1〜L5 へ委譲
```

- L2 のグローバル名は、実行中のシーンテーブルの `__global_name__`（`メイン_1` の形の登録名）である。`ACT_IMPL.init_scene` がシーン関数の先頭で `current_scene` を設定し、途中の Call（`act:call_restore`）と関数を呼ぶメソッドが、戻った後に呼ぶ前の値へ戻す（[シーン文脈の復元](internal-modules.md#シーン文脈の復元call_restorerestore_scene)）。これがローカルキー `:メイン_1:…` の検索になる。
- A2 のスコープ名は、`search_word` の入口でサニタイズされて `register_actor` のキーと一致する（[照合規則の共有](#照合規則の共有)）。
- `@pasta_search` の取得は、`find_act_handler`・`find_actor_handler` とも呼び出しごとの `pcall(require, "@pasta_search")` で行う。
- 見つかった値の後処理（関数なら呼ぶ、それ以外は文字列にする、見つからなければ失敗の報告）は `ACT_IMPL.word`・`ACT_IMPL.call`・`ACT_IMPL.expr_fn`・`ACT_IMPL.expr_fn_var` と、PROXY 側の `word`・`expr_fn`・`expr_fn_var` が行う（[名前の解決のメソッド](internal-modules.md#名前の解決のメソッド)）。
- グローバル関数の呼び出し（`＠＊名前（…）`）の生成コード `act:global_fn("名前", …)` は、この検索手順を通らず `GLOBAL[名前]` だけを引く（[生成コード用のメソッド](internal-modules.md#生成コード用のメソッドactor_proxyglobal_fn)）。

`ACT_IMPL.find_scene` は第 2 引数のグローバル名を使わず `find_handler("scene", key)` に委ねる（`how` は渡さず、モードどおり）。そのため、親を指定してローカルシーンを引く必要がある OnChoiceSelectEx・OnAnchorSelectEx・OnChoiceTimeout の既定ハンドラは、共通の `CHOICE_ROUTE.route`（`crates/pasta_lua/pasta_scripts/pasta/choice_route.lua`）で `SCENE.search(名前, 親)` を直接呼んでコルーチンを作る（親の決め方は [既定ハンドラ](shiori.md#lua-側の-shiori-エントリとイベント配送)）。`OnPastaSceneAt` の既定ハンドラは検索を使わず、位置から引いた登録名の組で `SCENE.co_exec_registered` を呼ぶ（[位置でのシーンの再生](debug.md#位置でのシーンの再生)）。`SCENE.co_exec` は `find_handler("scene", key, nil, "event")` で探すので、受け口の探し方（`PrefixNoUpper`、`"exact"` のモードでは `Exact`）になり、ここが `find_scene` との分かれ目である。`act:call` は `attrs.exact` が真のとき `"exact"` を渡す。

### 動的参照の検索

動的参照（`＠＄変数名`・`＠＄変数名（…）`）では、変数の値が検索キーになる。生成コードは `word(値, "変数の経路")`・`expr_fn_var(値, "変数の経路", 引数…)` を呼び、値は `WORD.dynamic_key` が検索キーに変換する（変換規則は [WORD.dynamic_key(value, var_path, via, act)](../lua/script-api.md#worddynamic_keyvalue-var_path-via-act)、置き場所は [動的参照のキー](internal-modules.md#動的参照のキーworddynamic_key)）。キーに変換した後は、`skip_methods` を真にして同じ検索手順を通る。

```text
skip_methods が真のとき（動的参照）
  A1  rawget(actor, key)              アクターオブジェクト自身のフィールドだけ
  A2  静的と同じ
  L1  rawget(current_scene, key)      シーンテーブル自身のキー（__global_name__・シーン関数）だけ
  L2  静的と同じ
  L3  探さない
  L4  静的と同じ（GLOBAL[key]）
  L5  静的と同じ
```

- L3 を飛ばすのは、変数の値が ACT のメソッド名（`talk`・`yield` など）と一致しても、そのメソッドを呼ばないためである。L1・A1 を `rawget` で引くのは、シーンテーブルの `SCENE_TABLE_IMPL`・アクターオブジェクトの `ACTOR_IMPL` からメタテーブル経由で継承した `create_word` などに一致させないためである。
- `GLOBAL` はメタテーブルを持たない表として、静的と同じく `GLOBAL[key]` で引く。値が `GLOBAL` のキー（ランタイムが登録する `yield`・`チェイントーク`・`close_ghost`・`ゴースト終了`・`pause_auto_talk`・`自動トーク停止`・`resume_auto_talk`・`自動トーク再開` を含む）と一致すれば、その値が見つかる。
- 名前を探す段（L2・L5・A2）に渡すキーは、静的な参照で同じ名前を書いた場合と同じ文字列である。選択状態のキャッシュのキーも同じになるため、`＠＄x`（値が `挨拶`）と `＠挨拶` は同じスコープでは 1 つの巡回を共有する。

### 検索結果からシーン関数へ

`SCENE.search(name, global_scene_name, act, how, staged)` は、`act` があれば `act.var`・`act.save` を添え、`how` と `staged` も渡して `@pasta_search` の `search_scene` を呼び、返った `(グローバル名, ローカル名)` で Lua 側のシーンテーブルから関数を引き、結果オブジェクトにして返す（手順と結果オブジェクトの形は [search と結果オブジェクト](internal-modules.md#search-と結果オブジェクト)）。Rust 側が返すのは名前だけであり、シーン関数そのものは Rust を通らない。`SCENE.co_exec` は `act:find_handler("scene", 名前, nil, "event")` で得た関数をコルーチンで包む。確定した走り方が演劇か設定のときは、`SCENE.co_exec` と `SCENE.co_exec_event_exact` が `PLAY.event_scene` で探す。今のシーンのグローバルシーンのローカルシーンを先に探し、次にグローバルシーンを `staged` を真にして探す。トークの間の `SCENE.co_exec_event_exact(act, name)` は `SCENE.co_exec_exact(name)` と同じである。`SCENE.co_exec_exact(name, local_name)` は `search_scene_exact(name, nil)` か `search_local_scene_exact(name, local_name)` の結果で `SCENE.get` を引く `SCENE.get_exact` の関数を、`SCENE.wrap` でコルーチンにする（[co_exec_exact](internal-modules.md#co_exec_exact)）。コルーチンの実行は [ランタイム実行モデル](execution-model.md) で扱う。

## 境界の受け渡し

| 境界 | 渡す側 → 受ける側 | 渡すもの | 所有 |
| ---- | ----------------- | -------- | ---- |
| Lua → Rust（辞書確定） | `pasta.scene`・`pasta.word` → `collect_scenes`・`collect_words` | `get_all_scenes()`・`get_all_words()` が返す Lua 側のテーブル | テーブルは Lua 側が所有し続ける。Rust は読むだけで変更せず、名前と値を `String` に写して `Vec` に集める。シーン関数（Lua の関数）は写さない |
| 辞書確定 → 検索 | `build_scene_registry`・`build_word_registry` → `SearchContext::with_aliases` | `SceneRegistry`・`WordDefRegistry`・`SceneAliasTable` | 値渡しで消費され、検索表に変換される |
| Rust → Lua（登録） | `search::register` → Lua VM | `SearchContext` のユーザーデータ | Lua VM がユーザーデータを所有し、`package.loaded["@pasta_search"]` から参照される。置き換えられた古いユーザーデータは、Lua から参照されなくなれば回収される |
| Lua → Rust（検索） | `SCENE.search`・`SCENE.co_exec_exact`（`search_local_scene_exact` を含む）・`find_act_handler`・`find_actor_handler` → `SearchContext` | 名前と親のグローバル名（`search_local_scene_exact` はグローバルシーン名とローカルシーン名。どちらも文字列）。条件で絞る検索では `var`・`save` の表も渡し、述語が選ぶ時点でその表を読む | 検索のたびに `SearchContext` のキャッシュを更新する（可変メソッド） |
| Rust → Lua（検索結果） | `SearchContext` → 呼び出し側 | シーンは `(グローバル名, ローカル名)`（条件漏れは `nil, "unmet"`）、単語は値の文字列 | 文字列の複製を返す。シーン関数への解決は Lua 側（`SCENE.search`）が行う |
| `pasta_core` ↔ `pasta_lua` | レジストリ型と検索表の利用 | `SceneRegistry`・`WordDefRegistry`・`SceneTable`・`WordTable` | `pasta_core` は Lua に依存しない。Lua との接続は `pasta_lua` の `search` と `runtime/finalize.rs` だけが持つ |

## 不変条件と制約

- 検索の権威は辞書確定後の `SearchContext` である。VM の構築から辞書確定までの間（`main.lua`・`entry.lua` の実行中）は、どの検索も見つからない（[段階構成](transpiler.md#段階構成)・[@pasta_search の利用できる時期](../lua/modules/pasta-search.md#利用できる時期)）。
- 辞書確定は `package.loaded["@pasta_search"]` を新しいユーザーデータで置き換える。それ以前に `require` して保持した参照は古い `SearchContext` を指したままになる。ランタイムの Lua コードは、`SCENE.search` が呼び出し時に、`find_act_handler`・`find_actor_handler` が呼び出しごとに取得し直す。
- Rust 側の検索は、1 回の呼び出しで 1 つのスコープだけを検索し、ローカルからグローバルへ移らない。
- 第 2 引数なしの `search_scene`・`search_scene_exact` は、`:` で始まるローカルのキーを除外する。渡した名前の `:` はサニタイズで `_` になるため、`:` で始まる名前を渡しても、ローカルシーンは候補にならない。
- 登録と検索は、同じ `sanitize_name`（[照合規則の共有](#照合規則の共有)）と同じ別名表を使う。別名は、登録ではトランスパイラが宣言名を置き換え、検索では第 2 引数なしの `search_scene` がサニタイズの前に名前を置き換える。
- 候補の列挙順はキーのバイト列の辞書順で決まり、同じキーの中は登録順（辞書確定では（名前, 通し番号）の昇順）である。
- 検索表は構築後に項目を追加・削除しない。変化するのは選択状態のキャッシュと `RandomSelector` だけである。
- `SearchContext` は Lua VM ごとに 1 つであり、検索表の選択状態はその VM の中だけで共有される。
- 属性のうち、条件・フラグは述語で、`＆優先`（`priority`）は並びと段で、`＆重み`（`weight`）は並びに乗せる回数で、`＆順番`（`index`）は並びを使わない番号の順の取り出しで、候補の選択を変える。`＆再生モード`（`play_mode`）は `staged` が効く検索でだけ述語に入る。そのほかの宣言は選択を変えない。述語は名前で候補を選ぶ検索（Call・イベント・選択肢とリンクの飛び先）にだけ渡り、名指しの再生（`search_scene_exact` を表なしで呼ぶ経路）と数える検索には渡らない。

## ソースの所在

- `crates/pasta_core/src/`
- `crates/pasta_lua/src/search/`
- `crates/pasta_lua/src/runtime/finalize.rs`
- `crates/pasta_lua/pasta_scripts/pasta/scene.lua`
- `crates/pasta_lua/pasta_scripts/pasta/word.lua`

検索の入口として本文で参照した Lua 側の検索手順は `crates/pasta_lua/pasta_scripts/pasta/act.lua`・`crates/pasta_lua/pasta_scripts/pasta/actor.lua` に、`finalize_scene` のスタブは `crates/pasta_lua/pasta_scripts/pasta/init.lua` にあり、辞書確定を呼ぶ順序は `crates/pasta_lua/src/runtime/factory.rs` が決める。テストは `crates/pasta_core/tests/word_table_test.rs`、`SceneTable` のテストは `crates/pasta_core/src/registry/scene_table_candidate_tests.rs`・`crates/pasta_core/src/registry/scene_table_resolve_filter_tests.rs`・`crates/pasta_core/src/registry/scene_table_pick_tests.rs`（重みと順番）にある。

## 経緯

- [pasta_search_module](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/pasta_search_module) — `@pasta_search` による検索の公開
- [scene-search-integration](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/scene-search-integration) — `SCENE.search` による Lua 側シーン検索の統合
- [pasta-scene-dictionary-finalization](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/pasta-scene-dictionary-finalization) — 実行時の辞書確定（Lua 側の収集から検索表の構築）
- [local-scene-act-call](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/local-scene-act-call) — 辞書確定経路でのローカルシーン名の解決
- [act-word-global-dict-search](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/act-word-global-dict-search) — Rust 側の自動フォールバックの廃止と、スコープ別の検索
- [handler-resolution-fallback](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/handler-resolution-fallback) — `find_handler` による検索順の統一
- [actor-dict-word-shuffle](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/actor-dict-word-shuffle) — アクター単語のシャッフルと順次消費
- [audit-pasta-core](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/audit-pasta-core) — `pasta_core` の監査と簡素化
- [touch-poke-shortcuts](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/touch-poke-shortcuts) — シーンの完全一致の検索（`resolve_scene_id_exact`・`search_scene_exact`・`SCENE.co_exec_exact`）

---

> 【高笑い】名前ひとつ引くのにも、これだけの段取りが控えておりますのよ！ 奥が深いでしょう？ 次は、見つけたシーンがどう動き出すのか、実行モデルへ参りましょう。

> 【アンソニー】表からは見えぬところで、ずいぶんと働いておるのでございますね。
