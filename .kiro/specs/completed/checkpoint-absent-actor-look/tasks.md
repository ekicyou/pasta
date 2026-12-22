# Implementation Plan

テストの番号は design.md の Testing Strategy の表の番号を指す。`shiori/event/play.lua`・`play_event_test.lua`・`slot_event_test.lua` と Rust の組み立て（`appearance.rs`・`builder.rs`）は触らない。

- [x] 1. 控えへ戻る時に、並びに居ないアクターの外見の記録を戻す
- [x] 1.1 スロット読込で、控えの並びに居ないアクターの表情と着せ替えの記録を控えの値へ戻す
  - コードを変える前に、テスト 3 で比べる 1 本目の全文を今のコードで取り、期待する字としてテストに書く
  - テスト 1〜4 と 6 を書き、直す前のコードで 1〜4 が失敗し、6 が成功することを確かめる
  - 画面のトークンを積む処理を、中身を変えずに内側の関数へ分ける。並びに居ないアクターの記録を戻す処理を足し、読込では 1 本目の組み立ての後、1 本目を返す前に呼ぶ。読込は公開の入口（`push_screen`）を通さず、分けた内側の関数を直に呼ぶ
  - 控えに記録の無いアクターは記録の無い状態にする。控えの表は写してから入れ、控えそのものを後の観測で変えない
  - 組み立ての後に呼ぶ理由と、続けて話している印を消す理由を、コメントに 1 行ずつ書く
  - この時点では、演劇再開の動作は変えない
  - 完了の状態: テスト 1〜4 と 6 が成功し、`checkpoint_test.lua` の今のテストも、期待する字を変えずにすべて成功する
  - _Boundary: pasta/checkpoint.lua_
  - _Dispatch: standard — 新しい処理と、呼ぶ順を守るテストを書く_
  - _Requirements: 1.1, 1.3, 1.4, 1.6, 1.7, 1.8, 2.1, 2.4, 2.5, 2.7, 3.4_

- [x] 1.2 控えの在る演劇再開で、同じ記録を出し直す 1 本の組み立ての前に戻す
  - コードを変える前に、テスト 5 で比べる「さくら」の部分の字を今のコードで取り、期待する字としてテストに書く
  - テスト 5 を書き、直す前のコードで失敗することを確かめる
  - 演劇再開が呼ぶ公開の入口で、画面のトークンを積んだ後に、1.1 で足した処理を呼ぶ。スロット読込の呼ぶ順は 1.1 のまま変えない
  - 完了の状態: テスト 5 と `checkpoint_test.lua` の今のテストがすべて成功し、控えの無い演劇再開を含む `play_event_test.lua` の今のテストが、変更なしですべて成功する
  - _Boundary: pasta/checkpoint.lua_
  - _Dispatch: mechanical — 呼ぶ場所とテストの中身を設計が決めている_
  - _Requirements: 1.2, 2.2, 2.3, 2.4, 2.6, 3.4_

- [x] 2. 保存して起動し直した後の読込を、結合テストで確かめる
  - テスト 7 を `novel_checkpoint_e2e_test.rs` に足す。演劇の 2 行目で保存し、起動し直して読み込み、3 行目で並びに居なかったアクターが話す
  - `checkpoint.lua` を 1.1 の前の版へ一時的に戻してテスト 7 が失敗することを確かめ、今の版へ戻して成功することを確かめる
  - 完了の状態: 3 行目が保存の時点の表情と着せ替えの復旧のタグで始まることをテスト 7 が確かめ、`novel_checkpoint_e2e_test` がすべて成功する。`checkpoint.lua` に差分は残っていない
  - _Boundary: novel_checkpoint_e2e_test.rs_（`checkpoint.lua` は失敗を確かめる間だけ戻す）
  - _Depends: 1.1_
  - _Dispatch: mechanical — 今の結合テストの形に合わせ、場面と期待を設計が決めている_
  - _Requirements: 1.5, 2.1, 2.8, 3.4_

- [x] 3. (P) マニュアルの 3 ページを直した後の動作に合わせ、スキルの references を作り直す
  - design.md の「マニュアル」の表のとおりに、`call-jump.md` の 2 つの節、`actor-dictionary.md` の「記録の寿命」、`talk-output.md` の「戻り方」と「戻る時の画面」を直す
  - スキルの references は `node book/tools/gen-skill-refs.mjs` で作り直し、手で直さない
  - 完了の状態: 表の 5 か所に書く内容が入り、`gen-skill-refs.mjs --check`・`link-check.mjs`・`novel-check.mjs` がすべて成功する
  - _Boundary: book/src, .claude/skills/pasta-ghost-authoring/references_
  - _Dispatch: mechanical — 書く内容を設計の表が決めている_
  - _Requirements: 3.1, 3.2, 3.3, 3.6, 3.7_

- [x] 4. x64 と x86 の両方で全体を確かめる
  - `cargo test -p pasta_lua` を、x64 と `--target i686-pc-windows-msvc` の両方で走らせる。前に環境変数 `NoDefaultCurrentDirectoryInExePath` を外す
  - `cargo fmt --all -- --check`、clippy、変えた Lua ファイルの luacheck を走らせる
  - 触らないと決めたファイルに差分が無いことを確かめる
  - 完了の状態: 両方のテストと 3 つの検査が失敗 0 件で終わり、変わったファイルが design.md の File Structure Plan の一覧に収まっている
  - _Depends: 1.2, 2, 3_
  - _Dispatch: mechanical — 決まったコマンドを走らせて結果を読む_
  - _Requirements: 2.6, 3.5_

## Implementation Notes

- 完了時の棚卸: その場で解決 0 件、申し送り 2 件（`novel-backlog-rollback`・`actor-enter-contract`）、起票 0 件。
- 1 本目に入る台詞の中で着けたパーツが画面に残ることは、議論の決定 3 で許した動作なので、起票しない。
- Internals Sync Gate: `talk-output.md` は更新した。`execution-model.md` は、控えの戻り方を `talk-output.md` に任せていて、実行の流れは変わらないので、更新しない。
