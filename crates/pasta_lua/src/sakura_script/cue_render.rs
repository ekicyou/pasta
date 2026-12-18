//! cue のトークン 1 つを pasta が持つ形のタグの文字列にし、cue の文脈の仮の値を更新する。

use super::builder::{BuildKeys, build_keys};
use super::tag::{
    arg_str, concat_piece, format_d, format_d_num, lua_tostring, num_text, push_bang, type_error,
};
use mlua::{IntoLua, Lua, LuaString, MultiValue, Table, Value};
use std::cell::OnceCell;

/// 殻が集めた値（`build_env.lua` の表を 1 回読んだ物）
pub(crate) struct CueEnv {
    pub cue_state: Value,
    pub save: Value,
    pub baseware: Value,
    pub balloon_warning: bool,
    pub no_spot_label: Value,
    pub formats: Option<Table>,
    pub call: Value,
    music: OnceCell<f64>,
    effect: OnceCell<f64>,
    areka: OnceCell<bool>,
}

#[derive(Clone, Copy)]
enum Category {
    Music,
    Effect,
}

impl Category {
    fn pending_key(self) -> &'static str {
        match self {
            Category::Music => "音量@曲",
            Category::Effect => "音量@効果音",
        }
    }

    fn save_key(self) -> &'static str {
        match self {
            Category::Music => "pasta_volume_music",
            Category::Effect => "pasta_volume_effect",
        }
    }
}

impl CueEnv {
    pub(crate) fn new(
        cue_state: Value,
        save: Value,
        baseware: Value,
        balloon_warning: bool,
        no_spot_label: Value,
        formats: Option<Table>,
        call: Value,
    ) -> Self {
        Self {
            cue_state,
            save,
            baseware,
            balloon_warning,
            no_spot_label,
            formats,
            call,
            music: OnceCell::new(),
            effect: OnceCell::new(),
            areka: OnceCell::new(),
        }
    }

    /// `build_env.lua` の `refresh` が返した表から作る
    pub(crate) fn from_table(env: &Table) -> mlua::Result<Self> {
        let formats = match env.raw_get("formats")? {
            Value::Table(t) => Some(t),
            Value::Nil => None,
            v => return Err(type_error("index", &v)),
        };
        Ok(Self::new(
            env.raw_get("cue_state")?,
            env.raw_get("save")?,
            env.raw_get("baseware")?,
            truthy(&env.raw_get::<Value>("balloon_warning")?),
            env.raw_get("no_spot_label")?,
            formats,
            env.raw_get("call")?,
        ))
    }

    /// `CUE_STATE.volume` と同じ。数で 0〜100 の外か数でなければ 100
    fn volume(&self, category: Category) -> mlua::Result<f64> {
        let cell = match category {
            Category::Music => &self.music,
            Category::Effect => &self.effect,
        };
        if let Some(&n) = cell.get() {
            return Ok(n);
        }
        let n = match index(&self.save, category.save_key())? {
            Value::Integer(i) => i as f64,
            Value::Number(n) => n,
            _ => 100.0,
        };
        let n = if (0.0..=100.0).contains(&n) { n } else { 100.0 };
        Ok(*cell.get_or_init(|| n))
    }

    /// `BASEWARE.is_areka` と同じ
    fn is_areka(&self) -> mlua::Result<bool> {
        if let Some(&b) = self.areka.get() {
            return Ok(b);
        }
        let b = match index(&self.save, "pasta_baseware_name")? {
            Value::String(s) => s.as_bytes().to_ascii_lowercase() == b"areka",
            _ => false,
        };
        Ok(*self.areka.get_or_init(|| b))
    }
}

fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

fn is_str(v: &Value, s: &str) -> bool {
    matches!(v, Value::String(x) if x.as_bytes() == s.as_bytes())
}

fn index(v: &Value, key: impl IntoLua) -> mlua::Result<Value> {
    match v {
        Value::Table(t) => t.raw_get(key),
        _ => Err(type_error("index", v)),
    }
}

fn table_of(v: Value) -> mlua::Result<Table> {
    match v {
        Value::Table(t) => Ok(t),
        v => Err(type_error("index", &v)),
    }
}

/// `ipairs` で読む並び
fn list(v: &Value) -> mlua::Result<Vec<Value>> {
    let Value::Table(t) = v else {
        return Err(type_error("index", v));
    };
    let mut out = Vec::new();
    for i in 1.. {
        let x: Value = t.raw_get(i)?;
        if x.is_nil() {
            break;
        }
        out.push(x);
    }
    Ok(out)
}

/// `v.args[i]`
fn arg_at(v: &Value, i: i64) -> mlua::Result<Value> {
    match index(v, "args")? {
        Value::Table(t) => t.raw_get(i),
        a => Err(type_error("index", &a)),
    }
}

fn nth(list: &[Value], i: usize) -> Value {
    list.get(i).cloned().unwrap_or(Value::Nil)
}

/// Lua の `tonumber(v)`
fn tonumber(lua: &Lua, v: &Value) -> mlua::Result<Option<f64>> {
    match v {
        Value::Integer(i) => Ok(Some(*i as f64)),
        Value::Number(n) => Ok(Some(*n)),
        Value::String(_) => lua.coerce_number(v.clone()),
        _ => Ok(None),
    }
}

fn number_of(v: &Value) -> Option<f64> {
    match *v {
        Value::Integer(i) => Some(i as f64),
        Value::Number(n) => Some(n),
        _ => None,
    }
}

fn bang(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    push_bang(&mut out, parts);
    out
}

/// `CUE_STATE.key_of` と同じ鍵
fn key_of(
    lua: &Lua,
    known: &Value,
    head: &[Value],
    target: &Value,
    args: &[Value],
) -> mlua::Result<Vec<u8>> {
    if is_str(known, "音量") {
        let mut key = "音量@".as_bytes().to_vec();
        let a = nth(args, 0);
        if truthy(&a) {
            key.extend(lua_tostring(lua, &a)?);
        }
        return Ok(key);
    }
    let mut key = Vec::new();
    for (i, h) in head.iter().enumerate() {
        if i > 0 {
            key.push(b',');
        }
        key.extend(concat_piece(lua, h)?);
    }
    key.push(b'@');
    if truthy(target) {
        key.extend(concat_piece(lua, target)?);
    }
    Ok(key)
}

/// `pending[key] or CUE_STATE.get(key)`
fn looked_up(env: &CueEnv, pending: &Table, key: &LuaString) -> mlua::Result<Value> {
    let v: Value = pending.raw_get(key)?;
    if truthy(&v) {
        return Ok(v);
    }
    match &env.cue_state {
        Value::Table(t) => t.raw_get(key),
        v => Err(type_error("index", v)),
    }
}

fn same_value(known: &Value, a: &[Value], b: &[Value]) -> bool {
    if is_str(known, "環境音") {
        return a.iter().all(|x| b.contains(x)) && b.iter().all(|x| a.contains(x));
    }
    a == b
}

fn value_of(
    lua: &Lua,
    k: &BuildKeys,
    head: &[Value],
    target: &Value,
    args: &[Value],
    actor: bool,
) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set(&k.head, lua.create_sequence_from(head.iter().cloned())?)?;
    t.raw_set(&k.target, target.clone())?;
    t.raw_set(&k.args, lua.create_sequence_from(args.iter().cloned())?)?;
    if actor {
        t.raw_set(&k.actor, true)?;
    }
    Ok(t)
}

