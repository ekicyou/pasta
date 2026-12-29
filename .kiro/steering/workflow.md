# 開発ワークフロー

Kiro仕様駆動開発における作業フローと完了基準。

> **関連ドキュメント**: [CLAUDE.md](../../CLAUDE.md) - AI開発支援ドキュメント（プロジェクト指示、コマンド一覧）

---

## 仕様フェーズ

```
requirements → design → tasks → implementation → implementation-complete
```

### コマンド
| コマンド                            | 用途       |
| ----------------------------------- | ---------- |
| `/kiro-spec-init "description"`     | 仕様初期化 |
| `/kiro-spec-requirements {feature}` | 要件定義   |
| `/kiro-spec-design {feature} [-y]`  | 設計生成   |
| `/kiro-spec-tasks {feature} [-y]`   | タスク分解 |
| `/kiro-impl {feature} [tasks]`      | 実装       |
| `/kiro-spec-status {feature}`       | 進捗確認   |

ウェーブの回し方: `/kiro-next`（棚卸・次のウェーブを組む）→ `/kiro-wave`（Opus の spec を 1 本 1 セッションで `/kiro-start`。タスク分解まで `main` に入っている spec は `/kiro-validate-design` で今のコードとのずれを直してから `/kiro-impl`。Fable の spec は警告して外し、開発者が Fable のセッションで打つ。クラウドでは、起こしたセッションを子のまま切り離さず、Fable の spec には何もしない待機用の子セッションを開く）→ 各 spec が上のフローを辿る。文書だけのウェーブの spec は、タスク分解の承認の後に文書だけの PR を先に入れ、実装を別のブランチと PR で行う（`.claude/skills/kiro-wave/docs-only.md`）。

---

## 完了基準（DoD）

すべて同時に満たすこと：

1. **Spec Gate**: 全フェーズ承認済み
2. **Test Gate**: `cargo test --all` 成功（`/kiro-complete` が、アーカイブをコミットした後に `cargo fmt --check`・`cargo clippy --all-targets --workspace -- -D warnings` と合わせて 1 回だけ回す）。`spec.json` に全体テスト済みの印（`full_test`）がある（クラウドのとき、全体が緑と言えないときは書かず、その訳の記録）
3. **Doc Gate**: 仕様差分を反映
4. **Steering Gate**: 既存ステアリングと整合
5. **Soul Gate**: [doc/SOUL.md](../../doc/SOUL.md) との整合性確認（タスク生成時に自動追加）
6. **Manual Sync Gate（条件付き）**: マニュアル（`book/`）とスキル生成物の同期確認
7. **Internals Sync Gate（条件付き）**: 内部設計章（`book/src/internals/`）と実装の追従確認

#### 2. Test Gate（全体テストは spec 1 本につき 1 回）

- 全体テスト（`cargo test --all`）を回すのは `/kiro-complete`（アーカイブの後）だけ。
- タスク・レビュー・`/kiro-validate-impl` では、触ったクレートのテスト（`cargo test -p <crate>`）を回す。`/kiro-validate-impl` は加えて `cargo check --workspace --all-targets` で、触っていないクレートのコンパイルも確かめる。
- 例外は、全体テストのコマンドを変える spec と、開発者が頼んだとき。赤を直した後の回し直しは数えない。
- ローカル PC でテストを走らせるときは、`TEMP`・`TMP` をワークツリーの `target/test-tmp` へ向ける。コマンドの形は [tech.md](tech.md)「一時の物の置き場」に従う。
- spec の外では、`/update` が依存の更新の後に回し、リリースではリリース CI が回す。

#### 6. Manual Sync Gate（条件付き）

**ルール本体はこのゲートに置く**（権威）。`kiro-complete` はこのゲートを発火・オーケストレーションするのみで、判定ルールを複製しない。

利用者向け情報（文法・公開 Lua API・`pasta.toml`）の権威はマニュアル（`book/src/`）であり、スキル `references/` の生成ファイルはマニュアル章から生成される。本ゲートは両者が同期していることを確認する。

