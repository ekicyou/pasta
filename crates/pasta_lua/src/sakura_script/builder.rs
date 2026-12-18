//! さくらスクリプトの組み立て: まとめたトークン列を読み、文字列を組み、スポットの表と見た目の記録を書き換える。
//!
//! 表はトークン・設定・殻が集めた値を `raw_get` で読む。アクターだけは `__index` が表のときにたどる。
#![allow(dead_code)] // shortcut: 内部用の関数の登録がまだ無く、単体テストだけが呼ぶ。登録したら外す

use super::SakuraScriptState;
use super::actor_style::{self, StyleState, StyleStore};
use super::appearance::{ActorLook, Key, LookMirror, look_keys};
use super::builder_text::{
    self as bt, CUE_SLOT_HEAD, ColumnState, Joined, LineEndMark, LineToken, Out, TextPiece,
    TokenKind,
};
use super::cue_render::{self, CueEnv, Rendered};
use super::tag::{Concern, concat_piece, format_d, lua_tostring, tag_at, type_error};
use super::talk::{self, ACTOR_TALK_KEYS, ActorTalk, TalkOptions};
use super::wait_inserter::LineEnd;
use mlua::{BorrowedBytes, Lua, LuaString, Table, Value};
use std::ops::{Deref, Range};
use std::rc::Rc;

macro_rules! build_keys {
    ($($field:ident = $s:literal),* $(,)?) => {
        /// 組み立てがよく引く鍵（Lua の文字列として 1 回だけ作る）
        pub(crate) struct BuildKeys {
            $(pub $field: LuaString,)*
            /// `ACTOR_TALK_KEYS` と同じ並び
            pub talk: Vec<LuaString>,
        }
        impl BuildKeys {
            fn new(lua: &Lua) -> mlua::Result<Self> {
                Ok(Self {
                    $($field: lua.create_string($s)?,)*
                    talk: ACTOR_TALK_KEYS
                        .iter()
                        .map(|k| lua.create_string(k))
                        .collect::<mlua::Result<_>>()?,
                })
            }
        }
    };
}

build_keys! {
    ty = "type", text = "text", actor = "actor", tokens = "tokens", seams = "seams",
    spot = "spot", name = "name", surface = "surface", dressup = "dressup", font = "font",
    id = "id", ms = "ms", n = "n", display = "display", target = "target", scope = "scope",
    index = "__index",
    spot_newlines = "spot_newlines", choice_newlines = "choice_newlines",
    after_choice_newlines = "after_choice_newlines", line_newlines = "line_newlines",
    no_wait = "no_wait", columns_out = "columns_out", cue = "cue",
}

/// この Lua の作り置きの鍵を返す（無ければ作って持たせる）。
pub(crate) fn build_keys(lua: &Lua) -> mlua::Result<Rc<BuildKeys>> {
    if let Some(keys) = lua.app_data_ref::<Rc<BuildKeys>>() {
        return Ok(Rc::clone(&keys));
    }
    let keys = Rc::new(BuildKeys::new(lua)?);
    lua.set_app_data(Rc::clone(&keys));
    Ok(keys)
}

fn truthy(v: &Value) -> bool {
    !matches!(v, Value::Nil | Value::Boolean(false))
}

/// 組み立てに渡す、殻が集めた値（`build_env.lua` の表を 1 回読んだ物）
pub(crate) struct BuildEnv {
    pub cue: CueEnv,
    pub unregistered: Option<Table>,
    pub passthrough: bool,
}

impl BuildEnv {
    pub(crate) fn from_table(env: &Table) -> mlua::Result<Self> {
        Ok(Self {
            cue: CueEnv::from_table(env)?,
            unregistered: match env.raw_get("unregistered")? {
                Value::Table(t) => Some(t),
                _ => None,
            },
            passthrough: truthy(&env.raw_get::<Value>("passthrough")?),
        })
    }

    /// `FAILURE.is_unregistered_actor` と同じ
    fn is_unregistered(&self, actor: &Value) -> mlua::Result<bool> {
        match &self.unregistered {
            Some(t) => Ok(matches!(t.raw_get(actor)?, Value::Boolean(true))),
            None => Ok(false),
        }
    }
}

/// 台詞の変換に渡す 1 つの台詞
pub(crate) struct TalkIn<'a> {
    pub actor: &'a Value,
    /// `nil` は None
    pub text: Option<&'a [u8]>,
    pub column: &'a mut ColumnState,
    pub line_ends: &'a [LineEndMark],
    pub no_wait: bool,
    pub passthrough: bool,
    /// 見た目と装いに関わる単位（text の中の範囲）を変換が足す所
    pub concerns: &'a mut Vec<(Range<usize>, Concern)>,
}

/// 台詞の変換。出力を out に足し、concerns が出力のその種の単位を漏れなく覚えたかを返す
/// （偽なら組み立ては出力を読み直す）
pub(crate) type Convert<'c> = dyn FnMut(&Lua, TalkIn<'_>, &mut Vec<u8>) -> mlua::Result<bool> + 'c;

/// 組み立てが使う本物の台詞の変換。台詞の設定はアクターごとに 1 回だけ読む
pub(crate) struct RealTalk<'s> {
    state: &'s SakuraScriptState,
    k: Rc<BuildKeys>,
    actors: Vec<(Table, Rc<ActorTalk>)>,
    /// 表でないアクター（`[talk]` の既定）
    plain: Option<Rc<ActorTalk>>,
    ends: Vec<LineEnd>,
    buf: String,
}

impl<'s> RealTalk<'s> {
    pub(crate) fn new(lua: &Lua, state: &'s SakuraScriptState) -> mlua::Result<Self> {
        Ok(Self {
            state,
            k: build_keys(lua)?,
            actors: Vec::new(),
            plain: None,
            ends: Vec::new(),
            buf: String::new(),
        })
    }

    fn actor_talk(&mut self, lua: &Lua, actor: &Value) -> mlua::Result<Rc<ActorTalk>> {
        let defaults = &self.state.default_wait_values;
        let found = match actor {
            Value::Table(t) => self.actors.iter().find(|(a, _)| a == t).map(|x| &x.1),
            _ => self.plain.as_ref(),
        };
        if let Some(a) = found {
            return Ok(Rc::clone(a));
        }
        let k = &self.k;
        let field = |i: usize| match actor {
            Value::Table(_) => actor_field(actor, &k.talk[i], &k.index),
            _ => Ok(Value::Nil),
        };
        let a = Rc::new(talk::read_actor_talk(lua, defaults, field, true)?);
        match actor {
            Value::Table(t) => self.actors.push((t.clone(), Rc::clone(&a))),
            _ => self.plain = Some(Rc::clone(&a)),
        }
        Ok(a)
    }

    /// `talk_to_script` と同じ変換。素通しなら変換せず、列の状態も変えない
    pub(crate) fn convert(
        &mut self,
        lua: &Lua,
        t: TalkIn,
        out: &mut Vec<u8>,
    ) -> mlua::Result<bool> {
        if t.passthrough {
            out.extend_from_slice(t.text.unwrap_or_default());
            return Ok(false);
        }
        let Some(bytes) = t.text.filter(|s| !s.is_empty()) else {
            return Ok(true);
        };
        let text = std::str::from_utf8(bytes).map_err(mlua::Error::external)?;
        let actor = self.actor_talk(lua, t.actor)?;
        let mut col = t
            .column
            .breaker()
            .ok_or_else(|| mlua::Error::runtime("column line has no integer representation"))?;
        self.ends.clear();
        self.ends.extend(
            t.line_ends
                .iter()
                .filter(|e| e.pos >= 1 && e.pos <= text.len())
                .map(|e| LineEnd {
                    end: e.pos,
                    author_wait: e.author_wait,
                }),
        );
        self.buf.clear();
        let opts = TalkOptions {
            line_ends: Some(&self.ends),
            no_wait: t.no_wait,
        };
        let exact = talk::convert(
            self.state,
            &actor,
            text,
            Some(&mut col),
            &opts,
            Some(t.concerns),
            &mut self.buf,
        );
        t.column.set_breaker(&col);
        out.extend_from_slice(self.buf.as_bytes());
        Ok(exact)
    }
}

