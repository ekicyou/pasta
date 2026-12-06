# pasta.baseware

> 【クローディア】舞台を貸してくださるベースウェアがどなたか、確かめる道具ですわ。名前と版さえ分かれば、相手に合わせて出す物を変えられますの。

> 【アンソニー】SSP でございますか、areka でございますか、と伺うわけでございますね。

---

`pasta.baseware` は、ゴーストを動かしているベースウェアの名前と版を返す、ランタイム同梱の Lua モジュールである。ベースウェアが areka かどうか、版が指定の版以上かを 1 か所で判定できる。

```lua
local BASEWARE = require("pasta.baseware")

if BASEWARE.is_areka() then
    -- areka のときだけの処理
end
```

## 読み込み方

`require("pasta.baseware")` で読む。`scripts/` 配下のスクリプトと、辞書の Lua ブロックから使える。

## 値の出どころ

- SHIORI のイベント `basewareversion` が届くたびに、Reference0 を版、Reference1 を名前として覚える。届いたイベントは今までどおり扱われ、同じ名前のシーンや登録したハンドラも呼ばれる。
- 覚えた値は予約グローバル変数 `＄＊pasta_baseware_name`・`＄＊pasta_baseware_version` に保存される（[予約グローバル変数](../../grammar/variables.md#予約グローバル変数pasta_-で始まる名前とデバッグdebug)）。SHIORI を読み直しても、ゴーストを起動し直しても、次に届くまで同じ値を返す。
- まだ一度も届いていなければ、名前も版も無い。

## 関数

| 関数 | 戻り値 | 内容 |
| ---- | ------ | ---- |
| `BASEWARE.name()` | 文字列か `nil` | ベースウェアの名前。届いていない・空の文字列なら `nil` |
| `BASEWARE.version()` | 文字列か `nil` | ベースウェアの版。名前が `nil` なら `nil` |
| `BASEWARE.is_areka()` | 真偽値 | 名前が `areka` なら `true`。英字の大小を区別せず、版は見ない |
| `BASEWARE.at_least(v)`・`BASEWARE.at_least(主, 副, 修正)` | 真偽値 | 版が指定の版以上なら `true` |

`at_least` は版を主・副・修正の 3 つの数として比べる。

- `v` は `"1.2.3"` の形の文字列で渡す。数で渡すときは主・副・修正を別の引数にする。
- 版の文字列は頭から `数.数.数` を読み、欠けた所は 0 とする。`"2.6"` は `2.6.0`、`"1.2.3-beta"` は `1.2.3` である。
- 版が無い・頭が数でないときは `false` を返す。

```lua
local BASEWARE = require("pasta.baseware")

-- basewareversion の Reference0 が "2.6.89"、Reference1 が "SSP" のとき
BASEWARE.name()             -- "SSP"
BASEWARE.version()          -- "2.6.89"
BASEWARE.is_areka()         -- false
BASEWARE.at_least("2.6")    -- true
BASEWARE.at_least(2, 7)     -- false
```

---

> 【したり顔】相手を知れば、出す物を迷いませんわ。届いた名前と版は覚えておきますから、読み直しの後もお任せくださいまし。

> 【アンソニー】では、ご挨拶の手配も相手に合わせて整えておきます。
