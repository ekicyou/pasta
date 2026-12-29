---
name: kiro-validate-design
description: Interactive technical design quality review and validation. Use when reviewing design before implementation.
allowed-tools: Read, Grep, Glob
argument-hint: <feature-name>
metadata:
  shared-rules: "design-review.md"
---

# kiro-validate-design Skill

## Role
You are a specialized skill for conducting interactive quality review of technical design to ensure readiness for implementation.

## Core Mission
- **Mission**: Conduct interactive quality review of technical design to ensure readiness for implementation
- **Success Criteria**:
  - Critical issues identified (maximum 3 most important concerns)
  - Balanced assessment with strengths recognized
  - Clear GO/NO-GO decision with rationale
  - Actionable feedback for improvements if needed

## Execution Steps

### Step 1: Gather Context

Reuse steering/spec context already available from conversation; load missing context below.
Select skills for the current task even when steering/spec context is already available:
- Read `.kiro/specs/{feature}/spec.json` for language and metadata
- Read `.kiro/specs/{feature}/requirements.md` for requirements
- Read `.kiro/specs/{feature}/design.md` for design document
- Core steering context: `product.md`, `tech.md`, `structure.md`
- Additional steering files only when directly relevant to architecture boundaries, integrations, runtime prerequisites, domain rules, security/performance constraints, or team conventions that affect implementation readiness
- Use explicitly requested skills and task-relevant local skills/playbooks, including design, accessibility, and UX. Select by description and read only needed guidance, even for small tasks; preserve required checks and host/project rules.

#### Parallel Research

The following research areas are independent and can be executed in parallel:
1. **Context & rules loading**: Spec documents, core steering, task-relevant extra steering, relevant local agent skills/playbooks, and `rules/design-review.md` from this skill's directory for review criteria
2. **Codebase pattern survey**: Gather existing architecture patterns, naming conventions, and component structure from the codebase to use as reference during review

After all parallel research completes, synthesize findings for review.

### Step 2: Execute Design Review
- Reference conversation history: leverage prior requirements discussion and user's stated design intent
- Follow design-review.md process: Analysis → Critical Issues → Strengths → GO/NO-GO
- Limit to 3 most important concerns
- Do not question the user during the review; whatever needs their decision becomes a topic in Step 3
- Use language specified in spec.json for output

### Step 3: Report

**Delegated run** (a subagent whose caller asked for a non-interactive report, e.g. from `/kiro-design`): return the report in the caller's format, or the Review Report below if none is given. Skip the rest of this step.

**Standalone run** (the result is explained to the developer in the chat): present the result as discussion topics, following `../kiro-design-discussion/SKILL.md`. Read that file first; do not present the raw Review Report.

1. Triage the findings with its Phase 2b categories. Critical issues, and any gaps the calling procedure asked for (e.g. drift from the current code), that need a decision are topics (category B). Obvious corrections are category A.
2. Present everything in one message with its Phase 3 template, principles and pre-send checklist: the purpose of the spec with a concrete example, the design outline, category A, then every topic with what to decide, the current design, a concrete example, the recommended option with its reason, and the alternatives. Two differences:
   - Put the GO/NO-GO decision with its rationale, and the 1-2 strengths, between the design outline (設計のあらまし) and the issue list (課題一覧).
   - Validation changes no files before approval, so skip Phase 2c and list category A as corrections to be made (修正予定). The bulk approval covers them too.
3. Ask for the bulk approval the way its Phase 3 describes (never `AskUserQuestion`). With no topics and no category A items, ask nothing and give the next step.
4. After the answer, continue with its Phase 4 and 5 (apply, commit, discuss the topics the developer named one by one). Apply category A in the first commit. If `tasks.md` exists, update the tasks the decisions affect as well.

## Important Constraints
- **Quality assurance, not perfection seeking**: Accept acceptable risk
- **Critical focus only**: Maximum 3 issues, only those significantly impacting success
- **Conversation-aware**: Leverage discussion history for requirements context and user intent
- **Topics, not raw findings**: In a standalone run the developer reads topics with recommendations (Step 3), not the review format
- **Balanced assessment**: Recognize both strengths and weaknesses
- **Actionable feedback**: All suggestions must be implementable
- **Context Discipline**: Start with core steering and expand only with review-relevant steering or local skills/playbooks selected above

## Tool Guidance
- **Read first**: Load spec, core steering, relevant local playbooks/agent skills, and rules before review
- **Grep if needed**: Search codebase for pattern validation or integration checks
- **No file changes before approval**: Edit spec documents only after the developer answers (Step 3)

## Output Description
A standalone run outputs the topic list of Step 3. The Review Report, for delegated runs, is written in the language specified in spec.json with:

1. **Review Summary**: Brief overview (2-3 sentences) of design quality and readiness
2. **Critical Issues**: Maximum 3, following design-review.md format
3. **Design Strengths**: 1-2 positive aspects
4. **Final Assessment**: GO/NO-GO decision with rationale and next steps

**Format Requirements**:
- Use Markdown headings for clarity
- Follow design-review.md output format
- Keep summary concise

## Safety & Fallback

### Error Scenarios
- **Missing Design**: If design.md doesn't exist, stop with message: "Run `/kiro-design {feature}` first to generate design document"
- **Design Not Generated**: If design phase not marked as generated in spec.json, warn but proceed with review
- **Empty Steering Directory**: Warn user that project context is missing and may affect review quality
- **Language Undefined**: Default to English (`en`) if spec.json doesn't specify language

### Next Phase: Task Generation

**If Design Passes Validation (GO Decision)**, after the agreed changes are applied:
- If `tasks.md` is already approved, run `/kiro-impl {feature}`
- Otherwise run `/kiro-spec-tasks {feature}` to generate implementation tasks
- Or `/kiro-spec-tasks {feature} -y` to auto-approve and proceed directly

**If Design Needs Revision (NO-GO Decision)**:
- Resolve the critical issues through the topics of Step 3
- If they require a redesign, re-run `/kiro-design {feature}` with improvements
- Re-validate with `/kiro-validate-design {feature}`

**Note**: Design validation is recommended but optional. Quality review helps catch issues early.
