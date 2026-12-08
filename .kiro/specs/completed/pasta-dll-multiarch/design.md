# 設計: pasta-dll-multiarch

## Overview

**Purpose**: main の CI（`.github/workflows/build.yml`）の job `build` の matrix に arm64（`aarch64-pc-windows-msvc`）の行を足し、arm64 の `pasta_shiori` のビルドが壊れたことに、PR とリリースの関門で気づけるようにする。

**Users**: pasta の開発者。PR・push・手動の起動・リリース CI の関門（`workflow_call`）で、arm64 の行の成否を見る。

**Impact**: job `build` は 2 行から 3 行になる。i686・x64 の行の step と結果は変わらない。配布物は変わらない。

### Goals

- arm64 の行が、release のプロファイルで `pasta_shiori` をビルドし、ビルドできなければ失敗する。
- arm64 のビルドのための開発者の環境（vcvarsall `x64_arm64`）を、arm64 のビルドの step 1 つの中に閉じる。
- steering の `tech.md` の CI の記述を、3 行の並びに合わせる。

### Non-Goals

- arm64 の DLL の試験（テスト・版 3 の 1 往復・PE の機械の種類・VC++ ランタイムの検査）。
- 配布物・`release.ps1`・`release.bat`・`release.yml`・マニュアルの変更。
- arm64 のランナー（`windows-11-arm`）の job の追加。
- `.cargo/config.toml`・`Cargo.lock`・依存の変更。

## Boundary Commitments

### This Spec Owns

- `build.yml` の job `build` の matrix の arm64 の行と、その行だけで動く「arm64 のビルド」の step。
- 既存の「Build pasta_shiori」「Run tests」「Run FFI tests with LongPathsEnabled=0」の 3 つの step に付ける、arm64 の行を外す条件。
- `tech.md` の「CI/CD」の `build.yml` の DLL ビルドとアーティファクトの記述。

### Out of Boundary

- i686・x64 の行の step の中身（条件の付け足しだけで、コマンドは変えない）。
- job `build` 以外の job（`build-unix`・`recipe`・`recipe-arm64-*`・`deny`・`manual-light` ほか）。
- `release.yml`（関門として `build.yml` を呼ぶ形はそのまま。arm64 の行は自動で関門に入る）。
- `.cargo/config.toml` の `[target.aarch64-pc-windows-msvc]` の静的 CRT の指定（在るのを確かめるだけ）。
- `novel-talk-flow` のファイル（`pasta_lua` の Lua・`code_gen/`・`sakura_script/`・`loader/config/`・`validate/`）。
- `completed/` の下の spec の記録、`book/` の下のマニュアル。

### Allowed Dependencies

