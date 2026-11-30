# AGENTS.md

This file provides guidance to coding agents when working with code in this repository.

**For requirements, quick start and useful commands, see [README.md](./README.md).**

## Rules

### Language

English is the official language of this repository. Everything in it must be written in English (code, comments, docs, commit messages), with one exception:

- **Prompt conversations**: reply in the language the user writes in.

### Git

- Prefer Conventional Commits. Apply the [`conventional-commits`](./.agents/skills/conventional-commits/SKILL.md) skill when writing commit messages. Commitlint validates the message in the `commit-msg` hook and rejects malformed messages.
- Create pull requests when the developer asks for them.

## Skills

| Skill | When to apply |
| --- | --- |
| [`conventional-commits`](./.agents/skills/conventional-commits/SKILL.md) | Writing a commit message that complies with Conventional Commits. |

Skills live in `.agents/skills/`.
