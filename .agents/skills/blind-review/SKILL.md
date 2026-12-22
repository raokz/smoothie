---
name: blind-review
description: Review the code changes made in this session (or a given commit, range or path) with fresh subagents that see only the code, then judge their findings and fix the accepted ones. Use when the user asks for a blind-review, a second opinion on the changes, or an unbiased review of them.
argument-hint: "[commit, range or paths; default: what this session changed]"
disable-model-invocation: true
---

# Blind review

Independent reviewers look at the code without knowing why it was written that way. You know why,
so you judge what they find. Neither half works alone: don't argue your case to them, and don't
take their word without checking.

## 1. Define the scope

What to review: `$ARGUMENTS`. If that is empty, review what this session changed. If this session
changed nothing, ask what to review; a dirty tree here is usually someone else's work.

Other sessions edit this tree too, so a plain `git diff` mixes their work with yours.

- List your files, then look through their diff for hunks you didn't write and leave those out.
- Write the diff to one patch file per slice in the scratchpad:
  - uncommitted: `git diff HEAD -- PATHS`
  - in a slot: `git -C "$TREE" diff -- PATHS`
  - committed: `git diff BASE TIP -- PATHS`, never `git show` or `git log -p`, which print the
    commit message
  - new untracked files don't appear in `git diff`: add each with
    `git diff --no-index /dev/null FILE`
- Leave `.md` files out of the patches. They explain your reasoning. You check them in step 4.
- Write one neutral sentence for what the whole change is meant to do, and one per slice if you
  split. State the goal only: no design rationale, no rejected alternatives, no reason it's right.

## 2. Decide how to split

- **Small or focused** (about one feature, up to roughly 1,000 changed lines or 8 files): one
  reviewer. Don't split what one reviewer can handle well.
- **Larger**: 2-5 slices along natural boundaries (a module, a feature, core / UI / root helpers /
  plugin), not by file count. Keep code with its tests, and an interface with its
  implementations. Keep each slice within the size above, so a reviewer has room to read around it.
- **When you split**, add one cross-cutting reviewer. It gets the full file list, all the patches
  and the overall goal, and looks only at how the slices fit together.
- If five slices can't hold it, review it in rounds, and say so in the report.

## 3. Brief the reviewers

Spawn fresh `general-purpose` agents with `model: "opus"`, all in one message so they run in
parallel. Never use a fork: it carries your reasoning with it.

Fill in this brief and add nothing that defends the change. You may add measured facts (a
benchmark number, a documented limit of an API) when a reviewer would otherwise have to guess.
Give them as data, without the conclusion you drew.

```
Review a code change. You have no background on it on purpose: judge it from the code alone.

Goal of the change: <one sentence>
Your slice: <patch file path(s)> (<files>)
Code to read around it: <tree path>

Rules
- Don't open any .md file, notes, plans or memory files, and don't read commit messages or PR
  descriptions (no git log, git show or git blame).
- Change nothing in the tree: no edits, no git state.
- You may run tests and small probes that need no compiling, to prove or rule out a finding.
  Write only to a temp folder of your own. Don't build (no cargo, cmake, make or ninja, so no
  cargo test), and run nothing that needs root, another machine, the live desktop or a password
  prompt. If only a build or compiled test would settle a finding, ask for it: end your report
  with "Build requests", each with the exact command, any test code it needs, the finding it
  settles, and which result would prove or disprove it. You'll be sent the output to finish from.
- The tree also holds unrelated unfinished work by others. Review only what is in the patch.
- Read any source outside the patch that you need: callers, related modules, existing helpers.
  Report only problems this change causes or contains, including ones it causes elsewhere.

Judge
a. Correctness: does it do what the goal says, including edge cases, error paths, races and
   cleanup?
b. Right level: is the logic in the layer that should own it, or does it patch a symptom (a
   workaround, special case, flag, retry or sleep hiding a root cause)? Does it use its libraries
   the way they are meant to be used? Would a maintainer see a deliberate design or a hack?
c. Architecture: responsibilities, boundaries, coupling, consistency with patterns already here.
d. Duplication: repeated logic, near-copies of helpers anywhere in the codebase, one fact written
   in two places. Search for existing helpers before saying there are none.
e. Quality: naming, readability, error handling, idiomatic code, dead code, tests for the new
   behaviour.
f. Cost: polling or work while idle, blocking a UI or event loop, unbounded memory, doing
   everything before showing anything.

For each finding: file:line, category (a-f), severity (blocking / should-fix / nit), a concrete
scenario that shows the problem, and a suggested fix. Say how sure you are and what you checked.
No style preferences without a reason. Finding nothing is a valid result.

End with what you checked and found sound, and anything you couldn't judge.
```

