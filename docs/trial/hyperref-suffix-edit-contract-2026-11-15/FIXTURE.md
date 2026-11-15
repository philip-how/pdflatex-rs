# Predeclared fixture and edit

The fixture is the reviewed V11 `LATEX_HYPERREF_TWO_PASS` article plus one
prefix line, `\everyjob={\message{REPLAYED-EVERYJOB}}`, inserted before
`\begin{document}`. The `\everyjob` assignment is made after job startup and
must not be replayed on resume. No production package or source hack is used.

Original fixture: `fixture/article-original.tex`
Edited fixture: `fixture/article-edited.tex`

```latex
\documentclass{article}
\usepackage{hyperref}
\everyjob={\message{REPLAYED-EVERYJOB}}
\begin{document}
\section{First section}
\subsection{First subsection}
First paragraph carries \textbf{bold text}, a bookmark target\label{sec:first}, a reference to \ref{sec:first}, and \url{https://example.invalid/}; it must resolve the section anchor and link.
\makeatletter
\@ifundefined{r@sec:first}{}{\section{Second section}\label{sec:second}}
\makeatother

\typeout{HYPERREF-PREFIX-ONCE}
\catcode`\|=13 \let|=\relax
|
Second paragraph references Section~\ref{sec:first} again and closes.
\end{document}
```

Capture boundary: the active `|` on the line after
`\typeout{HYPERREF-PREFIX-ONCE}` is the marker. The hook runs after the marker
token has been fetched and dispatched; the marker line is still the buffered
current line and the next physical line is unread. This is the same
pre-first-shipout returned-main vertical boundary as V11.

## Predeclared edit

Only the unread suffix starting on the physical line after `|` is replaced:

```latex
\subsection{Edited destination}\label{sec:edited}
Second paragraph references Sections~\ref{sec:first} and~\ref{sec:second} again and closes.
\end{document}
```

The edit adds a standard subsection, a standard label, and a reference to an
already-defined pass-1 label. It uses only macros, fonts and files already
present before capture. No new package, font, map, image, input or other
resource is requested.

## Baseline rule

The fixture is a genuine second pass:

1. Native pass 1 runs from the reviewed format with no aux/out, producing the
   pass-1 aux/out.
2. Capture pass 2 starts with **those same pass-1 aux/out bytes**. The V11
   inner capsule's two `OwnedOutput.input` baselines are exactly those bytes.
3. The clean edited pass 2 used for comparison must start from the **same
   pass-1 aux/out bytes**, not from a new pass-1 run of the edited source.
4. The fresh V12 resume restores the captured pass-2 log/aux/out prefixes and
   appends only the continuation. It does not replay the log, startup banner or
   `\everyjob`.

## Necessary preloads and expected closed neighbor

`\usepackage{hyperref}` and its transitive packages (`url`, `pdfescape`,
`hycolor`, `nameref`, `etoolbox`, `stringenc`, `intcalc`, `bitset`, etc.) are
read during the prefix. The article class, fonts and all dependencies are
therefore bound before the checkpoint. The edited suffix creates no new
input/file request.

Failed-closed neighbor for the negative plan: a suffix that adds
`\input{neighbor.tex}`, `\usepackage{microtype}` or a new font after the marker
must be refused by the continuation lookup guard and must roll back both output
prefixes; it must not be admitted by any V12 path exemption.

## Exact fixture facts (actual run)

| Fact | Value |
|---|---|
| Original source | 597 B, 16 physical lines, SHA-256 `f53c6239572296d815421ee5a2a5f1b87872ea9e4a7bd867d6a95aeffa5083ab` |
| Raw prefix | 512 B, 14 physical lines, `next_line=14`, `line_count=16`, SHA-256 `365e1dbe12a6cca95c8363aa009739fadf04ec38def9bbff25fd8fc25ed91521` |
| Edited source | 669 B, 17 physical lines, SHA-256 `cd9bf88d6160f9d011ab0d2b2e415c39df7455d40f957cd79ca23100492ea2f8` |
| Prefix/edit split | after the LF ending line 14 (`|`); first unread line is line 15; all 512 prefix bytes are immutable |
| Buffered current line | `|` (1 byte) at buffer `[64..65]`, `\endlinechar` at `65`; `first=66` |
| Pass-1 aux | 462 B, SHA-256 `1f22ecfb0441a89a2222845215d88f424efca3de4bbc94fb8bdc5a21e4fa1785` |
| Pass-1 out | 251 B, SHA-256 `467ae7920fa5059513e2376e66bb6ef0ab6e53af948eed27287a360b97e6a2a5` |
| Captured pass-2 new aux prefix | 138 B, SHA-256 `c11b9095bba22a04ff04fa43fe49d7b17bbb033276a8422d267434ca545ad106` |
| Captured pass-2 new out prefix | 0 B, SHA-256 `e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855` |
| Captured pass-2 log prefix | 7,842 B, SHA-256 `c2b425f8ec1f187d912aebb2bd90a653a0aafbb703926fbe55b994e688404180` |

## Expected natural changes from the edit

The clean edited pass 2 from the same pass-1 aux/out (actual observed):

| Artifact | Unedited pass 2 | Edited pass 2 |
|---|---|---|
| log | 8,892 B `3be1c46d...` | 9,020 B `2386402b...` |
| PDF | 49,299 B `21ce89fd...` | 50,513 B `c32b0cdc...` |
| aux | 632 B `d2c552f9...` | 827 B `8b5c7a98...` |
| out | 367 B `9868297c...` | 517 B `55f80647...` |

Semantic deltas:

- Text adds `2.1 Edited destination` and changes the second paragraph to
  `Sections 1.1 and ??` (the new `sec:second` reference is unresolved in this
  genuine pass 2 because pass 1 did not contain it).
- Named destinations grow from `Doc-Start`, `page.1`, `section.1`, `section.2`,
  `subsection.1.1` to include `subsection.2.1`.
- The `.out` outline file gains the bookmark
  `subsection.2.1` / `Edited destination` (4 bookmarks instead of 3).
- Aux gains the `2.1` toc line and `\newlabel{sec:edited}`.

Disclosed limit: the pass-2 PDF `/Outlines` tree remains the reviewed
two-entry `First section → First subsection` tree. The new outline data appears
in `.out` and appears in the PDF outline on the next natural pass (observed
pass 3: `First section → First subsection`, `Second section`, `Edited
destination`). This design does not claim generalized hyperref outline
behavior; the V12 resume comparison is against the genuine edited pass 2.
