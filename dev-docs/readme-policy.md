---
audience: maintainer
read-when: considering edits to a README*.md file
# load-on-match keys — Claude Code: paths; Cursor: globs, alwaysApply. Quoted: a bare leading * is a YAML alias.
paths: "**/README*.md"
globs: "**/README*.md"
alwaysApply: false
---

# README policy: `README*.md` files are the voice of the human maintainer

applies to: all files `README*.md` in the repo

Agents **MAY and should**:
- correct obvious mis-spellings
- correct or change identifier-like mentions, technical names, and quoted code/commands/paths
- add, correct or change markdown- and html formatting, links, internal references, images, badges etc.
- inform the user about factual errors or omissions
- when obviously needed, or explicitly asked by the user: suggest information to add (express as non-prose; e.g. convey the information as a bullet list or with incomplete sentences)
- if the user asks for it: insert or replace individual words, terms and/or names of brands, tools, products etc.
- copy intact line-chunks between human-authored files, if the user asks for it

Note: assume that the user prefers to keep READMEs relatively light, and likely prefers to omit some details and non-critical caveats.

Agents **MAY NOT**:
- edit the prose/phrasing of prose
- inform the human user of grammatical errors or non-idiomatic use of English
- suggest exact prose/phrasing to add

**If a task is seemingly blocked on a prose change** that needs the human user:
- continue the task, including making commits, as far as possible without stale claims/wrong facts being _pushed to remote_
- at the point necessary, inform the user and include what commit(s) the user needs to amend README changes into

## READMEs style guide

- prefer to write out dirs with a trailing slash; `some/dir/`
- many of the general `.md` rules, like "never enumerate or count `DocCategory`", do not apply to README files
