# Requirements Document

## Project Description (Input)

pasta が配っている SHIORI の本体は、32 ビット（i686）の `pasta.dll` 1 つだけである。areka は 64 ビットのベースウェアで、x64 と arm64 の Windows で動く。32 ビットの SHIORI は 32 ビットの helper のプロセスを起こして読むしかなく、arm64 の Windows では 32 ビットの DLL も x64 の DLL もエミュレーションで動く。開発者は、x64 版と arm64 版の pasta.dll を 32 ビット版と同じリリースで出し、見本ゴースト（hello-pasta）とスターターに、areka の探し方（shiori4 の名前の決まり）に合う名前 `pasta.x64.dll`・`pasta.arm64.dll` で同梱したい。作者も自分のゴーストに同じ名前で同梱でき、手順がマニュアルにある形にする。SSP 向けの 32 ビットの `pasta.dll` は、名前も中身も今のまま出す（`brief.md`。2026-10-23 の `/kiro-discovery`、2026-12-08 の棚卸の再測定）。

## Introduction

この spec は、pasta.dll を 3 つの arch（i686・x64・arm64）で作り、手元の作成（`release.bat`）とリリース CI が同じ一式を作るようにする。3 つの DLL を、見本ゴーストの `.nar`・スターターの `.nar`・SHIORI の本体の配布物に、shiori4 の名前の決まりの名前で入れ、リリース CI の検査と、作者向けのマニュアルを合わせる。

**前提**:

- 名前の決まりは、shiori4 の教科書の配布の決まり（`doc/textbook/distribution.md`。abi-conventions の論点 12）に従う。`pasta.dll` に対して、x64 の Windows のホストは `pasta.x64.dll` → `pasta.dll` の順に、arm64 の Windows のホストは `pasta.arm64.dll` →（x64 のプロセスを起こせるホストだけ）`pasta.x64.dll` → `pasta.dll` の順に探す。この spec は名前の決まりを変えない。
- 先に要る `shiori4-v3-portable`（版 3 の入口）と `ponytail-shiori`（SHIORI/3.0 の書き出しの型を C の `long`・i32 の `BOOL` に合わせる）は、どちらも完了している。x64・arm64 の pasta.dll は、その入口と型のまま作る。
- 2026-12-08 に確かめた事実: x64 の開発機で `aarch64-pc-windows-msvc` の `pasta_shiori` をそのまま作ると、LuaJIT のビルド（`msvcbuild.bat`）が arm64 のコンパイラで作ったホストの道具を x64 で起こせずに失敗する。Visual Studio の x64→arm64 の開発者の環境の中で同じ作成を行うと通り、できた DLL は機械の種類が arm64 で、VC++ ランタイムの DLL を読まない（静的 CRT が効く）。x64 も同じく作れる。arm64 の作成をどの環境で行うか（開発者の環境に入るか、arm64 のランナーで作るか）は設計で決める（OPEN QUESTION 2）。
- 版は決まっていない。この spec は、0.7.0 のウェーブ 1 に割り込みとして入る（2026-12-08 開発者の決定）。3 つの DLL を初めて配る版は、この spec が入った後の最初のリリースである。

用語:

- **arch**: pasta.dll が動く Windows の CPU の種類。`i686`（32 ビット）・`x64`（64 ビットの Intel・AMD）・`arm64`（64 ビットの ARM）の 3 つ。
- **3 つの DLL**: `pasta.dll`（i686）・`pasta.x64.dll`（x64）・`pasta.arm64.dll`（arm64）。
- **手元の作成**: 見本ゴーストの `release.bat`（とそれが呼ぶ `release.ps1`）。開発機で配布物一式を作る。
- **リリース CI**: リリースタグの push で動く `.github/workflows/release.yml`。
- **main の CI**: push・PR・手動の起動で動き、リリース CI の関門としても呼ばれる `.github/workflows/build.yml`。
- **機械の種類**: DLL の PE ヘッダにある、その DLL が動く CPU の種類（i686 = `0x014C`、x64 = `0x8664`、arm64 = `0xAA64`）。
- **2 つの .nar**: `hello-pasta.nar`（見本ゴースト）と `pasta-starter.nar`（入門の出発点 `my-ghost`）。

