# Requirements Document

## Project Description (Input)

pasta が配っている SHIORI の本体は、32 ビット（i686）の `pasta.dll` 1 つだけである。areka は 64 ビットのベースウェアで、x64 と arm64 の Windows で動く。discovery（2026-10-23）は、x64 版と arm64 版の pasta.dll を配ることを目指した（`brief.md`）。

2026-12-08 の要件の話し合いで、開発者は配布を変えないと決めた。今は 64 ビットの pasta.dll が実際に使われる場所が無いためである。この spec でやることは、arm64 の pasta.dll がビルドできることを確かめ、それを main の CI で見張るところまでとする。

## Introduction

main の CI（`.github/workflows/build.yml`）は、push・PR のたびに i686 と x64 の `pasta_shiori` をビルドしている。リリース CI も、この CI を関門として呼ぶ。arm64 の `pasta_shiori` は、今どこでもビルドしていない。この spec は、main の CI のビルドの並びに arm64 を x64 と同じ形で足す。これで、arm64 のビルドが壊れたことに、PR とリリースの関門で気づける。

**前提**（2026-12-08 に確かめた事実）:

- x64 の開発機で、`aarch64-pc-windows-msvc` の `pasta_shiori` をそのままビルドすると失敗する。LuaJIT のビルド（luajit-src の `msvcbuild.bat`）が、ホストで動かす道具を arm64 のコンパイラで作ってしまい、x64 の機械では起こせないためである。
- Visual Studio の x64→arm64 の開発者の環境（`vcvarsall.bat x64_arm64`）の中で同じビルドを行うと通る。できた DLL は、機械の種類が arm64 で、VC++ ランタイムの DLL を読まない（静的 CRT が効いている）。
- `msvcbuild.bat` は、その環境の変数（`VSCMD_ARG_HOST_ARCH`・`VSCMD_ARG_TGT_ARCH`・`VSINSTALLDIR`）を見て、x64→arm64 かどうかを判断する。この変数が i686・x64 のビルドに漏れると、そちらが壊れる。
- ルートの `.cargo/config.toml` には、arm64 の静的 CRT の指定が既にある（`pasta-recipe-multiarch` が入れた）。

用語:

- **main の CI**: push・PR・手動の起動で動き、リリース CI の関門としても呼ばれる `.github/workflows/build.yml`。
- **ビルドの並び**: main の CI の job `build` の matrix。今は i686（`arch: x86`）と x64（`arch: x64`）の 2 行がある。

## Boundary Context

- **In scope**:
  - main の CI のビルドの並びへの arm64 の行の追加と、arm64 の `pasta_shiori` のビルドが通ること。
  - steering の CI の記述を、増えた行に合わせること。
- **Out of scope**:
  - 配布物の変更。`pasta.dll.zip`・`hello-pasta.nar`・`pasta-starter.nar`・ネットワーク更新・GitHub Release の添付は、今のままにする（2026-12-08 開発者の決定）。
  - 手元の作成（`release.bat`・`release.ps1`）とリリース CI（`release.yml`）の変更。
  - マニュアルの変更（配布が変わらないので、作者向けの案内は要らない）。
  - arm64 の DLL の試験（テスト・版 3 の 1 往復・PE の機械の種類や VC++ ランタイムの検査）。この spec は、ビルドが通ることの確認までとする。
  - x64・arm64 の pasta.dll の配布（いつか配ると決めたときに、別に起票する）。
  - Windows 以外の共有ライブラリ、areka の側の探し方、areka での実機の確認。
- **Adjacent expectations**:
  - ルートの `.cargo/config.toml` の arm64 の静的 CRT の指定は、在るのを確かめるだけで、足し直さない。
  - 割り込みの約束（2026-12-08）: `novel-talk-flow` のファイル（`pasta_lua` の Lua・`code_gen/`・`sakura_script/`・`loader/config/`・`validate/`）を触らない。`Cargo.lock` と `tech.md` の依存を足さない。
  - `completed/` の下の spec の記録は、過去の決定の記録として書き換えない。
- **完成の定義**: 作業のブランチで main の CI を手動で起動し（`gh workflow run build.yml --ref <ブランチ>`）、arm64 の行を含むすべての行が成功した実行の記録（実行の URL）がそろったとき、この spec は完成とする。

## Requirements

### Requirement 1: main の CI での arm64 のビルドの見張り

**Objective:** As a 開発者, I want arm64 の pasta.dll がビルドできなくなったことに、PR とリリースの関門で気づけること, so that いつか arm64 版を配ると決めたときに、作り方が壊れていない状態から始められる

#### Acceptance Criteria

1. The main の CI shall ビルドの並びに、arm64（`aarch64-pc-windows-msvc`）の行を、i686・x64 の行と同じ並びに足す。
2. When main の CI が push・PR・手動の起動・リリース CI の関門として動くとき, the arm64 の行 shall `pasta_shiori` を release のプロファイルでビルドし、ビルドできなければ失敗する。
3. The arm64 の行 shall ルートの `.cargo/config.toml` の静的 CRT の指定のまま、`pasta_shiori` をビルドする。
4. The main の CI shall arm64 のビルドのための開発者の環境を、arm64 の行のビルドだけに閉じる。i686・x64 の行のビルドに影響させない。
5. The main の CI shall i686・x64 の行の今のビルド・テスト・clippy・版 3 の 1 往復を、今のとおり続ける。
6. The arm64 の行 shall テストを走らせない（ビルドが通ることの確認までとする）。
7. When 開発者が作業のブランチで main の CI を手動で起動したとき, the main の CI shall リリースタグを要らずに arm64 の行を含めて動く。

### Requirement 2: 記述の追従

**Objective:** As a 開発者, I want steering の CI の説明が、増えた arm64 の行を含んでいること, so that 後の spec が main の CI の形を正しく読める

#### Acceptance Criteria

1. The steering の `tech.md` shall main の CI のビルドの並びが i686・x64・arm64 の 3 行であることと、arm64 の行はビルドだけでテストを走らせないことを書く。
2. The `doc/TEST_COVERAGE.md` の CI のビルドの表 shall 同じ 3 行の並びと、行ごとのテストの有無を、今の main の CI のとおりに書く。
