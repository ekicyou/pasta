# Brief: parallel-mark-close

2026-12-23 の discovery で起票した。areka の spec `parallel-visual-script` の要件が確定したことを受けた、パラレルの印の不具合の直しである。areka の着地を待たない小さい修正として起票することは、開発者が承認した。

## Problem

- **作者**: 単語の中に `\![parallel,1]` を書くと、区間は単語の終わりまでと決まっている（`.kiro/steering/novel-terms.md`）。ところがトークの走り方では、話者が替わる所と 1 本の終わりで区間が閉じない。areka がパラレルを受けるようになると、閉じない区間は 1 本の終わりまで続き、後ろの台詞の字と `\-` が読み捨てられる。`\-` が読み捨てられると、メニューの「終わる」などから呼んだ別れのシーンで、ゴーストが終了しない。
- **SSP の利用者**: 取り決めの章は「ベースウェアが areka でなければ `\![parallel…]` を出さない」と決めている。トークの走り方では、SSP へも印が出る。SSP は印を読み飛ばすので見た目は崩れないが、strict の検査では印 1 つにつき記録が 1 件残る（areka のセッションの測り）。
- **演劇を作る作者**: 演劇で 1 行を待っている間に、イベントのシーンが先頭に `\![parallel]` の在る 1 本を返すと、待っていた演劇が先へ進めなくなる。

## Current State

2026-12-23 に main `88d587f8` で、使い捨ての試験（コミットしていない）で確かめた。

### 件 1: 区間の印

トークの走り方の出力。ベースウェアが areka でも SSP でも同じである。

| 書いた物 | 出る 1 本 |
| -------- | --------- |
| 印の単語の後に、同じアクターの台詞 | `\p[0]\![parallel,1]\s[3]\_w[300]\![parallel,0]わっ\e`（閉じる） |
| 印の単語の後に、別のアクターの台詞 | `\p[0]\![parallel,1]\s[3]\_w[300]\p[1]わっ\e`（閉じない） |
| 1 本の最後が印の単語 | `\p[0]わっ\![parallel,1]\s[3]\_w[300]\e`（閉じない） |
| 印の単語の後に `＞ゴースト終了` | `\p[0]またね。\_w[950]\![parallel,1]\s[3]\_w[300]\-\e`（閉じない。`\-` が区間に入る） |

- 閉じる印を足す `close_parallel`（`crates/pasta_lua/src/sakura_script/grouping.rs`）は、同じアクターの台詞をつなぐ `Pending::join` からだけ呼ばれる。つなぐ台詞が無いまま書き出す道（`Group::flush` と `Pending::into_table`）では呼ばれない。
- 印を消す `frame_tokens`（`crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua`）は、走り方だけを見て、ベースウェアを見ない。演劇と設定では areka へも印を消し、トークでは SSP へも印を残す。
- 印を消す `FRAME.strip_parallel`（`pasta/play_frame.lua`）は、`talk` と `sakura_script` のトークンの `\![parallel,1]`・`\![parallel,0]` だけを消す。`raw_script` のトークンと、引数の無い `\![parallel]` は残る。
- ト書き `！parallel` は、areka でない時は出ない（`cue_render.rs`）。

### 件 2: 演劇の間に返す、先頭に `\![parallel]` の在る 1 本

演劇の 1 行目を待っている間に、演劇のシーンを `OnMouseEnter` で走らせた。1 行目の末尾は `\x\![raise,OnPlayNext,1]` である。

| シーンの書き方 | 返る 1 本 | 1 行目の続き |
| -------------- | --------- | ------------ |
| `act:raw_script("\\![parallel]\\s[3]")` だけ | `\![parallel]\s[3]\e` | 残る。ID 1 の `OnPlayNext` で 2 行目が返る |
| `！parallel` の後に `さくら：\s[3]`（areka） | `\![parallel]\p[0]\s[3]\x\![raise,OnPlayNext,2]\e` | **消える** |
| `act:raw_script("\\![parallel]")` の後に `さくら：\s[3]` | 同じ（SSP でも印が残る） | **消える** |

- 「消える」の 2 つでは、待ちの ID が 2 に替わり、待っていた続き（`STORE.co_scene`）が捨てられる。ID 1 の `OnPlayNext` にも、出し直した後のクリックにも 204 を返す。
- 取り決めの補足で、ベースウェアは先頭に `\![parallel]` の在る 1 本で主の流れを替えず、`\x` と `\![raise,…]` を読み捨てる。だから areka の画面には 1 行目が残り、押しても先へ進まない見込みである（areka の実装はまだ無いので、実機では確かめられない）。
- 印の無い 1 本を返して演劇が置き換わるのは、今の決まりどおりの動きである。直す対象ではない。

## Desired Outcome

- 区間の開く印を出す 1 本では、印を書いた単語の終わりに必ず閉じる印が在る。話者の変わり目でも 1 本の終わりでも同じである。
- areka でないベースウェアへ返す 1 本に、`\![parallel…]` が出ない。
- 演劇の間に先頭に `\![parallel]` の在る 1 本を返しても、待っていた演劇が残り、押せば次の行へ進む。その 1 本の末尾に `\x` と `\![raise,OnPlayNext,…]` が付かない。

例（トークの走り方。`＠びくっ` の値は `「\![parallel,1]\s[3]\_w[300]」`）:

```pasta
さくら：＠びくっ
うにゅう：わっ
```