## Boundary Context

- **In scope**:
  - x64・arm64 の pasta.dll の作成（静的 CRT。32 ビット版と同じソース・同じ版）。
  - 手元の作成とリリース CI が、3 つの DLL を含む同じ一式を作ること。
  - 2 つの .nar と SHIORI の本体の配布物への、3 つの DLL の同梱。第三者のライセンスの表示を 3 つの arch に合わせること。
  - リリース CI の配布物の検査（3 つの DLL の在りか・機械の種類・VC++ ランタイムを読まないこと）。
  - タグを打たずに、リリース CI と同じ作成を CI で確かめられること。main の CI での x64・arm64 の見張り。
  - マニュアル（ダウンロードのページ、自分のゴーストへの arch ごとの DLL の同梱のしかた、`[loader] ffi = true` で作者の DLL を読むときの arch の注意）と、steering・リリースの手順書の記述。
  - 作った DLL をリポジトリに入れないこと（追跡の対象から外す）。
- **Out of scope**:
  - Windows 以外の共有ライブラリ（`libpasta.*.so`・`libpasta.dylib`）の配布。
  - areka の側の探し方と helper の作り（areka が持つ）。名前の決まりそのもの（areka と shiori4 が持つ）。
  - shiori4 の入口と SHIORI/3.0 の書き出しの中身（`shiori4-v3-portable`・`ponytail-shiori` が完了済み）。
  - `pasta_check` の arm64・Windows 以外への対応（`pasta_check.zip` は x64 のまま）。
  - SSP の 32 ビットの `pasta.dll` の名前・作り方・descript.txt の `shiori,pasta.dll` の変更。
  - debug 用の別の DLL（debug は同じ DLL の opt-in のまま。arch ごとに出荷物は 1 種類）。
  - リリースタグを打って本当のリリースを行うこと（`release` スキルが持つ）。
  - areka での x64・arm64 の実機の確認（後で areka の側で行う）。
- **Adjacent expectations**:
  - ルートの `.cargo/config.toml` の arm64 の静的 CRT の指定は、`pasta-recipe-multiarch` が入れた。この spec は在るのを確かめるだけで、足し直さない。
  - 割り込みの約束（2026-12-08）: `novel-talk-flow` のファイル（`pasta_lua` の Lua・`code_gen/`・`sakura_script/`・`loader/config/`・`validate/`）を触らない。`Cargo.lock` と `tech.md` の依存を足さない。0.7.0 のリリースまでに入らなければ、リリースを先にし、この spec はその後に入る。
  - 入った版のリリースの本文に、64 ビット・arm64 の pasta.dll を見どころとして載せることは、この spec の完了の作業で「次のリリースへの申し送り」に書く（見どころそのものは `release` スキルが書く）。
  - `completed/` の下の spec の記録は、過去の決定の記録として書き換えない。
- **作業の制約**: `.claude/skills/` の下（`pasta-check` スキル）の書き換えが作業の環境の分類器に拒まれたときは、回避の手段を探さず、入った分と残りを示して開発者の許可を求める。
- **完成の定義**: 3 つの DLL を含む一式が、手元の作成と、タグを打たない CI の確かめ（Requirement 6）の両方で作成と検査を通った記録がそろったとき、この spec は完成とする。

## Requirements

### Requirement 1: 3 つの arch の pasta.dll

**Objective:** As a areka の利用者, I want 自分の Windows の arch で直接動く pasta.dll があること, so that 32 ビットの helper やエミュレーションを通さずにゴーストを動かせる

#### Acceptance Criteria

