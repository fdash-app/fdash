# Handover: texts up to 2 MiB can be edited (step 8b of editors-plan.md)

Paused 2026-12-30. Branch `feat/large-edit`. The last commit is work in progress: never merge it as it is.

## Done

- Step 1, commit 7c17150f6, `pnpm check` passed: an input is told as what went and came, not as the whole text.
- Owner's phone trial of the trial page passed (Android, Chrome 159, 2 MiB, 49,285 to 74,154 lines); key to drawn letter,
  median/p95 in ms: typing 15/22 (first trial 80/1,296), held Backspace 15/24, dictation 37/55, after pasting 1 MiB
  12/25, the paste 35. No difference between document and model. The numbers stand in [editors-plan.md](editors-plan.md) too, under step 6.

## Half done: step 2, the region (in the last commit)

- `packages/ui-kit/src/text-edit-*.ts(x)` and `text-edit-region/`: the region behind `TextEditHandle`; `text-edit-area.tsx`
  chooses it or the text area. Unit tests there; `e2e/long-text-edit.spec.ts` with page objects `long-edited-text.ts`,
  `shown-rows.ts`, `open-editor.ts`. The four input sequences of the phone keyboard are covered in both.
- `apps/web/src/features/jobs/use-jobs.ts`: only job events write the job list. Before, every news of a screen (one per
  key) drew the whole shell again. Tested.
- `packages/web-core/src/changed-texts/told-news.ts`, used in `use-screen-text-edit.ts`: the plugin hears of a mere move
  of the cursor at most every 150 ms, of anything else at once. Unit tests pass; its effect is not measured.

## Temporary, to undo before step 2 is committed properly

- `packages/ui-kit/src/text-edit-size.ts`: `MOST_LINES` reads `globalThis.__ml`, else 1e9. Decide it by measurement or drop it.
- `e2e/zz-measure.spec.ts`: the measuring spec; delete it at the end. Environment: `M_ML=1` (region), `M_TEXTS=bytes:width,...`,
  `M_SLOW=1,6`, `M_ONLY`, `M_PROF`, `M_TRACE`; writes `.test-tmp/measure.txt`. Helpers in `.test-tmp/`: `run.sh`, `top.mjs`, `tr.mjs`.

## Untested or known

- `pnpm check` has not run for step 2. The last full e2e run `text-edit` had 81 passed, 3 failed; those 3 were fixed and
  passed alone; no full run since, and none after the changes in `use-jobs.ts` and `told-news.ts`.
- Region in the app, 256 KB, 6,094 lines, before `told-news.ts` (median/p95 ms): 1x single keys 13/18, composed 14/29,
  Backspace held 19/26, Enter held 18/29; 6x 60/150, 39/134, 192/631, 56/178. Text area, same text: 1x 14/25, 28/37,
  20/27, 20/29; 6x 101/222, 171/423, 1,545/2,845, 2,094/3,899. The gate of 50 ms is not met at 6x.
- What is left at 6x is mostly React and layout around the editor (the control bar measures itself when the place changes).
- Not measured: the region with 2 MiB in the app (contracts still limit a file to 256 KiB), 12x, memory.

## Decisions

- At compositionstart a selection over several rows is removed by the region: Chromium's joining wrote inline styles, which
  the CSP refuses.
- The text area stays for texts up to 256 KiB. Model and screen must agree, else the region draws from the model again.

## The coordinator's rules on limits

- No limit of lines without a measured reason. The size of this step stays 2 MiB, in one named constant per side.
- At the end measure 4, 8 and 16 MiB at 1x and 6x (opening, a key, saving, keeping, memory of page and core), write the
  table into editors-plan.md with what gives way first. Do not raise the limit.

## Next

1. Finish step 2: measure again, decide `MOST_LINES`, remove the temporary parts, docs, e2e, `pnpm check`, commit.
2. Step 3: marks, incremental search (as the viewer: a large text waits for Enter), replace, go to line.
3. Step 4: line numbers, limits of 2 MiB in contracts, core, plugin texts and docs. Planned rule for growth: a text may grow
   to about 8 MiB; beyond that it stays in the page and the notice `tooLong` says so. Nothing typed is refused.
4. Step 5: budgets in `test:perf`, changelog, ADR-0061, changed-files.md, decisions log, the table, the adversarial pass.
