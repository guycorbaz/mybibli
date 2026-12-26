# Story hotfix-815: the setup wizard pre-selects the reader's language

Status: review

GitHub issue: #815 (closes), P1. Outside any epic; ships in patch v1.31.2 with #816 and #811 (decided 2026-12-26).

## Story

As someone installing mybibli in a language other than French, I want the wizard to propose my language, so that clicking through does not file my new titles as French.

## Decisions (visible, Rule #25)

- **D1** Step 3 pre-selects the language the wizard is read in, while nobody has saved a default language (settings row still the seeded one). A saved language is kept.
- **D2** Label: "Default language of the interface and of new titles" / "Langue par défaut de l'interface et des nouveaux titres" / "Standardsprache der Oberfläche und neuer Titel" / "Lingua predefinita dell'interfaccia e dei nuovi titoli".
- **D3** The help of the step says when each use applies (four languages, `help.setup.step_preferences_text`).

Approved by the project lead on 2026-12-26 (D2 and D3 in the four languages), before the first review pass.

## Acceptance Criteria

1. Step 3 shows the reader's language checked, exactly one, in the four languages.
2. A language saved before is shown instead (version above the seeded one).
3. Existing installs are not touched: no migration, no write outside the wizard's own submit.

## Statement -> proof (manual, chapter 1)

| Statement | Proof |
|---|---|
| used for visitors whose language is unknown | `middleware::locale` (`resolve_locale`, last resort) |
| used for a new title when neither source nor form gives one | `TitleService::language_or_default` (#810) |
| the reader's language is pre-selected | `preselected_language`; `step_3_preselects_the_readers_language`; wizard E2E |

## Checklist (Rule #25)

No secret; no clock; (c) nothing changes on the real library: the wizard answers 404 once completed, and no step writes without a submit; (d) no new control; (e) no parameter naming a record.

## Known limit

A reader whose browser language is none of the four sees the wizard in French, the seeded default, so French is pre-selected for them. Recorded, not changed here.

## Senior Developer Review (AI)

**Pass 1 (2026-12-26): 0 High, 0 Medium, 5 Low.** German and Italian lines checked: correct. Fixed: L1 (manual chapter 2 now names both uses of the setting), L2 (checklist item (c)), L3 (a language set by hand in SQL is kept), L5 (template comment). L4 (two older messages still say "FR or EN") is visible copy, unreachable from the form: joins #818.
