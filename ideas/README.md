# Ideas

**Ideas live in GitHub issues of type _Idea_**:
[open ideas](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues?q=is%3Aissue+is%3Aopen+type%3AIdea).
This folder only keeps `done/`, the ideas implemented before the move
(29 Nov 2026), each with its `## Outcome`. Don't add files here.

To add an idea, open an issue with the **Idea** form
([new idea](https://github.com/Earlyflash/TheWeightOfOfficeGame/issues/new?template=idea.yml)) or the GitHub MCP tools
(`issue_write` with `type: Idea` and `issue_fields`).

## Issue fields

| Field | Values | Used for |
|---|---|---|
| Priority | Urgent, High, Medium, Low | Build order (Urgent first) |
| Effort | Low, Medium, High | Size; anything High should be split |
| Area | free text: `sim`, `ui`, `content`, `balance` | Two builds never run in the same Area at once |
| Overnight-Safe | Yes, No | Unattended builds only take Yes |
| Stage | Todo, In progress, In review, In test | Progress, if the field exists (builds can't set the built-in Status). Without it, the `in-progress` label marks a claimed idea. `In test` (and the `in-test` label) means merged into `next`, not yet in `main` |

Read field values from the API (`issue_field_values` in REST, or
`issue_read` in the MCP tools) rather than hard-coding them: fields may be
added. The old P0..P3 map to Urgent, High, Medium, Low.

## Body

```markdown
Depends on: #12, #34        <- optional; issues that must be closed first

## Why
What problem this solves or what experience it adds (cite signals, e.g.
"greedy bot picks drought option 1 100% of the time").

## What
Concrete changes: dilemma ids, effects, flags, schema additions.

## Files
What it touches and which other ideas it overlaps.

## Done when
Checkable acceptance criteria, e.g. "drought no longer in dominant_options",
"polsim validate has no new warnings", "check.sh passes".
```

Dependencies: the `Depends on:` line is the source of truth (the Idea
form's `### Depends on` heading, with the issues on the line below it,
counts the same). Native "blocked
by" relationships are welcome as well
(`scripts/auto/sync-dependencies.sh` adds them from the lines, needs `gh`).

Ideas migrated from `ideas/proposed/` start with a line like
`> Idea 0055 · P0 · mechanic · size M · source: playtest` and end with an
`<!-- idea-id: 0055 -->` marker, so the old numbers stay searchable.

## Which idea gets built next

An open Idea issue is eligible when: it isn't claimed (Stage is empty or
Todo, no `in-progress` or `in-test` label, built-in Status not yet in
progress or done), every issue on its `Depends on:` line is closed or in
test, no open PR closes or links
it, and no open PR works in the same Area. Unattended builds also need
Overnight-Safe = Yes. The highest Priority wins, then the lowest issue number
(the migrated ideas were created in the old backlog order).
`scripts/auto/next-idea.sh --all` prints the queue.

## Working on an idea

1. **Pick it up:** set Stage to *In progress* (or add the `in-progress`
   label) and comment with the branch name (`Working on this in feat/<slug>`).
2. **Open the PR:** its body says `Closes #N` (required; CI fails a `feat:`
   or `fix:` PR without one) and has an `## Outcome` section. Set Stage to
   *In review*. A partly built idea (one step of several) says `Part of #N`
   instead, and a comment on the issue says which step it delivers.
3. **Merge:** build PRs merge into `next` by themselves once CI is green.
   A workflow then marks the issue *in test* (the `in-test` label, and Stage
   *In test*) and removes `in-progress`; another closes it when Paul's batch
   PR carries it into `main` (CONTRIBUTING.md, "Batching through next"). A PR straight into `main` closes it the usual way. If the work is abandoned or the PR is
   closed without merging, set Stage back to *Todo* (or remove the label);
   the morning tidy-up does this too. After a `Part of #N` step merges,
   Stage goes back to *Todo* so the next step can be picked.
