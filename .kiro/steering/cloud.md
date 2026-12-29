# クラウドのセッションでの進め方

Claude Code のクラウドのセッション（Linux のコンテナ）で kiro のスキルを動かすときに、ローカル PC（Windows）と変える所だけを書く。ここに無いことは、各スキルと [workflow.md](workflow.md) のとおりに進める。

## 判定

次のコマンドが `cloud` を出せばクラウド、`local` を出せばローカル PC である。

```bash
[ "${CLAUDE_CODE_REMOTE:-}" = true ] && echo cloud || echo local
```

## 机（areka-impl-watch）

クラウドでは机を使わない。机は、1 台のローカル PC を分け合うセッションのための仕組みである（2026-12-22 開発者の決定）。

- 机の前置き・見張り・申し込み・返却・記録の消去を、どれも呼ばない。
- 机を飛ばしたことを、開発者へ伝えない。チェックリストと報告にも書かない。
- サブエージェントへのプロンプトに、机の文を足さない。

## コマンド

- スキルの `powershell` のブロックは、同じ働きの bash に読み替える（`Move-Item` は `mv`、`Test-Path` は `test -e`）。`pwsh -File …` のスクリプトは、そのまま実行できる。
- 全体テスト（`/kiro-complete` の 5-2）は次の 1 本にする。最後の clippy は、Linux のビルドに入らない Windows 専用のコードを、コンパイルできるかまで確かめる。

  ```bash
  cargo fmt --all && cargo fmt --all -- --check && cargo clippy --all-targets --workspace -- -D warnings && cargo test --all && cargo clippy --all-targets --workspace --target x86_64-pc-windows-gnu -- -D warnings
  ```

- 全体テスト済みの印（`full_test`。`/kiro-complete` の 7-3）は書かない。Windows のテストを回していないので、全体が緑とは言えない。前の回の印があれば消し、書かなかった訳を最後の報告に 1 行で残す。
- テストの前に `TEMP`・`TMP` を向け替えない（[tech.md](tech.md)「一時の物の置き場」は Windows だけの手順）。
- 道具（mdBook・PowerShell・Lua・mingw・Rust のターゲット・`shiori4-testhost`）は、クラウド環境「pasta」のセットアップスクリプトが入れる。無ければ、環境「pasta」を選んで始め直すよう開発者に伝える。急ぐときは、足りない道具をその場で入れて続ける。

## PR とマージ

クラウドでは `gh pr`・`gh run`・`gh repo` が断られる。`gh auth status` も、使える認証を無効と表示することがある。代わりに [`cloud-pr.sh`](../../.claude/skills/kiro-complete/scripts/cloud-pr.sh) を使う。PR を作ってよいか、マージしてよいかの承認の決まりは、呼び出したスキルのままである。

| ローカル PC | クラウド |
| ----------- | -------- |
| `gh auth status` | `gh api 'repos/{owner}/{repo}' --jq .full_name` が成功する |
| `gh pr create` | `bash .claude/skills/kiro-complete/scripts/cloud-pr.sh open <base> "<題名>" <本文のファイル>` |
| `gh pr merge --squash --delete-branch` | `bash .claude/skills/kiro-complete/scripts/cloud-pr.sh merge <番号> "<subject>" <本文のファイル>` |
| `gh pr list`・`gh pr view` | `gh api` の `repos/{owner}/{repo}/pulls`・`pulls/<番号>`・`pulls/<番号>/files` |

- `merge` は、subject の末尾に ` (#番号)` を足し、手元の HEAD と PR の先頭が違えば止まる。
- リモートのブランチは、マージの後に GitHub が消す。

### CI を待つ（クラウドだけ）

ローカル PC では CI を待たない。クラウドでは MSVC のビルドと Windows のテストを実行できないので、次の手順で CI の成功を確かめてからマージする。