- GitHub の `windows-latest` のランナーに入っている Visual Studio（ARM64 の MSVC の構成要素 `Microsoft.VisualStudio.Component.VC.Tools.ARM64`）と `vswhere.exe`（`%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\`）。`recipe` の job の arm64 のクロスが同じランナーで通っているので在る。
- 既存の action（`actions/checkout@v6`・`dtolnay/rust-toolchain@stable`・`Swatinem/rust-cache@v2`・`actions/upload-artifact@v7`）。新しい action は足さない。
- `luajit-src 210.7.4` の `msvcbuild.bat` が `VSCMD_ARG_HOST_ARCH`・`VSCMD_ARG_TGT_ARCH`・`VSINSTALLDIR` で x64→arm64 を見分ける作り。

### Revalidation Triggers

- `luajit-src`（`mlua-sys` 経由）の版を上げたとき: `msvcbuild.bat` の見分け方が変わると、arm64 の行の作り方を見直す。
- `windows-latest` の Visual Studio の版が変わり、vswhere の `-requires` で見つからなくなったとき。
- job `build` に step を足すとき: arm64 の行で動かしてよいか（テストや x64 の道具を要るものは外す）を決める。
- いつか arm64 の pasta.dll を配ると決めたとき（別に起票する）: この行の作り方を `release.ps1`・`release.yml` に持ち込むかを決め直す。

## Architecture

### Existing Architecture Analysis

- job `build` は `windows-latest` の 1 種類のランナーで、matrix の行ごとに別の job として動く。step の多くは `${{ matrix.target }}` で書かれ、x64 だけのもの（clippy・`shiori4-testhost`・版 3 の 1 往復）は `if: matrix.arch == 'x64'` で絞っている。
- 素の `cargo build --release --target aarch64-pc-windows-msvc -p pasta_shiori` は、x64 のランナーで失敗する。`luajit-src` の `msvcbuild.bat` が、ホストで動かす `minilua.exe`・`buildvm.exe` を arm64 のコンパイラで作ってしまうためである。vcvarsall `x64_arm64` の中なら通る（2026-12-08 に開発機で確かめた）。
- vcvarsall の変数が i686・x64 のビルドに漏れると、`msvcbuild.bat` が arm64 の dasc と x64 のホストの道具を選び、そちらが壊れる。

### Architecture Pattern & Boundary Map

```mermaid
flowchart TB
    subgraph build_job[job build matrix]
        X86[行 x86 i686]
        X64[行 x64 x86_64]
        ARM[行 arm64 aarch64]
    end
    X86 --> B1[Build pasta_shiori]
    X64 --> B1
    B1 --> T[Run tests と FFI テスト]
    X64 --> C[clippy と 版 3 の 1 往復]
    ARM --> B2[Build pasta_shiori arm64 shell cmd]
    B2 --> V[vswhere で VS を探す]
    V --> VC[vcvarsall x64_arm64]
    VC --> CB[cargo build release aarch64]
    T --> U[Upload artifact]
    C --> U
    CB --> U
```

- 型: 既存の matrix に 1 行を足し、arm64 の行だけ専用のビルドの step に分ける。
- 環境の閉じ方: vcvarsall は `shell: cmd` の step の中で `call` する。step は別の `cmd` のプロセスなので、変数はその step が終わると消え、次の step にも他の行（別の job）にも届かない。`$GITHUB_ENV` には書かない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| CI | GitHub Actions `windows-latest` | arm64 のクロスのビルド | 既存の job `build` |
| 道具 | Visual Studio の `vswhere.exe`・`vcvarsall.bat x64_arm64` | LuaJIT のクロスのビルドに要る変数を置く | ランナーに入っている物。新しい action なし |
| Rust | `dtolnay/rust-toolchain@stable` の `targets: aarch64-pc-windows-msvc` | arm64 の標準ライブラリ | 既存の `${{ matrix.target }}` のまま |

## File Structure Plan

### Modified Files

- `.github/workflows/build.yml` — job `build` の matrix に arm64 の行を足し、arm64 のビルドの step を足し、テストの 2 つの step と既存のビルドの step を arm64 の行から外す。
- `.kiro/steering/tech.md` — 「CI/CD」の `build.yml` の DLL ビルドの行とアーティファクトの行を、3 行の並びに直す。
- `doc/TEST_COVERAGE.md` — 「6. CI/CD テスト環境」のビルドの表を 3 行の並びに直す。

新しいファイルは作らない。

## Components and Interfaces

| Component | 置き場所 | Intent | Req Coverage |
|-----------|---------|--------|--------------|
| Arm64MatrixRow | `build.yml` job `build` の `matrix.include` | arm64 の行を i686・x64 と同じ並びに足す | 1.1, 1.2, 1.7 |
| Arm64BuildStep | `build.yml` job `build` の新しい step | 開発者の環境をこの step の中だけで作り、release の `pasta_shiori` をビルドする | 1.2, 1.3, 1.4 |
| Arm64StepGuards | `build.yml` job `build` の既存 3 step の `if:` | arm64 の行でテストと素のビルドを走らせない | 1.4, 1.5, 1.6 |
| SteeringCiNote | `tech.md` の「CI/CD」・`doc/TEST_COVERAGE.md` の 6 節 | 3 行の並びと、arm64 はビルドだけであることを書く | 2.1, 2.2 |

### Arm64MatrixRow

```yaml
          - target: aarch64-pc-windows-msvc
            arch: arm64
