# SHIORI 層

> 【したり顔】ベースウェアの呼びかけを受け止め、ゴーストの言葉を返す――それが SHIORI 層の務めですわ。FFI の境界からアクター、イベント配送、DLL のビルド構成まで、きっちり捌いて差し上げます。

> 【アンソニー】VM には専用の部屋をあてがい、取り次ぎは郵便受け一つきり――執事の私には、他人事と思えぬ仕組みでございます。

> 【冷笑】あなたより、よほど律儀な取り次ぎ役ですわよ。届いた順に、一通ずつ必ず捌きますもの。

---

この章では、pasta.dll としてベースウェアと通信する SHIORI 層を扱う。利用者から見たイベントとハンドラは [SHIORI イベントとハンドラ](../lua/shiori-events.md) が正である。

## 目的と責務

SHIORI 層は、ベースウェア（SSP など）が呼ぶライブラリの関数でリクエストを受け取り、Lua VM を所有する専用スレッドへ渡し、Lua 側でイベントを振り分けて作った応答を返す。

入口は 2 つある。どちらも同じ芯の型 `ActorInstance` につながり、同じアクターの処理を通る。

| 入口 | 書き出す関数 | OS | インスタンス |
| ---- | ------------ | -- | ------------ |
| 旧来の SHIORI/3.0 の入口 | `DllMain`・`loadu`・`load`・`request`・`unload`（HGLOBAL で受け渡す） | Windows だけ | プロセスに 1 つ（置き場 `LEGACY`） |
| shiori4 の版 3 | `shiori_get_api`（版 3 のテーブルの `load`・`request`・`notify`・`unload`） | Windows・Linux・macOS | `load` のたびに 1 つ（ハンドルをホストが持つ） |

この章が責務を持つのは次の事項である。

- FFI 境界: 旧来の入口（HGLOBAL の所有と解放、設置パスとリクエストの文字コード、`catch_unwind` による panic の封じ込め）と、版 3 の入口（要求の見分け。ABI の検査は `shiori4_abi` が行う）
- リクエスト文字列の解析と、Lua に渡すリクエストの表の組み立て
- アクターランタイム: インスタンスごとに VM を専用スレッドに固定し、そのインスタンスの mailbox（単一のキュー）経由でだけ触る仕組み。GET と NOTIFY の受け渡し（marshaling）、起動と再読み込み、終了処理（teardown）、ゴーストのディレクトリの占有
- プロセスに 1 つ残す状態と、それぞれを残す理由
- Lua 側の SHIORI エントリ（`SHIORI.load`・`SHIORI.request`・`SHIORI.unload`）と、`REG`・既定ハンドラ・シーン関数フォールバックによるイベントの振り分け
- 非同期トーク（`get_property` のコールバック）が SHIORI のリクエストとしてどう往復するか
- 仮想イベントディスパッチャ（OnTalk・OnHour とトーク頻度）
- `@pasta_sakura_script` の登録
- DLL のビルド構成（リリースプロファイル・静的 CRT・バージョン情報）

次の事項は他の章が権威を持ち、この章では再記述しない。