1. The 手元の作成とリリース CI shall i686・x64・arm64 の 3 つの arch の pasta.dll を、同じソースから作る。
2. The 手元の作成とリリース CI shall 3 つの DLL の版（ファイルの版・製品の版）を、どれもリポジトリの版にそろえる。
3. The 手元の作成とリリース CI shall `pasta.dll` を機械の種類が i686、`pasta.x64.dll` を x64、`pasta.arm64.dll` を arm64 の DLL にする。
4. The 手元の作成とリリース CI shall 3 つの DLL を、どれも VC++ の再頒布可能パッケージを入れていない Windows で読める形（VC++ ランタイムを DLL に静的に入れた形）で作る。対象は Microsoft がサポートしている Windows（Windows 10・11）で、その OS の部品である UCRT は DLL で読んでよい。
5. The 手元の作成とリリース CI shall 32 ビットの `pasta.dll` を、今と同じ名前・同じ arch・同じ作り方で作り、SSP の読み方を変えない。
6. The 手元の作成とリリース CI shall arch ごとに出荷する DLL を 1 種類にする（debug は同じ DLL の opt-in の機能のまま）。

### Requirement 2: 手元での一式の作成

**Objective:** As a 開発者, I want `release.bat` を実行するだけで 3 つの DLL を含む一式が手元にできること, so that リリースの前に、リリース CI と同じ一式を手元で確かめられる

#### Acceptance Criteria

1. When 開発者が `release.bat` を実行したとき, the 手元の作成 shall 開発者が Visual Studio の開発者用のコマンドプロンプトを自分で開かなくても、3 つの DLL を作り、見本ゴーストの `ghost/master/` に `pasta.dll`・`pasta.x64.dll`・`pasta.arm64.dll` の名前で置く。
2. When 手元の作成が成功したとき, the 手元の作成 shall リリース CI と同じ名前・同じ中身の並びの配布物を `release/` に作る。
3. If ある arch の作成に要る道具（Rust のターゲット・Visual Studio のその arch の構成要素）が開発機に無いとき, the 手元の作成 shall 無い道具とその入れ方を示して終了コード 1 で止まる。
4. If 3 つの DLL のどれかの作成が失敗したとき, the 手元の作成 shall 失敗した arch を示して終了コード 1 で止まり、残りの段へ進まない。
5. Where 開発者が DLL の作成を飛ばす指定（`-SkipDllBuild`）をしたとき, the 手元の作成 shall 作り済みの 3 つの DLL を使い、どれかが無ければ無い DLL の名前を示して終了コード 1 で止まる。
6. The 手元の作成 shall 段の見出しと番号、`release.bat` の説明、文書の段の並びを、増えた作成の段に合わせて一致させる。
7. The リポジトリ shall 手元の作成が見本ゴーストに置く `pasta.x64.dll`・`pasta.arm64.dll` を、`pasta.dll` と同じく追跡の対象から外す（コミットしない）。
8. While 見本ゴーストの `ghost/master/` に 3 つの DLL が置かれているとき, the 見本ゴーストの既存のテスト shall 今と同じ結果で通る。

### Requirement 3: 2 つの .nar への同梱

**Objective:** As a ゴーストの利用者, I want 見本ゴーストとスターターに 3 つの DLL が入っていること, so that SSP でも areka の x64・arm64 でも、同じ .nar をそのまま入れて動かせる

#### Acceptance Criteria

