# 設計の検証: pasta-dll-multiarch

- 検証した日: 2026-12-08
- 対象: `design.md`（`7e298f3b`）、`requirements.md`、`research.md`、steering の `tech.md`（「CI/CD」）
- 実物との照合: `.github/workflows/build.yml` の job `build`（matrix・step の並び・`if:`）、`release.yml` の artifact の受け取り、ルートの `.cargo/config.toml`、`doc/TEST_COVERAGE.md`

## 設計の検証のまとめ

範囲（`build.yml` の matrix に arm64 の行を 1 つ足し、専用のビルドの step 1 つと既存の 3 step の `if:` と `tech.md` の 2 行を直す）に見合った、小さく閉じた設計である。要件 1.1〜1.7・2.1 はすべて部品と確かめ方に結び付いており、実物の `build.yml` と照らしても食い違いは無い。実装に進んでよい。

## 重大な問題

なし。

照合で確かめたこと:

- **step の並び（1.5）**: 実物の job `build` の step は Checkout → Rust → cache → ロケール → `Build pasta_shiori` → `Run tests` → `Run FFI tests with LongPathsEnabled=0` → Clippy・`Install shiori4-testhost`・`SHIORI/4 v3 round trip`（3 つとも `if: matrix.arch == 'x64'`）→ `Upload artifact`。設計の表（Arm64StepGuards）は、この並びのうち条件の無い 3 つにだけ `!= 'arm64'` を付けるので、i686・x64 の行では今と同じに動く。
- **artifact（research.md 9.3 の問い 1）**: `build.yml` が受け取るのは `pasta-recipe-zips` だけ、`release.yml` が受け取るのは `release-assets` だけで、`pasta-dll-*` を受け取る job は無い。関門（`workflow_call`）で同じ実行に入っても、名前は `release-assets` とぶつからない。設計の仮定は正しい。
- **静的 CRT（1.3）**: ルートの `.cargo/config.toml` に `[target.aarch64-pc-windows-msvc]` の `+crt-static` が在る。step から rustflags を渡さない設計で、そのまま効く。
- **環境の閉じ方（1.4）**: `shell: cmd` の step は 1 つのプロセスで終わり、`$GITHUB_ENV` に書かないので、vcvarsall の変数は後の step にも他の行（別の job）にも届かない。
- **ARM64 の MSVC の道具の在りか**: 同じ `windows-latest` で、job `recipe` が arm64 の exe を x64 のランナーからクロスで作れている。

## 留意点（重大ではない。実装の中で片付く）

1. **step の `cmd` の書き方は、ファイルにして手元で 1 回通す**: 設計の「手元（実装の前）」の確かめは、手で打つ手順でなく、step の `run:` をそのまま `.cmd` に写して走らせる形にする。`for /f` の `%%i`、`%ProgramFiles(x86)%` を含む引用、`call vcvarsall.bat ... || exit /b 1` の終了の状態は、対話の `cmd` とバッチのファイルで振る舞いが違いうる。形は vswhere の公式の例と同じなので、通る見込みは高い。（1.2・1.4、design.md「Arm64BuildStep」「Testing Strategy」）
2. **`doc/TEST_COVERAGE.md` のビルドの表**: 「6. CI/CD テスト環境」のビルドの表は x86・x64 の 2 行で、arm64 が無いままになる（x86 を「ビルドのみ」とする記述は、この spec の前から既に古い）。要件 2.1 の対象は `tech.md` だけなので範囲の外だが、arm64 の行を 1 行足すなら手間は小さい。足すかどうかは設計の話し合いで決める。（2.1、design.md「SteeringCiNote」）
3. **後から job `build` に足す step**: 条件の無い step は arm64 の行でも走る。設計は「Revalidation Triggers」にこれを挙げており、それで足りる。

## 設計のよいところ

- **環境の閉じ方が、仕組みそのもので保証されている**: `try/finally` で戻す形や第三者の action（`$GITHUB_ENV` に残す）を採らず、`shell: cmd` の step 1 つのプロセスの寿命に閉じた。要件 1.4 を、書き忘れが起きない形で満たしている。
- **既存の形をそのまま使っている**: matrix の 1 行、`if: matrix.arch` の条件、既存の action だけで、新しいファイルもスクリプトも action も足さない。i686・x64 の行の step の中身は変えず、`release.yml` は関門として自動で arm64 の行を含む。

## 最終の判断

- **判断: GO**
- **理由**: 要件はすべて部品と確かめ方に結び付き、実物の `build.yml` との食い違いも、i686・x64 の行への影響も無い。残るのは手元での 1 回の確かめと文書の 1 行で、実装の中で片付く。
- **次の段**: 設計の話し合い（`/kiro-design-discussion pasta-dll-multiarch`）で留意点 2 の扱いを決め、`/kiro-spec-tasks pasta-dll-multiarch` へ進む。
