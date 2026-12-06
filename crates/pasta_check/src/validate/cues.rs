//! ト書き（`！` 行）の名前と字面の引数を、pasta.dll の実行時の決まりと照らす段。

use pasta_core::{CueAliasTable, KNOWN_CUES, LiteralArg, check_literal};
use pasta_dsl::PastaFile;
use pasta_dsl::parser::{CueArgToken, CueCommandNode, FileItem, LocalSceneItem};

use super::{FileText, Finding, FindingKind, col_after_indent, msg};

/// `cue_aliases` が None（別名表が分からない）なら名前の注意を出さない
pub(crate) fn check(
    parsed: &[(String, PastaFile)],
    texts: &[(String, FileText)],
    cue_aliases: Option<&CueAliasTable>,
) -> Vec<Finding> {
    let mut findings = Vec::new();
    for (path, file) in parsed {
        let cues = file
            .items
            .iter()
            .filter_map(|item| match item {
                FileItem::GlobalSceneScope(scene) => Some(scene),
                _ => None,
            })
            .flat_map(|scene| &scene.local_scenes)
            .flat_map(|local| &local.items)
            .filter_map(|item| match item {
                LocalSceneItem::CueCommand(cmd) if cmd.command != "select" => Some(cmd),
                _ => None,
            });
        for cmd in cues {
            let message = match KNOWN_CUES.iter().find(|c| c.name == cmd.command) {
                Some(known) => literal_args(cmd)
                    .and_then(|args| check_literal(known, cmd.scope.is_some(), &args))
                    .map(|e| (FindingKind::CueBadArgs, msg::cue_bad_args(&e))),
                None => cue_aliases
                    .filter(|t| !t.contains(&cmd.command) && !cmd.command.is_ascii())
                    .map(|_| {
                        (
                            FindingKind::CueUnknownName,
                            msg::cue_unknown_name(&cmd.command),
                        )
                    }),
            };
            if let Some((kind, message)) = message {
                findings.push(Finding::new(
                    kind,
                    path,
                    Some(cmd.span.start_line as u32),
                    Some(col_after_indent(texts, path, cmd.span) as u32),
                    message,
                ));
            }
        }
    }
    findings
}

/// 変数か `＠名前` を含むなら None（値が実行時まで分からない）
fn literal_args(cmd: &CueCommandNode) -> Option<Vec<LiteralArg>> {
    cmd.args
        .iter()
        .map(|arg| match arg {
            CueArgToken::Ident(s) | CueArgToken::StringLiteral(s) => {
                Some(LiteralArg::Str(s.clone()))
            }
            CueArgToken::Integer(n) => Some(LiteralArg::Num(*n as f64)),
            CueArgToken::Float(f) => Some(LiteralArg::Num(*f)),
            CueArgToken::AtRef(_) | CueArgToken::Var { .. } => None,
        })
        .collect()
}