```

- job の名前は `build-arm64` になる。必須のステータスチェックは無いので、名前が増えても PR の設定は変わらない。
- `Install Rust toolchain`（`targets: ${{ matrix.target }}`）・`Setup Rust cache`（`key: ${{ matrix.target }}`）は変えずに、そのまま arm64 にも効く。
- `Set Japanese locale for Shift-JIS support` は条件を付けずに残す（害が無く、条件を増やさない）。

### Arm64BuildStep

契約:

- 入力: ランナーの Visual Studio（vswhere の `-requires Microsoft.VisualStudio.Component.VC.Tools.ARM64` で見つかるもの）、`aarch64-pc-windows-msvc` の Rust の target。
- 出力: `target/aarch64-pc-windows-msvc/release/pasta.dll`。
- 失敗: VS が見つからない・vcvarsall が失敗する・cargo が失敗する、のどれでも、step は 0 でない終了の状態で終わり、行が失敗する。
- 環境: vcvarsall が置く変数は、この step の `cmd` のプロセスの中だけにある。

形（実装で細部を詰める）:

```yaml
      # LuaJIT の msvcbuild.bat は vcvarsall の変数でクロスを見分ける。他の行・step へ漏らさないよう、この step の中で当てる。
      - name: Build pasta_shiori (arm64)
        if: matrix.arch == 'arm64'
        shell: cmd
        run: |
          for /f "usebackq delims=" %%i in (`"%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.ARM64 -property installationPath`) do set "VSPATH=%%i"
          if not defined VSPATH exit /b 1
          call "%VSPATH%\VC\Auxiliary\Build\vcvarsall.bat" x64_arm64 || exit /b 1
          cargo build --release --target ${{ matrix.target }} -p pasta_shiori || exit /b 1
