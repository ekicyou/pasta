//! 台詞の変換の受け渡しと、組み立てが使う本物の変換。

use super::super::builder_text::{ColumnState, LineEndMark};
use super::super::tag::Concern;
use super::super::talk::{self, ActorTalk, TalkOptions};
use super::super::wait_inserter::LineEnd;
use super::super::{BuildKeys, SakuraScriptState, build_keys};
use super::BuildBufs;
use super::values::actor_field;
use mlua::{Lua, Table, Value};
use std::ops::Range;
use std::rc::Rc;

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
    /// 作者の描画の関数がアクターの欄を書き換えたかもしれないので、覚えた設定を捨てる
    pub forget_actors: bool,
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
    pub(crate) fn new(
        lua: &Lua,
        state: &'s SakuraScriptState,
        bufs: &mut BuildBufs,
    ) -> mlua::Result<Self> {
        Ok(Self {
            state,
            k: build_keys(lua)?,
            actors: std::mem::take(&mut bufs.talk_actors),
            plain: None,
            ends: std::mem::take(&mut bufs.ends),
            buf: std::mem::take(&mut bufs.talk_buf),
        })
    }

    /// 入れ物を空にして戻す
    pub(crate) fn release(mut self, bufs: &mut BuildBufs) {
        self.actors.clear();
        self.ends.clear();
        self.buf.clear();
        bufs.talk_actors = self.actors;
        bufs.ends = self.ends;
        bufs.talk_buf = self.buf;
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
        if t.forget_actors {
            self.actors.clear();
        }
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
