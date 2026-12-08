# Implementation Plan

- [x] 1. job `build` の並びに arm64 の行と、その行だけのビルドの step を足し、既存の step を arm64 の行から外す
  - 並び（matrix）に `aarch64-pc-windows-msvc`・`arch: arm64` の行を、i686・x64 の行と同じ形で足す。
  - arm64 の行だけで動く「arm64 のビルド」の step を、設計の Arm64BuildStep の形（`shell: cmd`・vswhere → vcvarsall `x64_arm64` → `cargo build --release --target … -p pasta_shiori`、各行 `|| exit /b 1`）で足す。rustflags は渡さず、`$GITHUB_ENV` にも書かない。
  - 既存の「Build pasta_shiori」「Run tests」「Run FFI tests with LongPathsEnabled=0」に `matrix.arch != 'arm64'` の条件を付ける。それ以外の step（clippy・版 3 の 1 往復・Upload artifact ほか）とコマンドは変えない。`on:` も変えない。
  - 手元で、確定した step の `run:` を `.cmd` に写し（`${{ matrix.target }}` は `aarch64-pc-windows-msvc` に置き換え）、`cmd /D /E:ON /V:OFF /C` で走らせて終了の状態 0 で終わり、`target/aarch64-pc-windows-msvc/release/pasta.dll` ができる。
  - 完了の状態: `build.yml` の差分が、行 1 つ・step 1 つ・条件 3 つの足し算だけで、YAML として読める（`actionlint` があれば通す、無ければ PowerShell の YAML 読み込みか目視）。手元の cmd の実行が成功している。
  - _Dispatch: mechanical — 設計が行・step・条件の形をそのまま与えている_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7_

- [x] 2. (P) steering と試験の一覧の CI の記述を 3 行に合わせる
  - `tech.md` の「CI/CD」の DLL ビルドの行を、x86・x64・arm64 の 3 行と、arm64 の行は x64 のランナーからのクロスで vcvarsall `x64_arm64` をそのビルドの step の中だけで当て、ビルドだけでテストを走らせないこと、に直す。アーティファクトの行に `pasta-dll-arm64` を足す。依存の記述は足さない。
  - `doc/TEST_COVERAGE.md` の 6 節の「GitHub Actions ワークフロー」の表の説明を「x86/x64/arm64 DLL ビルド・テスト」にし、「ビルドマトリックス」の表に arm64 の行（ビルドのみ・`pasta-dll-arm64`）を足し、古い x86 の行の「ビルドのみ」を x64 と同じテスト実行の書き方に直す。
  - 完了の状態: 2 つのファイルの差分が設計の SteeringCiNote の文言どおりで、どちらも 3 行の並びと行ごとのテストの有無が今の `build.yml` と一致している。
  - _Boundary: SteeringCiNote_
  - _Dispatch: mechanical — 設計が文言を与えている文書の書き換え_
  - _Requirements: 2.1, 2.2_

- [x] 3. 作業のブランチで main の CI を手動で起こし、arm64 の行を含めて緑になることを確かめる
  - タスク 1・2 をコミットした作業のブランチを push し、`gh workflow run build.yml --ref <ブランチ>` で起こす（PR は作らない）。
  - 実行の記録で、`build-arm64` が成功し「Build pasta_shiori (arm64)」が走り、「Build pasta_shiori」「Run tests」「Run FFI tests with LongPathsEnabled=0」が skipped であることを確かめる。
  - `build-x86`・`build-x64` が成功し、step の並びが今と同じ（clippy・版 3 の 1 往復は x64 で走る）ことを確かめる。
  - 赤なら原因を調べてタスク 1 の step を直し、手元の cmd で通してから起こし直す。
  - 完了の状態: arm64 の行を含む全 job が成功した実行の URL があり、tasks.md かコミットのメッセージに残っている。
  - _Depends: 1, 2_
  - _Dispatch: standard — CI の実行の読み取りと、赤のときの直しが要る_
  - _Requirements: 1.1, 1.2, 1.4, 1.5, 1.6, 1.7_

## Implementation Notes

- タスク 3 の実行: https://github.com/ekicyou/pasta/actions/runs/47978235367 （workflow_dispatch、ee804d78）。`build-arm64`・`build-x86`・`build-x64` を含む 13 job が成功。`build-arm64` は「Build pasta_shiori (arm64)」が走り、「Build pasta_shiori」「Run tests」「Run FFI tests with LongPathsEnabled=0」は skipped。
- spec の外: `cargo-deny` が advisories で赤（serde_json 1.0.154 の RUSTSEC-2026-0649・RUSTSEC-2026-0650、1.0.157 以上が要る）。main の 676bd124（run 47966627094）でも同じく赤で、この spec の変更とは関係ない。`/kiro-complete` の棚卸で扱う。
- 完了時にその場で解決: serde_json を 1.0.154 → 1.0.157 に上げた（`Cargo.lock` と `editors/recipe/src-tauri/Cargo.lock`）。手元の `cargo deny check advisories` が両方で ok。