For the cross-cutting reviewer, replace the "Judge" list with: duplication across slices,
inconsistent patterns or names between them, responsibilities leaking across boundaries, both
sides of each contract agreeing (messages, file formats, paths, units), and whether the design
holds together as a whole. It need not review every line.

## 4. Judge the findings

While the reviewers run, run the compiled tests for what changed, if they haven't run since the
last edit (in the background, in a slot where the build rules call for one). Also check what the
reviewers can't see:

- the change against the rules for its area: the root `AGENTS.md`, the nearest `AGENTS.md` and
  `*-RULES.md`, and `docs/PRIVILEGE-RULES.md` for anything touching root
- the `CONTEXT.md`, README and glossary text it makes wrong or out of date

Add what you find to the same list. Then, once every report is in:

- Merge and deduplicate. Where reviewers disagree or their fixes conflict, settle it in the code.
- Open the code for every finding. Don't accept on trust, and don't dismiss to defend your choice.
- Collect the reviewers' build requests and run them as one batch, in one slot, in the background.
  Skip one only if the code already settles it or it breaks a repo rule. Test code a reviewer
  supplied goes in the slot, never the shared tree. Send each reviewer its output with
  `SendMessage`, so it finishes with its context intact: output only, not your reading of it.
  One round of requests per reviewer; after that, settle what's left yourself.
- Mark each Accepted, Partly accepted or Rejected, with a one-line reason. Valid grounds for
  rejecting: the code shows it's wrong, a rule or `CONTEXT.md` requires it this way, or the user
  already decided it. "I intended that" is not one.
- Don't ask the user again about something they settled, unless the finding brings a fact they
  didn't have.
- For each rejection, ask whether the code misled a careful reader. If so, make it clearer through
  names or structure. If the reason lies outside the code, it goes in `CONTEXT.md`.
- If several findings point at the same spot, suspect the design, not the lines. Fix that instead
  of patching each one.

## 5. Fix

- Copy the files you are about to change to the scratchpad first, so the fixes can be diffed alone.
- Fix accepted blocking and should-fix findings, and nits only when trivial. Touch only your own
  changes; report a problem in someone else's work, don't fix it.
- If a fix would change behaviour the user chose, or grow well past the change itself, leave it
  for them to decide.
- Run the checks for what you touched, once for the whole batch, in the background and in a slot
  where the build rules call for one. Anything that compiles is yours to run, not a subagent's.
- If the fixes were substantial, send only the fix diff to one fresh reviewer with the same brief.
  Fixes to code that runs as root, or that deletes, moves or overwrites people's files, always
  count as substantial. Stop after that round; anything still open goes in the report.
- Don't commit unless the user asked.

## 6. Report

Keep it short:

1. The result in a sentence: sound as it was, sound after fixes, or not ready.
2. How you split it and why, in one line.
3. A table, most severe first: finding (with file:line), severity, verdict, reason. Put your own
   findings in it, marked as yours. Sum up rejected nits in one line.
4. What you changed, and which checks ran with their results. Say so if one didn't run.
5. What is left for the user to decide, each with your recommendation.