```

- `.cargo/config.toml` の `[target.aarch64-pc-windows-msvc]` の `+crt-static` は、cargo が自分で読む。step から rustflags は渡さない（1.3）。
- `shell: cmd` の失敗は最後のコマンドの終了の状態でしか決まらないので、行ごとに `|| exit /b 1` で止める。

### Arm64StepGuards

| 既存の step | 付ける条件 | 理由 |
|-------------|-----------|------|
| Build pasta_shiori | `if: matrix.arch != 'arm64'` | arm64 は Arm64BuildStep で作る。素のビルドは LuaJIT で落ちる |
| Run tests | `if: matrix.arch != 'arm64'` | x64 のランナーは arm64 のテストの exe を起こせない（1.6） |
| Run FFI tests with LongPathsEnabled=0 | `if: matrix.arch != 'arm64'` | 同上 |

- `Clippy`・`Install shiori4-testhost`・`SHIORI/4 v3 round trip` は既に `if: matrix.arch == 'x64'` なので、arm64 の行では動かない。変えない。
- `Upload artifact` は条件を付けずに残す。arm64 の行も x64 と同じく artifact `pasta-dll-arm64`（7 日）を上げる。`pasta-dll-*` を受け取る job は `build.yml`・`release.yml` のどちらにも無い（受け取るのは `pasta-recipe-zips`・`release-assets` だけ）ので、関門の実行の中でも名前はぶつからない。
- i686・x64 の行では、3 つの条件はどれも真なので、step の並びと中身は今のままになる（1.5）。

### SteeringCiNote

`tech.md` の「CI/CD」の 2 行を直す。

- DLL ビルド: 「マトリックスビルド: x86（`i686-pc-windows-msvc`）＋ x64（`x86_64-pc-windows-msvc`）＋ arm64（`aarch64-pc-windows-msvc`）。arm64 の行は x64 のランナーからのクロスで、vcvarsall `x64_arm64` をそのビルドの step の中だけで当て（LuaJIT の `msvcbuild.bat` が要る）、ビルドだけでテストを走らせない。x64 の行で `shiori4-testhost` による版 3 の 1 往復」
- アーティファクト: `pasta-dll-x86`, `pasta-dll-x64`, `pasta-dll-arm64`（7 日間保持）

あわせて、`doc/TEST_COVERAGE.md` の「6. CI/CD テスト環境」の「ビルドマトリックス」の表に arm64 の行（テスト実行は「ビルドのみ」、アーティファクトは `pasta-dll-arm64`）を足す。同じ表の x86 の行の「ビルドのみ」は古い（x86 の行もテストを走らせている）ので、x64 と同じ書き方に直す。上の「GitHub Actions ワークフロー」の表の説明も「x86/x64/arm64 DLL ビルド・テスト」にする。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ方 |
|-------------|---------|------------|---------|
| 1.1 | 並びに arm64 の行を足す | Arm64MatrixRow | `build.yml` の差分。実行に `build-arm64` が出る |
| 1.2 | どの起動でも release でビルドし、失敗で落ちる | Arm64MatrixRow, Arm64BuildStep | `build.yml` の `on:` は変えない（push・PR・`workflow_dispatch`・`workflow_call`）。step の `\|\| exit /b 1` |
| 1.3 | 静的 CRT の指定のままビルド | Arm64BuildStep | rustflags を渡さない。`.cargo/config.toml` の差分が無い |
| 1.4 | 開発者の環境を arm64 のビルドだけに閉じる | Arm64BuildStep, Arm64StepGuards | vcvarsall は `cmd` の step の中だけ。`$GITHUB_ENV` に書かない。x86・x64 の行が今のとおり通る |
| 1.5 | i686・x64 の今の検査を続ける | Arm64StepGuards | 条件は `!= 'arm64'` だけ。x86・x64 の行の step の並びが今と同じ |
| 1.6 | arm64 の行はテストを走らせない | Arm64StepGuards | arm64 の実行の記録で、テストの 2 step が skipped |
| 1.7 | 手動の起動でタグ無しに動く | Arm64MatrixRow | `gh workflow run build.yml --ref <ブランチ>` の実行が `build-arm64` を含んで緑 |
| 2.1 | `tech.md` に 3 行とビルドだけを書く | SteeringCiNote | `tech.md` の差分 |
| 2.2 | `TEST_COVERAGE.md` の表を 3 行に | SteeringCiNote | `doc/TEST_COVERAGE.md` の差分 |

## Error Handling

| 失敗 | 起き方 | 結果 |
|------|-------|------|
| VS の ARM64 の構成要素が無い | vswhere が何も返さない | `VSPATH` が無く `exit /b 1`。行が失敗 |
| vcvarsall の失敗 | `call` が 0 でない | `exit /b 1`。行が失敗 |
| arm64 のビルドの失敗（LuaJIT・リンク・Rust） | cargo が 0 でない | `exit /b 1`。行が失敗。`fail-fast: false` なので i686・x64 の行は最後まで走る |

## Testing Strategy

- **手元（実装の前）**: x64 の開発機で、Arm64BuildStep の `run:` をそのまま `.cmd` のファイルに写し、`cmd /D /E:ON /V:OFF /C`（Actions の `shell: cmd` と同じ形）で走らせて通ることを確かめる（1.2・1.3）。2026-12-08 の設計の話し合いの前に、一度通した（vswhere が VS 18 Community を返し、vcvarsall `x64_arm64` の中で `cargo build` が成功）。実装の後に、確定した `run:` でもう一度通す。
- **CI（完成の証拠）**: 作業のブランチで `gh workflow run build.yml --ref <ブランチ>` を起こし、次を実行の記録で確かめる。
  - `build-arm64` が成功し、`Build pasta_shiori (arm64)` が走り、`Build pasta_shiori`・`Run tests`・`Run FFI tests with LongPathsEnabled=0` が skipped（1.1・1.2・1.6・1.7）。
  - `build-x86`・`build-x64` が成功し、step の並びが今と同じ（clippy・版 3 の 1 往復は x64 で走る）（1.4・1.5）。
  - ほかの job も含め、実行全体が成功。実行の URL を残す（完成の定義）。
- **自動テストは足さない**: 変更は CI の設定だけで、確かめは CI の実行そのものである。

## Performance

- arm64 の行は別の job として並んで走る。LTO の `pasta_shiori` の release のビルド 1 回分の時間（数分〜十数分）が、実行全体の終わりを延ばしうる。テストを走らせないので、x64 の行より短い見込み。
- rust-cache に `aarch64-pc-windows-msvc` の key が 1 つ増える。
- リリース CI の関門（gate）にも同じ行が入る（開発者が受け入れ済み）。