/// アクターの表から `raw_get` で読み、無ければ表の `__index` だけをたどる（関数の `__index` は呼ばない）
fn actor_field(actor: &Value, key: &LuaString, index: &LuaString) -> mlua::Result<Value> {
    let mut t = match actor {
        Value::Table(t) => t.clone(),
        // 文字列の添字は string の表を引く。組み立てが読む名前はそこに無い
        Value::String(_) => return Ok(Value::Nil),
        v => return Err(type_error("index", v)),
    };
    for _ in 0..=8 {
        let v: Value = t.raw_get(key)?;
        if !v.is_nil() {
            return Ok(v);
        }
        match t
            .metatable()
            .map(|mt| mt.raw_get::<Value>(index))
            .transpose()?
        {
            Some(Value::Table(next)) => t = next,
            _ => break,
        }
    }
    Ok(Value::Nil)
}

/// アクターごとに 1 回読んだ欄
struct ActorInfo {
    name: Value,
    surface: Value,
    dressup: Value,
    /// 空でない文字列の `font` だけ
    font: Option<BorrowedBytes>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Talk,
    SakuraScript,
    Surface,
    Wait,
    Newline,
    Clear,
    RawScript,
    Choice,
    ChoiceTimeout,
    Cue,
    Spot,
    ClearSpot,
    Actor,
    Other,
}

impl Kind {
    fn of(v: &Value) -> Kind {
        let Value::String(s) = v else {
            return Kind::Other;
        };
        match &*s.as_bytes() {
            b"talk" => Kind::Talk,
            b"sakura_script" => Kind::SakuraScript,
            b"surface" => Kind::Surface,
            b"wait" => Kind::Wait,
            b"newline" => Kind::Newline,
            b"clear" => Kind::Clear,
            b"raw_script" => Kind::RawScript,
            b"choice" => Kind::Choice,
            b"choice_timeout" => Kind::ChoiceTimeout,
            b"cue" => Kind::Cue,
            b"spot" => Kind::Spot,
            b"clear_spot" => Kind::ClearSpot,
            b"actor" => Kind::Actor,
            _ => Kind::Other,
        }
    }

    fn line(self) -> TokenKind {
        match self {
            Kind::Talk => TokenKind::Talk,
            Kind::SakuraScript => TokenKind::SakuraScript,
            Kind::Choice => TokenKind::Choice,
            Kind::Cue => TokenKind::Cue,
            _ => TokenKind::Other,
        }
    }

    fn is_text(self) -> bool {
        matches!(self, Kind::Talk | Kind::SakuraScript)
    }
}

/// Lua の文字列を借りた物か、数を文字列にした物
enum Bytes {
    Lua(BorrowedBytes),
    Own(Vec<u8>),
}

impl Deref for Bytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            Bytes::Lua(b) => b,
            Bytes::Own(v) => v,
        }
    }
}

/// 台詞と sakura_script の `text`。`nil` は None、数は Lua の文字列化。ほかの型はエラー
fn text_of(lua: &Lua, v: Value) -> mlua::Result<Option<Bytes>> {
    match v {
        Value::Nil => Ok(None),
        Value::String(s) => Ok(Some(Bytes::Lua(s.as_bytes()))),
        Value::Integer(_) | Value::Number(_) => Ok(Some(Bytes::Own(concat_piece(lua, &v)?))),
        v => Err(type_error("convert to string", &v)),
    }
}

/// 継ぎ目の並び（1 始まりのバイト位置）。`nil`・`false` は None
fn seams_of(v: Value) -> mlua::Result<Option<Vec<usize>>> {
    let t = match v {
        Value::Table(t) => t,
        v if !truthy(&v) => return Ok(None),
        v => return Err(type_error("iterate over", &v)),
    };
    let mut out = Vec::new();
    for i in 1.. {
        let p = match t.raw_get::<Value>(i)? {
            Value::Nil => break,
            Value::Integer(p) if p >= 0 => p as usize,
            Value::Number(p) if p >= 0.0 && p.fract() == 0.0 => p as usize,
            v => return Err(type_error("compare", &v)),
        };
        out.push(p);
    }
    Ok(Some(out))
}

/// まとまりの中のトークン 1 つ
struct Inner {
    t: Option<Table>,
    kind: Kind,
    text: Option<Bytes>,
    seams: Option<Vec<usize>>,
}

impl Inner {
    fn line(&self) -> LineToken<'_> {
        LineToken {
            kind: self.kind.line(),
            text: self.text.as_deref(),
            seams: self.seams.as_deref(),
        }
    }
}

/// 吹き出しに最後に表示した物
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tail {
    Text,
    Choice,
}

/// スポットごとの状態。clear_spot で全部を消す
struct SpotState {
    key: Key,
    has_text: bool,
    tail: Option<Tail>,
    column: Option<ColumnState>,
}

/// 数の設定。`nil`・`false` は既定（Lua の `config.x or 既定`）
fn ratio(lua: &Lua, v: &Value, default: f64) -> mlua::Result<f64> {
    if truthy(v) {
        number(lua, v)
    } else {
        Ok(default)
    }
}

/// 算術に使う数。数に直せる文字列は Lua の算術と同じに数にする
fn number(lua: &Lua, v: &Value) -> mlua::Result<f64> {
    match v {
        Value::Integer(i) => Ok(*i as f64),
        Value::Number(n) => Ok(*n),
        Value::String(_) => lua
            .coerce_number(v.clone())?
            .ok_or_else(|| type_error("perform arithmetic on", v)),
        v => Err(type_error("perform arithmetic on", v)),
    }
}

fn string_of(v: &Value) -> mlua::Result<BorrowedBytes> {
    match v {
        Value::String(s) => Ok(s.as_bytes()),
        v => Err(type_error("index", v)),
    }
}

fn head2(b: &[u8]) -> &[u8] {
    &b[..b.len().min(2)]
}

/// LuaJIT が文字列に許す長さの上限
const LUA_MAX_STR: u64 = 0x7fff_ff00;

/// `string.rep("\\n", n)` と同じ。回数は LuaJIT と同じに 32 ビットの整数へ切り捨て、収まらない数は 0 回
fn newlines(n: f64) -> mlua::Result<Vec<u8>> {
    let count = if n > -2147483649.0 && n < 2147483648.0 {
        (n as i32).max(0) as u64
    } else {
        0
    };
    let len = count * 2;
    let mut s = Vec::new();
    if len > LUA_MAX_STR || s.try_reserve_exact(len as usize).is_err() {
        return Err(mlua::Error::runtime("not enough memory"));
    }
    for _ in 0..count {
        s.extend_from_slice(br"\n");
    }
    Ok(s)
}

/// ト書きの置き場 `\![` ＋ 0x1F ＋ `cue,N]` を左から探す。(始まり, 終わり, N)
fn next_slot(s: &[u8], from: usize) -> Option<(usize, usize, Option<usize>)> {
    let mut i = from;
    while let Some(off) = s
        .get(i..)?
        .windows(CUE_SLOT_HEAD.len())
        .position(|w| w == CUE_SLOT_HEAD)
    {
        let start = i + off;
        let rest = &s[start + CUE_SLOT_HEAD.len()..];
        let digits = rest.iter().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && rest.get(digits) == Some(&b']') {
            let n = std::str::from_utf8(&rest[..digits])
                .ok()
                .and_then(|d| d.parse().ok());
            return Some((start, start + CUE_SLOT_HEAD.len() + digits + 1, n));
        }
        i = start + 1;
    }
    None
}

/// 組み立て 1 回の状態
pub(crate) struct Build<'a> {
    lua: &'a Lua,
    env: &'a BuildEnv,
    k: Rc<BuildKeys>,
    spots_tab: Table,
    pub(crate) look: LookMirror,
    style: StyleState,
    spot_newlines: Value,
    choice_newlines: Value,
    after_choice_newlines: Value,
    line_newlines: Value,
    no_wait: bool,
    pub(crate) columns_out: Value,
    config_cue: Value,
    cue_ctx: Option<Table>,
    last_actor: Value,
    last_spot: Value,
    pending_break: bool,
    spots: Vec<SpotState>,
    actors: Vec<(Table, Rc<ActorInfo>)>,
    /// cue を見た（Lua は `ctx.cue_seen = true` を書く）
    pub(crate) cue_seen: bool,
    /// cue と割り当てでないトークンを見た（Lua は `ctx.cue_only = false` を書く）
    pub(crate) not_cue_only: bool,
    pub(crate) warnings: Vec<Vec<u8>>,
    pub(crate) out: Out,
    text_buf: Vec<u8>,
    conv_buf: Vec<u8>,
    concerns: Vec<(Range<usize>, Concern)>,
}