- areka へ: `\p[0]\![parallel,1]\s[3]\_w[300]\![parallel,0]\p[1]わっ\e`
- SSP へ: `\p[0]\s[3]\_w[300]\p[1]わっ\e`

印の単語の後に `＞ゴースト終了` を書いた時も、`\-` の前で閉じる。

- areka へ: `\p[0]またね。\_w[950]\![parallel,1]\s[3]\_w[300]\![parallel,0]\-\e`

## Approach

決めたこと:

- areka の着地を待たない、独立の小さい修正にする（開発者の承認）。
- 着地の順: areka のパラレルが入る版を出す前に、この直しを入れた pasta を出し、areka に同梱のゴーストの `pasta.dll` もその版へ更新する（開発者の承認）。
- 区間は話者の変わり目と 1 本の終わりで必ず閉じ、areka でないベースウェアへは印を出さない。

提案（未決。要件と設計で決める）:

- 件 1 の閉じる印は、`grouping.rs` の台詞を書き出す所で足す。`join` と書き出す所の両方が `close_parallel` を通るので、話者の変わり目・ト書きの前・1 本の終わりを 1 か所で受けられる。
- 件 1 の印を消す所は、`frame_tokens` で `pasta.baseware` の `is_areka()` を見る。枠の無い組み立てでも消す。ベースウェアの名前が分からない時は、areka でないとして消す。
- 件 2 は、先頭に `\![parallel]` の在る 1 本を `PLAY` の枠の外に置く（末尾を付けない・待ちを替えない・続きを捨てない）。areka でない時は印が消えて普通の 1 本になるので、今の動きのままにする。

## Scope

- **In**: 上の件 1 と件 2 の直し、赤くなることを先に確かめる再現テスト、マニュアルの食い違う所の直し（`book/src/internals/talk-output.md`・`book/src/grammar/block-structure.md`・`book/src/novel/dialogue.md` のうち要る所）、スキルの references の再生成。
- **Out**: 演劇と設定の走り方で、areka へ区間の印を出すこと（`novel-areka-output`）。拾わなかったクリックへ進める命令の 1 本を返すこと（`novel-areka-output`）。印の綴りと区間の長さの決まり。取り決めの章（補足は書き終えた）。

## Boundary Candidates

- 閉じる印（Rust の話者のまとめ）。
- ベースウェアに合わせて印を消す所（Lua の組み立ての入口）。
- 演劇の待ちと、先頭に `\![parallel]` の在る 1 本の扱い（`pasta/play.lua`・`pasta/play_frame.lua`）。

## Out of Boundary

- areka の側の読み方。
- 印の無い 1 本が演劇を置き換える、今の動き。

## Upstream / Downstream

- **Upstream**: なし（`novel-talk-flow`・`appearance-in-rust`・`scene-anchor-link` は入った）。
- **Downstream**: areka の `parallel-visual-script` が入る版（上の「着地の順」）。`novel-areka-output`（区間の印の対と、進める命令の 1 本を areka へ出す時の土台になる）。

## Existing Spec Touchpoints

- **Extends**: `novel-talk-flow`（パラレルの印）・`hello-novel-sample`（`join` で閉じる直し）。どちらも完了している。
- **Adjacent**: `sakura-script-file-split`（`grouping.rs` を触りうる。同じウェーブに置かない）、`novel-areka-output`（`play_frame.lua` の形の差し替え）。

## Constraints

- 取り決めの章の「パラレル」と「SSP と areka への出し分け」に合わせる。
- `\\` の後ろの `![parallel,1]` は字で、印に数えない（今の `close_parallel` と `find_mark` の決まりを保つ）。
- 台詞の継ぎ目の位置（`seams`）とリンクの字が、閉じる印のぶんでずれないこと。
- 印を書いていない辞書の出力は、1 バイトも変えない。
- 実機での確かめは、SSP（印が出ないこと）だけができる。areka の確かめは `parallel-visual-script` の着地の後になる。

## 測定（2026-12-23・main `88d587f8`）

- **触るファイル**: `crates/pasta_lua/src/sakura_script/grouping.rs`、`crates/pasta_lua/pasta_scripts/pasta/shiori/act.lua`・`pasta/play_frame.lua`・`pasta/play.lua`、テスト（`grouping.rs` のテスト・`tests/lua_specs/play_frame_test.lua`・`play_event_test.lua`）、上のマニュアル。
- **規模**: 4〜6 タスク。
- **種別**: バグ（取り決めと違う出力・演劇が止まる）。
- **版**: 未定。棚卸で決める。areka のパラレルが入る版より先に出す。
- **要件定義のモデル**: Opus。直す所が決まっていて、後の spec が土台にする新しい約束を作らない。
- **要件で決めること**:
  1. アクターの行に直に書いたさくらスクリプト（`sakura_script` のトークン）の開く印を、どこで閉じるか。区間は「単語の終わりまで」と決めてあり、行に直に書いた時の決まりは無い。推奨: そのアクター行の終わり。
  2. `act:raw_script` に書いた印を、areka でない時に消すか。マニュアルは「変換しないさくらスクリプト」と書いている。推奨: 消す（取り決めの「出さない」に例外を作らない）。
  3. 件 2 で、先頭に `\![parallel]` の在る 1 本を返したシーンが、その後ろに続きを持つ時（2 行目が在る・`yield`）の扱い。推奨: 1 本目だけを返し、残りは捨てて警告を記録する。
  4. 設定の走り方でも件 2 と同じに扱うか。推奨: 同じにする。