/// 1 つの cue を形にする間に読む値（Lua の版の `c`）
struct Shape<'a> {
    lua: &'a Lua,
    env: &'a CueEnv,
    pending: &'a Table,
    known: &'a Value,
    head: &'a [Value],
    target: &'a Value,
    args: &'a [Value],
    prev: &'a Value,
    spots: Option<&'a Table>,
    cur_spot: &'a Value,
}

impl Shape<'_> {
    fn spot_of(&self, actor: &Value) -> mlua::Result<Value> {
        match (self.spots, actor) {
            (Some(t), a) if !a.is_nil() => t.raw_get(a),
            _ => Ok(Value::Nil),
        }
    }

    fn prev_args(&self) -> mlua::Result<Vec<Value>> {
        if !truthy(self.prev) {
            return Ok(Vec::new());
        }
        let args = index(self.prev, "args")?;
        if truthy(&args) {
            list(&args)
        } else {
            Ok(Vec::new())
        }
    }

    fn volume_of(&self, category: Category) -> mlua::Result<f64> {
        let v: Value = self.pending.raw_get(category.pending_key())?;
        if truthy(&v)
            && let Some(n) = tonumber(self.lua, &arg_at(&v, 2)?)?
        {
            return Ok(n);
        }
        self.env.volume(category)
    }

    fn option(&self, out: &mut Vec<u8>, name: &[u8], n: &Value) -> mlua::Result<()> {
        let mut volume = b"--volume=".to_vec();
        volume.extend(num_text(self.lua, n)?);
        push_bang(out, &[b"sound", b"option", name, &volume]);
        Ok(())
    }

    /// 鳴らすタグと、区分の音量が 100 でなければ直後の音量の指定
    fn sound(
        &self,
        out: &mut Vec<u8>,
        verb: &[u8],
        name: &Value,
        category: Category,
    ) -> mlua::Result<()> {
        let n = self.volume_of(category)?;
        let name = arg_str(name)?;
        push_bang(out, &[b"sound", verb, &name]);
        if n != 100.0 {
            self.option(out, &name, &Value::Number(n))?;
        }
        Ok(())
    }

    /// 対象のスコープへ移って出し、今の吹き出しが在ればそこへ戻る
    fn at_spot(&self, body: Vec<u8>) -> mlua::Result<Vec<u8>> {
        let spot = self.spot_of(self.target)?;
        if spot == *self.cur_spot {
            return Ok(body);
        }
        let mut out = format!("\\p[{}]", format_d(self.lua, &spot)?).into_bytes();
        out.extend(body);
        if !self.cur_spot.is_nil() {
            out.extend(format!("\\p[{}]", format_d(self.lua, self.cur_spot)?).into_bytes());
        }
        Ok(out)
    }

    fn zorder_of(&self, actor: &Value) -> mlua::Result<f64> {
        if actor == self.target {
            return Ok(tonumber(self.lua, &nth(self.args, 0))?.unwrap_or(0.0));
        }
        let key = key_of(self.lua, self.known, self.head, actor, &[])?;
        let v = looked_up(self.env, self.pending, &self.lua.create_string(key)?)?;
        if !truthy(&v) {
            return Ok(0.0);
        }
        Ok(tonumber(self.lua, &arg_at(&v, 1)?)?.unwrap_or(0.0))
    }

    fn generic(&self) -> mlua::Result<Vec<u8>> {
        let mut parts = Vec::new();
        for h in self.head {
            parts.push(arg_str(h)?);
        }
        if !self.target.is_nil() {
            parts.push(arg_str(self.target)?);
        }
        for a in self.args {
            parts.push(arg_str(a)?);
        }
        Ok(bang(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>()))
    }

    fn music(&self) -> mlua::Result<Vec<u8>> {
        let mut out = Vec::new();
        let old = if truthy(self.prev) {
            arg_at(self.prev, 1)?
        } else {
            Value::Nil
        };
        if truthy(&old) {
            push_bang(&mut out, &[b"sound", b"stop", &arg_str(&old)?]);
        }
        let new = nth(self.args, 0);
        if truthy(&new) {
            self.sound(&mut out, b"loop", &new, Category::Music)?;
        }
        Ok(out)
    }

    fn ambient(&self) -> mlua::Result<Vec<u8>> {
        let old = self.prev_args()?;
        let new = self.args;
        let mut out = Vec::new();
        for name in &old {
            if !new.contains(name) {
                push_bang(&mut out, &[b"sound", b"stop", &arg_str(name)?]);
            }
        }
        for name in new {
            if !old.contains(name) {
                self.sound(&mut out, b"loop", name, Category::Effect)?;
            }
        }
        Ok(out)
    }

    fn effect(&self) -> mlua::Result<Vec<u8>> {
        let mut out = Vec::new();
        self.sound(&mut out, b"play", &nth(self.args, 0), Category::Effect)?;
        Ok(out)
    }

    fn volume(&self) -> mlua::Result<Vec<u8>> {
        let key = match &nth(self.args, 0) {
            v if is_str(v, "曲") => "曲@",
            v if is_str(v, "効果音") => "環境音@",
            _ => return Ok(Vec::new()),
        };
        let n = match tonumber(self.lua, &nth(self.args, 1))? {
            Some(n) => Value::Number(n),
            None => Value::Nil,
        };
        let v = looked_up(self.env, self.pending, &self.lua.create_string(key)?)?;
        let playing = if truthy(&v) {
            let args = index(&v, "args")?;
            if truthy(&args) {
                list(&args)?
            } else {
                Vec::new()
            }
        } else {
            Vec::new()
        };
        let mut out = Vec::new();
        for name in &playing {
            self.option(&mut out, &arg_str(name)?, &n)?;
        }
        Ok(out)
    }

    fn wait(&self) -> mlua::Result<Vec<u8>> {
        let n = tonumber(self.lua, &nth(self.args, 0))?
            .unwrap_or(0.0)
            .floor();
        // math.max(0, n) は SSE の maxsd と同じく、0 > n でなければ n を返す（NaN は NaN のまま）。
        let n = if 0.0 > n { 0.0 } else { n };
        Ok(format!("\\_w[{}]", format_d_num(n)).into_bytes())
    }

    fn position(&self) -> mlua::Result<Vec<u8>> {
        let x = nth(self.args, 0);
        if !truthy(&x) {
            return Ok(Vec::new());
        }
        let mut px = b"--X=".to_vec();
        px.extend(concat_piece(self.lua, &x)?);
        let mut py = b"--Y=".to_vec();
        py.extend(concat_piece(self.lua, &nth(self.args, 1))?);
        self.at_spot(bang(&[
            b"move",
            &px,
            &py,
            b"--base=screen",
            b"--base-offset=left.top",
            b"--move-offset=left.top",
        ]))
    }

    fn set(&self, what: &[u8]) -> mlua::Result<Vec<u8>> {
        let a = nth(self.args, 0);
        let v = if truthy(&a) {
            arg_str(&a)?
        } else {
            b"100".to_vec()
        };
        self.at_spot(bang(&[b"set", what, &v]))
    }

    fn zorder(&self) -> mlua::Result<Vec<u8>> {
        let mut list = Vec::new();
        if let Some(spots) = self.spots {
            for pair in spots.pairs::<Value, Value>() {
                let (actor, spot) = pair?;
                list.push((spot, self.zorder_of(&actor)?));
            }
        }
        if list.len() > 1
            && let Some((spot, _)) = list.iter().find(|(s, _)| number_of(s).is_none())
        {
            return Err(type_error("compare", spot));
        }
        // -0 を 0 にそろえて全順序で並べる（Lua の比べと同じ順で、並べ替えが乱れない）。
        let norm = |n: f64| if n == 0.0 { 0.0 } else { n };
        list.sort_by(|a, b| {
            norm(b.1).total_cmp(&norm(a.1)).then_with(|| {
                let (x, y) = (
                    number_of(&a.0).unwrap_or(0.0),
                    number_of(&b.0).unwrap_or(0.0),
                );
                norm(x).total_cmp(&norm(y))
            })
        });
        let mut out = br"\![reset,zorder]".to_vec();
        if !list.is_empty() {
            let mut parts: Vec<Vec<u8>> = vec![b"set".to_vec(), b"zorder".to_vec()];
            for (spot, _) in &list {
                parts.push(num_text(self.lua, spot)?);
            }
            push_bang(
                &mut out,
                &parts.iter().map(Vec::as_slice).collect::<Vec<_>>(),
            );
        }
        Ok(out)
    }

    /// 既定の形。名前の無い命令と知らない名前は頭・対象・引数の順のタグ
    fn form(&self) -> mlua::Result<Vec<u8>> {
        let known = match self.known {
            Value::String(s) => s.to_str().map(|s| s.to_string()).unwrap_or_default(),
            _ => String::new(),
        };
        match known.as_str() {
            "曲" => self.music(),
            "環境音" => self.ambient(),
            "効果音" => self.effect(),
            "音量" => self.volume(),
            "待つ" => self.wait(),
            "位置" => self.position(),
            "大きさ" => self.set(b"scaling"),
            "透明度" => self.set(b"alpha"),
            "重ね順" => self.zorder(),
            "舞台" | "転換" => Ok(Vec::new()),
            _ => self.generic(),
        }
    }
}