- **発火条件**: 当該 spec の変更が `book/`・`.claude/skills/pasta-ghost-authoring/`・`.claude/skills/pasta-lua-coding/` のいずれかに**触れる場合のみ**発火する。
- **スキップ**: 当該 spec の変更が上記のいずれにも触れない場合は、このゲートを**スキップ**する（無関係な spec の完了承認を重くしない）。Gate 1〜5 のみで完了可とする。
- **判定**: 発火時は次の 2 コマンドを実行し、**ともに exit 0** であることを確認する。
  ```powershell
  node book/tools/gen-skill-refs.mjs --check   # 鮮度チェック: スキル生成ファイルがマニュアル章からの生成結果と一致
  node book/tools/link-check.mjs               # リンク検証: マニュアル内リンク切れ・スキルの自己完結性
  ```
- **中断**: いずれかが**非ゼロ終了**した場合は、**完了を中断**する。
- **解消フロー**: マニュアル章（`book/src/`）を正として修正する → `node book/tools/gen-skill-refs.mjs` で生成ファイルを再生成する → コミットする → ゲートを再実行して通過させる。生成ファイルを手で直して合わせてはならない。

> 既存 Gate 1〜5 の意味・順序は変更しない。本ゲートは条件付きの**追加**である。

#### 7. Internals Sync Gate（条件付き）

**ルール本体はこのゲートに置く**（権威）。`kiro-complete` はこのゲートを発火・オーケストレーションするのみで、判定ルールを複製しない。

内部設計章（`book/src/internals/`）は実装の内部構造を解説する章であり、対象のソースが変わるたびに追従が要る。本ゲートは、当該 spec の変更が内部設計章の対象領域に触れたとき、該当章が実装に追従しているかを確認する。

- **対象領域のデータ**: [`book/src/internals/index.md`](../../book/src/internals/index.md) の「章と対象ソース範囲」表を正とする。表のパスはマニュアル CI のパス実在検査（`internals-path`）の対象であり、このゲートには表を複製しない。
- **変更ファイル一覧**: 次の 2 コマンドの出力の和とする（完了コミットより前に判定するため、作業ツリーとの差分と未追跡ファイルを含める）。`{default-branch}` は `kiro-complete` が解決したデフォルトブランチ。
  ```powershell
  git diff --name-only --no-renames $(git merge-base HEAD {default-branch})   # マージベースから作業ツリーまでの差分（--no-renames で移動元の旧パスも残す）
  git ls-files --others --exclude-standard                       # 未追跡ファイル
  ```
- **照合規則**: 変更ファイル一覧の各パスを表の各セルの値と照合する。値が `/` で終わるセルはパスの**接頭辞一致**、それ以外は**完全一致**とする。1 つのファイルが複数の章に一致した場合は、**一致したすべての章**を確認対象とする。
- **発火条件**: 変更ファイル一覧のいずれかが表のパスに一致する場合のみ発火する。
- **スキップ**: 一致が 1 件も無い場合は、このゲートを**スキップ**し、完了チェックリストに「(対象領域外によりスキップ)」と記録する。
- **判定**: 発火時は、一致した章ごとに次の (a)(b) のいずれかを満たすことを確認し、その結果（更新済み、または更新不要の理由）を章ごとに完了チェックリストへ記録する。
  - (a) 当該 spec がその章を更新した（変更ファイル一覧に `book/src/internals/<章のファイル>` が含まれる）。
  - (b) 更新不要の理由（例: テストのみの変更、章の記述粒度に影響しない内部リファクタ）を完了チェックリストに記録した。

  加えて、章の更新の有無にかかわらず次のコマンドを実行し、**exit 0** であることを確認する（ソース側の移動・リネームによる章のパス切れはマニュアル CI が起動しないため、ここで検出する）。
  ```powershell
  node book/tools/link-check.mjs   # internals-path（内部設計章のパス実在検査）を含むリンク検証
  ```
