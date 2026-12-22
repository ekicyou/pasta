//! トークンの文字の書き出し。

use super::super::actor_style::{self, StyleStore};
use super::super::appearance::{LookMirror, look_keys};
use super::super::builder_text::{self as bt, CUE_SLOT_HEAD, LineEndMark, LineToken, TextPiece};
use super::super::cue_render::{self, Rendered};
use super::super::link;
use super::super::tag::{Concern, format_d, lua_tostring, tag_at, type_error};
use super::super::value::truthy;
use super::Build;
use super::convert::{Convert, TalkIn};
use super::values::{Inner, Kind, number, string_of};
use mlua::{LuaString, Table, Value};
use std::ops::Range;
use std::rc::Rc;

fn head2(b: &[u8]) -> &[u8] {
    &b[..b.len().min(2)]
}

/// LuaJIT が文字列に許す長さの上限
const LUA_MAX_STR: u64 = 0x7fff_ff00;

/// `string.rep("\\n", n)` と同じ。回数は LuaJIT と同じ `(int32_t)n` で 32 ビットの整数へ切り捨てる
fn newlines(n: f64) -> mlua::Result<Vec<u8>> {
    // x86・x64 の変換は NaN と範囲の外を i32::MIN（0 回）にし、ほかの CPU は Rust の `as` と同じに飽和させる
    let x86 = cfg!(any(target_arch = "x86", target_arch = "x86_64"));
    let count = if x86 && !(n > -2147483649.0 && n < 2147483648.0) {
        0
    } else {
        (n as i32).max(0) as u64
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

impl<'a> Build<'a> {
    /// 区切りを出して 1 列進める（空のタグは出さず、列も動かさない）
    pub(super) fn put_break(&mut self, si: usize, tag: &str) {
        if tag.is_empty() {
            return;
        }
        self.out.put(tag.as_bytes());
        bt::next_column(self.column(si), 1.0);
    }

    pub(super) fn render_cue(&mut self, token: &Table) -> mlua::Result<Rendered> {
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
        // 作者の関数は表を読み書きできるので、呼ぶ前に写しを書き、呼んだ後は読み直す
        let known = match token.raw_get::<Value>(&self.k.def)? {
            Value::Table(def) => def.raw_get(&self.k.known)?,
            _ => Value::Nil,
        };
        if cue_render::author_of(&self.env.cue, &known)?.is_some() {
            self.write_back()?;
        }
        let spots = Value::Table(self.spots_tab.clone());
        let mut called_author = false;
        let r = cue_render::render(
            self.lua,
            &self.env.cue,
            &ctx,
            token,
            &spots,
            &self.last_spot,
            &mut self.warnings,
            &mut called_author,
        );
        if called_author {
            self.look = LookMirror::open(&self.look_tab, &look_keys(self.lua)?);
            self.actors.clear();
            self.forget_talk = true;
        }
        r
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
                    && link::takes_scope(&target)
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
    pub(super) fn emit(&mut self, e: &Emit, convert: &mut Convert) -> mlua::Result<Option<Value>> {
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
                forget_actors: std::mem::take(&mut self.forget_talk),
            },
            &mut conv,
        )?;
        *self.column(e.si) = column;
        // 頭が作者の書いた物かは、装いを差し込む前の出力で決める
        let by_author = !e.starts_with_link && head2(&conv) == head2(piece.text.unwrap_or(b"nil"));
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
    pub(super) fn observe(&mut self, speaker: &Value, spot: &Value, s: &[u8]) -> mlua::Result<()> {
        if !s.contains(&b'\\') {
            return Ok(());
        }
        let (has_actor, name) = self.speaker_name(speaker)?;
        self.look.observe_text(self.lua, has_actor, &name, spot, s)
    }
}

/// 出力するトークン 1 つと、それを読むのに要る物
pub(super) struct Emit<'e> {
    pub(super) actor: &'e Value,
    pub(super) si: usize,
    pub(super) kind: Kind,
    pub(super) inner: Option<&'e Inner>,
    pub(super) line: &'e LineToken<'e>,
    /// つないだ台詞のト書き（まとまりの中の添字。置き場の順）
    pub(super) cues: &'e [usize],
    pub(super) inners: &'e [Inner],
    pub(super) ends: &'e [LineEndMark],
    /// リンクの字（pasta が作る）で始まる台詞か
    pub(super) starts_with_link: bool,
}