const NEEDS_SPOT: [&str; 4] = ["位置", "大きさ", "透明度", "重ね順"];

/// `FAILURE.escape` と同じ
fn escape_failure(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &b in s {
        match b {
            b'\\' => out.extend_from_slice(br"\\"),
            b'%' => out.extend_from_slice(br"\%"),
            b'\r' | b'\n' => out.push(b' '),
            _ => out.push(b),
        }
    }
    out
}

/// スポットの無いアクターの失敗の表記（出さない設定なら空）。警告はいつも足す
fn no_spot(
    lua: &Lua,
    env: &CueEnv,
    name: &Value,
    target: &Value,
    warnings: &mut Vec<Vec<u8>>,
) -> mlua::Result<Vec<u8>> {
    let mut w = b"act:cue - actor has no spot: cue='".to_vec();
    w.extend(lua_tostring(lua, name)?);
    w.extend_from_slice(b"', actor='");
    w.extend(lua_tostring(lua, target)?);
    w.push(b'\'');
    warnings.push(w);
    if !env.balloon_warning {
        return Ok(Vec::new());
    }
    let mut body = lua_tostring(lua, &env.no_spot_label)?;
    if !target.is_nil() {
        body.extend_from_slice("：".as_bytes());
        body.extend(lua_tostring(lua, target)?);
    }
    let mut out = "【".as_bytes().to_vec();
    out.extend(escape_failure(&body));
    out.extend_from_slice("】".as_bytes());
    Ok(out)
}

/// 描画の結果。作者の関数が投げた値は、型を変えずに呼び手へ返す
pub(crate) enum Rendered {
    Text(Vec<u8>),
    AuthorError(Value),
}

/// `token.def.head`・`token.target`・`token.args` と、対象がアクターか
fn parts(token: &Table, k: &BuildKeys) -> mlua::Result<(Vec<Value>, Value, Vec<Value>, bool)> {
    let def = table_of(token.raw_get(&k.def)?)?;
    Ok((
        list(&def.raw_get(&k.head)?)?,
        token.raw_get(&k.target)?,
        list(&token.raw_get(&k.args)?)?,
        is_str(&def.raw_get::<Value>(&k.target_rule)?, "actor"),
    ))
}

/// 作者の関数の戻り値を、組み立てが `..` でつなぐのと同じ規則で文字列にする
fn author_text(lua: &Lua, v: &Value) -> mlua::Result<Vec<u8>> {
    if truthy(v) {
        concat_piece(lua, v)
    } else {
        Ok(Vec::new())
    }
}

/// 作者の関数を `env.call`（`pcall`）で呼ぶ。投げた値は `Err` にそのまま入る
#[allow(clippy::too_many_arguments)]
fn call_author(
    lua: &Lua,
    env: &CueEnv,
    author: Value,
    token: &Table,
    known: &Value,
    pending: &Table,
    prev: &Value,
    spots: Option<&Table>,
    cur_spot: &Value,
) -> mlua::Result<Result<Value, Value>> {
    let Value::Function(call) = &env.call else {
        return Err(type_error("call", &env.call));
    };
    let spots = match spots {
        Some(t) => t.clone(),
        None => lua.create_table()?,
    };
    lua.scope(|scope| {
        let default = scope.create_function(|lua, ()| {
            let (head, target, args, _) = parts(token, &*build_keys(lua)?)?;
            let c = Shape {
                lua,
                env,
                pending,
                known,
                head: &head,
                target: &target,
                args: &args,
                prev,
                spots: Some(&spots),
                cur_spot,
            };
            lua.create_string(c.form()?)
        })?;
        let c = lua.create_table()?;
        c.raw_set("token", token)?;
        c.raw_set("prev", prev)?;
        c.raw_set("baseware", &env.baseware)?;
        c.raw_set("spots", &spots)?;
        c.raw_set("cur_spot", cur_spot)?;
        c.raw_set("default", default)?;
        let mut ret = call.call::<MultiValue>((author, c))?.into_iter();
        let ok = ret.next().unwrap_or(Value::Nil);
        let v = ret.next().unwrap_or(Value::Nil);
        Ok(if truthy(&ok) { Ok(v) } else { Err(v) })
    })
}

/// 空の cue の文脈（`CUE_RENDER.new` と同じ形）
pub(crate) fn new_ctx(lua: &Lua, instant: bool) -> mlua::Result<Table> {
    let t = lua.create_table()?;
    t.raw_set("instant", instant)?;
    t.raw_set("pending", lua.create_table()?)?;
    t.raw_set("emitted", false)?;
    t.raw_set("cue_only", true)?;
    t.raw_set("cue_seen", false)?;
    Ok(t)
}

