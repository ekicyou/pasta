# 設計の検証: appearance-in-rust（組み立て本体を足した設計）

- 対象: `design.md`（`e4380266`）・`requirements.md`（2026-12-18 の範囲の広げ直しの後）・`research.md`（10 節と「計測」）
- 照らしたコード: `pasta/shiori/sakura_builder.lua`（`require` の並びと、Lua の関数を呼ぶ所）・`cue_render.lua`、`pasta/act.lua`（`is_speaker_token`・`actor_proxy`）・`pasta/actor.lua`（`ACTOR_IMPL`・`PROXY_IMPL` のメタテーブル）・`pasta/cue_state.lua`（`get`・`volume`）・`pasta/failure.lua`（`enabled`・`notation`・`is_unregistered_actor`）、`scriptlibs/lua_test/mocks.lua`、`tests/common/mod.rs`・`tests/shiori/event_handler_test.rs` のスタブ、`tests/lua_specs/act_call_restore_test.lua`・`shell_contract_test.lua`・`tag_test.lua`、`tests/sakura_build_speed_test.rs`、`tests/fixtures/legacy_shell/`
- 計測は走らせていない（依頼の範囲の外）。時間の判断は `research.md` 10.1 の数字による。

## 設計の検証のまとめ

組み立て 1 回を `_internal.build` の 1 回にまとめ、組み立ての後に Lua が読む表を `raw_get`・`raw_set` でその場で書き換える作りは、要件 12〜18 に沿っている。旧版の Lua を基準にした照合も手厚い。ただし、(1) テストの替え玉の `talk_to_script` を Rust から呼ぶ道が、開発者の必須条件（組み立ての途中で Lua を呼ばない）の外にあり、本番でも入りうる。さらに、この道でも動かないテストが 1 本ある。(2) x86 の 2 倍は、見込みの半分を占める部分の手当てを最後の手に回していて、届くかが S19 の後まで分からない。(3) 台詞の変換を速くする段の出力の守りが、トークンの並びだけにとどまる。どれも作りを大きく変えずに直せるが、(1) と (2) は直してからタスクに進むべきなので、判定は NO-GO とする。

## 重大な問題

### 重大 1: 替え玉の道は設計で消す。今の形では本番でも入り、`act_call_restore_test.lua` も通らない

- **問題**: 「替え玉の道」は、`SAKURA_SCRIPT.talk_to_script` が `_internal.talk_to_script` と同じ関数でなければ、Rust の組み立てから台詞のたびにその関数を呼ぶ。見分け方が関数の同一性なので、本番で作者が `require("@pasta_sakura_script").talk_to_script` を包み直しただけでも、組み立ての途中で Lua を呼ぶ遅い道へ黙って入る。18.3 の例外は作者の `CUE.define_format` の関数だけで、この道は当たらない。設計は採らなかった案を「スタブを使うテストの期待を書き直す（1.6 に反する）」と書くが、1.6 は `tests/common/mod.rs`・`event_handler_test.rs` のスタブを直すことを、期待を変えることに当たらないと明記している。期待を変えずにスタブの作りだけを替える案は検討されていない。また、`act_call_restore_test.lua` の `with_wait_builder`（290 行）は `_internal` の無い `{ talk_to_script = … }` を入れてから `sakura_builder` を読み直す。新しい殻は読み込みの時に `_internal or error(...)` で止まるので、この 2 本のテストは落ちる。設計の変更するファイルの一覧にも「Out of Boundary（スタブは直さずに動く）」にも、このテストが無い。
- **影響**: 開発者の必須条件（「lua とのやり取りが発生せず、丸ごと rust 化」）を、本番で破りうる道が残る。E2E（`tests/common/mod.rs` を使う 7 本）は本番と違うこの道を通るので、本番の道（`talk::convert` を組み立ての中で呼ぶ所）を E2E で確かめられない。1.6 の「Lua のテストを期待を変えずに通す」を、S19 の時点で満たせない。
- **提案**: 替え玉の道を消し、次の形にする。
  1. Rust に、テキストをそのまま返す台詞の変換 `_internal.talk_passthrough`（Rust の関数。`text or ""` と同じ振る舞い・列の状態を変えない）を足す。`tests/common/mod.rs`・`event_handler_test.rs` のスタブと、`mocks.lua` の `make_sakura_script` の `talk_to_script` をこの関数にする（本物の `_internal` が無い素の Lua では今の Lua の関数のまま）。期待は変わらない。
  2. 殻は `talk_to_script` がこの関数と同じときだけ `env.passthrough = true` を渡し、Rust はその中で変換を飛ばす。Lua の関数は呼ばない。それ以外の関数に替わっていても、組み立ては本物の変換を使う（実行中の差し替えは約束しない、という Boundary Context の扱いに揃える）。`env.talk` の欄と、Rust から台詞の変換を呼び返す道は作らない。
  3. `act_call_restore_test.lua` の 2 本（ウェイトを入れる替え玉で、失敗の表記が台詞の変換を通らないことを確かめる）は、同じ入力と同じ期待のまま `builder.rs` の単体テストへ移す。テストのときだけ、台詞の変換を差し替えられる口（`#[cfg(test)]` の関数の引数）を Rust に持つ。
  4. `shell_contract_test.lua` の「作者が渡した替え玉」（186 行）の期待を、上の 2 の振る舞いで書く。
  5. Open Questions の 1 を、この形に書き直す。どうしても Lua の替え玉を呼ぶ道を残すなら、本番で入らないことを作りで保証する（`#[cfg(test)]` か、`register` の引数で明示したときだけ有効）うえで、18.3 の例外を足すことを開発者に議題として出す。