- **中断**: (a)(b) のどちらも満たさない章がある場合、または `link-check.mjs` が**非ゼロ終了**した場合は、**完了を中断**し開発者に報告する。
- **解消フロー**: 該当章を現行の実装に合わせて更新する（または更新不要の理由を記録する）／章のパスと表を現行のソース配置に合わせる → コミットする → ゲートを再実行して通過させる。
- **Manual Sync Gate との関係**: 章を更新した場合は `book/` に触れるため、Gate 6（Manual Sync Gate）が既存の発火条件で発火し、鮮度チェックとリンク検証の通過も完了条件になる。

> 既存 Gate 1〜6 の意味・順序は変更しない。本ゲートは条件付きの**追加**である。

---

## 実装完了時アクション

仕様の実装が完了し、**開発者が明示的に「承認」した**際は、`/kiro-complete {feature}` を実行する（このスキルが以下を中断なく完遂する）。手順実体は `.claude/skills/kiro-complete/SKILL.md` を権威とし、本節の 1・3・4 はその要約である。DoD の Gate 6・7、§2 のスキルドキュメント更新検討、§3 の CI とリリースタグの扱い、§5 の印の読み方は本ファイルが権威で、`kiro-complete` はそれを読んで発火する。

### 1. コミット
```powershell
git add -A; git commit -m "<type>(<scope>): <summary>"
```
タイプ: `feat`, `fix`, `refactor`, `docs`, `test`

### 2. スキルドキュメント更新検討

実装内容が以下に該当する場合、対応するスキルの SKILL.md および references/ を読み込み、実装との乖離がないか検証・更新する。references/ の各ファイルが「生成」（マニュアルから生成）か「手書き」かは、各 SKILL.md の区分表に従う。

| 変更領域 | 対象スキル | 確認ポイント |
|----------|-----------|-------------|
| DSL文法・マーカー・シーン構造 | `pasta-ghost-authoring` | references/ の文法記述、§2マーカー一覧表、パターン集の整合性 |
| Lua API・ランタイム動作・モジュール追加 | `pasta-lua-coding` | references/ のAPI記述、モジュール一覧、コーディング規約の整合性 |
| 両方に影響する変更 | 両スキル | 役割分離（DSL層 vs Lua層）の境界が正しいか |

**手順**:
1. SKILL.md を読み込み、実装で変更・追加した機能が反映されているか確認
2. references/ 配下の該当ファイルを読み込み、記述の正確性を検証
3. 乖離があれば更新する:
   - **生成ファイル**（区分表で「生成」）: 生成ファイルは直接編集しない。生成元のマニュアル章（`book/src/`）を直し、`node book/tools/gen-skill-refs.mjs` で再生成する
   - **SKILL.md と手書きファイル**: 従来どおり直接更新する
4. 更新があった場合は SKILL.md の metadata.version をバンプし、コミット:
   ```powershell
   git add book/src/ .claude/skills/; git commit -m "docs(skill): <スキル名> を実装に同期"
   ```

**スキップ条件**: テストのみの変更、ドキュメントのみの変更、スキル対象外クレート（pasta_lsp等）のみの変更は対象外。

### 3. リモート同期（ブランチ戦略）

リモート同期は **PR（Pull Request）ベース**で行う。手順実体は `kiro-complete` のステップ8 で、本節はその要約である（CI とリリースタグの扱いは本節が権威）。

> フィーチャーブランチ／ワークツリーは Claude Code（ハーネス）のワークツリー機能が供給する。スキルは自前でブランチ／ワークツリーを作成しない。1つの feature = 1つのブランチ = 1つの PR とし、完了時に1回だけ PR を作成して squash マージする。**デフォルトブランチ（main）への直接 push は行わない。**

```powershell
git push -u {remote} $branch
gh pr create --base {default-branch} --head $branch --title "<subject>" --body "<body>"
gh pr merge --squash --delete-branch --subject "<subject>" --body "<body>"   # subject/body は {default-branch}..HEAD の履歴を開発単位で要約する
```

**CI を待たない**: squash マージは PR の CI 完了を待たずに行う。マージ前の関門は DoD の Test Gate（ローカルの `cargo test --all` と `cargo clippy --all-targets --workspace -- -D warnings`）であり、CI の緑を人や AI が見張る運用はしない。CI にしか見えない失敗（x86 ターゲット・ランナー固有のパス・cargo-deny・クリーンチェックアウト）で main が赤くなった場合は、次の作業より先に追いかけの修正で直す。取り消せない公開の前の検査は、リリース CI（`release.yml`）がタグのコミットで行う（verify と、`build.yml` の検査をすべて行う gate）。エージェントは main の CI の結果を公開の条件にしない。