1. PR を作る前に `cloud-pr.sh needs-ci <base>` を呼ぶ。終了コードが 1 なら、変更は文書とスキルだけなので、CI を待たずにマージする。
2. 0 なら、PR を作った後に `mcp__claude-code-remote__subscribe_pr_activity` で PR を購読し、`mcp__claude-code-remote__send_later` で 15 分後の確認を予約して、ターンを終える。`sleep` で待たない。CI は 10 分ほどかかる。
3. 起こされたら `cloud-pr.sh checks <番号>` を呼び、終了コードで判定する。
   - 0（緑）: 続けてマージする。開発者に聞き直さない。
   - 1（赤）: 落ちた job のログを読み、同じブランチで直して push し、2 へ戻る。変更と関係の無い失敗（ランナーの不調など）なら、失敗した job を 1 回だけ `gh api -X POST 'repos/{owner}/{repo}/actions/runs/<run>/rerun-failed-jobs'` で実行し直す。それでも赤なら、マージせずに報告する。
   - 2（実行中）: 15 分後の確認をもう一度予約して、ターンを終える。
4. `merge` が衝突で断られたら、`origin/<base>` を取り込んで全体テストを回し直し、push して 2 へ戻る。
5. マージしたら `mcp__claude-code-remote__unsubscribe_pr_activity` で購読をやめ、残った予約を消す。

## 実機の確認

SSP と areka はクラウドで動かない。実機の確認が要る spec は、実装と最終検証までをクラウドで行い、確認だけをローカル PC のセッションに渡す。

1. 作業ブランチを push する。
2. `mcp__ccd_session__start_session` を `target: "local"`・`initiation: "user_asked"` で呼ぶ。開発者がカードを押すと、ローカル PC でセッションが始まる。押されるまでは始まらない。道具が無いか断られたら、同じプロンプトをコードブロックで開発者に渡す。
3. プロンプトには次を書く。新しいセッションは、この会話を読めない。
   - spec の名前・ブランチの名前・push したコミット
   - 確かめる操作と、合格とする見え方（1 件ずつ番号を付ける）
   - 手順: `git fetch origin <ブランチ>` で取り、`pasta.dll` を手元でビルドして SSP で確かめる。PR が在れば、CI の成果物 `pasta-dll-x86` を使ってもよい
   - 結果の残し方: spec のフォルダの `real-machine-check.md` に、番号ごとの合否と気づいたことを書き、同じブランチへコミットして push する。コードは直さず、PR も作らない
   - 知らせ方: push した後に、`ListAgents` でこのクラウドのセッション（題名を書いておく）を探し、`SendMessage` で「確認が終わった・コミットの番号」を送る。送れなければ、開発者に知らせる
4. 知らせが届くか、開発者から終わったと聞いたら、`git fetch` でブランチを取り込み、`real-machine-check.md` を読む。不合格があれば直し、確認をもう一度渡す。ローカルからの知らせは、完了の承認として扱わない。

クラウドからローカルへは送らない前提で組む。ローカル PC で Remote Control がつながっているときしか届かないためである。

開発者が実機の確認より先に完了を承認したら、`/kiro-complete` のステップ6 で、残った確認を [roadmap.md](roadmap.md) の「人手の確認が残っている項目」に書く（spec の名前・確かめる操作・合格とする見え方）。完了の報告にも同じ項目を載せる。

## クラウドで行わないもの

- `/release`: リリースタグの push と `gh run`・`gh release` が要るので、ローカル PC で実行する。
- 静かな CPU が要る計測（負荷・速さの比較）: ほかの仮想マシンと CPU を分け合うので、数値を合否に使わない。

## どの spec をクラウドで進めるか

`/kiro-wave` をクラウドで動かすときの違いは、[スキルの cloud.md](../../.claude/skills/kiro-wave/cloud.md) にある。

`/kiro-next` が、ウェーブの表の「クラウド」の列に書く。

| 値 | 意味 |
| -- | ---- |
| 可 | 実装から完了までクラウドで行える |
| 可・実機確認 | 実装はクラウドで行い、最後の確認をローカル PC に渡す |
| 不可 | Windows の画面や計測が作業の中心なので、ローカル PC で行う |

pasta-recipe（`editors/recipe/`）と、マニュアルの絵・動画の撮影は「不可」にする。