/// cue のトークンをタグの文字列にする。出さない時は空。`ctx.pending` と `ctx.emitted` を更新する
///
/// 作者の関数を呼んだら `called_author` を真にする。呼び手は表を読み直す。
#[allow(clippy::too_many_arguments)]
pub(crate) fn render(
    lua: &Lua,
    env: &CueEnv,
    ctx: &Table,
    token: &Table,
    spots: &Value,
    cur_spot: &Value,
    warnings: &mut Vec<Vec<u8>>,
    called_author: &mut bool,
) -> mlua::Result<Rendered> {
    let ks = build_keys(lua)?;
    let def = table_of(token.raw_get(&ks.def)?)?;
    let remain = truthy(&def.raw_get::<Value>(&ks.remain)?);
    if !remain && !truthy(&ctx.raw_get::<Value>(&ks.instant)?) {
        return Ok(Rendered::Text(Vec::new()));
    }
    let known: Value = def.raw_get(&ks.known)?;
    let (mut head, mut target, mut args, mut actor) = parts(token, &ks)?;
    let force = truthy(&token.raw_get::<Value>(&ks.force)?);
    let pending = table_of(ctx.raw_get(&ks.pending)?)?;

    let mut key = None;
    let mut prev = Value::Nil;
    if remain {
        let k = lua.create_string(key_of(lua, &known, &head, &target, &args)?)?;
        if truthy(&token.raw_get::<Value>(&ks.quiet)?) {
            pending.raw_set(&k, value_of(lua, &ks, &head, &target, &args, actor)?)?;
            return Ok(Rendered::Text(Vec::new()));
        }
        prev = looked_up(env, &pending, &k)?;
        if truthy(&prev) && !force && same_value(&known, &list(&index(&prev, &ks.args)?)?, &args) {
            return Ok(Rendered::Text(Vec::new()));
        }
        key = Some(k);
    }

    let spots = match spots {
        Value::Table(t) => Some(t),
        v if !truthy(v) => None,
        v => return Err(type_error("index", v)),
    };
    let c = Shape {
        lua,
        env,
        pending: &pending,
        known: &known,
        head: &head,
        target: &target,
        args: &args,
        prev: &prev,
        spots,
        cur_spot,
    };
    let needs_spot = NEEDS_SPOT.iter().any(|k| is_str(&known, k));
    let (out, keep_value) = if needs_spot && c.spot_of(&target)?.is_nil() {
        // 全部書きは割り当てに無いアクターの覚えた値も積むので、作者の誤りでなく黙って飛ばす
        let out = if force {
            Vec::new()
        } else {
            no_spot(lua, env, &def.raw_get("name")?, &target, warnings)?
        };
        (out, true)
    } else if let Some(author) = author_of(env, &known)? {
        *called_author = true;
        let ret = call_author(
            lua, env, author, token, &known, &pending, &prev, spots, cur_spot,
        )?;
        let out = match ret {
            Ok(v) => author_text(lua, &v)?,
            Err(e) => return Ok(Rendered::AuthorError(e)),
        };
        // 作者の関数がトークンを書き換えても、Lua の版と同じく書き換えた後の値を置く
        (head, target, args, actor) = parts(token, &ks)?;
        (out, false)
    } else {
        (c.form()?, false)
    };
    if let Some(k) = key
        && !keep_value
    {
        pending.raw_set(k, value_of(lua, &ks, &head, &target, &args, actor)?)?;
    }

    let first = nth(&head, 0);
    if (is_str(&first, "play") || is_str(&first, "parallel")) && !env.is_areka()? {
        return Ok(Rendered::Text(Vec::new()));
    }
    if !out.is_empty() {
        ctx.raw_set(&ks.emitted, true)?;
    }
    Ok(Rendered::Text(out))
}

/// `_internal.cue_new`・`cue_render` を登録する
pub(super) fn register_internal(lua: &Lua, internal: &Table) -> mlua::Result<()> {
    internal.set(
        "cue_new",
        lua.create_function(|lua, opts: Option<Table>| {
            let instant = match opts {
                Some(t) => !matches!(t.raw_get("instant")?, Value::Boolean(false)),
                None => true,
            };
            new_ctx(lua, instant)
        })?,
    )?;
    internal.set(
        "cue_render",
        lua.create_function(
            |lua, (ctx, token, spots, cur_spot, env): (Table, Table, Value, Value, Table)| {
                let env = CueEnv::from_table(&env)?;
                let mut warnings = Vec::new();
                let r = render(
                    lua,
                    &env,
                    &ctx,
                    &token,
                    &spots,
                    &cur_spot,
                    &mut warnings,
                    &mut false,
                )?;
                let warnings = if warnings.is_empty() {
                    Value::Nil
                } else {
                    Value::Table(
                        lua.create_sequence_from(
                            warnings
                                .into_iter()
                                .map(|w| lua.create_string(w))
                                .collect::<mlua::Result<Vec<_>>>()?,
                        )?,
                    )
                };
                Ok(match r {
                    Rendered::Text(out) => {
                        (Value::String(lua.create_string(out)?), warnings, Value::Nil)
                    }
                    Rendered::AuthorError(e) => (
                        Value::Nil,
                        warnings,
                        Value::Table(lua.create_sequence_from([e])?),
                    ),
                })
            },
        )?,
    )?;
    Ok(())
}