**クラウドの例外**: クラウドのセッションは MSVC のビルドと Windows のテストを実行できないので、コードを変える PR だけ、CI の成功を待ってからマージする。手順は [cloud.md](cloud.md)「PR とマージ」にある。

- **ブランチの後始末**: リモートの feature ブランチは `--delete-branch` がマージ成功の後に API で消す。ローカルブランチとワークツリーはハーネスの teardown に任せる（ローカル削除の警告は非致命）。
- **PR 不可**（デフォルトブランチ上 / `{remote}` 不在 / `gh` 未認証）: 警告して PR・push をスキップし、ローカルコミットを保持する。
- **中断**: PR の作成・マージ（API）が失敗したら、ブランチを消さずに中断して開発者へ報告する。

> **release タグ公開のカーブアウト**: リリース手順（`release` スキル。`/release [X.Y.Z]` で実行する）は、版の更新の main 反映を、spec 完了と同じ **PR の squash マージ**（`gh pr merge --squash`）で行い、**デフォルトブランチへの直接 push は行わない**。リリースタグは、統合の後に main のコミット（squash マージでできたコミット）へ付ける。リリースが行う **タグ ref の push**（`git push origin vX.Y.Z`。ブランチ push ではない）のみが本セクションの直接 push 禁止の対象外であり、main のブランチ保護のもとでも成立する。`.claude/settings.json` はタグ push の許可（`git push origin v*`）を持ち、main への push の許可を持たない。

### 4. 仕様アーカイブ

移動を先に行い、移動後に `spec.json` の `phase` を `"completed"`、`updated_at` を現在日時にする（移動前に更新すると VSCode の仕様でファイルが復活する場合がある）。参照パス（spec 文書とソース全域）を `.kiro/specs/completed/<spec-name>/` へ直し、アーカイブのコミットを作ってから全体テストを 1 回回す。

**例外: 繰り返し仕様**: `review-improvement-loop` のような繰り返し実行型仕様は `completed/` に移動しない。`/kiro-impl` 実行のたびにタスクがリセットされ、常に `.kiro/specs/` 直下に留まる。

```powershell
Move-Item .kiro/specs/<spec-name> .kiro/specs/completed/
# .kiro/specs/completed/<spec-name>/spec.json の phase と updated_at を更新
git add -A; git commit -m "chore(<spec-name>): spec完了・アーカイブ"
```

最後に、検査の後の変更がテストの結果を変えないことを確かめ、spec.json に全体テスト済みの印（`full_test`）を書いてコミットする。形と読み方は次の「full_test」。

### 5. full_test（全体テスト済みの印）

`/kiro-complete` が、全体テストの緑を確かめた後に、spec.json の `approvals.implementation` へ書く。`commit` は、その緑がそのまま成り立つコミットの 40 桁の SHA。必ず 1 行で、`passed_at` を先に書く。

```json
"full_test": { "passed_at": "YYYY-MM-DDTHH:MM:SSZ", "commit": "<40 桁の SHA>" }
```

読む側は、最新の印と今の `main` の差から、全体テストが要るかを決める。

```bash
git fetch --quiet origin main
git grep -ho '"full_test".*' origin/main -- '.kiro/specs/*spec.json' | sort | tail -1   # 最新の印（-o で字下げの違いを落とす）
git grep -l '<commit>' origin/main -- '.kiro/specs/*spec.json'                          # その印を付けた spec
git fetch --quiet origin <commit>                                                       # squash で枝が消えていても SHA で取れる
git diff --name-only <commit> origin/main                                               # まだ全体テストを通っていない差
```

