# AGENTS.md

This file provides guidance to coding agents when working with code in this repository.

**For prerequisites and local development commands, see [Development in README.md](./README.md#development) and [Useful commands](./README.md#useful-commands).**

## Rules

### Language

English is the official language of this repository. Everything in it must be written in English (code, comments, docs, commit messages), with one exception:

- **Prompt conversations**: reply in the language the user writes in.

### Git

- Prefer Conventional Commits. Apply the [`conventional-commits`](./.agents/skills/conventional-commits/SKILL.md) skill when writing commit messages. Commitlint validates the message in the `commit-msg` hook and rejects malformed messages.
- Create pull requests when the developer asks for them.

### Tests

- Tests must never read or modify the user's personal notes. Use a temporary directory for any data a test writes.

## Skills

| Skill | When to apply |
| --- | --- |
| [`conventional-commits`](./.agents/skills/conventional-commits/SKILL.md) | Writing a commit message that complies with Conventional Commits. |

Skills live in `.agents/skills/`.