1. The 手元の作成とリリース CI shall `hello-pasta.nar` の `ghost/master/` に、`pasta.dll`・`pasta.x64.dll`・`pasta.arm64.dll` の 3 つを入れる。
2. The 手元の作成とリリース CI shall `pasta-starter.nar` の `ghost/master/` に、`hello-pasta.nar` と同じ 3 つの DLL を入れる。
3. The 手元の作成とリリース CI shall 2 つの .nar の `ghost/master/THIRD_PARTY_LICENSES.txt` を、3 つの DLL のどれかに入っている部品をすべて含む表示にする。
4. The 2 つの .nar shall descript.txt の SHIORI の指定を `shiori,pasta.dll` のままにする（arch ごとの DLL は、ホストが名前の決まりで探す）。
5. If `hello-pasta.nar` の大きさが決めた上限を超えたとき, the 手元の作成とリリース CI shall 大きさと上限を示して終了コード 1 で止まる。上限は 12 MB（12,582,912 バイト）とする。今の 7 MB では 3 つの DLL を入れた .nar が収まらない（v0.6.6 の .nar は 3,677,748 バイト、x64・arm64 の DLL は圧縮して各約 2.0〜2.1 MB で、合わせて約 7,779,000 バイトの見込み。2026-12-08 の実測）。上限は、置き間違いや無圧縮の絵を捕まえる歯止めとして置く（仮定。OPEN QUESTION 3）。
6. When hello-pasta のネットワーク更新の置き場所がリリースの `hello-pasta.nar` から作られたとき, the ネットワーク更新 shall 3 つの DLL を更新の対象のファイルとして載せる。

### Requirement 4: SHIORI の本体の配布物

**Objective:** As a ゴースト作者, I want 自分のゴーストに入れる 3 つの DLL を 1 つの配布物で取れること, so that 自分のゴーストを SSP と areka の x64・arm64 のどれでも動く形にできる

#### Acceptance Criteria

1. The リリース CI shall `pasta.dll.zip` に、`pasta.dll`・`pasta.x64.dll`・`pasta.arm64.dll`・`THIRD_PARTY_LICENSES.txt` の 4 つだけを入れる（arch ごとに配布物を分けない。OPEN QUESTION 1）。
2. The リリース CI shall `pasta.dll.zip` の `THIRD_PARTY_LICENSES.txt` を、3.3 と同じ、3 つの DLL の部品をすべて含む表示にする。
3. The リリース CI shall `pasta.dll.zip` の 3 つの DLL を、2 つの .nar に入れた 3 つの DLL と同じものにする。
4. The リリース CI shall GitHub Release の添付の名前と数（配布物 8 つと詳しいリリースノートの、合わせて 9 つ）を変えない。

### Requirement 5: リリース CI の配布物の検査

**Objective:** As a 開発者, I want DLL の取り違え・欠け・動的な CRT への戻りを、リリース CI が公開の前に見つけること, so that 間違った arch の DLL や、VC++ ランタイムを要る DLL を作者に配らない

#### Acceptance Criteria

1. When リリース CI が配布物を作り終えたとき, the リリース CI shall 公開の job へ進む前に、`pasta.dll.zip` と 2 つの .nar の中の 3 つの DLL について、在りか・機械の種類・VC++ ランタイムを読まないことを検査する。
2. If `pasta.dll.zip` の中身が 4.1 の 4 つでないとき, the リリース CI shall 見つけた中身を示して失敗する。
3. If `hello-pasta.nar` に 3 つの DLL のどれかが無いとき, the リリース CI shall 無い DLL の名前を示して失敗する。
4. If `pasta-starter.nar` の中身が、決まった並び（今の並びに `pasta.x64.dll`・`pasta.arm64.dll` を足したもの）と過不足なく一致しないとき, the リリース CI shall 足りないものと余計なものを示して失敗する。
5. If ある DLL の機械の種類が、その名前の arch と違うとき, the リリース CI shall その配布物と DLL の名前、期待した機械の種類と実際の機械の種類を示して失敗する。
6. If ある DLL が VC++ ランタイムの DLL（`vcruntime*.dll`・`msvcp*.dll` など。UCRT は含めない）を読み込む形で作られているとき, the リリース CI shall その DLL の名前と読み込む DLL の名前を示して失敗する。
7. When 検査で複数の問題が見つかったとき, the リリース CI shall 最初の 1 つで止めずに、見つけた問題をすべて示してから失敗する。
8. If 配布物の検査が失敗したとき, the リリース CI shall crates.io・Marketplace・GitHub Release のどこにも公開しない。
9. The リリース CI shall 3 つの DLL を作る間に `Cargo.lock` が書き換わったときに失敗する、今の検査を保つ。

