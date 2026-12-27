# Story 23.6: Merge two titles — the merge

Status: done

## Story

As an administrator,
I want the merge to move everything that belongs to the duplicate,
so that no volume or loan is lost.

Acceptance criteria: `epics.md`, story 23.6. Decisions: D1, D2, D3, D5, D11, D12, D13, D20 of epic 23. Texts approved with the epic, `merge.cover_failed` included.

## Design

**Before the transaction**, a plain read of the ids of the duplicate's series: read inside, it would open the snapshot before the locks.

**Lock order** (that of the series proposals: series → titles → the rest, each by primary key):

1. the duplicate's series, by id;
2. the two titles, lowest id first. Every insert naming a title (volume, credit, series place, label) needs a share lock on it, so it waits;
3. the checks: both live, both versions as shown, the refusal rules (D5, D12), then, with the credits of both locked, the same credits and covers as on the page (`shown_state`: they move no version), no series place outside step 1 (else: changed);
4. the duplicate's volumes, one by one; its series places; the expected tomes it settled; its labels; its credits.

A deadlock re-runs the whole merge, three attempts at most.

The whole merge runs in a task that a closed tab does not stop, under one write permit: a restore waits for its end, or it never starts.

**After the commit**, in the same task: under the kept title's lock, the cover file is copied when the duplicate's was chosen, and each proposal pending on the duplicate gets the usual staleness check, one transaction each (proposal before title: inside the merge it would be the reverse order). A check that fails is logged: the title is in the Trash, so the acceptance finds the proposal outdated anyway.

A chosen value is read from the locked rows. The form carries only field names and sides.

## Interleavings and states (Rule #22: one test per line)

| # | Situation | Expected |
|---|---|---|
| I1 | A volume is added to the duplicate, committed before the merge takes its locks | It moves with the others |
| I2 | A volume is added to the duplicate while the merge holds its locks | The add waits, then answers "title gone"; no live volume on a trashed title |
| I3 | A loan is recorded on a moving volume during the merge | One waits for the other; the loan is active, on the same volume, under the kept title |
| I4 | A loan is returned during the merge | Same; the volume is back at its place, under the kept title |
| I5 | A background fetch of the duplicate ends before the merge | Its version moved: refused as changed, nothing written |
| I6 | A background fetch of the duplicate ends after the merge | It writes nothing: no metadata, no cover, on the trashed or on the kept title |
| I7 | A proposal on the kept title is accepted before the merge | Version moved: refused as changed |
| I8 | A proposal on the duplicate is accepted after the merge | Outdated, nothing applied |
| I9 | The duplicate, or the kept title, is deleted before the merge | Refused as changed |
| I10 | Two opposite merges at the same time | One succeeds, the other is refused as changed; one live title holds every volume |
| I11 | The cover file cannot be copied | The merge stays; the kept title keeps its cover and its mark; the message says so |
| I12 | A code changed so that the pair is now two editions | Version moved: refused; a forged request with the right versions is refused by the rule |
| I13 | A credit added or removed by hand, an author or a cover stored by a background fetch, since the page | Refused as changed: none of them moves the version |
| I14 | A credit removed by hand during the merge | The removal waits, and is not undone |
| I15 | A volume moved by hand during the merge (volume, then title: the reverse order) | Whoever loses the deadlock runs again; the volume ends under the kept title |
| I16 | A restore started since the request, or during the merge once the client left | Nothing written; or the restore waits for the merge's end |
| I17 | A cover uploaded by hand while the merge runs, or before its own cover is copied | The merge's marks stay; the uploaded image is the one shown |

## Trial on realistic data — 2026-12-26

No copy of the production library is available here, so a library was generated: 1 200 titles in pairs (accents, quotes, Japanese, emoji, HTML and SQL characters, empty values), 1 823 volumes (some in the Trash), 442 loans, 300 contributors, 60 series, 20 labels. 300 pairs merged with choices drawn at random, contributors included. After each merge: every field is the side chosen, labels and series are the union of both, contributors as chosen. At the end: every volume and loan identical but for its title, no volume on a title in the Trash, the 600 other titles untouched. No error; at most 31 ms a merge. The trial's code is not kept.

### Local gates — 2026-12-27

Clippy 0. Rust: 2174 unit and 1215 integration tests passed. Browser suite: 567 passed, 2 skipped.

## Senior Developer Review (AI)

### Pass 1 — 2026-12-26

No High. Two Medium, fixed: credits and covers changed since the page were not seen (I13); the merge's task took no write permit (I16). Five Low, fixed: credits read without a lock (I14); a volume move could fail on a deadlock (I15); a cover upload could write back marks read before the merge; the cover mark stayed when the address could not be written; tests added for a loan begun first, real acceptances (I7, I8), an omnibus and the kept ISBN.

### Pass 2 — 2026-12-26

No High, no Medium. Four Low, fixed: a cover is written under the title's lock, by the upload and by the merge (I17, with its test); the credits are locked by primary key, not by range, with a lock-scope test; a failed address write leaves the file as it was.
