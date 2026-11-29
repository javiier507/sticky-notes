---
name: conventional-commits
description: How to write commit messages that follow Conventional Commits, matching the project's Commitlint and Commitizen configuration. Use only when the developer explicitly asks for a commit.
---

# Conventional Commits

## When to use this skill

Use it **only when the developer explicitly asks for a commit**. In this project, git commands (`git add`, `git commit`, `git push`) are never run without explicit permission.

The message must follow [Conventional Commits v1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) and the `@commitlint/config-conventional` rules the project enforces.

## Message format

```text
<type>[optional scope]: <description>

[optional body]

[optional footer(s)]
```

## Allowed types

| Type | Use |
| --- | --- |
| `feat` | Adds a new feature. |
| `fix` | Fixes a bug. |
| `docs` | Documentation-only changes. |
| `style` | Changes that do not affect logic: whitespace, formatting, semicolons. |
| `refactor` | Code change that neither fixes a bug nor adds a feature. |
| `perf` | Performance improvement. |
| `test` | Adds or fixes tests. |
| `build` | Changes to the build system or external dependencies. |
| `ci` | Changes to CI configuration or scripts. |
| `chore` | Other changes that do not modify source or test files. |
| `revert` | Reverts a previous commit. |

## Rules

- Write the message **in English**.
- `type` in **lowercase**.
- Description in **lowercase**, imperative mood ("add", not "added"), **no trailing period**.
- Maximum **100 characters** per line: header, body and footer.
- A **blank line** between the description and the body, and between the body and the footers.
- Commitlint rejects malformed messages in the `commit-msg` hook.

## Scope

Optional. A noun describing a section of the codebase, in parentheses:

```text
feat(auth): add oauth login
fix(api): fix user pagination
docs(readme): update install instructions
```

## Breaking changes

Mark them with `!` after the type/scope, with a `BREAKING CHANGE:` footer (uppercase), or both:

```text
feat(api)!: remove legacyId field from the response
```

```text
feat: change hasPermission signature

BREAKING CHANGE: the authUser parameter is now required
```

## Body and footers

- The body is free-form; it can have several paragraphs separated by blank lines. Explain **why**, not what.
- Footers follow the git trailer format, e.g. `Refs: #123`.
- `BREAKING CHANGE` and `BREAKING-CHANGE` are equivalent footer tokens.

## Examples

```text
feat: add permission check to users screen
fix(api): return empty list instead of null
refactor: simplify pagination logic
test: add tests for useFeatureFlag hook
chore: update dev dependencies
```

```text
revert: revert change that broke user loading

Refs: a1b2c3d
```

## Reminder

Never run `git add`, `git commit` or `git push` unless the developer explicitly asks. This skill only defines the message format once a commit has been requested.