impl<'a> Build<'a> {
    pub(crate) fn new(
        lua: &'a Lua,
        config: Option<&Table>,
        spots: Table,
        appearance: &Table,
        env: &'a BuildEnv,
    ) -> mlua::Result<Self> {
        let k = build_keys(lua)?;
        let get = |key: &LuaString| match config {
            Some(c) => c.raw_get::<Value>(key),
            None => Ok(Value::Nil),
        };
        Ok(Self {
            lua,
            env,
            spots_tab: spots,
            look: LookMirror::open(appearance, &look_keys(lua)?),
            style: StyleState::default(),
            spot_newlines: get(&k.spot_newlines)?,
            choice_newlines: get(&k.choice_newlines)?,
            after_choice_newlines: get(&k.after_choice_newlines)?,
            line_newlines: get(&k.line_newlines)?,
            no_wait: truthy(&get(&k.no_wait)?),
            columns_out: get(&k.columns_out)?,
            config_cue: get(&k.cue)?,
            cue_ctx: None,
            last_actor: Value::Nil,
            last_spot: Value::Nil,
            pending_break: false,
            spots: Vec::new(),
            actors: Vec::new(),
            cue_seen: false,
            not_cue_only: false,
            warnings: Vec::new(),
            out: Out::default(),
            text_buf: Vec::new(),
            conv_buf: Vec::new(),
            concerns: Vec::new(),
            k,
        })
    }

    /// まとめたトークン列を組み立て、`\e` で閉じる。作者の描画の関数が投げたら、そこでやめてその値を返す
    pub(crate) fn run(
        &mut self,
        groups: &Table,
        convert: &mut Convert,
    ) -> mlua::Result<Option<Value>> {
        for i in 1.. {
            let token: Value = groups.raw_get(i)?;
            if token.is_nil() {
                break;
            }
            if let Some(err) = self.group(&token, convert)? {
                return Ok(Some(err));
            }
        }
        self.out.put(b"\\e");
        Ok(None)
    }

    /// スポットごとの終わりの列の状態
    pub(crate) fn columns(&self) -> impl Iterator<Item = (&Value, &ColumnState)> {
        self.spots
            .iter()
            .filter_map(|s| s.column.as_ref().map(|c| (s.key.value(), c)))
    }

    fn note_cue(&mut self, kind: Kind) {
        match kind {
            Kind::Cue => self.cue_seen = true,
            Kind::Spot | Kind::ClearSpot => {}
            _ => self.not_cue_only = true,
        }
    }

    fn group(&mut self, token: &Value, convert: &mut Convert) -> mlua::Result<Option<Value>> {
        let t = match token {
            Value::Table(t) => t,
            // 文字列の添字は nil なので、種別の無いトークンとして飛ばす
            Value::String(_) => {
                self.note_cue(Kind::Other);
                return Ok(None);
            }
            v => return Err(type_error("index", v)),
        };
        let kind = Kind::of(&t.raw_get(&self.k.ty)?);
        if kind != Kind::Actor {
            self.note_cue(kind);
        }
        match kind {
            Kind::Spot => self.assign_spot(t)?,
            Kind::ClearSpot => self.clear_spots()?,
            Kind::Actor => return self.actor_group(t, convert),
            Kind::RawScript => {
                let text = string_of(&t.raw_get(&self.k.text)?)?;
                self.out.put_raw(&text);
                self.observe(&Value::Nil, &Value::Nil, &text)?;
            }
            _ => {}
        }
        Ok(None)
    }

    fn assign_spot(&mut self, t: &Table) -> mlua::Result<()> {
        let actor: Value = t.raw_get(&self.k.actor)?;
        if !truthy(&actor) {
            return Ok(());
        }
        let name = actor_field(&actor, &self.k.name, &self.k.index)?;
        if truthy(&name) {
            self.spots_tab
                .raw_set(name, t.raw_get::<Value>(&self.k.spot)?)?;
        }
        Ok(())
    }

    fn clear_spots(&mut self) -> mlua::Result<()> {
        let names = self
            .spots_tab
            .pairs::<Value, Value>()
            .map(|r| r.map(|(k, _)| k))
            .collect::<mlua::Result<Vec<_>>>()?;
        for name in names {
            self.spots_tab.raw_set(name, Value::Nil)?;
        }
        self.last_actor = Value::Nil;
        self.last_spot = Value::Nil;
        self.spots.clear();
        self.pending_break = false;
        Ok(())
    }

    fn actor_info(&mut self, actor: &Value) -> mlua::Result<Rc<ActorInfo>> {
        if let Value::Table(t) = actor
            && let Some((_, info)) = self.actors.iter().find(|(a, _)| a == t)
        {
            return Ok(Rc::clone(info));
        }
        let k = &self.k;
        let field = |key: &LuaString| actor_field(actor, key, &k.index);
        let info = Rc::new(ActorInfo {
            name: field(&k.name)?,
            surface: field(&k.surface)?,
            dressup: field(&k.dressup)?,
            font: match field(&k.font)? {
                Value::String(f) if !f.as_bytes().is_empty() => Some(f.as_bytes()),
                _ => None,
            },
        });
        if let Value::Table(t) = actor {
            self.actors.push((t.clone(), Rc::clone(&info)));
        }
        Ok(info)
    }

    fn find_spot(&self, spot: &Value) -> Option<usize> {
        let key = Key::new(spot.clone());
        self.spots.iter().position(|s| s.key.same(&key))
    }

    fn spot_entry(&mut self, spot: &Value) -> mlua::Result<usize> {
        if let Some(i) = self.find_spot(spot) {
            return Ok(i);
        }
        let key = Key::new(spot.clone());
        key.check()?;
        self.spots.push(SpotState {
            key,
            has_text: false,
            tail: None,
            column: None,
        });
        Ok(self.spots.len() - 1)
    }

    fn column(&mut self, si: usize) -> &mut ColumnState {
        self.spots[si]
            .column
            .get_or_insert_with(ColumnState::default)
    }

    /// 話者の切り替え: スポットを決め、`\p[N]`・見た目の復旧・装いを出す
    fn switch(&mut self, actor: &Value, tokens: &Table) -> mlua::Result<Value> {
        let lua = self.lua;
        let info = self.actor_info(actor)?;
        let mut spot: Value = self.spots_tab.raw_get(&info.name)?;
        if spot.is_nil() {
            spot = Value::Integer(0);
            if truthy(&info.name) && !self.env.is_unregistered(actor)? {
                let mut w = b"actor_spots fallback: '".to_vec();
                w.extend(concat_piece(lua, &info.name)?);
                w.extend_from_slice(b"' -> spot=0");
                self.warnings.push(w);
            }
        }
        let tag = format!(r"\p[{}]", format_d(lua, &spot)?);
        self.out.put(tag.as_bytes());
        let look = ActorLook {
            name: info.name.clone(),
            surface: info.surface.clone(),
            dressup: info.dressup.clone(),
        };
        let restored = self.look.restore(lua, &look, &spot, tokens)?;
        self.out.put(&restored);
        let styled = actor_style::switch(&mut self.style, info.font.as_deref(), &spot)?;
        self.out.put(&styled);
        Ok(spot)
    }

