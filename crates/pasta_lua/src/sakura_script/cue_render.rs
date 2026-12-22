//! cue のトークン 1 つを pasta が持つ形のタグの文字列にし、cue の文脈の仮の値を更新する。

use super::tag::{
    arg_str, concat_piece, format_d, format_d_num, lua_tostring, num_text, push_bang, type_error,
};
use super::{BuildKeys, build_keys};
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
#[path = "cue_render_tests.rs"]
mod tests;