### Requirement 6: タグを打たない確かめと main の CI の見張り

**Objective:** As a 開発者, I want リリースタグを打たずに、リリース CI と同じ作成と検査を CI で通せること, so that 試す口の無いリリース CI の新しい段が、本当のリリースの日に初めて壊れることが無い

#### Acceptance Criteria

1. When main の CI が push・PR・手動の起動で動くとき, the main の CI shall リリース CI と同じ手順（同じ種類のランナー・同じ作成の環境）で、x64・arm64 の pasta.dll を作り、作れなければ失敗する。
2. The main の CI とリリース CI shall 3 つの DLL の作成と 5.5・5.6 の検査に、同じ手順を使う（片方だけを直すと食い違う形にしない）。
3. When 開発者が作業のブランチで main の CI を手動で起動したとき, the main の CI shall リリースタグを要らずに 3 つの DLL の作成（1.1）と 5.5・5.6 の検査を行い、どこにも公開しない。
4. When main の CI が動くとき, the main の CI shall 6.1 で作った arm64 の pasta.dll を arm64 のランナーで読み、版 3 の入口で 1 往復（読み込み・要求・応答・解放）できることを確かめる。
5. When main の CI が動くとき, the main の CI shall arm64 のランナーで pasta のワークスペースの Rust のテストを走らせ、失敗すれば失敗する（OPEN QUESTION 4。arm64 のランナーで走らせられないと分かったときは、黙って外さずに開発者に戻して決め直す）。
6. The main の CI shall i686・x64 の今の作成・テスト・x64 の版 3 の 1 往復を、今のとおり続ける。
7. When リリース CI が関門として main の CI を呼ぶとき, the main の CI shall 6.1・6.4・6.5 も関門に含める。
8. The main の CI shall 作業のブランチで成功した実行の記録（実行の URL）を、spec の完了の証拠として残せる形にする。

### Requirement 7: 作者向けの文書

**Objective:** As a ゴースト作者, I want 3 つの DLL の取り方と、自分のゴーストへの入れ方をマニュアルで読めること, so that 自分のゴーストを SSP と areka の x64・arm64 で動く形にできる

#### Acceptance Criteria

1. The マニュアルのダウンロードのページ shall 「SHIORI の本体」の節と「やりたいこと → 取るファイル」の表の行で、`pasta.dll.zip` に 3 つの DLL が入っていることと、それぞれがどのホスト向けか（`pasta.dll` は SSP などの 32 ビットのホスト、`pasta.x64.dll`・`pasta.arm64.dll` は 64 ビットのホスト）を示す。
2. The マニュアル shall 自分のゴーストの `ghost/master/` に 3 つの DLL を同じ名前で置くこと、descript.txt の SHIORI の指定は `shiori,pasta.dll` のままでよいこと、64 ビットのホストが名前の決まりの順に探すことを示す。
3. The マニュアル shall `[loader] ffi = true` で作者が自分の DLL を読むとき、作者の DLL の arch を、ホストが選んで読んだ pasta.dll の arch と合わせなければ読めないことを示す。
4. If マニュアルの見出しを変えてアンカーが変わったとき, the マニュアル shall そのアンカーを指す章を同じ変更で直し、マニュアルのリンクの検査を通す。
5. The steering の `tech.md`・`structure.md`、見本ゴーストの `README.md`・リリースの手順書 `RELEASE.md`、`pasta-check` スキルの手順と配布物の記述、arm64 の静的 CRT の指定を pasta-recipe のためと説明している所（ルートの `.cargo/config.toml` のコメント・マニュアルの `internals/shiori.md`） shall 手元の作成の段・`pasta.dll.zip` と 2 つの .nar の中身・main の CI の DLL の作成を、変わった後の形で書く。