    fn actor_group(&mut self, t: &Table, convert: &mut Convert) -> mlua::Result<Option<Value>> {
        let actor: Value = t.raw_get(&self.k.actor)?;
        let tokens = match t.raw_get::<Value>(&self.k.tokens)? {
            Value::Table(x) => x,
            v => return Err(type_error("iterate over", &v)),
        };
        let inners = self.read_inners(&tokens)?;

        if truthy(&actor) && self.last_actor != actor {
            let spot = self.switch(&actor, &tokens)?;
            self.pending_break = false;
            if let Some(i) = self.find_spot(&spot) {
                let s = &mut self.spots[i];
                self.pending_break = s.has_text;
                // 切り替えは行の状態の区切れ（字の無い行の継ぎ目で spot_newlines と重ねない）
                if let Some(c) = s.column.as_mut() {
                    c.joinable = false;
                    c.line_pending = false;
                }
            }
            self.last_spot = spot;
            self.last_actor = actor.clone();
        }

        // 話し手なしのまとまりはスポット 0 の吹き出しに出る
        let tail_spot = match &self.last_spot {
            Value::Nil => Value::Integer(0),
            v => v.clone(),
        };
        let si = self.spot_entry(&tail_spot)?;
        self.column(si);

        let lines: Vec<LineToken> = inners.iter().map(Inner::line).collect();
        let joined = bt::join_cue_talks(&lines);
        let jlines: Vec<LineToken> = joined
            .iter()
            .map(|j| match j {
                Joined::Token(i) => lines[*i],
                Joined::Talk { text, seams, .. } => LineToken {
                    kind: TokenKind::Talk,
                    text: Some(text),
                    seams: seams.as_deref(),
                },
            })
            .collect();
        let ends = bt::find_line_ends(&jlines);

        for (k, j) in joined.iter().enumerate() {
            let line = &jlines[k];
            let (kind, inner) = match j {
                Joined::Token(i) => (inners[*i].kind, Some(&inners[*i])),
                Joined::Talk { .. } => (Kind::Talk, None),
            };
            let (lead, cleared, trail) = if kind.is_text() {
                bt::text_parts(&TextPiece {
                    is_talk: kind == Kind::Talk,
                    text: line.text,
                    seams: line.seams.unwrap_or(&[]),
                })
            } else {
                (false, false, false)
            };
            let emit = Emit {
                actor: &actor,
                si,
                kind,
                inner,
                line,
                cues: match j {
                    Joined::Talk { cues, .. } => cues,
                    Joined::Token(_) => &[],
                },
                inners: &inners,
                ends: &ends[k],
            };
            let stopped = match kind {
                Kind::Cue => match inner.and_then(|x| x.t.as_ref()) {
                    Some(ct) => match self.render_cue(ct)? {
                        Rendered::Text(s) => {
                            self.out.put(&s);
                            None
                        }
                        Rendered::AuthorError(e) => Some(e),
                    },
                    None => None,
                },
                Kind::Clear => {
                    let r = self.emit(&emit, convert)?;
                    self.pending_break = false;
                    let s = &mut self.spots[si];
                    if !self.last_spot.is_nil() {
                        s.has_text = false;
                    }
                    s.tail = None;
                    r
                }
                Kind::Choice => {
                    let tag = match self.spots[si].tail {
                        Some(Tail::Text) => {
                            bt::newline_tag(ratio(self.lua, &self.choice_newlines, 1.5)?)
                        }
                        Some(Tail::Choice) => bt::plain_newline_tag(ratio(
                            self.lua,
                            &self.after_choice_newlines,
                            1.0,
                        )?),
                        None => String::new(),
                    };
                    self.put_break(si, &tag);
                    self.spots[si].tail = Some(Tail::Choice);
                    self.emit(&emit, convert)?
                }
                _ if lead => {
                    if self.pending_break {
                        let tag = bt::newline_tag(ratio(self.lua, &self.spot_newlines, 1.5)?);
                        self.put_break(si, &tag);
                        self.pending_break = false;
                    } else if self.spots[si].tail == Some(Tail::Choice) {
                        let tag = bt::plain_newline_tag(ratio(
                            self.lua,
                            &self.after_choice_newlines,
                            1.0,
                        )?);
                        self.put_break(si, &tag);
                    }
                    let s = &mut self.spots[si];
                    if !self.last_spot.is_nil() {
                        s.has_text = true;
                    }
                    s.tail = Some(Tail::Text);
                    self.emit(&emit, convert)?
                }
                _ => self.emit(&emit, convert)?,
            };
            if stopped.is_some() {
                return Ok(stopped);
            }
            if cleared {
                // 台詞に書いた `\c` は clear のトークンと同じに状態を戻す。後ろの字は消した吹き出しの最初の字
                self.pending_break = false;
                let s = &mut self.spots[si];
                if !self.last_spot.is_nil() {
                    s.has_text = trail;
                }
                s.tail = trail.then_some(Tail::Text);
            }
        }
        Ok(None)
    }

    /// まとまりの中のトークンを読み、cue の印を付ける
    fn read_inners(&mut self, tokens: &Table) -> mlua::Result<Vec<Inner>> {
        let mut out = Vec::new();
        for i in 1.. {
            let inner = match tokens.raw_get::<Value>(i)? {
                Value::Nil => break,
                Value::Table(t) => {
                    let kind = Kind::of(&t.raw_get(&self.k.ty)?);
                    let (text, seams) = if kind.is_text() {
                        (
                            text_of(self.lua, t.raw_get(&self.k.text)?)?,
                            seams_of(t.raw_get(&self.k.seams)?)?,
                        )
                    } else {
                        (None, None)
                    };
                    Inner {
                        t: Some(t),
                        kind,
                        text,
                        seams,
                    }
                }
                Value::String(_) => Inner {
                    t: None,
                    kind: Kind::Other,
                    text: None,
                    seams: None,
                },
                v => return Err(type_error("index", &v)),
            };
            self.note_cue(inner.kind);
            out.push(inner);
        }
        Ok(out)
    }

    /// 区切りを出して 1 列進める（空のタグは出さず、列も動かさない）
    fn put_break(&mut self, si: usize, tag: &str) {
        if tag.is_empty() {
            return;
        }
        self.out.put(tag.as_bytes());
        bt::next_column(self.column(si), 1.0);
    }

    fn render_cue(&mut self, token: &Table) -> mlua::Result<Rendered> {
        let ctx = match &self.cue_ctx {
            Some(c) => c.clone(),
            None => {
                let c = match &self.config_cue {
                    Value::Table(c) => c.clone(),
                    v if !truthy(v) => cue_render::new_ctx(self.lua, true)?,
                    v => return Err(type_error("index", v)),
                };
                self.cue_ctx = Some(c.clone());
                c
            }
        };
        let spots = Value::Table(self.spots_tab.clone());
        let mut called_author = false;
        cue_render::render(
            self.lua,
            &self.env.cue,
            &ctx,
            token,
            &spots,
            &self.last_spot,
            &mut self.warnings,
            &mut called_author,
        )
    }

    /// 台詞でないトークンの出力
    fn token_text(&mut self, si: usize, kind: Kind, t: Option<&Table>) -> mlua::Result<Vec<u8>> {
        let lua = self.lua;
        let Some(t) = t else {
            return Ok(Vec::new());
        };
        let k = Rc::clone(&self.k);
        let field = |key: &LuaString| t.raw_get::<Value>(key);
        Ok(match kind {
            Kind::Surface => {
                let mut s = br"\s[".to_vec();
                s.extend(lua_tostring(lua, &field(&k.id)?)?);
                s.push(b']');
                s
            }
            Kind::Wait => format!(r"\_w[{}]", format_d(lua, &field(&k.ms)?)?).into_bytes(),
            Kind::Newline => {
                let n = number(lua, &field(&k.n)?)?;
                bt::next_column(self.column(si), n);
                newlines(n)?
            }
            Kind::Clear => {
                bt::first_column(self.column(si));
                br"\c".to_vec()
            }
            Kind::RawScript => string_of(&field(&k.text)?)?.to_vec(),
            Kind::Choice => {
                let display = string_of(&field(&k.display)?)?;
                let target = string_of(&field(&k.target)?)?;
                let mut s = br"\![*]\q[".to_vec();
                s.extend(bt::escape_choice(&display));
                s.push(b',');
                s.extend(bt::escape_choice(&target));
                if let Value::String(scope) = field(&k.scope)?
                    && !target.starts_with(b"On")
                    && !target.starts_with(b"script:")
                {
                    s.push(b',');
                    s.extend(bt::escape_choice(&scope.as_bytes()));
                }
                s.push(b']');
                s
            }
            Kind::ChoiceTimeout => {
                let ms = match field(&k.ms)? {
                    Value::Integer(i) => Some(i as f64),
                    Value::Number(n) => Some(n),
                    _ => None,
                };
                format!(r"\![set,choicetimeout,{}]", bt::timeout_ms(ms)).into_bytes()
            }
            _ => Vec::new(),
        })
    }