- 次の差は「差が無い」と同じに扱う: `.kiro/steering/**`・`.claude/skills/**`・印を付けた spec のフォルダ（どれも `.pasta` を除く）。`/kiro-complete` が、テストの後の変更として許す範囲で、印を書くコミット自身もここに入る。
- ほかの差は、文書だけでも「試験なし」と読まない。次の物は、試験が実ファイルとして読む。どの差にどの試験を回すかは、読む側の手順が決める。
  - リポジトリの全部の `.pasta`（`.kiro/`・`doc/`・`book/` の下も。`pasta_dsl` の `corpus_reading_test`・`span_oracle_test`）
  - `book/src/` の文法の章・`reference/pasta-toml.md`・`reference/shell.md`・`img/hello-pasta/`
  - `editors/vscode/src/semanticTokensProvider.ts`
  - `crates/` の下の文書（`crates/pasta_sample_ghost/` の `STAGES.md`・`art/hello-novel/README.md`）
- 印が示すのは、ローカル PC（Windows）の `/kiro-complete` が回すコマンド（`cargo fmt`・`cargo clippy`・`cargo test --all`）の緑だけである。x86・Linux・macOS のテストとライセンスの検査は CI が行う。
- 印は、`commit` の中身の全体が緑と言えるときだけ書かれる。赤を残して着地した spec と、クラウドで完了した spec には印が無く、その変更は前の印からの差に出る。
- 印が無い・SHA を取れない・`git diff` が失敗したときは、全体テストを回す。
- 印は spec ごとに書く。1 つのファイルにまとめると、並走の PR どうしで衝突する。

---

## タスク生成ルール

### 必須タスク（自動追加）

**`/kiro-spec-tasks` 実行時、以下のタスクを常に生成リストに含めること**：

#### 最終タスク: ドキュメント整合性確認

すべての実装タスクの後に、以下の最終タスクを**必ず追加**する：

```markdown
**Task: ドキュメント整合性の確認と更新**

実装完了後、以下のドキュメントとの整合性を確認・更新：

1. [ ] doc/SOUL.md - コアバリュー・設計原則との整合性確認
2. [ ] book/src/ - 利用者向け仕様（文法・公開 Lua API・pasta.toml）の該当章を更新し、`node book/tools/gen-skill-refs.mjs` でスキル生成ファイルを再生成（該当する場合）
3. [ ] doc/TEST_COVERAGE.md - 新規テストのマッピング追加
4. [ ] クレートREADME - API変更の反映（該当する場合）
5. [ ] steering/* - 該当領域のステアリング更新
6. [ ] .claude/skills/pasta-ghost-authoring/ - DSL文法変更時に SKILL.md・手書きファイルを同期（該当する場合）
7. [ ] .claude/skills/pasta-lua-coding/ - Lua API変更時に SKILL.md・手書きファイルを同期（該当する場合）

特に、以下の場合は**doc/SOUL.md更新が必須**：
- コアバリュー（日本語フレンドリー、UNICODE識別子、yield型、宣言的フロー）に影響
- 設計原則（行指向文法、前方一致、UI独立性）に影響
- Phase 0完了基準（DoD）の進捗に影響
```

### タスク生成時の注意事項

- 実装タスクは具体的かつテスト可能な粒度に分割
- 各タスクにDoD（完了条件）を明記
- 最終タスク「ドキュメント整合性確認」は**削除・省略禁止**
- タスク順序は依存関係を考慮（テストファースト推奨）

---

## 回帰責任（Regression-First Fix）

- **同一PRで修正**: 既存テストが落ちたらマージ前に修正
- **原因特定**: 最小再現を特定し根本原因を修正
- **テスト更新**: 挙動変更が正当なら、テストを先に更新し理由を明記

---

## 禁止事項

### MVP禁止

以下の表現は完成宣言に使わない：
- 「MVP」「部分実装」「スキャフォールドのみ」「とりあえず動く」

**推奨表現**:
- 「全テスト合格」（`/kiro-complete` の全体テストが緑になった後だけ）「DoD Gate通過」「追加タスク待ち（未完成）」

### 危険な Git 操作の禁止

**❌ 絶対禁止**：複数の変更を巻き込む可能性のある破壊的 Git 操作