- **要件**: 18.2, 18.3, 1.6, 1.8, 13.8
- **根拠**: design.md「Architecture Integration」の 3 つ目の箇条、「LuaShells・BuildEnv」の `talk` の行、「替え玉の道」、「Out of Boundary」の最後の箇条、「Open Questions / Risks」の 1

### 重大 2: x86 の 2 倍は、見込みの最大の部分を最後の手当てに回していて、確かめるのが遅い

- **問題**: 見込みの表（x86）では、見た目の記録・復旧・装いが 45〜65 µs で、合計 96〜116 µs の半分を占め、目標（同じ込み具合で約 111 µs）の境目にある。この部分は Lua の表を mlua の `raw_get`・`raw_set` で読み書きする層で、`research.md` 10.1 の数字（3 つの部品を移して x86 で 47 µs 遅くなり、行き来は 20 µs だけ）からは、LuaJIT が JIT で回していた同じ計算より Rust の側が遅いと読める。開発者の最初の問い（LuaJIT の JIT がかなり速いのか）の答えもここにある。それなのに「2 倍に届かせる手」の 1〜5 はこの部分を減らさず、減らす手（L1 の名前の作り置き・L2 の装いの構造体・L3 の早い戻り・L5 のスポットの記録の写し）は S20 の手当てに回っている。S13 の後の確かめ（x86 185 µs）は台詞の変換しか見ないので、この部分が縮まないことは S19 の後まで分からない。さらに、`observe`・`through` は、ウェイトを入れた後の出力を `\` ごとに正規表現で読み直すので、`\_w[…]` が増えるほど遅くなる。見込みにこの数え方は入っていない。
- **影響**: S20 で L5 まで入れて届かないと、9.8 により spec を完了にできない。そのとき、作りの土台（表を生のまま読み書きする案 A）を最後の段で組み替えることになり、照合と段の戻しやすさの利点が薄れる。
- **提案**:
  1. S11 か S13 に、見た目の記録・復旧・装いだけを Rust から計測の入力の引数で呼んで測る小さな計測（記録だけ・`research.md` に書く）を足し、この部分が x86 で何 µs かを S18 の前に確かめる。
  2. 出力を変えない L1（よく引くキーを登録の時に Lua の文字列として作り置く）・L2（装いの状態を組み立ての間は Rust の構造体で持つ）・L3（見た目に関わるタグが無ければ `observe` を呼ばない）を、手当てでなく S18 の作りに入れる。
  3. 組み立ての中では、`observe`・`through` に出力を読み直させず、台詞の変換が切り出した単位（タグの名前と位置）を渡す形を S18 で採る。少なくとも、ウェイトのタグ（`\_w`・`\w`）を正規表現に通さず飛ばす早道を `tag.rs` に置く。
  4. 1 の数字で 45 µs を大きく超えるなら、L5（スポットの記録を組み立ての間は Rust に持ち、終わりに書き戻す）を S18 の作りに入れるかを、S18 の前に開発者に諮る。S13 の後の確かめの数字（x64 135 µs・x86 185 µs）に、この部分の数字を並べて知らせる。
- **要件**: 9.6, 9.8, 18.2
- **根拠**: design.md「Performance & Scalability」の「測った内訳」「2 倍に届かせる手」・見込みの表・「足りないときの手当て」、「Migration Strategy」の S13・S20 の行と直後の 1 つ目の箇条

### 重大 3: 台詞の変換を速くする段（S13）の出力を、まるごとの写しで守っていない

- **問題**: 旧版との照合は、旧版も今の `talk_to_script` を呼ぶので、台詞の変換の違いを見つけられない（設計も認めている）。その守りとして置くのは、トークナイザのトークンの並びの写し（`tokenizer_reference_test.rs`）と、`budoux` の無いときの列の送りを `break_lines_impl` に空の規則を渡した結果と比べることだけである。S13 はウェイトの挿入（`insert_waits` を `String` に書く形に変える）、改行（`budoux` の無いアクターの新しい道）、アクターの設定の読み方も変え、S14 は `Token::shows_text` と `column_move` の中身を `tag.rs` へ移す。これらの組み合わせ（ウェイトの値・`budoux`・行末の並び・列の状態の受け渡し・`no_wait`）の出力のバイト列を、移す前の値と比べる物が無い。今の `tests/sakura_script/*.rs` は決まった入力しか見ない。
- **影響**: 1.1 の「1 バイトも違わない」の破れが、S13〜S14 で入っても照合では見つからない。S22 で照合を外した後は、見つける手が無くなる。
- **提案**: S11 で、移す前の `talk_to_script` の出力をまるごと写した表を作る。決まった種の乱数で作った台詞（`tokenizer_reference_test.rs` と同じ字の種類）と、アクターの設定（`script_wait_*`・`budoux`・`budoux_newlines`・`budoux_jump` のあり・なし）、列の状態の入力、行末の並び、`no_wait` を組み合わせ、出力の文字列と、書き戻された列の状態を `tests/fixtures/` に保存する（数百件）。`talk_reference_test.rs` で、S12・S13・S14・S18・S20 の各段とその後もずっと同じであることを確かめる。S22 でも外さない（台詞の変換は後の spec でも出力を変えない）。S13 は 3 つの変更（トークナイザ・ウェイトの挿入・改行）を別々のコミットにし、違いが出たときに段で見分けられるようにする。
- **要件**: 1.1, 8.2, 12.5, 15.3, 17.5
- **根拠**: design.md「TalkCore」の「速くする変更」と最後の箇条、「LegacyCompare」の「読み込み」の箇条の最後の文、「Migration Strategy」の S11・S13・S14・S22 の行

## そのほかの指摘（重大でない）

1. **警告を戻り値で返し、殻が後で出す道**: 組み立ての Rust の呼び出しが返った後に Lua が `warn` を呼ぶので、18.2（組み立ての途中）には当たらない。受け入れてよい。ただし Lua の版は `log` を読み込みの時に掴み、新しい殻は呼んだ時点で引く。テストが `@pasta_log` を入れ替えて組み立てを読み直さない場合だけ出る先が変わるので、`finish` の説明に 1 行書く。作者の描画の関数が組み立ての途中でログを出すと、警告との前後が Lua の版と入れ替わる。これも 1 行書く。
2. **`refresh` の Lua の呼び出し**: 組み立ての前なので 18.2 に当たらず、受け入れてよい。ただ毎回 `CUE_STATE.volume` 2 回・`BASEWARE.is_areka`・`FAILURE.enabled`（`pasta.config` を引く）を呼ぶ。x86 の予算が厳しいので、`pasta.save` の表と予約名を渡して Rust が `raw_get` と範囲の確かめを行う形も比べて、速い方を S18 で選ぶ。
3. **アクターを `Table::get` で読む**: pasta のアクターの `__index` は表なので、今は Lua の関数を呼ばない。作りで保証するため、`raw_get` で引き、無ければメタテーブルの `__index` が表のときだけたどる（関数ならたどらずに値なしとする）関数にする。本番で 18.2 を破る道が、作者がメタテーブルを付け替えたときにも生まれない。
4. **Lua を呼ばないことのテスト（NoLuaCallProbe）**: C でない関数だけを数えるので、Rust が誤って Lua の組み込み関数（`string.format` など）を呼んでも数えない。`builder.rs`・`cue_render.rs`・`grouping.rs`・`talk.rs` の中で `Function::call`・`call_function` を使う所が作者の描画の関数の 1 か所だけであることを、ソースを読む小さなテストで確かめる。
5. **失敗の表記の文言が 2 か所になる**: `【対象のアクターが割り当てに無い：…】` を Rust に写すと、`failure.lua` の `FAILURE.LABEL` と `FAILURE.format` が変わったときに Rust が追従しない。ラベルの文字列を `env` で渡すか、`failure_sites_test.lua` が Rust の出力も見ていることを確かめて、ずれたら落ちるようにする。
6. **段の戻しやすさ**: どの段も 1 コミットで、本番の道を替える段（S15 の `group`・S17 の `cue_render` の殻・S19 の `sakura_builder` の殻）が別々なので、`git revert` 1 回で戻せる。S19 は殻への切り替え・Lua のテストの削除・照合の 2 本目・NoLuaCallProbe・`conformance_test.rs` の整理を 1 コミットに入れる。切り替えとテストの削除は同時でないと落ちるので 1 コミットでよいが、照合の 2 本目と NoLuaCallProbe は S19 の前の別のコミットにできる（`_internal.build` を直接呼ぶ形なら S18 の後に置ける）。
7. **`pairs` の順と表の同一性**: 照合は表の中身を比べるので、Rust が中の表を作り直したか（3.1）は見つけない。`builder.rs` の単体テストの「同じ表であること」を、スポットの表・記録の表に加えて `spots[n]`・`spots[n].binds`・`pending` にも当てる。
8. **文書**: 日本語は用語が揃っていて読める。「Open Questions / Risks」の 1 の「採らなかった案」の書き方は、1.6 の例外を見落とした理由づけになっているので、重大 1 の直しで書き直す。

## 設計の強み

1. **組み立ての後に Lua が読む表を、その場で生のまま読み書きする**: スポットの表・見た目の記録の表・cue の文脈を Rust の構造体へ読み直さず、Lua の局所関数を 1 対 1 で写すので、表の同一性・`false` と値なし・数のキーが作りの上で残る。作者の描画の関数のエラーを `pcall` で値のまま受けて殻が投げ直す作りも、文字列でないエラーの値を守る。
2. **旧版を凍結した照合を 2 通り走らせる**: 作った入力 2,000 本に加え、全部の Lua のテストが呼ぶ組み立てを旧版と比べ、比べた回数が 1,000 を超えることまで確かめる。出力だけでなく、スポット・記録・cue の文脈・列の状態・警告・エラーの有無を比べるので、組み立て本体の 1 バイトの違いは高い確率で見つかる（台詞の変換の中は重大 3 で補う）。

## 最終の判定

- **判定**: NO-GO
- **理由**: 重大 1 は開発者の必須条件（組み立ての途中で Lua を呼ばない）を本番で破りうる道と、S19 で落ちるテストを残す。重大 2 は合否の条件（x86 で 90 µs 以下）に届く見込みが境目のまま、確かめが最後の段まで遅れる。どちらも作りの土台を変えずに直せる。
- **次の手順**:
  1. design.md を直す。替え玉の道を消して `talk_passthrough` と `act_call_restore_test.lua` の 2 本の移し先を書く（重大 1）。見た目の記録・装いの計測を S11〜S13 に足し、L1〜L3 と単位を渡す形を S18 の作りに入れる（重大 2）。台詞の変換のまるごとの写しを S11 に足し、S13 を 3 つのコミットに分ける（重大 3）。
  2. 直した後に `/kiro-validate-design appearance-in-rust` で確かめ直し、設計のディスカッションで、重大 2 の 4（L5 を最初から入れるか）を議題にする。
  3. その後 `/kiro-spec-tasks appearance-in-rust` でタスクを作り直す（今の `tasks.md` は 3 つの部品の範囲のまま）。

## 検証の指摘への対応（2026-12-18）

開発者の一括承認の下で、指摘を全部 `design.md`・`research.md`（10.9）・`tasks.md` に取り込んだ。確かめ直しの検証は走らせていない。

| 指摘 | 対応 | design.md の場所 |
|------|------|------------------|
| 重大 1（替え玉の道） | 道を消した。Rust の素通しの変換 `_internal.talk_passthrough` を足し、テストの準備 2 か所と `mocks.lua` の入れ替え先にする。殻はその関数との同一性だけを見て `env.passthrough` を渡す。`act_call_restore_test.lua` の 2 本は `builder.rs` の単体テストへ移す。Rust が Lua の関数を呼ぶ所は作者の描画の関数の 1 か所だけ | TalkCore「素通しの変換」、BuildCore「テストのための変換の差し替え口」、Open Questions の 1 |
| 重大 2（x86 の 2 倍） | よく引くキーの作り置き・装いの状態を Rust の値で持つこと・見た目に関わる単位が無ければ呼ばないこと・見た目の記録を Rust の写しで持って終わりに書き戻すことを、最初から作りに入れた。組み立ては出力を読み直さず、台詞の変換が覚えた単位を渡す。見た目だけの小さな計測を S12 に置き、S19 で取り直す。提案 4（写しを入れるかを開発者に諮る）は、開発者の方針（最大の作りを選ぶ）で入れると決めた | AppearanceCore「写しに載せ替える」、ActorStyleCore、TagCore（`concern_of`・ウェイトのタグの早道）、BuildCore「出力を読み直さない」、Performance & Scalability |
| 重大 3（台詞の変換の守り） | 台詞の変換の出力と書き戻された列の状態を S11 でまるごと写し、全部の段で比べ、S28 の後も残す。速くする段を 3 つのコミット（S14・S15・S16）に分けた | TalkCore「出力の写し（TalkReference）」、Migration Strategy |
| そのほか 1（警告の出る先と前後） | `finish` の説明に 2 行足した | LuaShells・BuildEnv |
| そのほか 2（`refresh` の呼び出し） | `pasta.save` の表を渡して Rust が読む形に決めた。殻が呼ぶ Lua の関数は `FAILURE.enabled` の 1 つ | LuaShells・BuildEnv の表、CueRenderCore |
| そのほか 3（アクターの読み方） | `raw_get` で引き、`__index` が表のときだけたどる。関数は呼ばない | BuildCore「アクターの読み方」 |
| そのほか 4（Lua を呼ばないテスト） | Lua の関数を呼ぶ書き方がソースの 1 か所だけであることの確かめを足した | NoLuaCallProbe |
| そのほか 5（失敗の表記の文言） | 種類の名前を `env.no_spot_label` で渡す。枠とエスケープは `failure_sites_test.lua` が見ていることを S23 で確かめる | CueRenderCore |
| そのほか 6（段の分け方） | Lua を呼ばないテストを殻への切り替えの前（S24）に置いた | Migration Strategy |
| そのほか 7（表の同一性） | 照合と単体テストの確かめを `spots[n]`・`spots[n].binds`・`pending` ほかに広げた | LegacyCompare、Testing Strategy |
| そのほか 8（文書） | Open Questions の 1 を書き直した | Open Questions / Risks |

時間を測る段（S12・S16・S19・S26）は負荷テストの机が要る。実装者は測らずに止まり、コントローラに机を求める。`research.md` 10.1 の数字は机なしで測った物なので、取り直すまでの見込みにだけ使う。