    /// トークン 1 つを出力し、見た目の記録に読ませる
    fn emit(&mut self, e: &Emit, convert: &mut Convert) -> mlua::Result<Option<Value>> {
        if e.kind.is_text() {
            return self.emit_text(e, convert);
        }
        let s = self.token_text(e.si, e.kind, e.inner.and_then(|x| x.t.as_ref()))?;
        let s = self.through(e.actor, &s)?.unwrap_or(s);
        let raw = e.kind == Kind::RawScript;
        if raw {
            self.out.put_raw(&s);
        } else {
            self.out.put(&s);
        }
        // raw_script はアクター未指定の生さくらスクリプトとして記録する
        let speaker = if raw { &Value::Nil } else { e.actor };
        let spot = self.last_spot.clone();
        self.observe(speaker, &spot, &s)?;
        Ok(None)
    }

    /// 台詞と sakura_script の出力。行の改行を差し込み、変換し、ト書きの置き場に cue を描く
    fn emit_text(&mut self, e: &Emit, convert: &mut Convert) -> mlua::Result<Option<Value>> {
        let lua = self.lua;
        let piece = TextPiece {
            is_talk: e.kind == Kind::Talk,
            text: e.line.text,
            seams: e.line.seams.unwrap_or(&[]),
        };
        let mut column = *self.column(e.si);
        let mut text_buf = std::mem::take(&mut self.text_buf);
        let mut conv = std::mem::take(&mut self.conv_buf);
        let mut concerns = std::mem::take(&mut self.concerns);
        text_buf.clear();
        conv.clear();
        concerns.clear();
        let mapped = match (&self.line_newlines, piece.text) {
            (_, None) | (Value::Nil, _) => None,
            (v, Some(_)) => {
                let r = number(lua, v)?;
                bt::join_lines(&piece, &mut column, Some(r), e.ends, &mut text_buf)
            }
        };
        let (text, ends) = match &mapped {
            Some(m) => (Some(&text_buf[..]), &m[..]),
            None => (piece.text, e.ends),
        };
        let known = convert(
            lua,
            TalkIn {
                actor: e.actor,
                text,
                column: &mut column,
                line_ends: ends,
                no_wait: self.no_wait,
                passthrough: self.env.passthrough,
                concerns: &mut concerns,
            },
            &mut conv,
        )?;
        *self.column(e.si) = column;
        // 頭が作者の書いた物かは、装いを差し込む前の出力で決める
        let by_author = head2(&conv) == head2(piece.text.unwrap_or(b"nil"));
        let r = if known && e.cues.is_empty() {
            self.emit_known(
                e.actor,
                &conv,
                text.unwrap_or_default(),
                &concerns,
                by_author,
            )
            .map(|()| None)
        } else {
            self.emit_reread(e, &mut conv, by_author)
        };
        self.text_buf = text_buf;
        self.conv_buf = conv;
        self.concerns = concerns;
        r
    }

    /// 変換が覚えた単位で出す。単位が無ければ装いも記録も触らない
    fn emit_known(
        &mut self,
        actor: &Value,
        conv: &[u8],
        text: &[u8],
        concerns: &[(Range<usize>, Concern)],
        by_author: bool,
    ) -> mlua::Result<()> {
        let has = |c: Concern| concerns.iter().any(|x| x.1 == c);
        let styled = if has(Concern::Clear) {
            self.through(actor, conv)?
        } else {
            None
        };
        let s = styled.as_deref().unwrap_or(conv);
        if by_author {
            self.out.put_raw(s);
        } else {
            self.out.put(s);
        }
        let spot = self.last_spot.clone();
        if styled.is_some() {
            // 装いは作者が書いた任意のタグ列なので、差し込んだ出力を読む
            return self.observe(actor, &spot, s);
        }
        if has(Concern::Look) {
            let (has_actor, name) = self.speaker_name(actor)?;
            let units = concerns
                .iter()
                .filter(|x| x.1 == Concern::Look)
                .map(|x| tag_at(text, x.0.start));
            self.look
                .observe_units(self.lua, has_actor, &name, &spot, units)?;
        }
        Ok(())
    }

    /// 出力を読み直して出す。ト書きの置き場に cue を描く
    fn emit_reread(
        &mut self,
        e: &Emit,
        conv: &mut Vec<u8>,
        by_author: bool,
    ) -> mlua::Result<Option<Value>> {
        let s = match self.through(e.actor, conv)? {
            Some(styled) => styled,
            None => std::mem::take(conv),
        };
        let mut stopped = None;
        let (s, observed) = if e.cues.is_empty() {
            (s, None)
        } else {
            let (mut out, mut observed) = (Vec::with_capacity(s.len()), Vec::new());
            let mut last = 0;
            while let Some((start, end, n)) = next_slot(&s, last) {
                out.extend_from_slice(&s[last..start]);
                observed.extend_from_slice(&s[last..start]);
                let cue = n
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| e.cues.get(i))
                    .and_then(|&i| e.inners[i].t.clone());
                if let Some(ct) = cue {
                    match self.render_cue(&ct)? {
                        Rendered::Text(r) => out.extend(r),
                        Rendered::AuthorError(err) => {
                            stopped = Some(err);
                            break;
                        }
                    }
                }
                last = end;
            }
            out.extend_from_slice(&s[last..]);
            observed.extend_from_slice(&s[last..]);
            (out, Some(observed))
        };
        if stopped.is_some() {
            return Ok(stopped);
        }
        if by_author {
            self.out.put_raw(&s);
        } else {
            self.out.put(&s);
        }
        let spot = self.last_spot.clone();
        self.observe(e.actor, &spot, observed.as_deref().unwrap_or(&s))?;
        Ok(None)
    }

    /// 装いのあるアクターなら、引数の無い `\c`・`\x` の直後に装いを差し込む。差し込みが無ければ None
    fn through(&mut self, actor: &Value, s: &[u8]) -> mlua::Result<Option<Vec<u8>>> {
        if !self.style.any()? || !truthy(actor) {
            return Ok(None);
        }
        let info = self.actor_info(actor)?;
        let spot = self.last_spot.clone();
        actor_style::through_bytes(&mut self.style, info.font.as_deref(), &spot, s)
    }

    /// 記録に渡す (アクターがあるか, 名前)
    fn speaker_name(&mut self, speaker: &Value) -> mlua::Result<(bool, Value)> {
        if speaker.is_nil() {
            return Ok((false, Value::Nil));
        }
        Ok((true, self.actor_info(speaker)?.name.clone()))
    }

    /// 出力を見た目の記録に読ませる（`APPEARANCE.observe` と同じ順に読む）
    fn observe(&mut self, speaker: &Value, spot: &Value, s: &[u8]) -> mlua::Result<()> {
        if !s.contains(&b'\\') {
            return Ok(());
        }
        let (has_actor, name) = self.speaker_name(speaker)?;
        self.look.observe_text(self.lua, has_actor, &name, spot, s)
    }
}

/// 出力するトークン 1 つと、それを読むのに要る物
struct Emit<'e> {
    actor: &'e Value,
    si: usize,
    kind: Kind,
    inner: Option<&'e Inner>,
    line: &'e LineToken<'e>,
    /// つないだ台詞のト書き（まとまりの中の添字。置き場の順）
    cues: &'e [usize],
    inners: &'e [Inner],
    ends: &'e [LineEndMark],
}

#[cfg(test)]
mod tests {
    use super::*;
    use mlua::Function;