| 禁止コマンド             | 理由                                   | 代替手段                                       |
| ------------------------ | -------------------------------------- | ---------------------------------------------- |
| `git revert <commit>`    | 他セッションの未コミット作業を巻き込む | `git show <commit>` で差分確認後、手動で逆変更 |
| `git reset --hard`       | 未コミット変更を完全消去               | `git status` で確認後、必要なら `git stash`    |
| `git checkout -- <file>` | ファイル単位の強制破棄                 | `git diff <file>` で確認後、エディタで手動修正 |
| `git clean -fd`          | 未追跡ファイルの一括削除               | `git clean -fdn` で確認後、個別削除            |

**✅ 安全な修正手順**：

1. **状況確認**：
   ```powershell
   git status              # 未コミット変更を確認
   git diff                # 差分を確認
   ```

2. **変更の取り消し（ファイル単位）**：
   ```powershell
   # エディタで手動修正（推奨）
   # または git restore で個別復元
   git restore <file>      # 慎重に使用
   ```

3. **コミット単位の修正**：
   ```powershell
   # revert の代わりに逆コミットを手動作成
   git show <commit>       # 差分確認
   # エディタで逆変更を適用
   git add <files>
   git commit -m "revert: <変更内容の説明>"
   ```

**複数セッション作業時の原則**：

- **コミット前に必ず `git status` 確認**
- **未コミット変更がある場合、破壊的操作は厳禁**
- **疑問があれば開発者に確認**
- **AI エージェント間での作業共有を前提とした慎重な Git 操作**

---

## ドキュメント保守

### 更新チェックリスト

コード変更時に以下のドキュメント更新を確認：

| 変更種別             | 更新対象ドキュメント                                    |
| -------------------- | ------------------------------------------------------- |
| コアバリュー影響     | **doc/SOUL.md（最優先）**、book/src/ の該当章＋スキル再生成 |
| 公開API変更          | クレートREADME、book/src/ の該当章＋スキル再生成        |
| DSL文法変更          | book/src/grammar/ の該当章＋スキル再生成、steering/grammar.md、doc/SOUL.md（設計原則） |
| ディレクトリ構造変更 | steering/structure.md、クレートREADME                   |
| 依存関係変更         | steering/tech.md、クレートREADME                        |
| 開発フロー変更       | steering/workflow.md、CLAUDE.md                         |
| DSL文法変更          | .claude/skills/pasta-ghost-authoring/ (SKILL.md＋手書きファイル。生成ファイルは再生成) |
| Lua API変更          | book/src/lua/ の該当章＋スキル再生成、.claude/skills/pasta-lua-coding/ (SKILL.md＋手書きファイル) |
| 新クレート追加       | README.md（ドキュメントマップ）、クレートREADME新規作成 |
| テストカバレッジ変更 | doc/TEST_COVERAGE.md                                        |

### 保守責任

| ドキュメント     | 更新トリガー                             |
| ---------------- | ---------------------------------------- |
| **doc/SOUL.md**      | **コアバリュー・設計原則変更（最優先）** |
| README.md        | プロジェクト概要変更、新クレート追加     |
| CLAUDE.md        | AI開発支援プロジェクト指示変更           |
| book/src/        | 利用者向け仕様（文法・公開 Lua API・pasta.toml）の変更（権威） |
| doc/TEST_COVERAGE.md | テスト追加・削除・機能変更               |
| クレートREADME   | クレートAPI/構造変更                     |
| steering/*       | 対応領域の変更                           |

### 保守ルール

1. **コアバリュー変更時**: まずdoc/SOUL.mdを更新、その後マニュアルの該当章（book/src/）を更新し、`node book/tools/gen-skill-refs.mjs` でスキル生成ファイルを再生成
2. **API変更時**: 対応するクレートREADMEの「公開API」セクションを更新
3. **仕様変更時**: まずマニュアルの該当章（book/src/）を更新し、`node book/tools/gen-skill-refs.mjs` でスキル生成ファイルを再生成
4. **テスト追加時**: doc/TEST_COVERAGE.mdのマッピングを更新
5. **PR時確認**: ドキュメント更新漏れがないかDoDチェックリストで確認