/// `token.def.known and CUE.format_of(token.def.known)`
pub(crate) fn author_of(env: &CueEnv, known: &Value) -> mlua::Result<Option<Value>> {
    match &env.formats {
        Some(formats) if truthy(known) => {
            let f: Value = formats.raw_get(known)?;
            Ok(truthy(&f).then_some(f))
        }
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Function;

    const MAKE_CUE: &str = r#"
        local KNOWN = {
            ["曲"] = { true, "none" }, ["環境音"] = { true, "none" }, ["効果音"] = { false, "none" },
            ["音量"] = { true, "none" }, ["待つ"] = { false, "none" }, ["クリック待ち"] = { false, "none" },
            ["位置"] = { true, "actor" }, ["重ね順"] = { true, "actor" }, ["大きさ"] = { true, "actor" },
            ["透明度"] = { true, "actor" }, ["舞台"] = { true, "none" }, ["転換"] = { false, "none" },
        }
        return function(name, target, args, extra)
            extra = extra or {}
            local k = KNOWN[name]
            local def
            if k then
                def = { name = name, head = { name }, remain = k[1], known = name, target_rule = k[2] }
            else
                def = { name = name, head = extra.head or { name }, remain = extra.remain or false }
            end
            return { type = "cue", def = def, target = target, args = args or {},
                force = extra.force, quiet = extra.quiet }
        end
    "#;

    struct Fx {
        lua: Lua,
        env: CueEnv,
        make: Function,
        warnings: Vec<Vec<u8>>,
    }

    fn fx_with(save: &str, balloon: bool) -> Fx {
        let lua = Lua::new();
        let save: Value = lua.load(format!("return {save}")).eval().unwrap();
        let env = CueEnv::new(
            Value::Table(lua.create_table().unwrap()),
            save,
            Value::Table(lua.create_table().unwrap()),
            balloon,
            Value::String(lua.create_string("対象のアクターが割り当てに無い").unwrap()),
            Some(lua.create_table().unwrap()),
            lua.globals().get("pcall").unwrap(),
        );
        let make = lua.load(MAKE_CUE).eval().unwrap();
        Fx {
            lua,
            env,
            make,
            warnings: Vec::new(),
        }
    }

    fn fx() -> Fx {
        fx_with("{}", true)
    }

    impl Fx {
        fn token(&self, src: &str) -> Table {
            let f: Function = self
                .lua
                .load(format!("return function(cue) return cue({src}) end"))
                .eval()
                .unwrap();
            f.call(&self.make).unwrap()
        }

        fn value(&self, src: &str) -> Value {
            self.lua.load(format!("return {src}")).eval().unwrap()
        }

        fn try_at(
            &mut self,
            ctx: &Table,
            src: &str,
            spots: &str,
            cur: &str,
        ) -> mlua::Result<String> {
            let token = self.token(src);
            let (spots, cur) = (self.value(spots), self.value(cur));
            match self.render_token(ctx, &token, &spots, &cur, &mut false)? {
                Rendered::Text(out) => Ok(String::from_utf8(out).unwrap()),
                Rendered::AuthorError(_) => panic!("author error"),
            }
        }

        fn render_token(
            &mut self,
            ctx: &Table,
            token: &Table,
            spots: &Value,
            cur: &Value,
            called_author: &mut bool,
        ) -> mlua::Result<Rendered> {
            render(
                &self.lua,
                &self.env,
                ctx,
                token,
                spots,
                cur,
                &mut self.warnings,
                called_author,
            )
        }

        fn define(&self, name: &str, src: &str) {
            let f: Function = self.lua.load(src).eval().unwrap();
            self.env.formats.as_ref().unwrap().raw_set(name, f).unwrap();
        }

        fn global<T: mlua::FromLua>(&self, name: &str) -> T {
            self.lua.globals().get(name).unwrap()
        }

        fn at(&mut self, ctx: &Table, src: &str, spots: &str, cur: &str) -> String {
            self.try_at(ctx, src, spots, cur).unwrap()
        }

        fn r(&mut self, ctx: &Table, src: &str) -> String {
            self.at(ctx, src, "nil", "nil")
        }

        fn ctx(&self) -> Table {
            new_ctx(&self.lua, true).unwrap()
        }

        fn pending_args(&self, ctx: &Table, key: &str) -> Option<Vec<String>> {
            let p: Table = ctx.raw_get("pending").unwrap();
            let v: Option<Table> = p.raw_get(key).unwrap();
            v.map(|v| {
                let args: Table = v.raw_get("args").unwrap();
                args.sequence_values::<String>()
                    .map(Result::unwrap)
                    .collect()
            })
        }
    }

    fn emitted(ctx: &Table) -> bool {
        ctx.raw_get("emitted").unwrap()
    }

    #[test]
    fn new_ctx_has_lua_shape() {
        let f = fx();
        let ctx = new_ctx(&f.lua, false).unwrap();
        assert!(!ctx.raw_get::<bool>("instant").unwrap());
        assert!(!emitted(&ctx));
        assert!(ctx.raw_get::<bool>("cue_only").unwrap());
        assert!(!ctx.raw_get::<bool>("cue_seen").unwrap());
        assert_eq!(ctx.raw_get::<Table>("pending").unwrap().raw_len(), 0);
        assert!(f.ctx().raw_get::<bool>("instant").unwrap());
    }

    #[test]
    fn generic_form_lists_head_target_args() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(
            f.r(&ctx, r#""合図", "さくら", { "a" }"#),
            r"\![合図,さくら,a]"
        );
        assert!(emitted(&ctx));
        assert_eq!(f.r(&ctx, r#""合図""#), r"\![合図]");
        assert_eq!(
            f.r(&ctx, r#""揺れ", nil, { "3" }, { head = { "shake", "x" } }"#),
            r"\![shake,x,3]"
        );
        assert_eq!(
            f.r(&ctx, r#""x", "a,b", { "x]y", '"q"' }"#),
            r#"\![x,"a,b",x\]y,"""q"""]"#
        );
        assert_eq!(
            f.r(&ctx, r#""クリック待ち", nil, { "5" }"#),
            r"\![クリック待ち,5]"
        );
        assert!(f.try_at(&ctx, r#""x", nil, { 5 }"#, "nil", "nil").is_err());
    }

    #[test]
    fn instant_cues_are_dropped_when_ctx_is_not_instant() {
        let mut f = fx();
        let ctx = new_ctx(&f.lua, false).unwrap();
        assert_eq!(f.r(&ctx, r#""合図""#), "");
        assert_eq!(f.r(&ctx, r#""待つ", nil, { "500" }"#), "");
        assert_eq!(f.r(&ctx, r#""効果音", nil, { "a.wav" }"#), "");
        assert!(!emitted(&ctx));
        assert_eq!(
            f.r(
                &ctx,
                r#""bind", nil, { "1" }, { head = { "bind" }, remain = true }"#
            ),
            r"\![bind,1]"
        );
        assert!(emitted(&ctx));
    }

    #[test]
    fn same_value_is_skipped_and_pending_updated() {
        let mut f = fx();
        let ctx = f.ctx();
        let bind = |t: &str, a: &str, extra: &str| {
            format!(r#""bind", {t}, {a}, {{ head = {{ "bind" }}, remain = true{extra} }}"#)
        };
        assert_eq!(
            f.r(&ctx, &bind(r#""さくら""#, r#"{ "1" }"#, "")),
            r"\![bind,さくら,1]"
        );
        assert_eq!(f.r(&ctx, &bind(r#""さくら""#, r#"{ "1" }"#, "")), "");
        assert_eq!(
            f.r(&ctx, &bind(r#""さくら""#, r#"{ "2" }"#, "")),
            r"\![bind,さくら,2]"
        );
        assert_eq!(f.pending_args(&ctx, "bind@さくら"), Some(vec!["2".into()]));
        let p: Table = ctx
            .raw_get::<Table>("pending")
            .unwrap()
            .raw_get("bind@さくら")
            .unwrap();
        assert_eq!(p.raw_get::<String>("target").unwrap(), "さくら");
        assert_eq!(
            p.raw_get::<Table>("head")
                .unwrap()
                .raw_get::<String>(1)
                .unwrap(),
            "bind"
        );
        assert!(p.raw_get::<Value>("actor").unwrap().is_nil());
        assert_eq!(
            f.r(&ctx, &bind(r#""さくら""#, r#"{ "2" }"#, ", force = true")),
            r"\![bind,さくら,2]"
        );
        assert_eq!(f.r(&ctx, &bind("nil", "{}", "")), r"\![bind]");
        assert_eq!(f.pending_args(&ctx, "bind@"), Some(vec![]));
        assert_eq!(f.r(&ctx, &bind("nil", "{}", "")), "");

        let committed: Table = f.lua.load(r#"return { ["bind@うにゅう"] = { head = { "bind" }, target = "うにゅう", args = { "1" } } }"#).eval().unwrap();
        f.env.cue_state = Value::Table(committed.clone());
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, &bind(r#""うにゅう""#, r#"{ "1" }"#, "")), "");
        assert_eq!(
            f.r(&ctx, &bind(r#""うにゅう""#, r#"{ "3" }"#, "")),
            r"\![bind,うにゅう,3]"
        );
        let kept: Table = committed.raw_get("bind@うにゅう").unwrap();
        assert_eq!(
            kept.raw_get::<Table>("args")
                .unwrap()
                .raw_get::<String>(1)
                .unwrap(),
            "1"
        );

        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""合図", nil, { "1" }"#), r"\![合図,1]");
        assert_eq!(f.r(&ctx, r#""合図", nil, { "1" }"#), r"\![合図,1]");
        assert!(
            ctx.raw_get::<Table>("pending")
                .unwrap()
                .pairs::<Value, Value>()
                .next()
                .is_none()
        );
    }

    #[test]
    fn quiet_only_sets_pending() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""曲", nil, { "a" }, { quiet = true }"#), "");
        assert!(!emitted(&ctx));
        assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["a".into()]));
        assert_eq!(f.r(&ctx, r#""曲", nil, { "a" }"#), "");
        assert_eq!(
            f.r(&ctx, r#""位置", "さくら", { "1", "2" }, { quiet = true }"#),
            ""
        );
        let p: Table = ctx
            .raw_get::<Table>("pending")
            .unwrap()
            .raw_get("位置@さくら")
            .unwrap();
        assert!(p.raw_get::<bool>("actor").unwrap());
    }

    #[test]
    fn music_and_ambient_forms() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "a.ogg" }"#),
            r"\![sound,loop,a.ogg]"
        );
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "b,c.ogg" }"#),
            r#"\![sound,stop,a.ogg]\![sound,loop,"b,c.ogg"]"#
        );
        assert_eq!(f.r(&ctx, r#""曲""#), r#"\![sound,stop,"b,c.ogg"]"#);
        assert_eq!(f.r(&ctx, r#""曲""#), "");

        assert_eq!(
            f.r(&ctx, r#""環境音", nil, { "雨", "風" }"#),
            r"\![sound,loop,雨]\![sound,loop,風]"
        );
        assert_eq!(f.r(&ctx, r#""環境音", nil, { "風", "雨" }"#), "");
        assert_eq!(
            f.pending_args(&ctx, "環境音@"),
            Some(vec!["雨".into(), "風".into()])
        );
        assert_eq!(
            f.r(&ctx, r#""環境音", nil, { "風", "虫" }"#),
            r"\![sound,stop,雨]\![sound,loop,虫]"
        );
        assert_eq!(
            f.r(&ctx, r#""環境音""#),
            r"\![sound,stop,風]\![sound,stop,虫]"
        );

        assert_eq!(
            f.r(&ctx, r#""効果音", nil, { "雷.wav" }"#),
            r"\![sound,play,雷.wav]"
        );
        assert_eq!(
            f.r(&ctx, r#""効果音", nil, { "雷.wav" }"#),
            r"\![sound,play,雷.wav]"
        );
    }

    #[test]
    fn volumes_from_save_and_pending() {
        let mut f = fx_with(
            "{ pasta_volume_music = 50, pasta_volume_effect = 30 }",
            true,
        );
        let ctx = f.ctx();
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "a" }"#),
            r"\![sound,loop,a]\![sound,option,a,--volume=50]"
        );
        assert_eq!(
            f.r(&ctx, r#""効果音", nil, { "e" }"#),
            r"\![sound,play,e]\![sound,option,e,--volume=30]"
        );
        assert_eq!(
            f.r(&ctx, r#""環境音", nil, { "x" }"#),
            r"\![sound,loop,x]\![sound,option,x,--volume=30]"
        );
        assert_eq!(
            f.r(&ctx, r#""音量", nil, { "曲", "40" }"#),
            r"\![sound,option,a,--volume=40]"
        );
        assert_eq!(
            f.pending_args(&ctx, "音量@曲"),
            Some(vec!["曲".into(), "40".into()])
        );
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "b" }"#),
            r"\![sound,stop,a]\![sound,loop,b]\![sound,option,b,--volume=40]"
        );
        assert_eq!(
            f.r(&ctx, r#""音量", nil, { "効果音", "0x14" }"#),
            r"\![sound,option,x,--volume=20]"
        );
        assert_eq!(
            f.r(&ctx, r#""音量", nil, { "曲", "100" }"#),
            r"\![sound,option,b,--volume=100]"
        );
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "c" }"#),
            r"\![sound,stop,b]\![sound,loop,c]"
        );
        assert_eq!(f.r(&ctx, r#""音量", nil, { "声", "10" }"#), "");
        assert_eq!(
            f.r(&ctx, r#""音量", nil, { "曲", "2.5" }"#),
            r"\![sound,option,c,--volume=2.5]"
        );
        assert!(
            f.try_at(&ctx, r#""音量", nil, { "効果音", "abc" }"#, "nil", "nil")
                .is_err()
        );

        for save in [
            "{ pasta_volume_music = 150 }",
            "{ pasta_volume_music = '50' }",
            "{ pasta_volume_music = 0/0 }",
        ] {
            let mut f = fx_with(save, true);
            let ctx = f.ctx();
            assert_eq!(
                f.r(&ctx, r#""曲", nil, { "a" }"#),
                r"\![sound,loop,a]",
                "{save}"
            );
        }
        let mut f = fx_with("{ pasta_volume_music = 0 }", true);
        let ctx = f.ctx();
        assert_eq!(
            f.r(&ctx, r#""曲", nil, { "a" }"#),
            r"\![sound,loop,a]\![sound,option,a,--volume=0]"
        );
    }

    #[test]
    fn wait_matches_lua_number_reading() {
        let mut f = fx();
        let ctx = f.ctx();
        for arg in [
            "'500'", "'1.5'", "'-3'", "'0x10'", "' 7 '", "'abc'", "nil", "12.9", "-0.5", "'1e3'",
            "'inf'", "'-inf'", "'nan'", "2^40", "2^63", "{}",
        ] {
            let got = f.r(&ctx, &format!(r#""待つ", nil, {{ {arg} }}"#));
            let want: String = f
                .lua
                .load(format!(
                    r#"local a = {arg}; return string.format("\\_w[%d]", math.max(0, math.floor(tonumber(a) or 0)))"#
                ))
                .eval()
                .unwrap();
            assert_eq!(got, want, "{arg}");
        }
    }

    const SPOTS: &str = r#"{ ["さくら"] = 0, ["うにゅう"] = 1 }"#;
    const TAIL: &str = ",--base=screen,--base-offset=left.top,--move-offset=left.top]";

    #[test]
    fn spot_forms_and_scope_moves() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(
            f.at(&ctx, r#""位置", "さくら", { "1200", "-8" }"#, SPOTS, "0"),
            format!(r"\![move,--X=1200,--Y=-8{TAIL}")
        );
        assert_eq!(
            f.at(&ctx, r#""位置", "さくら", { 1.5, 2 }"#, SPOTS, "0"),
            format!(r"\![move,--X=1.5,--Y=2{TAIL}")
        );
        assert_eq!(f.at(&ctx, r#""位置", "さくら""#, SPOTS, "0"), "");
        assert_eq!(f.pending_args(&ctx, "位置@さくら"), Some(vec![]));
        assert!(
            f.try_at(&ctx, r#""位置", "さくら", { "1" }"#, SPOTS, "0")
                .is_err()
        );
        assert_eq!(
            f.at(&ctx, r#""大きさ", "さくら", { "150" }"#, SPOTS, "0"),
            r"\![set,scaling,150]"
        );
        assert_eq!(
            f.at(&ctx, r#""大きさ", "さくら""#, SPOTS, "0"),
            r"\![set,scaling,100]"
        );
        assert_eq!(
            f.at(&ctx, r#""透明度", "さくら""#, SPOTS, "0"),
            r"\![set,alpha,100]"
        );
        assert_eq!(
            f.at(&ctx, r#""透明度", "うにゅう", { "50" }"#, SPOTS, "0"),
            r"\p[1]\![set,alpha,50]\p[0]"
        );
        assert_eq!(
            f.at(&ctx, r#""大きさ", "うにゅう", { "80" }"#, SPOTS, "nil"),
            r"\p[1]\![set,scaling,80]"
        );
        assert_eq!(
            f.at(&ctx, r#""透明度", "うにゅう", { "60" }"#, SPOTS, "1.0"),
            r"\![set,alpha,60]"
        );
        assert_eq!(
            f.at(&ctx, r#""位置", "さくら", { "0", "0" }"#, SPOTS, "1"),
            format!(r"\p[0]\![move,--X=0,--Y=0{TAIL}\p[1]")
        );
    }

    #[test]
    fn zorder_sorts_by_number_then_spot() {
        let mut f = fx();
        let spots = r#"{ ["a"] = 0, ["b"] = 1, ["c"] = 2, ["d"] = 3 }"#;
        f.env.cue_state =
            f.value(r#"{ ["重ね順@b"] = { args = { "5" } }, ["重ね順@c"] = { args = { "x" } } }"#);
        let ctx = f.ctx();
        f.r(&ctx, r#""重ね順", "d", { "7" }, { quiet = true }"#);
        assert_eq!(
            f.at(&ctx, r#""重ね順", "a", { "-0" }"#, spots, "0"),
            r"\![reset,zorder]\![set,zorder,3,1,0,2]"
        );
        assert_eq!(
            f.at(&ctx, r#""重ね順", "c", { "9" }"#, spots, "0"),
            r"\![reset,zorder]\![set,zorder,2,3,1,0]"
        );
    }

    #[test]
    fn missing_spot_writes_failure_notation_and_warning() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(
            f.at(&ctx, r#""位置", "ちび", { "1", "2" }"#, SPOTS, "0"),
            "【対象のアクターが割り当てに無い：ちび】"
        );
        assert_eq!(
            f.warnings
                .last()
                .map(|w| String::from_utf8_lossy(w).into_owned()),
            Some("act:cue - actor has no spot: cue='位置', actor='ちび'".into())
        );
        assert_eq!(f.pending_args(&ctx, "位置@ちび"), None);
        assert!(emitted(&ctx));
        assert_eq!(
            f.at(&ctx, "\"重ね順\", \"a\\\\b%\\r\\n\"", "nil", "0"),
            r"【対象のアクターが割り当てに無い：a\\b\%  】"
        );
        assert_eq!(
            f.at(&ctx, r#""大きさ""#, SPOTS, "0"),
            "【対象のアクターが割り当てに無い】"
        );
        assert_eq!(
            String::from_utf8_lossy(f.warnings.last().unwrap()),
            "act:cue - actor has no spot: cue='大きさ', actor='nil'"
        );

        let before = f.warnings.len();
        let ctx = f.ctx();
        assert_eq!(
            f.at(
                &ctx,
                r#""透明度", "ちび", { "5" }, { force = true }"#,
                SPOTS,
                "0"
            ),
            ""
        );
        assert_eq!(f.warnings.len(), before);
        assert!(!emitted(&ctx));

        let mut f = fx_with("{}", false);
        let ctx = f.ctx();
        assert_eq!(f.at(&ctx, r#""透明度", "ちび", { "5" }"#, SPOTS, "0"), "");
        assert_eq!(f.warnings.len(), 1);
        assert!(!emitted(&ctx));
    }

    #[test]
    fn play_and_parallel_need_areka() {
        let play = r#""流す", nil, { "1" }, { head = { "play", "x" } }"#;
        let parallel = r#""並べる", nil, { "a" }, { head = { "parallel" }, remain = true }"#;
        for name in ["'areka'", "'AReka'"] {
            let mut f = fx_with(&format!("{{ pasta_baseware_name = {name} }}"), true);
            let ctx = f.ctx();
            assert_eq!(f.r(&ctx, play), r"\![play,x,1]");
            assert_eq!(f.r(&ctx, parallel), r"\![parallel,a]");
        }
        for save in [
            "{ pasta_baseware_name = 'SSP' }",
            "{}",
            "{ pasta_baseware_name = 1 }",
        ] {
            let mut f = fx_with(save, true);
            let ctx = f.ctx();
            assert_eq!(f.r(&ctx, play), "");
            assert_eq!(f.r(&ctx, parallel), "");
            assert_eq!(f.pending_args(&ctx, "parallel@"), Some(vec!["a".into()]));
            assert!(!emitted(&ctx));
        }
    }

    #[test]
    fn stage_and_transition_render_nothing() {
        let mut f = fx();
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""舞台", nil, { "開く" }"#), "");
        assert_eq!(f.r(&ctx, r#""転換", nil, { "500" }"#), "");
        assert!(!emitted(&ctx));
        assert_eq!(f.pending_args(&ctx, "舞台@"), Some(vec!["開く".into()]));
    }

    #[test]
    fn keys_follow_cue_state_key_of() {
        let f = fx();
        let s = |v: &str| f.value(v);
        let key = |known: &str, head: &str, target: &str, args: &str| {
            let head = list(&s(head)).unwrap();
            let args = list(&s(args)).unwrap();
            String::from_utf8(key_of(&f.lua, &s(known), &head, &s(target), &args).unwrap()).unwrap()
        };
        assert_eq!(
            key("'音量'", "{ '音量' }", "nil", "{ '曲', '5' }"),
            "音量@曲"
        );
        assert_eq!(key("'音量'", "{ '音量' }", "nil", "{ 12 }"), "音量@12");
        assert_eq!(key("'音量'", "{ '音量' }", "nil", "{}"), "音量@");
        assert_eq!(key("nil", "{ 'a', 'b' }", "'x'", "{}"), "a,b@x");
        assert_eq!(key("nil", "{ 'a', 2 }", "1.5", "{}"), "a,2@1.5");
        assert_eq!(key("nil", "{ 'a' }", "false", "{}"), "a@");
    }

    fn text(r: Rendered) -> String {
        match r {
            Rendered::Text(t) => String::from_utf8(t).unwrap(),
            Rendered::AuthorError(_) => panic!("author error"),
        }
    }

    #[test]
    fn author_format_gets_lua_argument_table() {
        let mut f = fx();
        f.define(
            "曲",
            r#"function(c) SEEN = c; return "<" .. c.default() .. ">" end"#,
        );
        let ctx = f.ctx();
        f.r(&ctx, r#""曲", nil, { "a" }, { quiet = true }"#);
        let old: Table = ctx
            .raw_get::<Table>("pending")
            .unwrap()
            .raw_get("曲@")
            .unwrap();
        let token = f.token(r#""曲", nil, { "b" }"#);
        let (spots, cur) = (f.value(SPOTS), f.value("1"));
        let mut called = false;
        let out = f
            .render_token(&ctx, &token, &spots, &cur, &mut called)
            .unwrap();
        assert_eq!(text(out), r"<\![sound,stop,a]\![sound,loop,b]>");
        assert!(called);
        assert!(emitted(&ctx));

        let seen: Table = f.global("SEEN");
        assert_eq!(seen.raw_get::<Table>("token").unwrap(), token);
        assert_eq!(seen.raw_get::<Table>("prev").unwrap(), old);
        assert_eq!(Value::Table(seen.raw_get::<Table>("spots").unwrap()), spots);
        assert_eq!(seen.raw_get::<Value>("baseware").unwrap(), f.env.baseware);
        assert_eq!(seen.raw_get::<i64>("cur_spot").unwrap(), 1);
        assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["b".into()]));
        let new: Table = ctx
            .raw_get::<Table>("pending")
            .unwrap()
            .raw_get("曲@")
            .unwrap();
        assert_ne!(new, old);

        f.define("効果音", r#"function(c) SEEN = c; return c.default() end"#);
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), r"\![sound,play,e]");
        let seen: Table = f.global("SEEN");
        assert!(seen.raw_get::<Value>("prev").unwrap().is_nil());
        assert!(seen.raw_get::<Value>("cur_spot").unwrap().is_nil());
        let empty: Table = seen.raw_get("spots").unwrap();
        assert!(empty.pairs::<Value, Value>().next().is_none());
    }

    #[test]
    fn author_default_reads_token_when_called() {
        let mut f = fx();
        f.define(
            "効果音",
            r#"function(c) c.token.args[1] = "z"; return c.default() end"#,
        );
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), r"\![sound,play,z]");
        f.define("曲", r#"function(c) c.token.args[1] = "y"; return "" end"#);
        let ctx = f.ctx();
        assert_eq!(f.r(&ctx, r#""曲", nil, { "x" }"#), "");
        assert!(!emitted(&ctx));
        assert_eq!(f.pending_args(&ctx, "曲@"), Some(vec!["y".into()]));
    }

    #[test]
    fn author_return_values() {
        let mut f = fx();
        let ctx = f.ctx();
        for (ret, want) in [("12", "12"), ("nil", ""), ("false", ""), ("'x'", "x")] {
            f.define("効果音", &format!("function() return {ret} end"));
            assert_eq!(f.r(&ctx, r#""効果音", nil, { "e" }"#), want, "{ret}");
        }
        f.define("効果音", "function() return {} end");
        assert!(
            f.try_at(&ctx, r#""効果音", nil, { "e" }"#, "nil", "nil")
                .is_err()
        );
    }

    #[test]
    fn author_error_value_passes_unchanged() {
        let mut f = fx();
        f.define("曲", r#"function() ERR = { code = 1 }; error(ERR) end"#);
        let ctx = f.ctx();
        let token = f.token(r#""曲", nil, { "a" }"#);
        let mut called = false;
        let out = f
            .render_token(&ctx, &token, &Value::Nil, &Value::Nil, &mut called)
            .unwrap();
        let Rendered::AuthorError(Value::Table(err)) = out else {
            panic!("table error expected");
        };
        assert_eq!(err, f.global::<Table>("ERR"));
        assert!(called);
        assert!(!emitted(&ctx));
        assert_eq!(f.pending_args(&ctx, "曲@"), None);

        f.define("曲", r#"function() error("boom", 0) end"#);
        let out = f
            .render_token(&ctx, &token, &Value::Nil, &Value::Nil, &mut called)
            .unwrap();
        assert!(matches!(out, Rendered::AuthorError(Value::String(s)) if s == "boom"));
    }

    #[test]
    fn no_lua_call_without_author_format() {
        let mut f = fx();
        f.env.call = f.value("function() CALLS = (CALLS or 0) + 1 end");
        f.define("位置", "function() CALLS = (CALLS or 0) + 100 end");
        let ctx = f.ctx();
        let mut called = false;
        for (src, spots) in [
            (r#""効果音", nil, { "e" }"#, "nil"),
            (r#""合図", nil, { "1" }"#, "nil"),
            (r#""曲", nil, { "a" }"#, "nil"),
            (r#""大きさ", "さくら", { "5" }"#, SPOTS),
            (r#""位置", "ちび", { "1", "2" }"#, SPOTS),
        ] {
            let token = f.token(src);
            let spots = f.value(spots);
            f.render_token(&ctx, &token, &spots, &Value::Integer(0), &mut called)
                .unwrap();
        }
        assert!(!called);
        assert!(f.global::<Value>("CALLS").is_nil());
    }

    #[test]
    fn yield_in_author_format_is_an_error() {
        let Fx { lua, env, make, .. } = fx();
        let formats = env.formats.clone().unwrap();
        let yielder: Function = lua
            .load("function() coroutine.yield(1) return 'x' end")
            .eval()
            .unwrap();
        formats.raw_set("効果音", yielder).unwrap();
        let ctx = new_ctx(&lua, true).unwrap();
        let f = lua
            .create_function(move |lua, token: Table| {
                let (mut w, mut called) = (Vec::new(), false);
                let r = render(
                    lua,
                    &env,
                    &ctx,
                    &token,
                    &Value::Nil,
                    &Value::Nil,
                    &mut w,
                    &mut called,
                )?;
                Ok(match r {
                    Rendered::AuthorError(v) => (false, v),
                    Rendered::Text(t) => (true, Value::String(lua.create_string(t)?)),
                })
            })
            .unwrap();
        let run: Function = lua
            .load(
                r#"return function(f, cue)
                    return coroutine.wrap(function() return f(cue("効果音", nil, { "e" })) end)()
                end"#,
            )
            .eval()
            .unwrap();
        let (ok, err): (bool, String) = run.call((f, make)).unwrap();
        assert!(!ok);
        assert!(err.contains("yield"), "{err}");
    }

    #[test]
    fn internal_functions_take_env_table_and_return_three_values() {
        let lua = Lua::new();
        let internal = lua.create_table().unwrap();
        register_internal(&lua, &internal).unwrap();
        lua.globals().set("I", internal).unwrap();
        let make: Function = lua.load(MAKE_CUE).eval().unwrap();
        lua.globals().set("cue", make).unwrap();
        lua.load(
            r#"
            local function env(formats, balloon)
                return { cue_state = {}, save = {}, baseware = {}, balloon_warning = balloon,
                    no_spot_label = "対象のアクターが割り当てに無い", formats = formats, call = pcall,
                    unregistered = nil, passthrough = false }
            end
            assert(I.cue_new({ instant = false }).instant == false)
            local ctx = I.cue_new()
            assert(ctx.instant == true and ctx.emitted == false and ctx.cue_only == true
                and ctx.cue_seen == false and next(ctx.pending) == nil)

            local out, w, e = I.cue_render(ctx, cue("曲", nil, { "a" }), nil, nil, env({}, true))
            assert(out == "\\![sound,loop,a]" and w == nil and e == nil, out)
            assert(ctx.emitted == true and ctx.pending["曲@"].args[1] == "a")

            out, w, e = I.cue_render(ctx, cue("位置", "ち\\び", { "1", "2" }), {}, 0, env({}, true))
            assert(out == "【対象のアクターが割り当てに無い：ち\\\\び】", out)
            assert(#w == 1 and w[1] == "act:cue - actor has no spot: cue='位置', actor='ち\\び'", w[1])
            assert(e == nil)
            out, w = I.cue_render(ctx, cue("位置", "ちび", { "1", "2" }), {}, 0, env({}, false))
            assert(out == "" and #w == 1)

            local ERR = { code = 1 }
            out, w, e = I.cue_render(ctx, cue("効果音", nil, { "e" }), nil, nil,
                env({ ["効果音"] = function() error(ERR) end }, true))
            assert(out == nil and w == nil and e[1] == ERR)
            "#,
        )
        .exec()
        .unwrap();
    }
}