    // 凍らせた旧版の組み立てを、凍らせた見た目と装いの上で読む。台詞の変換は素通しから始める
    const SETUP: &str = r#"
        local dir = ...
        local SAKURA = require("@pasta_sakura_script")
        local real_talk = SAKURA.talk_to_script
        function USE_REAL_TALK() SAKURA.talk_to_script = real_talk end
        SAKURA.talk_to_script = SAKURA._internal.talk_passthrough
        W = {}
        package.loaded["@pasta_log"] = { warn = function(m) W[#W + 1] = m end }
        package.loaded["pasta.config"] = { get = function(_, _, d) return d end }
        package.loaded["pasta.store"] = { cue_state = {} }
        package.loaded["pasta.save"] = {}
        package.loaded["pasta.baseware"] = {}
        package.loaded["pasta.shiori.appearance"] = dofile(dir .. "/appearance.lua")
        package.loaded["pasta.shiori.actor_style"] = dofile(dir .. "/actor_style.lua")
        LEGACY = dofile(dir .. "/sakura_builder.lua")
        local function key(k) return type(k) .. ":" .. tostring(k) end
        function DUMP(v)
            if type(v) ~= "table" then return key(v) end
            local ks = {}
            for k in pairs(v) do ks[#ks + 1] = k end
            table.sort(ks, function(a, b) return key(a) < key(b) end)
            local out = {}
            for _, k in ipairs(ks) do out[#out + 1] = key(k) .. "=" .. DUMP(v[k]) end
            return "{" .. table.concat(out, ",") .. "}"
        end
        function ENV() return require("pasta.shiori.build_env").refresh(SAKURA) end
        function NEW_LOOK() return SAKURA._internal.appearance_new() end
        function RUN_LEGACY(make)
            W = {}
            local groups, config, spots, look = make()
            config = config or {}
            config.columns_out = {}
            local ok, out = pcall(LEGACY.build, groups, config, spots, look)
            if not ok then return false, tostring(out) end
            return true, out, W, { DUMP(spots), DUMP(look), DUMP(config.columns_out) }
        end
    "#;

    /// (出力, 警告, スポットの表, 見た目の記録, 列の状態)
    type Outcome = (Vec<u8>, Vec<Vec<u8>>, String, String, String);

    fn lua() -> Lua {
        let lua = Lua::new();
        let module = crate::sakura_script::register(&lua, None).unwrap();
        let package: Table = lua.globals().get("package").unwrap();
        let loaded: Table = package.get("loaded").unwrap();
        loaded.set("@pasta_sakura_script", module).unwrap();
        let dir = env!("CARGO_MANIFEST_DIR");
        package
            .set(
                "path",
                format!("{dir}/pasta_scripts/?.lua;{dir}/pasta_scripts/?/init.lua"),
            )
            .unwrap();
        lua.load(SETUP)
            .call::<()>(format!("{dir}/tests/fixtures/legacy_shell"))
            .unwrap();
        lua
    }

    fn state() -> SakuraScriptState {
        let config = crate::loader::TalkConfig::default();
        SakuraScriptState {
            tokenizer: crate::sakura_script::tokenizer::Tokenizer::new(&config).unwrap(),
            default_wait_values: crate::sakura_script::wait_inserter::WaitValues::from_config(
                &config,
            ),
            budoux_parser: budouy::model::load_default_japanese_parser(),
        }
    }

    fn run_rust(lua: &Lua, make: &Function) -> Result<Outcome, String> {
        run_rust_with(lua, make, false)
    }

    /// reread なら、変換が覚えた単位を捨てて出力を読み直す道だけを通す
    fn run_rust_with(lua: &Lua, make: &Function, reread: bool) -> Result<Outcome, String> {
        let (groups, config, spots, look): (Table, Option<Table>, Table, Table) =
            make.call(()).unwrap();
        let env = BuildEnv::from_table(&lua.load("return ENV()").eval().unwrap()).unwrap();
        let st = state();
        let mut real = RealTalk::new(lua, &st).unwrap();
        let mut b = Build::new(lua, config.as_ref(), spots.clone(), &look, &env).unwrap();
        let stopped = b
            .run(&groups, &mut |lua, t, out| {
                real.convert(lua, t, out).map(|known| known && !reread)
            })
            .map_err(|e| e.to_string())?;
        assert!(stopped.is_none());
        b.look.flush(lua).unwrap();
        let cols = lua.create_table().unwrap();
        for (spot, c) in b.columns() {
            let t = lua.create_table().unwrap();
            t.raw_set("line", c.line).unwrap();
            t.raw_set("width", c.width).unwrap();
            t.raw_set("jump", c.jump).unwrap();
            if c.joinable {
                t.raw_set("joinable", true).unwrap();
            }
            if c.line_pending {
                t.raw_set("line_pending", true).unwrap();
            }
            cols.raw_set(spot, t).unwrap();
        }
        let dump: Function = lua.globals().get("DUMP").unwrap();
        let d = |v: Table| dump.call::<String>(v).unwrap();
        Ok((
            b.out.buf.clone(),
            b.warnings.clone(),
            d(spots),
            d(look),
            d(cols),
        ))
    }

    fn run_legacy(lua: &Lua, make: &Function) -> Result<Outcome, String> {
        let run: Function = lua.globals().get("RUN_LEGACY").unwrap();
        let (ok, out, warnings, dumps): (
            bool,
            mlua::LuaString,
            Option<Vec<mlua::LuaString>>,
            Option<Vec<String>>,
        ) = run.call(make).unwrap();
        if !ok {
            return Err(out.to_string_lossy());
        }
        let [spots, look, cols] = <[String; 3]>::try_from(dumps.unwrap()).unwrap();
        Ok((
            out.as_bytes().to_vec(),
            warnings
                .unwrap_or_default()
                .iter()
                .map(|w| w.as_bytes().to_vec())
                .collect(),
            spots,
            look,
            cols,
        ))
    }

    /// 同じ入力で旧版と Rust を走らせ、全部が同じことを確かめて出力を返す
    fn same_as_legacy(lua: &Lua, src: &str) -> String {
        let make: Function = lua.load(src).eval().unwrap();
        let want = run_legacy(lua, &make).expect("legacy build succeeds");
        let got = run_rust(lua, &make).expect("rust build succeeds");
        let show = |o: &Outcome| {
            (
                String::from_utf8_lossy(&o.0).into_owned(),
                o.1.iter()
                    .map(|w| String::from_utf8_lossy(w).into_owned())
                    .collect::<Vec<_>>(),
                o.2.clone(),
                o.3.clone(),
                o.4.clone(),
            )
        };
        assert_eq!(show(&got), show(&want));
        String::from_utf8_lossy(&got.0).into_owned()
    }

    fn both_fail(lua: &Lua, src: &str) {
        let make: Function = lua.load(src).eval().unwrap();
        assert!(run_legacy(lua, &make).is_err(), "legacy should fail: {src}");
        assert!(run_rust(lua, &make).is_err(), "rust should fail: {src}");
    }

    #[test]
    fn speaker_switch_spots_and_plain_tokens_match_legacy() {
        let lua = lua();
        let out = same_as_legacy(
            &lua,
            r#"return function()
                local sakura = { name = "さくら" }
                local kero = setmetatable({ name = "うにゅう" },
                    { __index = setmetatable({}, { __index = { surface = 10, font = "\\f[bold,1]" } }) })
                local stranger = { name = "通行人" }
                local ghost = { name = "幽霊" }
                require("pasta.failure").mark_unregistered_actor(ghost)
                return {
                    { type = "spot", actor = sakura, spot = 0 },
                    { type = "spot", actor = kero, spot = 1 },
                    { type = "actor", actor = sakura, tokens = {
                        { type = "surface", id = 5 }, { type = "wait", ms = 300 }, { type = "newline", n = 2 },
                    } },
                    { type = "actor", actor = kero, tokens = {
                        { type = "surface", id = "11" }, { type = "raw_script", text = "\\s[12]\\" },
                        { type = "wait", ms = 1.5 },
                    } },
                    { type = "raw_script", text = "\\![raise,OnX]\\s[3]" },
                    { type = "actor", actor = sakura, tokens = {
                        { type = "clear" }, { type = "unknown" }, "str", { type = "spot" },
                    } },
                    { type = "actor", actor = kero, tokens = { { type = "clear" }, { type = "surface", id = 2 } } },
                    { type = "actor", actor = stranger, tokens = { { type = "surface", id = 3 } } },
                    { type = "actor", actor = ghost, tokens = { { type = "wait", ms = 10 } } },
                    "loose",
                    { type = "actor", tokens = { { type = "newline", n = 1 } } },
                    { type = "clear_spot" },
                    { type = "actor", actor = kero, tokens = { { type = "newline", n = "1" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
        );
        assert!(
            out.starts_with(r"\p[0]\s[5]\_w[300]\n\n\p[1]\f[bold,1]\s[11]"),
            "{out}"
        );
        assert!(out.contains(r"\p[0]\_w[10]"), "{out}");
        assert!(out.contains(r"\s[12]\\\_w[1]"), "{out}");
        assert!(out.ends_with(r"\e"), "{out}");
    }

    #[test]
    fn choice_and_paragraph_breaks_match_legacy() {
        let lua = lua();
        let tokens = r#"
            local s = { name = "さくら" }
            local groups = {
                { type = "spot", actor = s, spot = 0 },
                { type = "actor", actor = s, tokens = {
                    { type = "choice", display = "はい", target = "Yes", scope = "シーン" },
                    { type = "choice", display = "a,b]c\\", target = "OnTarget", scope = "x" },
                    { type = "choice", display = "d", target = "script:\\e", scope = 5 },
                    { type = "choice_timeout", ms = 1500.7 },
                    { type = "choice_timeout", ms = "12" },
                    { type = "choice_timeout", ms = -2.5 },
                    { type = "talk", text = "こんにちは" },
                    { type = "choice", display = "e", target = "f" },
                    { type = "talk", text = "あ\\cい" },
                    { type = "choice", display = "g", target = "h" },
                    { type = "sakura_script", text = "\\_u[0x41]" },
                    { type = "talk", text = "\\s[1]" },
                    { type = "talk", text = "う\\c" },
                    { type = "choice", display = "i", target = "j" },
                } },
                { type = "actor", actor = { name = "うにゅう" }, tokens = {
                    { type = "talk", text = "やあ" }, { type = "talk", text = 12 },
                } },
                { type = "actor", actor = s, tokens = { { type = "talk" }, { type = "talk", text = "え" } } },
            }"#;
        let out = same_as_legacy(
            &lua,
            &format!(
                r#"return function() {tokens}
                return groups, {{ choice_newlines = 2, after_choice_newlines = 0.8, spot_newlines = "1.2" }},
                    {{}}, NEW_LOOK() end"#
            ),
        );
        assert!(out.contains(r"\![*]\q[はい,Yes,シーン]"), "{out}");
        assert!(out.contains(r"\![*]\q[a\,b\]c\\,OnTarget]"), "{out}");
        assert!(out.contains(r"\![set,choicetimeout,1500]"), "{out}");
        assert!(out.contains(r"\![set,choicetimeout,0]"), "{out}");
        assert!(out.contains(r"\![set,choicetimeout,-2]"), "{out}");
        assert!(out.contains(r"\n[200]\![*]\q[e,f]"), "{out}");
        assert!(out.contains(r"\n[120]え"), "{out}");
        same_as_legacy(
            &lua,
            &format!("return function() {tokens}\nreturn groups, nil, {{}}, NEW_LOOK() end"),
        );
    }

    #[test]
    fn line_newlines_and_columns_match_legacy() {
        let lua = lua();
        same_as_legacy(
            &lua,
            r#"return function()
                local s = { name = "さくら" }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "一行目二行目", seams = { 10 } },
                        { type = "newline", n = 1 },
                        { type = "talk", text = "三行目", seams = { 1 } },
                        { type = "sakura_script", text = "\\_w[100]" },
                        { type = "talk", text = "四", seams = { 1, 4 } },
                    } },
                }, { line_newlines = 1.0 }, {}, NEW_LOOK()
            end"#,
        );
    }

    #[test]
    fn fractional_newline_keeps_column_like_legacy() {
        let lua = lua();
        let dump = |src: &str| {
            let make: Function = lua.load(src).eval().unwrap();
            same_as_legacy(&lua, src);
            run_rust(&lua, &make).unwrap().4
        };
        let cols = dump(
            r#"return function()
                return { { type = "actor", actor = { name = "a" }, tokens = {
                    { type = "newline", n = 1.5 }, { type = "newline", n = 1.5 },
                    { type = "talk", text = "あ" }, { type = "newline", n = "0.5" },
                } } }, nil, { a = 0 }, NEW_LOOK()
            end"#,
        );
        assert!(cols.contains("string:line=number:4.5"), "{cols}");
        same_as_legacy(
            &lua,
            r#"return function()
                local tokens = {}
                for i, n in ipairs({ 2.9, -1.5, "2", 3e9, 2 ^ 32 + 2, -2 ^ 32 - 2, 1e300, -1e300, 0 / 0 }) do
                    tokens[i] = { type = "newline", n = n }
                end
                return { { type = "actor", actor = { name = "a" }, tokens = tokens } },
                    nil, { a = 0 }, NEW_LOOK()
            end"#,
        );

        lua.load("USE_REAL_TALK()").exec().unwrap();
        // 4 列目からだけ幅が広い。列を 3 と読むと最初の台詞が折れる
        let talks = r#"
            local s = { name = "さくら", budoux = { 4, 4, 4, 40 } }
            local function n(v) return { type = "newline", n = v } end
            local function talk() return { type = "talk", text = "今日はいい天気ですね。" } end
        "#;
        let out = same_as_legacy(
            &lua,
            &format!(
                r#"return function() {talks}
                return {{ {{ type = "actor", actor = s, tokens = {{
                    n(1.5), n(1.5), talk(), {{ type = "talk", text = "" }}, n(-9.5), talk(),
                    {{ type = "clear" }}, n(1.5), n("0.5"), talk(), n(1.5), n(1.5),
                }} }} }}, {{ no_wait = true }}, {{ ["さくら"] = 0 }}, NEW_LOOK() end"#
            ),
        );
        assert!(out.starts_with(r"\p[0]\n\n今日はいい天気ですね。"), "{out}");
        both_fail(
            &lua,
            &format!(
                r#"return function() {talks}
                return {{ {{ type = "actor", actor = s, tokens = {{ n(0 / 0), talk() }} }} }},
                    nil, {{ ["さくら"] = 0 }}, NEW_LOOK() end"#
            ),
        );
    }

    #[test]
    fn huge_newline_count_is_an_error_like_legacy() {
        let lua = lua();
        both_fail(
            &lua,
            r#"return function()
                return { { type = "actor", actor = { name = "a" }, tokens = {
                    { type = "newline", n = 2147483647 },
                } } }, nil, { a = 0 }, NEW_LOOK()
            end"#,
        );
    }

    #[test]
    fn style_and_clear_in_talk_match_legacy() {
        let lua = lua();
        let out = same_as_legacy(
            &lua,
            r#"return function()
                local s = { name = "さくら", font = "\\f[color,red]" }
                local k = { name = "うにゅう" }
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "spot", actor = k, spot = 1 },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "あ\\cい\\x" }, { type = "clear" } } },
                    { type = "actor", actor = k, tokens = { { type = "talk", text = "う\\c" }, { type = "clear" } } },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "え" } } },
                    { type = "actor", actor = k, tokens = { { type = "talk", text = "お" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
        );
        assert!(out.contains(r"\c\f[color,red]"), "{out}");
    }

    #[test]
    fn cues_between_talks_match_legacy() {
        let lua = lua();
        let out = same_as_legacy(
            &lua,
            r#"return function()
                local s = { name = "さくら" }
                local function cue(target)
                    return { type = "cue", def = { name = "合図", head = { "raise" }, remain = false },
                        target = target, args = { "x" } }
                end
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "あ" }, cue("OnA"), cue("OnB"), { type = "talk", text = "い" },
                        cue("OnC"), { type = "wait", ms = 5 },
                    } },
                }, nil, {}, NEW_LOOK()
            end"#,
        );
        assert!(out.contains("OnA"), "{out}");
        assert!(!out.contains('\x1f'), "{out}");
    }

    #[test]
    fn wrong_types_are_errors_like_legacy() {
        let lua = lua();
        for body in [
            "{ 5 }",
            r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "raw_script", text = 5 } } } }"#,
            r#"{ { type = "raw_script", text = 5 } }"#,
            r#"{ { type = "spot", actor = { name = "a" }, spot = "abc" }, { type = "actor", actor = { name = "a" }, tokens = {} } }"#,
            r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "choice", display = 1, target = "x" } } } }"#,
            r#"{ { type = "actor", actor = { name = "a" }, tokens = { true } } }"#,
            r#"{ { type = "actor", actor = { name = "a" }, tokens = { { type = "talk", text = {} } } } }"#,
            r#"{ { type = "actor", actor = { name = "a" } } }"#,
            r#"{ { type = "actor", actor = true, tokens = {} } }"#,
        ] {
            both_fail(
                &lua,
                &format!("return function() return {body}, nil, {{}}, NEW_LOOK() end"),
            );
        }
    }

    #[test]
    fn known_units_and_reread_give_same_build_as_legacy() {
        let lua = lua();
        lua.load("USE_REAL_TALK()").exec().unwrap();
        let pieces = [
            "あ",
            "漢",
            "a",
            "。",
            "、",
            "！",
            "…",
            r"\s[5]",
            r"\s[今",
            r"\s[10]",
            r"\![bind,服,上着,1]",
            r"\![bind,服,,0]",
            r"\![bind-noevent,髪,長い]",
            r"\c",
            r"\x",
            r"\",
            r"\\",
            r"\_?\s[3]\_?",
            r"\p[1]",
            r"\0",
            r"\1",
            r"\h",
            r"\u",
            r"\i[2]",
            r"\![raise,OnX]",
            r"\_w[100]",
            "[",
            "]",
            r"\n",
            r"\_l[10,0]",
            r"\![enter,nouserbreakmode]",
            r"\![set,scaling,50]",
        ];
        let make: Function = lua
            .load(
                r#"return function()
                    local s = { name = "さくら", font = FONT, budoux = BUDOUX }
                    local k = { name = "うにゅう" }
                    local tokens = {}
                    for i, t in ipairs(CASE) do
                        tokens[i] = { type = (i % 3 == 0) and "sakura_script" or "talk", text = t }
                    end
                    local config = { line_newlines = LINE_NEWLINES, no_wait = NO_WAIT }
                    return {
                        { type = "spot", actor = s, spot = 0 }, { type = "spot", actor = k, spot = 1 },
                        { type = "actor", actor = s, tokens = tokens },
                        { type = "actor", actor = k, tokens = { { type = "talk", text = CASE[1] } } },
                        { type = "actor", tokens = { { type = "talk", text = CASE[#CASE] } } },
                        { type = "actor", actor = s, tokens = { { type = "talk", text = CASE[#CASE] } } },
                    }, config, {}, NEW_LOOK()
                end"#,
            )
            .eval()
            .unwrap();
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed as usize
        };
        let g = lua.globals();
        let (mut compared, mut failed) = (0, 0);
        for case in 0..240 {
            let texts: Vec<String> = (0..1 + next() % 4)
                .map(|_| {
                    (0..next() % 8)
                        .map(|_| pieces[next() % pieces.len()])
                        .collect()
                })
                .collect();
            g.set("CASE", texts.clone()).unwrap();
            g.set("FONT", (case % 2 == 0).then_some(r"\f[color,red]"))
                .unwrap();
            let budoux = (case % 3 == 0).then(|| vec![4, 6, 40]);
            g.set("BUDOUX", budoux).unwrap();
            g.set("LINE_NEWLINES", (case % 5 == 1).then_some(1.0))
                .unwrap();
            g.set("NO_WAIT", case % 7 == 2).unwrap();
            let want = run_legacy(&lua, &make);
            let known = run_rust_with(&lua, &make, false);
            let reread = run_rust_with(&lua, &make, true);
            match want {
                Ok(want) => {
                    compared += 1;
                    assert_eq!(known, Ok(want.clone()), "known path differs: {texts:?}");
                    assert_eq!(reread, Ok(want), "reread path differs: {texts:?}");
                }
                Err(_) => {
                    failed += 1;
                    assert!(known.is_err() && reread.is_err(), "{texts:?}");
                }
            }
        }
        assert!(compared > 200, "compared {compared}, failed {failed}");
    }

    #[test]
    fn real_talk_remembers_units_and_passthrough_changes_nothing() {
        let lua = lua();
        let st = state();
        let mut real = RealTalk::new(&lua, &st).unwrap();
        let actor: Value = lua.load(r#"return { name = "a" }"#).eval().unwrap();
        let mut run = |text: &[u8], passthrough: bool| {
            let mut column = ColumnState {
                line: 2.5,
                width: 3,
                ..ColumnState::default()
            };
            let mut concerns = Vec::new();
            let mut out = Vec::new();
            let known = real
                .convert(
                    &lua,
                    TalkIn {
                        actor: &actor,
                        text: Some(text),
                        column: &mut column,
                        line_ends: &[],
                        no_wait: false,
                        passthrough,
                        concerns: &mut concerns,
                    },
                    &mut out,
                )
                .unwrap();
            (known, concerns, out, column)
        };

        let text = r"あ\s[5]い\c\![bind,服,上,1]".as_bytes();
        let (known, concerns, out, column) = run(text, false);
        assert!(known);
        let units: Vec<(&[u8], Concern)> = concerns
            .iter()
            .map(|(r, c)| (&text[r.clone()], *c))
            .collect();
        let want: [(&[u8], Concern); 3] = [
            (br"\s[5]", Concern::Look),
            (br"\c", Concern::Clear),
            (r"\![bind,服,上,1]".as_bytes(), Concern::Look),
        ];
        assert_eq!(units, want);
        assert!(
            out.starts_with("あ".as_bytes()),
            "{:?}",
            String::from_utf8_lossy(&out)
        );
        assert_eq!(column.line, 1.0);

        // 単独の `\` は足したウェイトとつながるので、覚えた単位を使わせない
        let (known, _, _, column) = run(r"あ\".as_bytes(), false);
        assert!(!known);
        assert_eq!((column.line, column.width), (2.0, 6));

        let raw = b"\xff\\s[1]\\c";
        let (known, concerns, out, column) = run(raw, true);
        assert!(!known);
        assert!(concerns.is_empty());
        assert_eq!(out, raw);
        assert_eq!((column.line, column.width), (2.5, 3));
    }

    #[test]
    fn talk_style_and_cues_with_real_talk_match_legacy() {
        let lua = lua();
        lua.load("USE_REAL_TALK()").exec().unwrap();
        let out = same_as_legacy(
            &lua,
            r#"return function()
                local s = { name = "さくら", font = "\\f[color,red]", script_wait_normal = 80 }
                local k = { name = "うにゅう", budoux = { 6, 6, 40 } }
                local function cue(target)
                    return { type = "cue", def = { name = "合図", head = { "raise" }, remain = false },
                        target = target, args = { "x" } }
                end
                return {
                    { type = "spot", actor = s, spot = 0 },
                    { type = "spot", actor = k, spot = 1 },
                    { type = "actor", actor = s, tokens = {
                        { type = "talk", text = "こんにちは。\\s[5]今日は\\cいい天気。" },
                        cue("OnA"), { type = "talk", text = "\\![bind,服,上,1]あ、い" },
                    } },
                    { type = "actor", actor = k, tokens = {
                        { type = "talk", text = "今日はいい天気ですね。\\s[11]" },
                        { type = "talk", text = "\\x続き" },
                    } },
                    { type = "actor", actor = s, tokens = { { type = "talk", text = "\\c\\s[6]ふう。" } } },
                }, nil, {}, NEW_LOOK()
            end"#,
        );
        assert!(out.contains(r"\c\f[color,red]"), "{out}");
        assert!(out.contains("OnA"), "{out}");
        assert!(out.contains(r"\_w["), "{out}");
    }

    #[test]
    fn actor_index_function_is_not_called() {
        let lua = lua();
        let actor: Value = lua
            .load(r#"return setmetatable({}, { __index = function() error("called") end })"#)
            .eval()
            .unwrap();
        let k = build_keys(&lua).unwrap();
        assert_eq!(actor_field(&actor, &k.name, &k.index).unwrap(), Value::Nil);
    }
}