- `EVENT.fire` がハンドラの返したコルーチンを再開し、`STORE.co_scene` とコールバック待ちを更新する規則は [ランタイム実行モデル](execution-model.md#イベントからシーンへ) で扱う。
- VM の構築（`PastaLoader::load_with_config` の内側）は [ローダ自己展開とモジュール解決](loader.md) と [ランタイム実行モデル](execution-model.md#vm-の構築とモジュール登録) で扱う。
- ACT のトークをさくらスクリプトにする処理は [トーク出力とアピアランス](talk-output.md) で扱う。
- 開発用のイベント（`pasta.shiori.event.scene_play`）の門と `@pasta_debug` は [開発用のイベントとシーンマップ](debug.md) で扱う。
- ログの振り分け（`LoadDirGuard`・`GlobalLoggerRegistry`）と文字コード変換の実装は [ロギングとエンコーディング](logging-encoding.md) で扱う。
- イベントの一覧、ハンドラの戻り値と応答の対応、`act.req` のフィールド、`RES` の関数、仮想ディスパッチャの利用者から見た挙動は [SHIORI イベントとハンドラ](../lua/shiori-events.md) が正である。起動の失敗がどう見えるかは [起動シーケンスとモジュール解決](../reference/startup.md#2-起動シーケンス) が正である。

## 構成要素

### スレッドとデータの経路

```text
ホストのスレッド                                    アクタースレッド "pasta-actor"（インスタンスごとに 1 本）
────────────────                                    ──────────────────────────────────────────
旧来: loadu / load ── lifecycle::spawn_actor ─┐
版 3: load ── PastaV3::load ──────────────────┤
                                              ▼
                      ActorInstance::spawn_with
                        REGISTRY.try_claim(設置パス)   ディレクトリの占有
                        mailbox()
                        spawn_actor_thread_with
                          ModuleRef::acquire           pasta.dll の参照を 1 つ足す
                          join の約束 bounded(1) ───→ thread::spawn
                        （構築の完了を待つ）            PastaShiori::load（VM を構築）
                              ←── ロードの成否（bool）
                      旧来: LEGACY.store(インスタンス)    while let Ok(msg) = rx.recv()
                      版 3: PastaV3 がインスタンスを持つ
旧来: request ── marshal_request ── ActorInstance::request ─┐
版 3: request・notify ─────────────────────────────────────┤
                      classify_request（pest で GET・NOTIFY・SHIORI/2.x を 1 回で判定）
       GET:    try_send(Get{req, reply}) ────────────→ shiori.request(生文字列)
               recv_timeout(5 秒) ←─────────────────── reply.send(応答)
       NOTIFY: try_send(Notify{req}) → 即 204 ──────→ shiori.request(生文字列)（応答は捨てる）
旧来: unload ── teardown_actor
版 3: unload ── ActorInstance の Drop
       send(Stop{done}) ─────────────────────────────→ ループを抜ける → drop(PastaShiori) → drop(rx)
       recv_timeout(5 秒) ←──────────────────────────── done.send(())
       ack が届いた: ActorThread::join
                       約束を送る ───────────────────→ 約束を受けて閉包から戻る
                       join → ModuleRef::release（参照を返す）
       届かない:     ActorThread::detach（約束の送り手を落とす。warn）
                                                      遅れて片付けと ack を終え、約束が無いので
                                                      FreeLibraryAndExitThread（参照を返して終わる）
DllMain: どの通知でも何もしない
```

VM（`PastaLuaRuntime` を内包する `PastaShiori`）は `!Send` であり、アクタースレッドで作られ、そこで使われ、そこで破棄される。スレッドをまたぐのは、生のリクエスト文字列・応答文字列・応答用のチャネルの送信端など `Send` な値と、`Send + Sync` な `ActorInstance` だけである。アクタースレッドは同期の `recv()` だけで待ち、OS のウィンドウやメッセージの仕組みを使わないので、どの OS でも同じ形で動く。アクタースレッドは走っている間 pasta.dll の参照を 1 つ持ち、ホストが `unload` を呼ばずに `FreeLibrary` しても DLL は外れない（[unload・DllMain と teardown](#unloaddllmain-と-teardown)）。

### Rust 側（pasta_shiori）

| ファイル | 役割 |
| -------- | ---- |
| `crates/pasta_shiori/src/windows.rs` | 旧来の入口（`#[cfg(windows)]`）。`loadu`・`load` の共通本体 `load_entry`、`loadu` 済みの印 `LOADU_INITIALIZED`、`unload` の後始末、どの通知でも何もしない `DllMain`、各入口の `catch_unwind`、応答の HGLOBAL 化。戻り値は C の `BOOL`（`i32`）、長さは C の `long` |
| `crates/pasta_shiori/src/v3.rs` | 版 3 の入口（全部の OS）。`shiori_get_api` と版 3 のテーブル `API_V3`、`shiori4_abi::Shiori` を実装する `PastaV3`（`ActorInstance` を 1 つ持つ）、応答の開始行から状態の数を読む `status_of` |
| `crates/pasta_shiori/src/util/hglobal/` | `ShioriString`（HGLOBAL の取り込みと解放、`GMEM_FIXED` での確保、UTF-8・ANSI としての読み出し）。ANSI の変換は `MultiByteToWideChar`（`CP_ACP`）による |
| `crates/pasta_shiori/src/actor/instance.rs` | 芯の型 `ActorInstance`（mailbox の送信端・アクタースレッドのハンドル・設置パス・要求の連番）。起動 `spawn`・`spawn_with`（ディレクトリの占有 `ClaimMode`）、`request`・`get`・`notify`、解けない要求の警告 `warn_unreadable`、後始末 `request_stop`・`shutdown`・`shutdown_with_timeout` と `Drop` |
| `crates/pasta_shiori/src/actor/lifecycle.rs` | 旧来の入口の置き場 `static LEGACY`（`ArcSwapOption<ActorInstance>`）と、旧来の入口が呼ぶ `spawn_actor`・`marshal_request`・`teardown_actor` |
| `crates/pasta_shiori/src/actor/mailbox.rs` | mailbox を流れるメッセージ `ActorMsg`（`Get`・`Notify`・`Stop`。`Get` の応答用チャネルは応答文字列を運ぶ）と `ActorMsg::stop`、`MailboxRequest`（`seq` と生のリクエスト文字列）、mailbox の生成（flume の unbounded） |
| `crates/pasta_shiori/src/actor/thread.rs` | アクタースレッドの起動 `spawn_actor_thread_with`（失敗を返す）と、同期の `recv()` でメッセージを処理するループ。`ActorThread`（スレッドのハンドル・ロードの成否・join の約束の送り手・モジュールの参照。`join`・`detach`） |
| `crates/pasta_shiori/src/actor/module_ref.rs` | pasta.dll の参照 `ModuleRef`。`acquire`（`GetModuleHandleExW` で 1 つ足す）・`release`（`FreeLibrary`）・`release_and_exit_thread`（`FreeLibraryAndExitThread`）。Windows 以外では何もしない |
| `crates/pasta_shiori/src/actor/marshaling.rs` | 旧来と版 3 の入口が共に使う要求の判定 `classify_request`（`RequestKind`）、`marshal_get`・`marshal_notify`、Rust で作る唯一の 204 `default_204`、GET の待ち時間の上限 `GET_TIMEOUT`（5 秒） |
| `crates/pasta_shiori/src/actor/teardown.rs` | `Stop{done}` を送って完了の通知を待つ `teardown_via_sender` と結果 `TeardownReport`（`acked`・`already_done`・`anomaly`・`joined`） |
| `crates/pasta_shiori/src/shiori.rs` | `PastaShiori`。ランタイムの構築、`SHIORI.load`・`SHIORI.request`・`SHIORI.unload` の関数のキャッシュ、ディレクトリの占有の札（`set_claim`）、`Drop` での後始末 |
| `crates/pasta_shiori/src/lua_request.rs` | リクエスト文字列を Lua の表にする `parse_request` と、日時の表を作る `lua_date`・`lua_date_from` |
| `crates/pasta_shiori/src/util/parsers/` | SHIORI/3.0 と SHIORI/2.x のリクエストの pest 文法（`crates/pasta_shiori/src/util/parsers/req_parser.pest`）と、そこから生成されるパーサ |
| `crates/pasta_shiori/src/error.rs` | `MyError` と、500 応答・400 応答の文字列を作る `to_shiori_response`・`to_shiori_400_response` |
| `crates/pasta_shiori/build.rs` | pasta.dll に埋め込むバージョン情報（`VERSIONINFO`）の生成 |

`crates/pasta_shiori/src/util/shiori.md` は SHIORI の外部仕様の写しで、実装からは参照されない。

### Lua 側（`crates/pasta_lua/pasta_scripts/pasta/shiori/`）

| モジュール | 役割 |
| ---------- | ---- |
| `pasta.shiori.entry` | グローバルの `SHIORI` 表（`load`・`request`・`unload`）。`GLOBAL.close_ghost`（`GLOBAL["ゴースト終了"]`）・`GLOBAL.pause_auto_talk`（`GLOBAL["自動トーク停止"]`）・`GLOBAL.resume_auto_talk`（`GLOBAL["自動トーク再開"]`）も登録する |
| `pasta.shiori.event` | `EVENT.fire`（振り分けとコルーチンの再開）と、ハンドラが無いときの `EVENT.no_entry` |
| `pasta.shiori.event.register` | `REG`。依存を持たない表で、生のキーには代入したハンドラ（鎖の底）だけを置く。鎖はモジュールのローカル変数 `chains` に持ち、登録の口 `REG:register(id, fn)` はメタテーブルの `__index` から、`EVENT.fire` が鎖の写しを取る口は `getmetatable(REG).handlers(id)` から引く（`REG.handlers` からは見えない）。`REG.register` に代入すると、生のキーが先に引かれて登録の口が隠れる |
| `pasta.shiori.event.boot`・`pasta.shiori.event.choice_select`・`pasta.shiori.event.choice_timeout`・`pasta.shiori.event.second_change`・`pasta.shiori.event.mouse` | 既定ハンドラ（OnBoot・OnChoiceSelectEx・OnAnchorSelectEx・OnChoiceTimeout・OnSecondChange・OnMouseDoubleClick・OnMouseMove）を `REG` に登録する。`pasta.shiori.event.mouse` は、つつき・撫でのショートカットの候補の名前・アクター名の解決・撫での判定も持つ |
| `pasta.shiori.event.virtual_dispatcher` | 仮想イベント（OnHour・OnTalk）の判定と発行 |
| `pasta.shiori.event.play` | 既定ハンドラ（OnPlayNext）を `REG` に登録し、`＞演劇再開`・`＞クリック待ちモード`・`＞既読スキップモード`・`＠中断中の演劇` を `GLOBAL` に置く。拾われなかったクリックとキーで続きを進める口（`PLAY_EVENT.advance`）・入力の観察（`PLAY_EVENT.observe`）・出し直し（`PLAY_EVENT.reshow`）も持つ（[1 行ずつの走り方のイベント](#1-行ずつの走り方のイベント)） |
| `pasta.shiori.clock` | SSP の仮想時刻と OS の時計のずれ・時刻の飛びを持つ時計。合図の判定・仮想時刻の読み取り・ずれを足した時刻と日付・飛びを差し引いた時計 |
| `pasta.shiori.event.callback` | 非同期トークのコールバック待ちの登録・ルーティング・タイムアウトの掃引 |
| `pasta.shiori.event.scene_play` | 既定ハンドラ（OnPastaScene・OnPastaSceneAt・OnPastaDumpVariables）を `REG` に登録する。デバッグが有効なときだけ、名前か位置で指名したシーンを再生するか、グローバル変数を書き出す（[開発用のイベントの門](debug.md#開発用のイベントの門)） |
| `pasta.shiori.event.recommend` | 既定ハンドラ（メニューのリソース `sakura.recommendsites` など・ボタンの名前のリソース・OnRecommendsiteChoice）を `REG` に登録し、`＞おすすめ項目`・`＞おすすめ区切り` を `GLOBAL` に置く。メニューのシーンは `EVENT.drive` を通さず、自前のコルーチンで 1 回だけ動かして、続き・持ち越し・ほかの予約に触れない（[おすすめメニュー](../grammar/call-jump.md#おすすめメニュー)） |
| `pasta.shiori.event.slot` | `＞スロット保存`・`＞スロット読込`・`＞スロット消去`・`＠スロット情報`・`＠保存数` を `GLOBAL` に置く。スロットは `pasta.save` の `pasta_slots` に持つ（[スロットの保存と読込](#スロットの保存と読込)） |
| `pasta.shiori.event.sys_resume` | 既定ハンドラ（OnSysResume）を `REG` に登録する。`SCENE.co_exec` でイベント名のシーンを探し、あればそのコルーチンを返す。無く、Reference0 が `auto` でなければ、`virtual_dispatcher.wake_talk(act)` を呼んで 204 を返す（スリープ明けのおしゃべりの予約。[OnSysResume](../lua/shiori-events.md#onsysresumeスリープ明けのおしゃべり)） |
| `pasta.shiori.event.external_control` | 既定ハンドラ（OnPastaCallFunction・OnPastaSetSaveVariable）を `REG` に登録する。デバッグの有無によらず、名前で指名したものを `＞名前` と同じ探し方で呼ぶか、グローバル変数に代入する（[OnPastaCallFunction](../lua/shiori-events.md#onpastacallfunction名前を外から呼ぶ)・[OnPastaSetSaveVariable](../lua/shiori-events.md#onpastasetsavevariableグローバル変数に代入)） |
| `pasta.shiori.res` | SHIORI/3.0 の応答文字列を作る `RES` |
| `pasta.shiori.act` | SHIORI 用の ACT。`build` が組立を呼ぶ（[トーク出力とアピアランス](talk-output.md)・[ト書きの出力](talk-output.md#ト書きの出力)） |
| `pasta.shiori.sakura_builder`・`pasta.shiori.appearance`・`pasta.shiori.actor_style`・`pasta.shiori.tag`・`pasta.shiori.cue_render` | 殻。本体は `@pasta_sakura_script` の内部用の表（`_internal`）にあり、Rust（`crates/pasta_lua/src/sakura_script/`）で書いてある。担当は、さくらスクリプトの組立、外見の復旧、装いの出し入れ、ト書きのタグへの変換と、タグの引数のエスケープ（`TAG.arg`）・数の十進の表記（`TAG.num`）・`\![…]` の組み立て（`TAG.bang`）。`TAG` は `set_property`・`get_property` のタグとト書きのタグが共有する（[トーク出力とアピアランス](talk-output.md)） |
| `pasta.shiori.build_env` | 組立の前に Rust へ渡す値（cue の状態・保存の値・ベースウェアの判定・作者の書式の関数など）を集め、組立の後に警告のログと作者の関数のエラーの投げ直しをする |
| `pasta.shiori` | 空の表を返すだけのモジュール。リポジトリ内に `require` する箇所は無いが、展開されるスクリプトの公開面として残している |

## 処理とデータの流れ

### load とアクターの起動

#### 旧来の入口

`loadu` と `load` は、設置パスの文字コードだけが異なる 2 つの入口で、どちらも `load_entry` を通る。`loadu` は UTF-8、`load` はシステムの ANSI コードページ（`CP_ACP`）として設置パスを読む。

```text
load_entry(entry, hdir, len, encoding)
 1. hdir が null → false
 2. ShioriString::capture(hdir, len)   以後のどの経路でも Drop で GlobalFree される
 3. load かつ LOADU_INITIALIZED → 何もせず true（loadu 済みの状態を保つ）
 4. len == 0 → false（C の long の負の長さは 0 に読む）
 5. catch_unwind(load_impl)            panic は false
load_impl
 a. 設置パスを UTF-8（to_utf8_str）か ANSI（to_ansi_str）で読む。失敗 → false
 b. loadu なら LOADU_INITIALIZED = true（ロードが失敗しても立てたままにする）
 c. lifecycle::spawn_actor(設置パス)
 d. 同じ設置パスで LoadDirGuard を張り直し、入口名と成否を 1 行ログに出す
```

- `LOADU_INITIALIZED` をロードの失敗時にも立てるのは、続いて `load` が呼ばれたときに、ANSI で欠落したパスによる別の失敗で `loadu` の失敗の原因を上書きしないためである。印を下ろすのは `unload` だけである（`DllMain` は触らない）。利用者から見た扱いは [起動シーケンスとモジュール解決](../reference/startup.md#loadu-を呼ばないホストでは非-ansi-の設置パスを扱えない) を参照する。
- アクターの道（`spawn_actor`・`ActorInstance`・アクタースレッド・`PastaShiori::load`）はモジュールハンドルを受け取らない。`SHIORI.load` の 1 つ目の引数には、どの入口からも常に 0 を渡す（`DllMain` が受け取るハンドルも保持しない）。
- d でガードを張り直すのは、ログのファイルへの振り分けがスレッドごとの設置パスで決まり、アクタースレッドで張ったガードが FFI 入口のスレッドには及ばないためである（[ロギングとエンコーディング](logging-encoding.md)）。

`spawn_actor` は次の順に動く。

```text
spawn_actor(load_dir)
 1. 前のインスタンスの設置パスを手元に取る
 2. 置き場の後始末（teardown_actor と同じ。ack が届けば join）  前のインスタンスがあれば終わらせる（再読み込み）
 3. 2 が打ち切り（ack が来ずにスレッドを手放した）で、1 と同じ設置パスなら ClaimMode::TakeOver、
    そうでなければ ClaimMode::Exclusive
 4. ActorInstance::spawn_with(load_dir, mode)。失敗 → false（置き場は空のまま）
 5. LEGACY.store(Some(Arc::new(インスタンス)))
 6. 成否（インスタンスの loaded）を返す
```

3 の引き継ぎは、手放したスレッドの VM がまだ持つ占有を新しい世代で引き継ぎ、今の SSP での再読み込みの振る舞いを保つ。手放された古い VM が後で片付けを終えても、札の世代が違うので新しい持ち主の項目は消えない（[ディレクトリの占有](#ディレクトリの占有)）。

#### 版 3 の入口

`shiori_get_api(3)` は版 3 のテーブル `API_V3`（プロセスの間ずっと同じ static）を返し、3 以外（4 を含む）には NULL を返す。テーブルの関数は `shiori4_abi` が実装し、`copy_from_slice` の有無・UTF-8 の検査・パニックの捕捉・応答の写しを行ってから、`PastaV3` の `shiori4_abi::Shiori` の実装を呼ぶ。

```text
PastaV3::load(mode, dir)
 1. mode が V3 でなければ SHIORI_E_UNSUPPORTED
 2. dir が絶対パスでないか、ディレクトリでない → SHIORI_E_INVALID_ARG（ログは出さない）
 3. ActorInstance::spawn(dir)             ClaimMode::Exclusive。失敗 → 500（NULL）
 4. 同じ設置パスで LoadDirGuard を張り、入口名 v3 と成否を 1 行ログに出す
 5. インスタンスを返す（辞書・Lua・SHIORI.load の失敗でも返す）
```

2 でカレントディレクトリに頼らないのは、ホストのカレントディレクトリがゴーストのディレクトリと限らないためである。版 3 は再読み込みの印も置き場も持たず、`load` のたびに新しいインスタンスを作る。旧来の入口のインスタンスとは別のインスタンスとして並ぶ。

#### ActorInstance の起動

`ActorInstance::spawn_with` は、どちらの入口からも次の順に動く。

```text
ActorInstance::spawn_with(load_dir, mode)
 1. 占有: Exclusive → REGISTRY.try_claim(load_dir)。項目が既にあれば
            その設置パスのログに warn を出して Err(DirInUse)
          TakeOver  → REGISTRY.take_over(load_dir)。引き継いだことを warn
 2. (tx, rx) = mailbox()                 このインスタンスの新しいチャネル
 3. spawn_actor_thread_with(load_dir, rx, 札)
      ModuleRef::acquire で pasta.dll の参照を 1 つ足す（失敗 → OS の誤りを返す）
      join の約束のチャネル bounded(1) を作る（送り手は ActorThread、受け手は閉包が持つ）
      スレッド "pasta-actor" を起こし、その上で
        LoadDirGuard を張る（約束を待つ前まで）
        PastaShiori に札を渡し（set_claim）、load(load_dir)
        ロードの成否（bool）を bounded(1) で送り返す
        メッセージループへ入る
      起こせない                            → 参照をその場で返して OS の誤り
      呼び出し側は送り返しを recv() で待つ   → VM の構築と SHIORI.load が終わるまで戻らない
      送り返しの前にスレッドが終わった      → そのスレッドを join し、参照を返して io::ErrorKind::Other
 4. 3 が失敗 → 既定の PastaLogger を登録してから error を出し、占有を外して
              Err(NotReady)（スレッドが送り返す前に終わった）か Err(Thread)（起こせない・参照を取れない）
 5. ActorInstance { tx, スレッドのハンドル, load_dir, seq } を返す
```

4 でロガーをその場で作るのは、VM のロガーがまだ無いときにも、立ち上がれなかった理由をゴーストのログに残すためである。3 で参照をスレッドより先に取るのは、参照を持たないアクタースレッドを作らないためである。

`PastaShiori::load` はアクタースレッドの上で次を行う。

1. 設置パスを覚え、存在しなければ理由 `load directory not found: <設置パス>` を `last_load_error` に残して `false` を返す（覚えておくのは、VM の片付けでそのディレクトリの占有を外すため）。パスは入口が読んだ形のままで、`load` が ANSI で表せない文字を `?` に置き換えたならその形で出る。
2. 既定の設定でロガーを `GlobalLoggerRegistry` に登録し（占有で作られた項目にロガーが入る）、`init_tracing()` で購読者を入れ（プロセスで最初の 1 回だけ）、`LoadDirGuard` を張る。
3. `RuntimeConfig::new()` を作り、`PastaLoader::load_with_config` でランタイムを構築する。失敗したらエラーの文字列を `last_load_error` に残して `false` を返す。
4. `SHIORI` 表から `load`・`request`・`unload` の関数を取り出してキャッシュする。リクエストのたびに表を引かないためである。どれも省略でき、無い `load` は成功として扱い（5）、無い `request` には 204 を返し（後述）、無い `unload` は呼ばない。`unload` 以外が無いときは warn ログを出す。
5. `SHIORI.load(0, 設置パスの文字列)` を呼ぶ。関数が無ければ成功とみなす。`false` を返すかエラーなら `false`。

ロードが失敗しても、アクタースレッドは起動したままインスタンスに残り（旧来の入口では `LEGACY` に入り、版 3 ではインスタンスを返す）、以後のリクエストを受け付ける。GET の応答は失敗の段階で異なる。1 で設置パスが無かった場合と 3 のランタイムの構築に失敗した場合は、残した理由を 500 応答で返す（1 では `X-ERROR-REASON: Load error: load directory not found: <設置パス>`）。5 で `SHIORI.load` が失敗した場合はランタイムが残っているため、リクエストは通常どおり `SHIORI.request` で処理される（[アクタースレッドのメッセージループ](#アクタースレッドのメッセージループ) の `PastaShiori::request`）。

### request と GET・NOTIFY の振り分け

```text
request(req, &mut len)
 1. req が null → null を返し len = 0
 2. ShioriString::capture(req, len)      入力の HGLOBAL は必ず解放される
 3. catch_unwind(request_impl)           panic は default_204
request_impl
 a. UTF-8 として読む。失敗 → default_204
 b. lifecycle::marshal_request(文字列)
 c. 応答を GlobalAlloc(GMEM_FIXED) の領域へ写し、len に長さを入れて返す
    確保に失敗したら null と len = 0
marshal_request
 i.   LEGACY.load_full()。空（load 前・unload 後）→ default_204
 ii.  ActorInstance::request
        classify_request で見分ける
        Get・Shiori2(Get)       → get    （seq を採番して marshal_get）
        Notify・Shiori2(Notify) → notify （seq を採番して marshal_notify）
        解けない                → warn_unreadable("legacy", …) の後に default_204
```

要求の判定は `marshaling::classify_request` の 1 つで、旧来と版 3 の入口が共に使う。pest の `req` 規則で要求を 1 回なめ、`get`・`notify` の規則でメソッドを、`header2` の規則で SHIORI/2.x の見出しを覚えて、`RequestKind`（`Get`・`Notify`・`Shiori2(メソッド)`）を返す。解けなければ pest の誤り（位置つき）を返す。解けたのにメソッドが無い（文法上起きない）ときも、panic せずに誤りを返す。SHIORI/2.x の要求を Lua へ届けるか 400 にするかは、呼んだ入口が決める。

版 3 の `request`・`notify` は、判定の結果で次のように渡す。

| 判定（`classify_request`） | `request` | `notify` |
| -------------------------- | --------- | -------- |
| `Get`（`GET SHIORI/3.0`） | `ActorInstance::get` の応答の全文。戻り値の状態の数は、開始行 `SHIORI/3.0 NNN` の NNN（`status_of`）。読めなければ 500 にして warn を出し、本文はそのまま返す | アクターへ送らず 400（debug の理由は `GET is not accepted by notify`） |
| `Notify` | `ActorInstance::notify`（即 204 の全文）。戻り値は 204 | `ActorInstance::notify`。戻り値は 204 |
| `Shiori2`（SHIORI/2.x の見出し） | アクターへ送らず、理由 `SHIORI/2.x is not supported` を `X-ERROR-REASON` に入れた 400 の全文 | アクターへ送らず 400 |
| 解けない（誤り） | アクターへ送らず、理由 `unreadable request` の 400 の全文 | アクターへ送らず 400 |

- 弾いた要求（SHIORI/2.x と、`notify` に来た GET）は、そのインスタンスのログに debug を 1 行出す。
- 解けない要求は、どちらの入口でも `ActorInstance::warn_unreadable` がインスタンスの設置パスで `LoadDirGuard` を張ってから warn を 1 行出す。欄は `seam="request.unreadable"`・`entry`（`legacy` か `v3`）・`line`・`col`（pest の誤りの始めの位置。1 始まり）・`first_line`（要求の 1 行目。無ければ空）で、要求の全文は載せない。旧来の入口は警告の後に `default_204` を返す。
- 見出しの区切りは、コロンと、続く空白 1 つまで（文法の `_tag`）である。`Key: value` の値は `value`、`Key:value` も `value`、値の無い `Key:` の行も受け付けて値は空の文字列、`Key:  two` の値は ` two`（2 つ目の空白から後）になる。値の空いた見出しは、`parse_request` が `reference[N]` と `dic[見出し]` に `""` を入れる。旧来と版 3 は同じ文法を通るので、受け付ける要求は同じである。
- `seq` はインスタンスごとの連番で、ログで順序を追うためだけに使う。
- `marshal_get` は `bounded(1)` の応答用チャネルを作って `ActorMsg::Get` に同梱し、`try_send` で投入してから `recv_timeout(GET_TIMEOUT)` で待つ。値が届けばそれを返し、応答用チャネルが送られずに破棄された（`Disconnected`）か、5 秒を過ぎた（`Timeout`）か、`try_send` に失敗したなら `default_204` を返す。
- `marshal_notify` は `ActorMsg::Notify` を `try_send` し、成否に関わらずすぐ `default_204` を返す。アクターの処理は待たない。
- メソッドの判定は VM に投入する前に、ホストのスレッドで行う。同じリクエスト文字列は、アクタースレッドで `parse_request` がもう一度解析する。
- 旧来の入口の応答の HGLOBAL はホストが解放する。DLL は解放しない。版 3 の応答は `shiori4_abi` がホストの `copy_from_slice` で写す。

### アクタースレッドのメッセージループ

アクタースレッドは、同期の `rx.recv()` だけで待つ単一のループを回す。

```text
while let Ok(msg) = rx.recv()
  Get { req, reply }  → shiori.request(&req.raw)
                          Ok(応答)   → reply.send(応答)
                          Err(e)     → reply.send(e.to_shiori_response())  500 応答
  Notify { req }      → shiori.request(&req.raw)（結果は捨てる）
  Stop { done }       → done を持ってループを抜ける
ループの後
  drop(shiori)        PastaShiori の Drop（後述）
  drop(rx)            以後の Stop の再送が Disconnected になる
  done.send(())       全資源を解放した後に完了を通知する
  LoadDirGuard・設置パス・ready の送り手を落とす
  join の約束を recv() で待つ
    届いた            → 閉包から戻る（参照は join した親が返す）
    送り手が落ちた    → ModuleRef::release_and_exit_thread（参照を返してスレッドを終える）
```

`PastaShiori::request` は、ランタイムが無ければ `MyError::Load`（ロードの失敗の理由）か `MyError::NotInitialized` を返す。ランタイムがあれば `LoadDirGuard` を張り、次の順で `SHIORI.request` を呼ぶ。

1. キャッシュした `SHIORI.request` が無ければ、`marshaling::default_204()` を返す。
2. `lua_request::parse_request` でリクエストを Lua の表にする。失敗したら 400 応答（`to_shiori_400_response`）を返す。
3. `SHIORI.request(表)` を呼び、戻り値の文字列を返す。呼び出しが失敗したら（`SHIORI.request` の `xpcall` の外でのエラー、戻り値を文字列にできないなど）`MyError::Script` を返し、アクターがそれを 500 応答にする。204 以外の応答では、リクエストと応答の全文を debug レベルでログに出す。

`parse_request` が作る表は次のとおりである。フィールドの意味は [act.req](../lua/shiori-events.md#actreq) が正である。

- `reference`・`dic`・`date` は常に作る。`date` は `OffsetDateTime::now_local()` から作り、ヘッダ `X-Pasta-Time`（RFC 3339）があればその日時で作り直す。`X-Pasta-Time` が解析できなければ `MyError::InvalidPastaTime` になり、400 応答になる。
- `Charset`・`ID`・`BaseID`・`Status`・`SecurityLevel`・`Sender` は対応するフィールドに、`ReferenceN` は `reference[N]` に入れる。どのヘッダも `dic[ヘッダ名]` に入る。
- 1 行目が `GET` か `NOTIFY` かで `method` を `"get"`・`"notify"` にする。SHIORI/3.0 は `version = 30`、SHIORI/2.x は 1 行目のイベント名を `id` に、版を `20`〜`29` にする。
- 解析結果の列は再帰ではなく反復で処理する。ヘッダの数はホストが決めるため、再帰ではスタックを使い果たしてホストのプロセスごと落ちうる。

次のリクエストは、その下の表になる。

```text
GET SHIORI/3.0
Charset: UTF-8
Sender: SSP
SecurityLevel: local
ID: OnMouseDoubleClick
Reference3: 0
Reference4: head
```

```lua
{
  method = "get", version = 30,
  charset = "UTF-8", sender = "SSP", security_level = "local", id = "OnMouseDoubleClick",
  reference = { [3] = "0", [4] = "head" },
  dic = { Charset = "UTF-8", Sender = "SSP", SecurityLevel = "local", ID = "OnMouseDoubleClick",
          Reference3 = "0", Reference4 = "head" },
  date = { … },  -- 受け取った時刻
}
```

### unload・DllMain と teardown

```text
旧来: unload()
 1. LOADU_INITIALIZED = false
 2. catch_unwind(teardown_actor)        異常があれば warn ログ
 3. 常に 1（TRUE）
旧来: DllMain                           どの通知でも何もせず 1 を返す
teardown_actor() = 置き場の後始末(5 秒)
置き場の後始末(timeout)
 a. インスタンス = LEGACY.swap(None)     以後の送信を断つ。空なら already_done（冪等）
 b. Arc::try_unwrap が成功 → ActorInstance::shutdown_with_timeout(timeout)
    失敗（別のスレッドで要求が走っている） → request_stop（Stop と ack の待ちだけ）。
      最後の参照の Drop が後始末を終える
版 3: unload（shiori4_abi が PastaV3 を Drop） → ActorInstance の Drop
      まだ片付けていなければ shutdown と同じ手順を行う
ActorInstance の後始末(timeout)
 i.  teardown_via_sender(tx, timeout)
 ii. acked か already_done → ActorThread::join（joined = true）
     それ以外（ack が来ない） → ActorThread::detach（手放す）。warn「actor thread abandoned」
ActorThread::join
 1. 約束を送る                          アクタースレッドは約束を受けて閉包から戻る
 2. JoinHandle の join
 3. ModuleRef::release                  参照を返す（スレッドが panic で終わっていても返す）
ActorThread::detach
 - 約束の送り手と JoinHandle を落とすだけ。参照は、片付けを終えたアクタースレッドが自分で返す
teardown_via_sender(tx, timeout)
 - send(Stop{done}) が失敗（受信側がもう無い）→ already_done（何もしない）
 - done を recv_timeout で待つ
     届いた      → acked（正常な終了）
     Timeout     → anomaly（warn ログ）
     Disconnected → anomaly（warn ログ）
```

- 後始末の決まりは、ack を待ち、届いたら join する、である。join するのは ack が届いたときと、受け口がもう閉じていた（already_done）ときだけである。どちらでもアクタースレッドがするのは、受け口を閉じた後の ack の送信・スレッドの局所の値の片付け・約束の待ちだけなので、join は上限なしでも止まらない。そのため `unload` が返るとき、アクタースレッドはライブラリのコードを出ている。
- アクタースレッドは、起こす前に足した pasta.dll の参照（`ModuleRef`）を 1 つ持つ。参照を返すのは、join を終えた親（約束を送った道）か、約束を受け取れなかったアクタースレッド自身のどちらか一方だけで、型ではなく約束のチャネルで決まる。親は join の後に返すので、返すときにはスレッドはもう DLL のコードを走らせていない。`ModuleRef` は `Drop` を持たず、返し忘れた参照はプロセスの終わりまで DLL を外さない側に倒れる。Windows 以外では参照を持たず、3 つの関数は何もしない（`release_and_exit_thread` も戻り、スレッドはそのまま終わる）。
- ack が 5 秒で来なければスレッドを手放す（`detach`）。手放したスレッドは後で VM を片付けて ack を送り、約束が無いので `FreeLibraryAndExitThread` で参照を返して終わる。それが最後の参照なら、そのスレッドの上で `DllMain`（何もしない）と std の後始末が走ってから DLL が外れ、スレッドは外れた DLL のコードへ戻らない。手放したスレッドの VM が持つディレクトリの占有は、そのスレッドが VM を片付けるまで残る。版 3 から同じディレクトリをすぐ読み直すと断られる。旧来の入口の再読み込みだけは引き継ぐ（[load とアクターの起動](#旧来の入口)）。
- `try_unwrap` が失敗するのは、片付けと同時に別のスレッドで要求が走っているとき（SHIORI の単一スレッドの規約に反する呼び方）だけである。最後の参照の Drop が送る `Stop` は、先の `Stop` でループを抜けたアクターに届かず already_done になり、その Drop は join する。ループはもう抜けているので、join は止まらない。
- `Stop` は他のメッセージと同じ FIFO を通るため、先に積まれたメッセージを処理し終えてからループを抜ける。
- `PastaShiori` の `Drop` は、キャッシュした `SHIORI.unload` を呼び（`call_lua_unload`）、続けて `release_runtime` でランタイムを手放す。`release_runtime` は次の順に進む。
  1. 設置パスがあれば `LoadDirGuard` を張る（メソッドを抜けるまで保つ）。
  2. キャッシュした Lua 関数を捨てる（VM を参照しているため、ランタイムより先に捨てる）。
  3. ランタイムを破棄する。ここで永続化データが保存される（[永続化](execution-model.md#永続化)）。
  4. info「Unregistering logger」を出す。
  5. 占有の札があれば `release_claim(札)`（札の世代が項目の今の世代と同じときだけ項目を消す）、無ければ `unregister(設置パス)` で、ロガーの登録と占有を外す。最後の参照が落ち、フラッシュしてログファイルが閉じる。

  登録を外すのを最後にするのは、`SHIORI.unload` の結果・永続化データの保存の失敗・登録解除の通知を、ファイルを閉じる前に書くためである（[FFI 入口と終了処理のログ](#ffi-入口と終了処理のログ)）。
- 完了の通知は、VM の破棄と mailbox の受信側の破棄が終わってから送る。通知を受け取った時点で、VM・ディレクトリの占有の解放は済んでいる。
- `DllMain` はどの通知でも何もせず 1 を返す。`FreeLibrary` による `DLL_PROCESS_DETACH` は、参照を持つアクタースレッドが 1 つも無いとき（片付けるものが無いとき）にしか来ない。プロセスの終了による `DLL_PROCESS_DETACH` では、他のスレッドが既に止められていてアクターが応答できない。そのため、`unload` を呼ばれずにホストのプロセスが終わったときは、`SHIORI.unload` も永続化データの保存も走らない。`DllMain` はローダーロックを持ったまま呼ばれるため、そこでスレッドを起こさず、待たない。スレッドは `load` を起点に起こす。
- ホストが `unload` を呼ばずに `FreeLibrary` したときは、参照の数が 1 減るだけで、`FreeLibrary` はすぐ戻り、pasta.dll は外れない。アクタースレッドは mailbox で待ったまま VM と一緒に残る（ホストを落とさず、止めない）。`SHIORI.unload` と永続化データの保存は、その時点では走らない。同じプロセスで同じ pasta.dll を読み直すと（DLL は外れていないので `DLL_PROCESS_ATTACH` は走らない）、旧来の入口では次の `loadu` の `spawn_actor` が前のインスタンスを普段どおりに片付ける。`SHIORI.unload` と保存はそのときに走る。
- 受け入れている危険が 2 つある。
  1. 版 3 のホストが `unload` を呼ばずに外したインスタンスは、ハンドルを誰も持たないので片付かず、ディレクトリの占有を持ち続ける。同じディレクトリを版 3 で読み直すと、`load` はプロセスを再起動するまで NULL になる（生きた別のインスタンスとは区別できない）。版 3 のホストの契約は `unload` を呼ぶことである。
  2. 前の回に `loadu` で読んだホストが `unload` を呼ばずに外し、次の回は `load`（ANSI）だけで読み直すと、前の回の `LOADU_INITIALIZED` が残っている（印を下ろす `unload` が呼ばれず、`DLL_PROCESS_ATTACH` も走らない）。そのため `load` は何もせずに TRUE を返し、前の回のインスタンスがそのまま残る。`loadu` で読み直すホスト（SSP）は、前のインスタンスが片付くので当たらない。
- 再読み込み（`unload` の後の `load`、または `load` の再呼び出し）は、`spawn_actor` の 2 で前のインスタンスを終わらせ、新しいスレッド・チャネル・VM を作る。`PastaShiori::load` の中にある、既存のランタイムを捨てて作り直す分岐（info「Releasing existing runtime for reload」→ `release_runtime` → `last_load_error` を消す。`SHIORI.unload` は呼ばない）は、FFI の経路では通らない（インスタンスごとに新しい `PastaShiori` を作るため）。

### FFI 入口と終了処理のログ

SHIORI の各入口と終了処理のログがどのロガーへ届くかは、[ロギングとエンコーディング](logging-encoding.md#残るログと捨てるログ) が書く。この章の側の決まりは、終了処理でロガーの登録を外すのを最後にすることだけである。`SHIORI.unload` の結果・永続化データの保存の失敗・登録解除の通知を、ファイルを閉じる前に書くためである。ログを残すために、`unload` の戻り値（常に 1）・待ち時間の上限（5 秒）・応答の内容は変えない。

### ディレクトリの占有

同じゴーストのディレクトリを 2 つのインスタンスが読むと、保存ファイルとログのファイルを取り合う。そのため、生きているインスタンスどうしは同じディレクトリを読まない。占有は、ロガーの登録簿 `GlobalLoggerRegistry`（`REGISTRY`）の項目で表す。項目が在ること＝そのディレクトリが占有されていることで、占有のためにプロセスに 1 つの状態を新しく足さない。

- 1 項目は、ロガー（まだ無いこともある）・量の設定・世代の数を持つ。鍵は設置パスの `PathBuf` で、正規化せずに比べる。
- `try_claim` は項目が無いときだけ「ロガー無し・既定の量」の項目を新しい世代で足し、札（`ClaimToken`。鍵と世代）を返す。項目があれば `None` で、起動は `DirInUse` で断る。
- `take_over` は項目の世代を新しくして札を返す（ロガーと量の設定は引き継ぐ）。使うのは旧来の入口の再読み込みだけである。
- `release_claim` は、札の世代が項目の今の世代と同じときだけ項目を消す。世代の数は表に 1 つの連番で、項目を消しても戻さない。項目ごとの数にすると、消して作り直した項目の世代が古い札と重なり、手放された古い VM が今の持ち主の項目を消してしまうためである。
- 札を持つのは VM（`PastaShiori`）で、`release_runtime` の最後に返す。起動に失敗したときは `ActorInstance::spawn_with` が返す。

旧来の入口の `load` が、版 3 のインスタンスが占有しているディレクトリを指したときは FALSE を返し、アクターを起こさない（以後の GET は 204）。

### プロセスに 1 つ残す状態

インスタンスの状態（VM・アクタースレッド・mailbox・辞書・変数・保存ファイル・ログの出し先・要求の連番）は、どれもインスタンスごとに持つ。プロセスに 1 つ残すのは次のものだけである。

| 状態 | 場所 | 残す理由 |
| ---- | ---- | -------- |
| `LEGACY`（`ArcSwapOption<ActorInstance>`） | `crates/pasta_shiori/src/actor/lifecycle.rs` | 旧来の入口は、呼び出し側にインスタンスのハンドルを返せない ABI であるため。旧来の入口の中に閉じ込め、芯・アクター・版 3 の入口は参照しない |
| `LOADU_INITIALIZED`（`AtomicBool`） | `crates/pasta_shiori/src/windows.rs` | 同じく旧来の入口のハンドルの無い ABI のため（`loadu` の後の `load` を何もしないことにする印）。旧来の入口の中に閉じ込める |
| tracing の購読者 | `crates/pasta_lua/src/logging/tracing_init.rs` の `init_tracing` | Rust の tracing の既定の購読者は、プロセスに 1 つの仕組みであるため |
| `REGISTRY`（`GlobalLoggerRegistry`） | `crates/pasta_lua/src/logging/registry.rs` | 1 つの購読者から、ログをゴーストのディレクトリごとに振り分けるため。ディレクトリの占有と世代の連番もここに持つ |
| `UNIQUE_COUNTER`（`AtomicU64`） | `crates/pasta_lua/src/loader/extract.rs` | 自己展開の一時・退避ディレクトリの名前の接尾辞を作る数を振るだけで、振る舞いに効かない |

- 版 3 のテーブル `API_V3` は変わらない定数で、状態ではない。
- ログの文脈 `CURRENT_LOAD_DIR` はスレッドごとの値（`thread_local!`）で、プロセスに 1 つではない。

### ログの量の判定

購読者はプロセスに 1 つで、量の設定（`EnvFilter`）は `REGISTRY` の項目ごとに持つ。`update_tracing_filter(load_dir, config)` がその項目の量の設定を作り直す。判定の決まりは [ログフィルタ](logging-encoding.md#ログフィルタ) が書く。

### Lua 側の SHIORI エントリとイベント配送

起動の 7 段目（[VM の構築とモジュール登録](execution-model.md#vm-の構築とモジュール登録)）で `require("pasta.shiori.entry")` が評価される。`pasta.shiori.entry` が `require` するモジュールの評価で、既定ハンドラが `REG` に登録される。どの既定ハンドラも `REG.X = REG.X or ハンドラ` の形で登録し、そのキーが空のときだけ入る。`scripts/main.lua`（先に実行される）でゴーストが登録したハンドラはそのまま残り、辞書の Lua ブロック（後に評価される）で登録したハンドラは既定ハンドラを置き換える。

```text
pasta.shiori.entry
  ├→ pasta.shiori.event
  │     ├→ pasta.shiori.event.register（REG）・pasta.shiori.res・pasta.shiori.act
  │     │  pasta.store・pasta.shiori.event.callback・pasta.baseware
  │     ├→ pasta.shiori.event.play           REG.OnPlayNext を登録。演劇再開・中断中の演劇・クリック待ちモード・既読スキップモード を pasta.global に追加
  │     ├→ pasta.shiori.event.boot           REG.OnBoot を登録
  │     ├→ pasta.shiori.event.choice_select  REG.OnChoiceSelectEx・REG.OnAnchorSelectEx を登録
  │     ├→ pasta.shiori.event.choice_timeout REG.OnChoiceTimeout を登録
  │     ├→ pasta.shiori.event.second_change  REG.OnSecondChange を登録
  │     │     └→ pasta.shiori.event.virtual_dispatcher
  │     ├→ pasta.shiori.event.mouse          REG.OnMouseDoubleClick・REG.OnMouseMove を登録
  │     │     └→ pasta.store・pasta.shiori.event.virtual_dispatcher
  │     ├→ pasta.shiori.event.scene_play     REG.OnPastaScene・REG.OnPastaSceneAt・REG.OnPastaDumpVariables を登録
  │     ├→ pasta.shiori.event.external_control  REG.OnPastaCallFunction・REG.OnPastaSetSaveVariable を登録
  │     ├→ pasta.shiori.event.recommend      メニューとボタンの名前のリソース・REG.OnRecommendsiteChoice を登録
  │     ├→ pasta.shiori.event.sys_resume     REG.OnSysResume を登録
  │     │     └→ pasta.scene・pasta.shiori.event.virtual_dispatcher
  │     └→ pasta.shiori.event.slot           スロット保存・スロット読込・スロット消去・スロット情報・保存数 を pasta.global に追加
  │           └→ pasta.slot_vars・pasta.checkpoint・pasta.store
  ├→ pasta.shiori.res
  ├→ pasta.cue_state                       出口の CUE_STATE.commit_returned
  ├→ pasta.pillar                          出口の PILLAR.commit_returned
  ├→ pasta.play（呼び出し時）              出口の PLAY.commit_returned
  ├→ pasta.choice_timeout                  出口の CHOICE_TIMEOUT.commit_returned
  └→ pasta.global                            close_ghost・ゴースト終了・pause_auto_talk・自動トーク停止・resume_auto_talk・自動トーク再開 を追加
```

既定ハンドラの上書きがどの時点で効くかは [既定ハンドラと上書き](../lua/shiori-events.md#既定ハンドラと上書き) を参照する。

`SHIORI` の関数は次のとおりである。`SHIORI = SHIORI or {}` で、既にあるグローバルの表に関数を足す。

| 関数 | 動作 |
| ---- | ---- |
| `SHIORI.load(hinst, load_dir)` | 何もせず `true` を返す |
| `SHIORI.request(req)` | `STOP.clear()` で前の要求の控えを空にしてから、`xpcall` の中で `EVENT.fire(req)` を呼ぶ。エラーは、文字列なら最初の 1 行を、そうでなければ `nil` を理由にし、控え（`STOP.take()`・`STOP.take_handler()`）と一緒に `STOP.response` に渡す。表記の応答が返ればそれを、`nil` なら `RES.err` で 500 応答を返す（`nil` の理由は `"Unknown error"` になる。[止まるエラーの控えと応答](#止まるエラーの控えと応答)）。どの応答も 1 つの出口を通り、返す前に `CUE_STATE.commit_returned(req, 応答)` が、その要求で仮置きした残る命令の値のうち、NOTIFY でない要求の 200 の本文に入ったもの（タグを出さない値だけの仮置きは 200・204）だけを確定し、仮置きを空にする（[ト書きの出力](talk-output.md#ト書きの出力)）。続けて `PILLAR.commit_returned(req, 応答)` が、着いたシーンの柱を確定か取り消しにする（[柱](talk-output.md#柱)）。その次に `PLAY.commit_returned(req, 応答)` が、仮置きした 1 本のうち応答に入った物で再生の状態を確定する（[区切りと枠](talk-output.md#区切りと枠)）。最後に `CHOICE_TIMEOUT.commit_returned(req, 応答)` が、時間切れの飛び先を確定か消去にする（[時間切れの飛び先の記憶](internal-modules.md#時間切れの飛び先の記憶pastachoice_timeout)） |
| `SHIORI.unload()` | 何もしない |

`EVENT.fire(req)` は、振り分けの前に `BASEWARE.observe(req)` を呼ぶ。これは `basewareversion` のときだけ、その Reference0（版）・Reference1（名前）を `pasta.save` の `pasta_baseware_version`・`pasta_baseware_name` に書く。振り分けは変えない（判定の関数は [pasta.baseware](../lua/modules/pasta-baseware.md)）。続けて `PLAY_EVENT.observe(req)` を呼ぶ。これも振り分けは変えない（[1 行ずつの走り方のイベント](#1-行ずつの走り方のイベント)）。振り分けは次の順である。

1. `CALLBACK.try_route(req)` が応答を返せば、それを返す（待っているコールバックの再開）。`CLOCK.observe(req)` が時計の返事（OnPastaClock）を受け取れば 204 を返す。この 2 つで返した回は、鎖も `REG` の値も呼ばない。
2. 鎖（`REG:register` で重ねたハンドラ）の写しを `getmetatable(REG).handlers(req.id)` で 1 回だけ取り、新しく登録した順に呼ぶ。1 つ呼ぶたびに `act = create_act(req)` を作り直して渡す。`create_act` は `SHIORI_ACT.new(STORE.actors, req)` に続けて `transfer_req_to_var`・`transfer_date_to_var` を 1 回ずつ呼び、シーンを選ぶ前に Reference と日時の変数を `var` に入れる（[イベントのシーンを選ぶ前の転記](../grammar/variables.md#イベントのシーンを選ぶ前の転記)）。真の値を返したらそこで止め、その act と戻り値で 4 へ進む。`nil`・`false` なら次へ回る。写しを取った後の登録・外しは次のイベントから効く。作者から見た規則は [ハンドラを重ねる](../lua/shiori-events.md#ハンドラを重ねるregregister) が正である。
3. 全部見送れば（鎖が空でも）、`create_act` で作った新しい `act` で底を呼ぶ。底は表の生の値 `rawget(REG, req.id)` で、無ければ `EVENT.no_entry` である。底の戻り値は真偽で見ない。`EVENT.no_entry` は `SCENE.co_exec(act, req.id)` でイベント名のシーンを探し、見つかればそのコルーチンを返す。無ければ `PLAY_EVENT.advance(act)` の戻り値（進める続きのコルーチンか `nil`）を返す（`pasta.scene` は循環を避けるため呼び出し時に `require` する）。
4. 戻り値がコルーチンなら `EVENT.drive` で再開し、その出力を `RES.ok` で応答にする（出力は接頭辞にかかわらず常に `Value`）。`SHIORI/` で始まる文字列なら応答全体として包まずに返し、それ以外の文字列なら `RES.ok` で包み、それ以外（鎖の `true`・数・表を含む）なら 204 を返す。コルーチンの扱いは [イベントからシーンへ](execution-model.md#イベントからシーンへ) で扱う。

既定ハンドラの中身は次のとおりである。アクター名の解決（`@pasta_config` の `spot` と `STORE.appearance.owners`）・候補の段・撫での判定の規則は [つつき・撫でのショートカット](../lua/shiori-events.md#つつき撫でのショートカット) が正である。

| ハンドラ | 動作 |
| -------- | ---- |
| `REG.OnBoot` | `SCENE.co_exec(act, act.req.id)`。シーン関数フォールバックと同じ |
| `REG.OnChoiceSelectEx` | イベント名のシーン → 選択 ID のローカルシーン → グローバルシーンの順に探す（表の下の手順） |
| `REG.OnAnchorSelectEx` | イベント名のシーン → リンクの飛び先のローカルシーン → グローバルシーンの順に探す（表の下の手順） |
| `REG.OnChoiceTimeout` | 覚えた時間切れの飛び先のローカルシーン → グローバルシーンの順に探し、飛び先が無ければイベント名のシーンを探す（表の下の手順） |
| `REG.OnMouseDoubleClick` | `act.req.reference[3]`（スコープ番号）からアクター名を、`act.req.reference[4]`（部位）を部位として、ショートカットの 1〜8 段の名前を上から `SCENE.co_exec_event_exact` で探し、最初に見つかったコルーチンを返す。無ければ `SCENE.co_exec(act, "OnMouseDoubleClick")`。抑止は見ない |
| `REG.OnMouseMove` | 撫での判定（`check_stroke`）を毎回回す。撫でたと決めた回だけ、アクター名を引いて 1〜8 段を `SCENE.co_exec_event_exact` で探し、見つかればそのコルーチンを返す。それ以外は `SCENE.co_exec(act, "OnMouseMove")` |
| `REG.OnSecondChange` | `CALLBACK.sweep` → `virtual_dispatcher.dispatch` → `PLAY_EVENT.reshow` → `CLOCK.take_probe` の順に試す（手順は [仮想時刻の時計](#仮想時刻の時計pastashioriclock)） |
| `REG.OnPlayNext` | Reference0 が待っているクリック待ちの ID と同じなら、待ちを消して `STORE.co_scene` を返す。それ以外は `nil`（[1 行ずつの走り方のイベント](#1-行ずつの走り方のイベント)） |

```text
REG.OnChoiceSelectEx・REG.OnAnchorSelectEx（choice_select.lua の select_handler(イベント名) が作る）
 1. SCENE.co_exec(act, イベント名) があればそれ
 2. CHOICE_ROUTE.route(act, act.req.reference[1], act.req.reference[2], イベント名)
      （選択 ID かリンクの飛び先と、\q の 3 番目・\_a の 2 番目の引数。出したグローバルシーンの登録名）

REG.OnChoiceTimeout
 1. CHOICE_TIMEOUT.take() で覚えた飛び先を取り出す（取り出すと消える）
 2. 飛び先があれば CHOICE_ROUTE.route(act, 飛び先, 覚えたグローバルシーン名, "OnChoiceTimeout", 覚えた記憶)
    （nil でも 3 へは進まない）
 3. 無ければ SCENE.co_exec(act, "OnChoiceTimeout")

CHOICE_ROUTE.route(act, 名前, 親, 主語, 引き継ぎ)
 1. 親が文字列で、SCENE.get_global_table で引ける → それ
    そうでなければ                               → STORE.last_global_scene
 2. 引き継ぎ（省くと CHOICE_TIMEOUT.carried(名前)）のローカル変数の写しを、探す前に act.var へ入れる
    （SHIORI_ACT.carry_var。Reference・イベント名・日時は今の要求の値）
 3. SCENE.search(名前, 親, act) で探し、無ければ SCENE.search(名前, nil, act) でグローバルシーンを探す
    見つかった関数を、選択肢かリンクを出したシーンの引数で呼ぶコルーチンに包んで返す
 4. どちらも見つからない
      どちらかが "unmet" → FAILURE.raise で SCENE_UNMET（対象 主語 ＞名前）
      名前が無いだけ     → nil（204）
```

- `OnAnchorSelectEx` は、要求が届いただけで記憶を消すイベント（`PLAY_EVENT.observe` の選択肢待ち、`CHOICE_TIMEOUT.commit_returned` の飛び先と引き継ぐ値）に入れない。204 を返した後に、待っている 1 本・ほかのリンク・選択肢・時間切れを、押される前と同じに動かすためである。
- `CHOICE_ROUTE.route` が検索を直接呼ぶのは、`SCENE.co_exec` が親のグローバルシーンを渡せないためである。
- 撫での判定には、部位・スコープ番号・なめらかな時計の時刻（`CLOCK.steady(act.req)` に `act.req.date.ns` を足した小数の秒）と、`virtual_dispatcher.is_blocked(act.req.status)` を渡す。判定の状態はモジュールのローカル変数 1 つで、保存しない。
- `OnSecondChange` の `CALLBACK.sweep(CLOCK.steady(act.req) or os.time(), act.req)` の応答は、期限切れの待機を再開した結果（出力の 200、止まるエラーの表記の 200、または表記を出さない設定での理由付きタイムアウトの 500）の全文であり、`EVENT.fire` が包まずに返す。

### 非同期トーク

SHIORI はベースウェアが問い合わせるだけの通信であり、シーンの途中で SSP のプロパティを読むには、要求を応答に載せ、値を後のリクエストで受け取るしかない。非同期トークはこれを 1 つのシーンの中の待ち合わせとして実現する。

```text
リクエスト 1（任意のイベント）
  シーン内 act:get_property(名前…)
    CALLBACK.stage_pending("OnPastaCallBack{N}", 期限, 理由)
    応答の Value に \![get,property,OnPastaCallBack{N},名前…] を載せて中断
リクエスト 2（SSP が発行する OnPastaCallBack{N}。値は Reference に入る）
  EVENT.fire → CALLBACK.try_route
    待っているコルーチンを pending から外し、EVENT.drive で (Reference の配列, nil, 要求) を渡して再開し、
    その出力を応答にする
期限切れ（OnSecondChange のたびに確認）
  OnSecondChange の既定ハンドラ → CALLBACK.sweep
    期限切れの待機を集めて pending から外し、番号順に EVENT.drive で (nil, 理由, 要求) を渡して再開する
    最初に生まれた応答（出力の 200、表記の 200、または表記を出さない設定での理由付きタイムアウトの 500）をその回の応答にする
```

- アクターランタイムの上では、リクエスト 1 と 2 は別々の mailbox のメッセージとして順に処理される。待っているコルーチンは、その間 VM の `CALLBACK.pending` に保たれる。Rust 側はコルーチンを持たない。
- 再開したシーンは、通常のイベントと同じ再開の手順（`EVENT.drive`）を通る。待ち合わせの状態の遷移（`consume_staged`・`set_co_scene` との関係）は [コールバック待ちとの関係](execution-model.md#コールバック待ちとの関係) で、掃引の手順は [期限切れの掃引](execution-model.md#期限切れの掃引callbacksweep) で扱う。利用者から見た挙動は [OnPastaCallBack](../lua/shiori-events.md#onpastacallbackコールバック応答) が正である。

### 1 行ずつの走り方のイベント

演劇と設定の 1 本は、末尾で `OnPlayNext` を起こして次の 1 本を求める（[区切りと枠](talk-output.md#区切りと枠)）。`pasta.shiori.event.play`（`PLAY_EVENT`）は、その続きを返す受け口と、待っている 1 本（`STORE.play.wait`）を入力に合わせて動かす口を持つ。作者から見た規則は [再生モード](../grammar/block-structure.md#再生モード) が正である。

| 口 | 呼ぶ所 | 動作 |
| -- | ------ | ---- |
| `REG.OnPlayNext` | `EVENT.fire` の底 | 待ちの種類が `click` で、Reference0 が待ちの ID と同じなら、待ちを消して `STORE.co_scene` を返す。古い ID と ID の無い要求は `nil`（204） |
| `PLAY_EVENT.advance(act)` | `EVENT.no_entry`（イベント名のシーンが無いとき） | 待ちの種類が `click` で、要求が左クリックの `OnMouseClick`（Reference5 が `0`）か、Enter・スペースの `OnKeyPress` なら、待ちを消して `STORE.co_scene` を返す。続きの ACT に `_play_advance` を立て、次の 1 本の枠に形 `advance` の字を足させる |
| `PLAY_EVENT.observe(req)` | `EVENT.fire` の頭 | `OnMouseClick`・`OnMouseDoubleClick`・`OnKeyPress` で、`pasta.save` の既読スキップモードが `入` なら `切` にする（確定した走り方が設定の間と、演劇で待ちの無い間は切にしない）。`OnChoiceSelect`・`OnChoiceSelectEx`・`OnChoiceTimeout` で、種類が `choice` の待ちを消す |
| `PLAY_EVENT.reshow(act)` | `REG.OnSecondChange` | 待ちがあり、Status に `talking` も `choosing` も無ければ、`FRAME.reshow` で組んだ出し直しの 1 本（文字列）を返す。続きは進めない |

- `REG.OnPlayNext` と `PLAY_EVENT.advance` が返すコルーチンは `STORE.co_scene` そのものなので、`EVENT.drive` は続きの再開として扱う（[継続トークと co_scene の更新](execution-model.md#継続トークチェイントークと-co_scene-の更新)）。
- 出し直しの 1 本は文字列なので `EVENT.drive` を通らない。新しい ID の待ちは、出口の `PLAY.commit_returned` が置く。
- `GLOBAL.stage_resume`（`＞演劇再開`）は、設定の待っていた 1 本を先に返し、取っておいた演劇の待っていた 1 本を出し直しの形で組んで `coroutine.yield` する。確定した控えが在れば、待っていた 1 本の始まりの画面を `CHECKPOINT.push_screen` で書く（[戻る時の画面](talk-output.md#戻る時の画面)）。無ければ、待ちの写しの位置・大きさ・透明度・重ね順だけを書く。頭出しの間は何もせずに戻る。設定の間でなければ、使い方の誤りを報告する。
- `GLOBAL.held_stage`（`＠中断中の演劇`）は、走り方が設定で、取っておいた物（`act._play_held_op`、無ければ `STORE.play.held`）の走り方が演劇で、イベントで設定へ着いた（`by_event`）時に `1` を返す。ほかは `nil` を返し、何も書き換えない。
- `GLOBAL.click_wait_mode`（`＞クリック待ちモード`）と `GLOBAL.read_skip_mode`（`＞既読スキップモード`）は、`pasta.save` の `クリック待ちモード`・`クリック待ち時間`・`既読スキップモード` を書く。値が誤りなら、使い方の誤りを報告してモードを変えない（[失敗の報告（pasta.failure）](internal-modules.md#失敗の報告pastafailure)）。

### スロットの保存と読込

`pasta.shiori.event.slot` は、`GLOBAL` に `スロット保存`・`スロット読込`・`スロット消去`・`スロット情報`・`保存数` と英字の名前（`slot_save`・`slot_load`・`slot_clear`・`slot_info`・`save_count`）を置く。作者から見た規則は [スロットの保存と読込](../grammar/call-jump.md#スロットの保存と読込) が正である。控えそのものは [控えと戻り方](talk-output.md#控えと戻り方) で扱う。

| 関数 | 動作 |
| ---- | ---- |
| `GLOBAL.slot_save(act, slot)` | `PLAY.flush(act)` で前の 1 本を先に返してから、`CHECKPOINT.latest(act)` の写し（無ければ `{ slot = スロット変数の写し }`）に日時 `saved` を足してスロットに置き、`@pasta_persistence.save` を 1 回呼ぶ。書けなければ `SLOT`（保存ファイルを書けない）を報告し、スロットは残す |
| `GLOBAL.slot_load(act, slot)` | スロットが無いか形が崩れていれば `SLOT` を報告する。`here` が無ければ、スロット変数を戻し、値の無いスロット変数に既定値を入れて、控えと取っておいた演劇を捨てる。在れば、スロットの写しを控えにし、写しの `slot` の値の無いスロット変数に既定値を入れて `CHECKPOINT.restore` を呼ぶ。戻ってきたら失敗で、理由を報告する |
| `GLOBAL.slot_clear(act)` | スロット変数を全部消し、スロット変数の既定値を入れて、控えと取っておいた演劇を捨てる |
| `GLOBAL.slot_info(act, slot)` | 表題と日時の新しい表を返す。スロットが無いか形が崩れていれば `nil` |
| `GLOBAL.save_count()` | 保存のあるスロットの数を返す。自動保存と名前のスロットも数え、形の崩れたスロットは数えない |

- スロットは `pasta.save` の `pasta_slots[名前]` に置く。名前は、数なら `tostring` した文字列、空でない文字列ならそのままである。ほかの値は名前にならない値を報告して何もしない。
- `pasta_slots` が表でなければ、読む時は空と見て、書く時は作り直す。どちらも警告を出す。
- 控えと取っておいた演劇を捨てる時は、`CHECKPOINT.discard(act, "clear")` を呼び、`STORE.play.held`・`act._play_held_op`・組み立て中の 1 本が持つ `held_op` を消す。
- 既定値は `pasta.save_default` の `fill(入れ先, SLOT_VARS.is_slot)` で入れる（[SAVE モジュールの内部](internal-modules.md#save-モジュールの内部)）。`pasta_slots` の中のスロットは書き換えない。
- 2 つ目より後の引数は読まない。
- `slot_save`・`slot_load`・`slot_clear` は、頭出しの間は何もせずに戻る。`slot_info` と `save_count` は頭出しの間も答える。
- スロットの写しと控えは `SLOT_VARS.writable` で取る。`slot_load` が写しを渡すのは、着いた時の控えへ戻ると、1 行目で控えの `actors` を取り直して書き換えるためである。
- `saved` は、`act._resume_req`（無ければ `act.req`）の日付（`CLOCK.date`）を `年/月/日 時:分` の形にする。日付が取れなければ OS の時計を使う。
- 形の確かめは欄の型で見る。`slot` が表で `saved` が文字列であること、`here` が在れば、`here` の `global`・`local_key`・`scene_name` が文字列で、`line` が 1 以上の整数で、`var`・`args`・`actors` とその `spots`・`looks`・`cues` が表であることである。
- 表題は、`here` のシーンが登録に在る時だけ導く。`STORE.scene_attrs[global]` の `__start__`、続けてローカルの並びで、宣言の `表題`・`title` の最後の値である。書いていなければ `here.scene_name` である。

| `CHECKPOINT.restore` の理由 | 報告する札（詳細） |
| --------------------------- | ------------------ |
| `"scene"` | `SCENE_NOT_FOUND` |
| `"line"`・`"mode"` | `SLOT`（その行に着かない） |
| `"error"` | `SLOT`（途中でエラー）。警告にエラーの文言を足す |
| `"notify"` | `MISUSE`（シーンの中から呼ぶ） |

### 止まるエラーの控えと応答

Lua のエラーでシーンやハンドラが止まったとき（止まるエラー）の表記は、`pasta.shiori.stop`（`STOP`）が作る。止まった場所の名前を作るため、エラーが `SHIORI.request` に届くまでに失われる act を、要求ごとに 1 つずつ控えておく。

- `EVENT.drive` は、コルーチンがエラーで終わると、`STOP.hold(co, err)` でそのコルーチンの act（`FAILURE.act_of(co)`）とエラーの値を控えてから `false` を返す。`EVENT.fire` は、`false` を受けたらそのエラーを投げ直す。
- `EVENT.fire` は、ハンドラ（鎖のハンドラ・`REG` の関数・`EVENT.no_entry`）を 1 つ呼ぶ直前ごとに、渡す act を `STOP.hold_handler(act)` で控え直す。シーンの外（ハンドラの中）で止まったときは、止まったハンドラの act に積んだ台詞の後に表記が出る。見送った鎖のハンドラの act は控えが上書きされるので、その台詞は表記に混ざらない。
- `SHIORI.request` は、要求の始めに `STOP.clear()` で両方の控えを空にする。エラーを受けたら `STOP.take()`・`STOP.take_handler()` で控えを取り出し、理由の行（エラー文の最初の行）・要求の ID・ID が `On` で始まるかと一緒に `STOP.response` に渡す。
- エラーの値が `FAILURE.raise` の記録（`FAILURE.is_raised`）なら、`STOP.response` は記録の種類と対象をそのまま表記の種類と対象にし、止まった場所の名前を説明にする（`【条件に合うシーンが無い：＞秘密（＊OnMouseDoubleClick）】`）。理由の行は記録の `tostring`（`条件に合うシーンが無い：＞秘密`）になる。
- `STOP.response` は、控えた act（シーンの失敗の act、無ければハンドラの act）から止まった場所の名前を作り、エラー文の場所を直し、ログに警告を 1 行出す（`FAILURE.notation`）。表記を出す設定で、ID が `On` で始まる要求なら、act の末尾に表記を `raw_script` として積んで組み立てた値を `Value` に、受けた理由を `X-Error-Reason` にした `RES.ok`（`200 OK`）の全文を返す。表記を出さない設定・ID が `On` で始まらない・組み立てに失敗したときは `nil` を返し、`SHIORI.request` は `RES.err` の 500 を返す。
- 期限切れの掃引（`CALLBACK.sweep`）は、待機ごとの `time_out` で `EVENT.drive` の直後に、成否にかかわらず `STOP.take()` で控えを取り出す（同じ要求の後の止まるエラーに古い控えを混ぜない）。理由付きの待機がエラーで終わると、`timeout_message` を理由と表記の対象にして `STOP.response` に渡し（`【時間切れ：…】`）、`nil` なら `RES.err(理由)` の 500 を候補にする（警告は再開の前に出した 1 行だけで、`STOP.response` は警告を出さない）。理由の無い待機がエラーで終わると、イベント名を前に付けた警告を出し、スクリプトのエラーの表記の応答を候補にする（表記を出さない設定では候補を作らない）。

表記の形・止まった場所の示し方・出る応答と設定ごとの違いは、[止まるエラーの表記](../reference/runtime-failures.md#止まるエラーの表記) が正である。

### 仮想イベントディスパッチャ（OnTalk・OnHour）

OnTalk と OnHour は、`REG.OnSecondChange` の既定ハンドラが毎回呼ぶ `pasta.shiori.event.virtual_dispatcher` が発行する。状態はモジュールのローカル変数 `next_hour_unix`（次の正時）・`seen_epoch`（前に見た時刻の飛びの通し番号）・`next_talk_time`（次のトーク時刻）・`talk_suspend_count`（最後に自動トークを出したときの `CLOCK.suspend_count()`）だけで、`next_hour_unix`・`next_talk_time` は 0 が「未設定」を表す。状態は VM と同じ寿命（`load` から `unload` まで）で、保存されない。

```text
dispatch(act)
 1. act.req.date が無ければ nil
 2. is_blocked(act.req.status) なら nil
 3. STORE.auto_talk_paused が真なら nil
 4. PLAY.stepping_now() が真（確定した走り方が演劇か設定）なら nil
 5. check_hour(act) がコルーチンを返せばそれを返す
 6. check_talk(act) を返す
```

利用者から見た判定の順・ブロック対象のキーワードと照合の仕方・OnHour のシーン候補の順・トーク間隔の決まり方・テスト用の関数は、[仮想ディスパッチャ](../lua/shiori-events.md#仮想ディスパッチャ)（[ブロック対象 Status キーワード](../lua/shiori-events.md#ブロック対象-status-キーワード)・[OnHour](../lua/shiori-events.md#onhour)・[pasta.toml 設定](../lua/shiori-events.md#pastatoml-設定)・[テスト用関数](../lua/shiori-events.md#テスト用関数)）が正である。ここではそれを実現する仕組みだけを書く。

```text
check_hour(act)                    今 = CLOCK.now(act.req)（仮想時刻。下の「仮想時刻の時計」）
 1. next_hour_unix が 0 → 次の正時（今 - 今 % 3600 + 3600）と seen_epoch を記録して nil
 2. CLOCK.epoch() が seen_epoch と違う（時刻が飛んだ）
      → seen_epoch を更新し、今の 70 秒前（REBASE_GRACE）から同じ式で次の正時を決め直す
 3. 今 < next_hour_unix → nil
 4. 同じ式で次の正時を記録し直し、act:transfer_date_to_var() で日時変数を転記する
 5. 時報のシーンを候補の順に探す（{HH} は CLOCK.date(act.req).hour から作る）
      見つかった → next_talk_time を CLOCK.steady(act.req) から決め直し（時報の直後にトークを続けない）、
                   talk_suspend_count に CLOCK.suspend_count() を記録して、コルーチンを返す
      どれも無い → nil

check_talk(act)                    今 = CLOCK.steady(act.req)（飛びを差し引いた時計）
 1. next_talk_time が 0 → 次のトーク時刻を決めて nil
 2. 今 < next_talk_time → nil
 3. 正時までの残り（next_hour_unix - CLOCK.now(act.req)）が 0 より大きく hour_margin 未満 → nil
      next_talk_time は変えないので、次の秒にまた判定する
 4. シーンを探す前に next_talk_time を決め直す
 5. STORE.co_scene があればそれ、無ければ OnTalk のシーンを探して返す
      コルーチンを返すときは talk_suspend_count に CLOCK.suspend_count() を記録する

restart_timers(act)                自動トークの再開の関数が 1 回呼ぶ
 1. next_talk_time を 0 に戻す
 2. CLOCK.now(act.req) が取れない → next_hour_unix を 0 にして終わる
 3. 次の正時が今の next_hour_unix より後か、CLOCK.epoch() が seen_epoch と違う
      → next_hour_unix を置き換え、seen_epoch を記録する
    talk_suspend_count は戻さない

wake_talk(act)                     スリープ明けのおしゃべりの予約。発行はしない
 次のどれかなら何もしない
   act.req か act.req.date が無い（CLOCK.steady(act.req) が nil）
   next_talk_time が 0（初回の時刻決めの前）
   CLOCK.suspend_count() が 0（OnSysSuspend を見ていない）
   talk_suspend_count が CLOCK.suspend_count() と同じ（最後のスリープの後に自動トークを出し済み）
 それ以外 → next_talk_time を CLOCK.steady(act.req) に置く
```

- トーク時刻は飛びを差し引いた時計で数えるので、仮想時刻の設定し直しに左右されない。正時までの残りは仮想時刻で数える。
- 次のトーク時刻は「現在時刻 + `math.random(最小間隔, 最大間隔)`」で決める。間隔は、決めるたびにローカル関数 `get_config` が `pasta.save` と `@pasta_config` を読み直して求める（キャッシュしない）。`hour_margin` は `[ghost].hour_margin` が有限の数ならその値をそのまま使い、無いとき・数でないとき・NaN・無限大のときは 30 を使う（ローカル関数 `finite_or`）。`[ghost]` の既定値の補完は [設定読込](loader.md#設定読込) で扱う。
- ブロック中（`dispatch` の 2 で終わる間）は `check_hour`・`check_talk` を呼ばないため、`next_hour_unix`・`next_talk_time` は進まない。そのため、ブロックが解けた最初の判定で、過ぎていた正時やトーク時刻の条件が成り立つ。
- `dispatch` の 3 の `STORE.auto_talk_paused` は、`GLOBAL.pause_auto_talk`／`resume_auto_talk`（`pasta/shiori/entry.lua`）が書く（[自動トークを止めている間](../lua/shiori-events.md#自動トークを止めている間)）。止めている間もブロック中と同じく時計は進まないが、再開の関数が `restart_timers(act)` で時計を決め直す。そのため、ブロックと違い、止めている間に過ぎた正時は再開の後にも発行されない。`set_co_scene` を通らないので、中断中の継続は捨てずに残る。
- `dispatch` の 4 の門は、`GLOBAL.resume_auto_talk` では開かない。走り方がトークに確定したとき、`PLAY.commit_returned` が `restart_timers` で時計を決め直す。
- `wake_talk` の予約は、次の OnSecondChange からの `check_talk` が、ブロックと止める門を通ったうえで出す。`restart_timers` が `next_talk_time` を 0 に戻せば消える。
- 返したコルーチンは `EVENT.fire` が `EVENT.drive` で再開する。仮想イベントのうち継続を再開するのは OnTalk だけで、OnHour のシーンは割り込みになる（[継続トークと co_scene の更新](execution-model.md#継続トークチェイントークと-co_scene-の更新)）。
- 仮想イベントは `REG` を通らない。OnHour・OnTalk で発行するシーンはどれも `SCENE.co_exec` で探す（テスト用の差し替え `scene_executor` が設定されていればそれを使う）。

#### 仮想時刻の時計（pasta.shiori.clock）

SSP の仮想時刻は SHIORI のリクエストのヘッダに載らない。SSP によっては（2.9.18）SSP のプロセスの中の OS の時計そのものが仮想時刻になり、`act.req.date` も仮想時刻になるが、そうでない SSP のために `pasta.shiori.clock`（以下 `CLOCK`）が OS の時計とのずれを持つ。どちらの SSP でも Apply・Reset は「今」の飛びになるため、`CLOCK` は飛びも数える。利用者から見た読み取りの手順・返事の扱い・ずれの使われ方は [OnPastaClock](../lua/shiori-events.md#onpastaclock仮想時刻の読み取り) が正である。`CLOCK` は `pasta.shiori.event`・`pasta.shiori.act`・`pasta.shiori.event.second_change`・`pasta.shiori.event.virtual_dispatcher`・`pasta.shiori.event.mouse` から読まれるため、循環参照を避けて `pasta.shiori.event.*`・`pasta.shiori.act`・`pasta.store` を `require` しない。

状態はモジュールのローカル変数 8 つだけである。

| 変数 | 型 | 初期値 | 意味 |
| ---- | -- | ------ | ---- |
| `_offset` | 整数（秒） | `0` | 仮想時刻 − OS の時計。0 は仮想時刻なし |
| `_probe_armed` | 真偽値 | `false` | 仮想時刻の読み取りを予約しているか |
| `_prev_now` | 整数（秒）か `nil` | `nil` | 前の OnSecondChange の `now` |
| `_epoch` | 整数 | `0` | 時刻の飛びの通し番号 |
| `_jump_total` | 整数（秒） | `0` | 飛びの合計（ふだんの 1 秒分を除く） |
| `_resumed` | 真偽値 | `false` | `OnSysResume` の後で、次の 1 回の差を飛びとみなさないか |
| `_suspended` | 真偽値 | `false` | `OnSysSuspend` の後で、次の 1 回の飛びを飛びとみなさないか（飛ばない差では下ろさない） |
| `_suspend_count` | 整数 | `0` | `OnSysSuspend` を見た回数（`X-Pasta-Time` の有無に関わらず数える）。判定には使わず、ディスパッチャが `suspend_count()` で読む |

状態は保存しない。VM と同じ寿命（`load` から `unload` まで）で、次の `load` で初期値から始まる。

`CLOCK.observe(req)` は、`EVENT.fire` が `REG` より前に、すべてのリクエストで呼ぶ（[Lua 側の SHIORI エントリとイベント配送](#lua-側の-shiori-エントリとイベント配送)）。読み取りの予約を返すのは、OnSecondChange の既定ハンドラである。

```text
REG.OnSecondChange（既定。鎖の底）
 1. CALLBACK.sweep                   タイムアウトの応答があればそれ
 2. dispatcher.dispatch(act)         シーンがあればそれ
 3. PLAY_EVENT.reshow(act)           待っている 1 本が消されていれば出し直しの 1 本
 4. is_blocked(act.req.status) なら nil
 5. CLOCK.take_probe(act.req)        予約があれば読み取りのスクリプト
```

```text
observe(req)
 OnPastaClock（読み取りの返事）
   SecurityLevel が external → false（受け取らない）
   それ以外 → 返事を受け取って true（呼び元は 204 を返し、REG へ進まない）
     Reference0〜5 を tonumber で整数に読み、os.time（地方時）で Unix 時刻にする
     act.req.date.unix との差をずれ（_offset）にする
       差の絶対値が 2 秒以下（OFFSET_DEADBAND） → 0
       値が読めない                            → 0 に戻して警告ログ
       ずれが変わった                          → デバッグログ
 OnSysResume  → _resumed を立てる
 OnSysSuspend → _suspended を立て、_suspend_count を 1 増やす
 X-Pasta-Time のあるリクエスト → ここで false（合図も飛びも見ず、返事も無視する）
 OnSecondChange   → watch_jump(now)
 OnMinuteChange   → now % 60 が 2 秒を超え 58 秒未満     → _probe_armed を立てる
 OnHourTimeSignal → now % 3600 が 60 秒を超え 3595 秒未満 → _probe_armed を立てる

watch_jump(now)                    d = now − _prev_now
 d が −2 秒より小さいか 90 秒より大きい（JUMP_BACK・JUMP_FORWARD）
   _resumed か _suspended が立っている → 数えずに _suspended を下ろす（スリープ明けは飛びにしない）
   それ以外 → _epoch を 1 増やし、_jump_total に d − 1 を足す
 飛ばない差で _resumed が立っている → _suspended を下ろす（スリープせずに戻った場合に印を残さない）
 どの場合も最後に _resumed を下ろし、_prev_now を now にする

take_probe(req)
 予約（_probe_armed）が無い・X-Pasta-Time がある → nil
 予約がある → 予約を消して、仮想時刻の読み取りのスクリプトを返す
```

- 合図の許容幅: 毎分の合図は ±2 秒、毎時の合図は遅れを 60 秒・早まりを 5 秒まで許す（トークできるまで待つ遅れを許すため）。幅はローカル定数 `MINUTE_TOLERANCE`・`HOUR_LATE_TOLERANCE`・`HOUR_EARLY_TOLERANCE` である。外れた合図で読み取りを予約する。
- 読み取りのスクリプトは `\![get,property,OnPastaClock,system.year,system.month,system.day,system.hour,system.minute,system.second]\e` である。`take_probe` を呼ぶのは OnSecondChange の既定ハンドラだけで、何も発行せず Status がブロック対象でない回に限る。予約が無い回は何も返さないため、毎秒のバルーンには影響しない。
- 読み出し: `now(req)` は `req.date.unix + _offset`、`date(req)` はずれを足した時刻から `os.date("*t")` で作った新しい日付の表（`act.req.date` と同じ形）を返す。ずれが 0 なら `req.date` をそのまま返し、`act.req.date` は書き換えない。日時変数の転記（`pasta.shiori.act` の `transfer_date_to_var`）は `CLOCK.date` を読む。`offset()` は `_offset` を返す。`X-Pasta-Time` のあるリクエストでは、`now` は `req.date.unix` を、`date` は `req.date` をそのまま返す。
- スリープの合図: SSP 2.9.18 では、`OnSysSuspend` は復帰してから最初の OnSecondChange より前に届き、`OnSysResume` は最初の OnSecondChange より数秒遅れて届くので、両方を見る。`_suspend_count` は判定に使わず、ディスパッチャが `suspend_count()` で読む。
- ずれが変わったとき（読み取りの返事）も、次の OnSecondChange で `now` が飛ぶので `watch_jump` の同じ判定に入る。
- なめらかな時計: `steady(req)` は `now(req) − _jump_total`（`X-Pasta-Time` があれば `req.date.unix`）を返す。おしゃべりの間隔（`check_talk`）、`act:get_property` の期限（シーンを最後に再開した要求 `act._resume_req`、無ければ `act.req` の時刻から数える）と `CALLBACK.sweep` に渡す今（`req.date` が無ければ `os.time()`）、撫での判定の時刻（`pasta.shiori.event.mouse`）はこれで数える。`epoch()` は `_epoch` を返し、ディスパッチャが `seen_epoch` と比べる。飛んでから次の OnSecondChange までの 1 秒足らずの間に始まった期限や撫では、補正前の時計で数える。
- 仮想時刻を使わずに OS の時計を手で 90 秒より進めたか 2 秒より戻したときも、飛びになる（10 時 30 分から 9 時 30 分へ戻すと 10 時に時報が出る。10 時 30 分から 12 時 10 分へ進めると 13 時まで時報が出ず、おしゃべりは残りの間隔を待つ）。
- 見落とし: ずれの変化の秒の端数が毎分の許容幅（±2 秒）に入ると、毎分の合図では気づかない。そのときは仮想の正時の `OnHourTimeSignal` で気づき、決め直しの猶予（70 秒）で時報が数秒遅れて 1 回出る。仮想時刻を戻した（Reset）のを見落とすと、古いずれが最大 1 時間残り、実際の正時の `OnHourTimeSignal` で直る。ずれの変化が 1 時間の倍数に近いと気づけない。

### 応答文字列の出どころ

応答文字列を作る場所は 4 つあり、ヘッダの組が異なる。

| 作る場所 | 応答 | ヘッダ | 使われる場合 |
| -------- | ---- | ------ | ------------ |
| `RES`（Lua） | 200・204・311・312・400・500 | `Charset`・`Sender`・`SecurityLevel` と追加分。500 の理由と、止まるエラーの表記の 200 の理由は `X-Error-Reason` | `EVENT.fire` と `SHIORI.request` のすべての応答 |
| `marshaling::default_204`（Rust） | 204 | `Charset`・`Sender`・`SecurityLevel` | NOTIFY、アクターが居ない、旧来の入口で要求が解けない、GET の応答が来ない、panic、UTF-8 として読めない、`SHIORI.request` が定義されていない |
| `MyError::to_shiori_response`（Rust） | 500 | `Charset`・`X-ERROR-REASON` | ロードの失敗（設置パスが無いときの `load directory not found` を含む）・未ロード・`SHIORI.request` の呼び出しの失敗 |
| `MyError::to_shiori_400_response`（Rust） | 400 | `Charset`・`X-ERROR-REASON` | リクエストの解析の失敗（`X-Pasta-Time` の誤りを含む） |

- `default_204` は Rust で作る唯一の 204 で、バイト列は `RES.no_content()` が既定の `RES.env` で作る応答と同じである。行の終わりは CRLF で、空行で終わる。

  ```text
  SHIORI/3.0 204 No Content
  Charset: UTF-8
  Sender: Pasta
  SecurityLevel: local
  ```

- Rust の 500・400 の理由は `single_line` で 1 行にする。`stack traceback:` の行から後を捨て、残りの行を前後の空白を除いて半角スペースでつなぐ。改行を含まない理由はそのまま使う。

### `@pasta_sakura_script` の登録

VM の構築の途中で、`register_sakura_script_module`（`crates/pasta_lua/src/runtime/module_registry.rs`）が `crate::sakura_script::register` を直接呼び、返った表を `package.loaded["@pasta_sakura_script"]` に置く。`register` には `pasta.toml` の `[talk]`（`TalkConfig`）を渡し、無ければ既定値を使う。

応答のさくらスクリプトは、VM の中で、Lua の殻 `pasta.shiori.sakura_builder` を通して `@pasta_sakura_script`（Rust）が作る（[トーク出力とアピアランス](talk-output.md)）。

### DLL のビルド構成

`crates/pasta_shiori/Cargo.toml` はライブラリ名を `pasta`、`crate-type` を `cdylib` と `rlib` にしている。`cdylib` が Windows では pasta.dll、Linux では `libpasta.so`、macOS では `libpasta.dylib` になり、`rlib` は統合テストが Rust から使うためのものである（`crates/pasta_shiori/src/lib.rs` は `shiori_get_api` と、Windows では `load`・`loadu`・`request`・`unload` を再エクスポートし、テストが出荷シンボルそのものを呼べるようにしている）。

- `crates/pasta_shiori/src/windows.rs` と `crates/pasta_shiori/src/util/hglobal/` は `#[cfg(windows)]` で、Windows 以外のビルドは旧来の入口を持たない。
- `crates/pasta_shiori/src/v3.rs` と `crates/pasta_shiori/src/actor/` は全部の OS でコンパイルする。Linux・macOS の共有ライブラリが書き出すのは `shiori_get_api` だけである。
- 依存のうち Windows だけのものは `windows-sys` で、`[target.'cfg(windows)'.dependencies]` に置く。版 3 の ABI は `shiori4_abi`、旧来の入口の置き場は `arc-swap`、mailbox は `flume` が担う。アクターの実行に OS ごとの実行器は使わない。
- CI（`.github/workflows/build.yml`）は、Windows のほかに Linux・macOS でリリースビルドとワークスペースのテストを回し、3 つの OS で `shiori4-testhost` による版 3 の 1 往復を確かめる。

リリースビルドの設定はルートの [Cargo.toml](https://github.com/ekicyou/pasta/blob/main/Cargo.toml) の `[profile.release]` にあり、ワークスペースの全クレートに効く。pasta.dll の大きさを小さくするための設定である。

設定は `opt-level = "z"`・`lto = true`・`codegen-units = 1`・`panic = "abort"`・`strip = true` である。

`panic = "abort"` のため、リリースビルドでは panic がホストのプロセスごと中止させる。旧来の入口の `catch_unwind` と、版 3 の入口がパニックを `SHIORI_E_PANIC` で返す `shiori4_abi` の捕捉が効くのは、巻き戻すプロファイル（dev・test）だけである。リリースでは、どちらの入口でもパニックでプロセスが終わる。この扱いは変えない。

ルートの `.cargo/config.toml` は、`i686-pc-windows-msvc`・`x86_64-pc-windows-msvc`・`aarch64-pc-windows-msvc` のそれぞれに `-Ctarget-feature=+crt-static` を与え、MSVC の CRT を静的にリンクする（aarch64 の段は、pasta-recipe の arm64 版と、CI での pasta.dll の arm64 のビルドの確かめのため）。pasta.dll は VC++ 再頒布可能パッケージ（`vcruntime140.dll` など）に依存しない。Cargo は `.cargo/config.toml` を作業ディレクトリから上へ探すため、ルートから `cargo build -p pasta_shiori` を実行する CI でも効くよう、クレートの下ではなくルートに置いている。

`crates/pasta_shiori/build.rs` は、`CARGO_PKG_VERSION` などから `VERSIONINFO` の `.rc` を `OUT_DIR` に生成し、`embed_resource::compile_for_cdylib` で pasta.dll にだけ埋め込む。数値のバージョンは「メジャー,マイナー,パッチ,0」で、文字列のバージョンは `CARGO_PKG_VERSION` そのものである。Windows で `rc.exe` が使えず埋め込みに失敗するとビルドを失敗させる（`manifest_required().unwrap()`）。Windows 以外では何もしない。

## 境界の受け渡し

| 境界 | 渡す側 → 受ける側 | 渡すもの | 所有 |
| ---- | ----------------- | -------- | ---- |
| ホスト → pasta.dll（`loadu`・`load`） | ホスト → `load_entry` | 設置パスの HGLOBAL と長さ | 受け取った時点で DLL が所有し、どの経路でも解放する |
| ホスト ↔ pasta.dll（`request`） | ホスト → `request` → ホスト | リクエストの HGLOBAL と長さ（入力）、応答の HGLOBAL と長さ（戻り値と `len`） | 入力は DLL が解放する。応答（`GMEM_FIXED`）はホストが解放する |
| ホスト ↔ 版 3 の入口 | ホスト → `shiori4_abi` → `PastaV3` | 設置パス・要求の UTF-8 の文字列、応答の全文と状態の数 | インスタンスのハンドルはホストが持ち、`unload` で返す。応答はホストの `copy_from_slice` で写す |
| 入口のスレッド → アクタースレッド | `ActorInstance` の `get`・`notify`・後始末 → mailbox | `ActorMsg`（生のリクエスト文字列と `seq`、応答用・完了通知用の送信端）と、join の約束（`()`） | メッセージは move される。VM はアクタースレッドから出ない。mailbox の送信端は `ActorInstance` が、受信端はアクタースレッドが持つ。`ActorInstance` は旧来の入口では `LEGACY` が、版 3 では `PastaV3` が持つ |
| アクタースレッド → 入口のスレッド | 応答用チャネル・起動の報告用チャネル | 応答文字列、ロードの成否（`bool`） | 文字列と `Send` な値だけが渡る |
| `pasta_shiori` → `pasta_lua`（構築） | `PastaShiori::load` → `PastaLoader::load_with_config` | 設置パスと `RuntimeConfig` | `PastaShiori` が `PastaLuaRuntime`・キャッシュした Lua 関数・占有の札を所有する |
| Rust → Lua（リクエスト） | `PastaShiori` → `SHIORI.request` | `parse_request` が作った表 | 表は VM が所有し、ACT の `req` として残る |
| Lua → Rust（応答） | `SHIORI.request` → `PastaShiori` | SHIORI 応答の文字列の全体 | 文字列の複製が Rust に渡る |
| `pasta_lua` のコア → `@pasta_sakura_script` | `register_sakura_script_module` → `sakura_script::register` | VM と `TalkConfig` | 返った表は `package.loaded` に置かれて VM が所有する |

## 不変条件と制約

- VM（`PastaShiori`・`PastaLuaRuntime`）はアクタースレッドで作られ、使われ、破棄される。`PastaShiori` に `unsafe impl Send`・`Sync` は無く、スレッドをまたぐのは `Send` な値と `Send + Sync` な `ActorInstance` だけである。
- インスタンス 1 つにアクタースレッド 1 本・mailbox 1 本・VM 1 つである。mailbox を消費するのはアクタースレッドの同期 `recv()` のループ 1 つだけで、`select!` は使わない。新しい種類のメッセージは、別のチャネルではなく `ActorMsg` の新しい variant として足す。これにより VM への同時アクセスは構造上起こらず、メッセージは投入順に処理される。NOTIFY はすぐ 204 を返すが、その処理が終わるまで後続の GET は処理されない。
- インスタンスの状態は、ほかのインスタンスへ漏れない。プロセスに 1 つ残す状態は [プロセスに 1 つ残す状態](#プロセスに-1-つ残す状態) に挙げたものだけである。
- 生きているインスタンスどうしは、同じゴーストのディレクトリを読まない（[ディレクトリの占有](#ディレクトリの占有)）。
- 旧来の入口の送信の経路（`marshal_request`）は `LEGACY` の `load_full` だけでインスタンスを得て、ロックを取らない。`store`・`swap` するのは起動と終了のときだけである。
- ホストのスレッドを際限なく待たせない。GET の応答待ちと終了の完了待ちはそれぞれ 5 秒で打ち切る。応答を返せない場合はすべて `default_204` を返す。終了の完了待ちの後の join は、ack が届いたとき（または受け口がもう閉じていたとき）だけ行うので止まらない。
- リクエストの処理のエラー（ロードの失敗・未ロード・`SHIORI.request` の失敗）は 500 応答になり、設定にかかわらずバルーンに何も出ない。204 は応答を返せなかった場合だけの安全網である。`SHIORI.request` の `xpcall` の中で止まったエラーは、表記を出す設定で ID が `On` で始まる要求なら表記の 200、それ以外は `RES.err` の 500 になる。NOTIFY ではどちらもホストへ届かず、`default_204` が返る（[止まるエラーの控えと応答](#止まるエラーの控えと応答)）。
- GET が 5 秒を過ぎて 204 を返しても、アクタースレッドの処理は止めない（LuaJIT の実行は途中で止められない）。その処理は最後まで進み、応答は受け取り手が無いため捨てられる。VM の状態はその処理の結果どおりに更新される。
- 入力の HGLOBAL は DLL が必ず解放し、応答の HGLOBAL はホストが解放する。`GlobalAlloc` の失敗は null のまま使わず、null の応答と長さ 0 にする。
- 旧来の入口は `catch_unwind` で、版 3 の入口は `shiori4_abi` の捕捉（`SHIORI_E_PANIC`）で panic をホストへ伝えない。ただし、これが効くのは巻き戻すビルドだけで、リリースでは `panic = "abort"` のためプロセスが終わる。そのため正常な経路では panic を起こさない書き方をする（`crates/pasta_shiori/src/actor/marshaling.rs` の正常経路に `unwrap`・`expect` が無いことをテストが確かめる。リクエストの解析は再帰しない）。
- `DllMain` はどの通知でも何もしない（スレッドを起こさず、待たず、片付けない）。アクタースレッドは `load` を起点に起こす。
- アクタースレッドは走っている間 pasta.dll の参照を 1 つ持つ。そのため `FreeLibrary` で pasta.dll が外れるのは、参照を持つアクタースレッドが 1 つも無いときだけである。参照を返すのは、join した親か、手放されたスレッド自身のどちらか一方だけである。
- 終了処理は何度呼んでも安全である（`unload` の二重呼び出し、置き場の後始末と最後の参照の Drop の重なり）。ack が届けばスレッドを join し、届かなければ手放す。完了の通知は VM の破棄と mailbox の受信側の破棄が済んでから送る。
- ロガーの登録を外すのは、ランタイムを手放す処理（`release_runtime`）の最後である。完了の通知の後に出たログは捨てる。
- FFI 入口の応答のバイト列は変えない。テストが固定している（[ソースの所在](#ソースの所在)）。
- 仮想イベントディスパッチャの状態は保存されず、再読み込みのたびに初めからになる。
- 静的 CRT の設定は、ワークスペースのルートから実行したビルドにだけ効く（ルートの `.cargo/config.toml`）。

## ソースの所在

- `crates/pasta_shiori/src/`
- `crates/pasta_shiori/build.rs`
- `crates/pasta_shiori/Cargo.toml`
- `crates/pasta_lua/pasta_scripts/pasta/shiori/`
- `.cargo/config.toml`

リリースプロファイルはルートの [Cargo.toml](https://github.com/ekicyou/pasta/blob/main/Cargo.toml) にある。テストは `crates/pasta_shiori/tests/`・`crates/pasta_shiori/src/windows_tests.rs`・`crates/pasta_shiori/src/shiori_lifecycle_tests.rs`・`crates/pasta_shiori/src/shiori_request_tests.rs` にある。FFI 入口の応答のバイト列は `crates/pasta_shiori/tests/byte_invariant_test.rs` が固定する。版 3 の GET が旧来の入口と同じバイト列を返すことは `crates/pasta_shiori/tests/shiori4_v3_entry_test.rs` が、2 つのインスタンスが混ざらないことは `crates/pasta_shiori/tests/multi_instance_test.rs` が、後始末の決まり（join・手放し）は `crates/pasta_shiori/tests/actor_instance_test.rs` が、`unload` を呼ばずに `FreeLibrary` で外してもホストが落ちず止まらないことは `crates/pasta_shiori/tests/free_library_test.rs` が、再読み込みを繰り返しても OS のハンドルが増えないことは `crates/pasta_shiori/tests/actor_reload_leak_test.rs` が確かめる。

本文で参照した主なファイルは次のとおりである。旧来の入口は `crates/pasta_shiori/src/windows.rs`、版 3 の入口は `crates/pasta_shiori/src/v3.rs`、芯の型は `crates/pasta_shiori/src/actor/instance.rs`、アクターランタイムは `crates/pasta_shiori/src/actor/`、ディレクトリの占有とログの量の判定は `crates/pasta_lua/src/logging/registry.rs`・`crates/pasta_lua/src/logging/tracing_init.rs`、リクエストの解析は `crates/pasta_shiori/src/lua_request.rs` と `crates/pasta_shiori/src/util/parsers/req_parser.pest`、Lua 側の振り分けは `crates/pasta_lua/pasta_scripts/pasta/shiori/entry.lua`・`crates/pasta_lua/pasta_scripts/pasta/shiori/event/init.lua`、仮想イベントは `crates/pasta_lua/pasta_scripts/pasta/shiori/event/virtual_dispatcher.lua`、1 行ずつの走り方のイベントは `crates/pasta_lua/pasta_scripts/pasta/shiori/event/play.lua`、スロットは `crates/pasta_lua/pasta_scripts/pasta/shiori/event/slot.lua`・`crates/pasta_lua/pasta_scripts/pasta/slot_vars.lua` にある。`@pasta_sakura_script` の登録を呼ぶ側は `crates/pasta_lua/src/runtime/module_registry.rs`・`crates/pasta_lua/src/runtime/factory.rs` である。

## 経緯

- [shiori-entry](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/shiori-entry) — Lua 側の SHIORI エントリ
- [shiori-event-module](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/shiori-event-module) — `EVENT.fire` と `REG` によるイベントの振り分け
- [shiori-res-module](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/shiori-res-module) — 応答文字列を作る `RES`
- [alpha01-shiori-alpha-events](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/alpha01-shiori-alpha-events) — 主要イベントのハンドラの登録
- [alpha02-virtual-event-dispatcher](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/alpha02-virtual-event-dispatcher) — 仮想イベントディスパッチャ
- [onhour-fallback-chain](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/onhour-fallback-chain) — OnHour のシーン候補の順
- [onhour-date-var-transfer](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/onhour-date-var-transfer) — OnHour での日時変数の転記
- [suppress-ontalk-on-choosing](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/suppress-ontalk-on-choosing)・[ontalk-block-condition](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/ontalk-block-condition) — Status による仮想イベントの抑止
- [talk-frequency-persistence](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/talk-frequency-persistence) — トーク頻度の `pasta.save` への保存と読み直し
- [choice-definition-dsl](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/choice-definition-dsl) — OnChoiceSelectEx の既定ハンドラ
- [shiori-async-talk](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/shiori-async-talk) — 非同期トーク（`get_property` のコールバック）
- [audit-pasta-shiori](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/audit-pasta-shiori) — FFI 境界の安全性の点検（HGLOBAL の解放・確保の失敗・反復の解析）
- [pasta-actor-feasibility](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/pasta-actor-feasibility)・[pasta-actor-runtime](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/pasta-actor-runtime) — アクターランタイム
- [lua-require-robustness](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/lua-require-robustness) — `loadu`、処理のエラーを 500 応答で返す契約
- [pasta-toml-logging-consistency](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/pasta-toml-logging-consistency) — ランタイムの解放を `release_runtime` にまとめ、ロガーの登録解除を最後にする
- [touch-poke-shortcuts](https://github.com/ekicyou/pasta/tree/main/.kiro/specs/completed/touch-poke-shortcuts) — OnMouseDoubleClick・OnMouseMove の既定ハンドラと、既定ハンドラを上書きしない登録（`REG.X = REG.X or …`）

---

> 【お辞儀】呼ばれたら応える――ただそれだけのことに、これほどの備えを欠かさない SHIORI 層には、頭が下がりますわ。次は、応答の中身、トーク出力とアピアランスへ参りましょう。

> 【アンソニー】NOTIFY にはすぐ 204 を返しても、片付くまで次の GET はお待たせする――律儀さも筋金入りでございます。
