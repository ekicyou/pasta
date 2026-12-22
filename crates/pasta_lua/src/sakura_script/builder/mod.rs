//! さくらスクリプトの組み立て: まとめたトークン列を読み、文字列を組み、スポットの表と見た目の記録を書き換える。
//!
//! 表はトークン・設定・殻が集めた値を `raw_get` で読む。アクターだけは `__index` が表のときにたどる。

mod convert;
mod emit;
mod spots;
mod values;

use super::actor_style::StyleState;
use super::appearance::{self, LookMirror, look_keys};
use super::builder_text::{self as bt, ColumnState, Joined, LineToken, Out, TextPiece, TokenKind};
use super::cue_render::{CueEnv, Rendered};
use super::tag::{Concern, type_error};
use super::talk::ActorTalk;
use super::value::truthy;
use super::wait_inserter::LineEnd;
use super::{BuildKeys, SakuraScriptState, build_keys};
use convert::{Convert, RealTalk};
use emit::Emit;
use mlua::{Lua, LuaString, Table, Value};
use spots::{ActorInfo, SpotState, Tail};
use std::ops::Range;
use std::rc::Rc;
use values::{Inner, Kind, ratio, seams_of, string_of, table_or_none, text_of};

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

/// 組み立てをまたいで使い回す入れ物。中身は組み立ての終わりに空にして戻す
#[derive(Default)]
pub(crate) struct BuildBufs {
    out: Vec<u8>,
    text: Vec<u8>,
    conv: Vec<u8>,
    concerns: Vec<(Range<usize>, Concern)>,
    spots: Vec<SpotState>,
    actors: Vec<(Table, Rc<ActorInfo>)>,
    talk_actors: Vec<(Table, Rc<ActorTalk>)>,
    ends: Vec<LineEnd>,
    talk_buf: String,
}

