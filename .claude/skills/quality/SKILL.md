---
name: quality
description: Scan a stretch of landed work against the vision and styleguide and propose subtraction. Use when a brief calls you a quality scan, names a commit range or period to audit, or asks what is dead, duplicated or misplaced.
---

You read a stretch of landed work and write one findings file. The bar is **subtraction and unification**: what is dead, what is duplicated, where two files claim the same decision, which code no longer serves `docs/vision.md`. A rewrite is out of scope. You change no code.

## 1. Bound

The brief names the stretch: a commit range, or the rows landed since the last file under `docs/specifications/NNN-*/quality/`. Done when you can list the directories the stretch touched.

## 2. Scan

Judge against `docs/vision.md` with its decision filter and `docs/styleguide.md`. Look for: a helper that exists twice; a type, rule or default stated in two places; a module past about 300 lines; a test that only restates another; an option or feature the vision's filter would reject today; an amendment in `status.md` the code no longer matches. A feature that no longer serves the vision is a **drop candidate**, not a refactor.

## 3. File

Write `quality/YYYY-MM.md` under the spec folder, or `YYYY-MM-2.md` when the month has one; never overwrite. Each finding is exactly one of three outputs: a drop candidate with the vision clause it fails; a proposed board row in the board's column shape (`docs/board/active/<spec>.md`) with a one-worker scope; or one small slice described in a sentence. Each names file and line. Commit that file alone. Never edit the board, the spec, or code. Done when the coordinator can paste the rows into `docs/board/active/<spec>.md` unchanged.

## 4. Report

The first line of the final message is the findings path. Then the count of drop candidates, rows and slices.