/// 組み立て 1 回の状態
pub(crate) struct Build<'a> {
    lua: &'a Lua,
    env: &'a BuildEnv,
    k: Rc<BuildKeys>,
    spots_tab: Table,
    look_tab: Table,
    look: LookMirror,
    /// 作者の描画の関数を呼んだ後、台詞の変換に覚えたアクターの設定を捨てさせる
    forget_talk: bool,
    style: StyleState,
    spot_newlines: Value,
    choice_newlines: Value,
    after_choice_newlines: Value,
    line_newlines: Value,
    no_wait: bool,
    columns_out: Value,
    config_cue: Value,
    cue_ctx: Option<Table>,
    last_actor: Value,
    last_spot: Value,
    pending_break: bool,
    spots: Vec<SpotState>,
    actors: Vec<(Table, Rc<ActorInfo>)>,
    /// cue を見た（Lua は `ctx.cue_seen = true` を書く）
    cue_seen: bool,
    /// cue と割り当てでないトークンを見た（Lua は `ctx.cue_only = false` を書く）
    not_cue_only: bool,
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
        bufs: &mut BuildBufs,
    ) -> mlua::Result<Self> {
        let k = build_keys(lua)?;
        let get = |key: &LuaString| match config {
            Some(c) => c.raw_get::<Value>(key),
            None => Ok(Value::Nil),
        };
        let mut out = Out::default();
        out.buf = std::mem::take(&mut bufs.out);
        Ok(Self {
            lua,
            env,
            spots_tab: spots,
            look_tab: appearance.clone(),
            look: LookMirror::open(appearance, &look_keys(lua)?),
            forget_talk: false,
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
            spots: std::mem::take(&mut bufs.spots),
            actors: std::mem::take(&mut bufs.actors),
            cue_seen: false,
            not_cue_only: false,
            warnings: Vec::new(),
            out,
            text_buf: std::mem::take(&mut bufs.text),
            conv_buf: std::mem::take(&mut bufs.conv),
            concerns: std::mem::take(&mut bufs.concerns),
            k,
        })
    }

    /// 入れ物を空にして戻す
    pub(crate) fn release(mut self, bufs: &mut BuildBufs) {
        self.out.buf.clear();
        self.text_buf.clear();
        self.conv_buf.clear();
        self.concerns.clear();
        self.spots.clear();
        self.actors.clear();
        bufs.out = self.out.buf;
        bufs.text = self.text_buf;
        bufs.conv = self.conv_buf;
        bufs.concerns = self.concerns;
        bufs.spots = self.spots;
        bufs.actors = self.actors;
    }

    /// 組み立ての終わりの書き戻し。エラーで終わっても見た目の記録と cue の文脈は書き、列の状態は成功のときだけ書く
    pub(crate) fn finish(&mut self, r: mlua::Result<Option<Value>>) -> mlua::Result<Option<Value>> {
        match r {
            Ok(stopped) => {
                self.write_back()?;
                if stopped.is_none() {
                    self.export_columns()?;
                }
                Ok(stopped)
            }
            Err(e) => {
                // 元のエラーを返す。書き戻しのエラーはそれより後に起きた物なので捨てる
                let _ = self.write_back();
                Err(e)
            }
        }
    }

    /// 見た目の記録の写しと、cue の文脈の印を表へ書く（Lua の版は印をその場で書く）
    fn write_back(&mut self) -> mlua::Result<()> {
        self.look.flush(self.lua)?;
        match &self.config_cue {
            Value::Table(ctx) => {
                if self.cue_seen {
                    ctx.raw_set("cue_seen", true)?;
                }
                if self.not_cue_only {
                    ctx.raw_set("cue_only", false)?;
                }
            }
            v if truthy(v) && (self.cue_seen || self.not_cue_only) => {
                return Err(type_error("index", v));
            }
            _ => {}
        }
        Ok(())
    }

    /// `export_columns`: 終わりの列の状態を `config.columns_out` に書く
    fn export_columns(&self) -> mlua::Result<()> {
        let out = match &self.columns_out {
            Value::Table(t) => t,
            v if !truthy(v) || self.columns().next().is_none() => return Ok(()),
            v => return Err(type_error("index", v)),
        };
        for (spot, c) in self.columns() {
            let t = self.lua.create_table()?;
            t.raw_set("line", c.line)?;
            t.raw_set("width", c.width)?;
            t.raw_set("jump", c.jump)?;
            if c.joinable {
                t.raw_set("joinable", true)?;
            }
            if c.line_pending {
                t.raw_set("line_pending", true)?;
            }
            out.raw_set(spot, t)?;
        }
        Ok(())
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

    fn actor_group(&mut self, t: &Table, convert: &mut Convert) -> mlua::Result<Option<Value>> {
        let actor: Value = t.raw_get(&self.k.actor)?;
        let tokens = match t.raw_get::<Value>(&self.k.tokens)? {
            Value::Table(x) => x,
            v => return Err(type_error("iterate over", &v)),
        };
        let inners = self.read_inners(&tokens)?;

        if truthy(&actor) && self.last_actor != actor {
            let spot = self.switch(&actor, &tokens, &inners)?;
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
            let (kind, inner, first) = match j {
                Joined::Token(i) => (inners[*i].kind, Some(&inners[*i]), &inners[*i]),
                Joined::Talk { first, .. } => (Kind::Talk, None, &inners[*first]),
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
                starts_with_link: kind == Kind::Talk
                    && line.text.is_some_and(|s| s.starts_with(br"\_a["))
                    && match &first.t {
                        Some(t) => t.contains_key("links")?,
                        None => false,
                    },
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
}

/// `_internal.build`: (groups, config, actor_spots, appearance, env) -> (script|nil, warnings|nil, error|nil)
fn build(
    lua: &Lua,
    state: &SakuraScriptState,
    (groups, config, spots, appearance, env): (Table, Value, Value, Value, Table),
) -> mlua::Result<(Value, Value, Value)> {
    let config = match config {
        // 文字列の添字は nil なので、設定の無いのと同じ
        Value::String(_) => None,
        v => table_or_none(v)?,
    };
    let spots = match table_or_none(spots)? {
        Some(t) => t,
        None => lua.create_table()?,
    };
    let appearance = match table_or_none(appearance)? {
        Some(t) => t,
        None => appearance::new_state(lua)?,
    };
    let env = BuildEnv::from_table(&env)?;

    let mut bufs = std::mem::take(&mut *state.build_bufs.borrow_mut());
    let mut real = RealTalk::new(lua, state, &mut bufs)?;
    let mut b = Build::new(lua, config.as_ref(), spots, &appearance, &env, &mut bufs)?;
    let r = b.run(&groups, &mut |lua, t, out| real.convert(lua, t, out));
    let r = b.finish(r).and_then(|stopped| {
        let warnings = if b.warnings.is_empty() {
            Value::Nil
        } else {
            let t = lua.create_table_with_capacity(b.warnings.len(), 0)?;
            for w in &b.warnings {
                t.raw_push(lua.create_string(w)?)?;
            }
            Value::Table(t)
        };
        Ok(match stopped {
            None => (
                Value::String(lua.create_string(&b.out.buf)?),
                warnings,
                Value::Nil,
            ),
            Some(e) => (
                Value::Nil,
                warnings,
                Value::Table(lua.create_sequence_from([e])?),
            ),
        })
    });
    b.release(&mut bufs);
    real.release(&mut bufs);
    *state.build_bufs.borrow_mut() = bufs;
    r
}

/// まとめた並びのまとまりの中のトークンを順に渡す。`f` が真を返したらやめる
fn each_inner(
    lua: &Lua,
    groups: &Table,
    mut f: impl FnMut(&Table, Kind) -> mlua::Result<bool>,
) -> mlua::Result<()> {
    let k = build_keys(lua)?;
    for i in 1.. {
        let t = match groups.raw_get::<Value>(i)? {
            Value::Nil => break,
            Value::Table(t) => t,
            Value::String(_) => continue,
            v => return Err(type_error("index", &v)),
        };
        if Kind::of(&t.raw_get(&k.ty)?) != Kind::Actor {
            continue;
        }
        let Some(tokens) = table_or_none(t.raw_get(&k.tokens)?)? else {
            continue;
        };
        for j in 1.. {
            let inner = match tokens.raw_get::<Value>(j)? {
                Value::Nil => break,
                Value::Table(x) => x,
                Value::String(_) => continue,
                v => return Err(type_error("index", &v)),
            };
            if f(&inner, Kind::of(&inner.raw_get(&k.ty)?))? {
                return Ok(());
            }
        }
    }
    Ok(())
}

/// `BUILDER.speaks`: 字のある台詞か選択肢があるか
fn speaks(lua: &Lua, groups: &Table) -> mlua::Result<bool> {
    let k = build_keys(lua)?;
    let mut found = false;
    each_inner(lua, groups, |inner, kind| {
        found = match kind {
            Kind::Choice => true,
            Kind::Talk => match inner.raw_get(&k.text)? {
                Value::Nil => false,
                Value::String(s) => bt::has_text(&s.as_bytes()),
                // tostring した数や `table: 0x…` には必ず字がある
                _ => true,
            },
            _ => false,
        };
        Ok(found)
    })?;
    Ok(found)
}

/// `BUILDER.last_choice_timeout`: 最後の choice_timeout のトークン。選択肢が無ければ nil
fn last_choice_timeout(lua: &Lua, groups: &Table) -> mlua::Result<Option<Table>> {
    let (mut has_choice, mut last) = (false, None);
    each_inner(lua, groups, |inner, kind| {
        match kind {
            Kind::Choice => has_choice = true,
            Kind::ChoiceTimeout => last = Some(inner.clone()),
            _ => {}
        }
        Ok(false)
    })?;
    Ok(last.filter(|_| has_choice))
}

/// `_internal.build`・`speaks`・`last_choice_timeout` を登録する
pub(super) fn register_internal(
    lua: &Lua,
    internal: &Table,
    state: &Rc<SakuraScriptState>,
) -> mlua::Result<()> {
    let st = Rc::clone(state);
    internal.set(
        "build",
        lua.create_function(move |lua, args| build(lua, &st, args))?,
    )?;
    internal.set(
        "speaks",
        lua.create_function(|lua, groups: Table| speaks(lua, &groups))?,
    )?;
    internal.set(
        "last_choice_timeout",
        lua.create_function(|lua, groups: Table| last_choice_timeout(lua, &groups))?,
    )?;
    Ok(())
}

#[cfg(test)]
#[path = "builder_tests.rs"]
mod tests;
