# GrimoireTUI full review

4 December 2026 · Version 0.9.1 · Revision `cf6415c`

**5 critical · 38 major · 26 minor**

Two tests lost newly typed prose. The desktop closed after both the scene and its recovery location became unwritable. The phone editor discarded an edit during a quick scene switch. A third test produced a successful manuscript export with a whole chapter missing.

## Scope and checks

I reviewed the Rust workspace, the terminal and command-line entry points, the mobile frontend and native bridge, the example, the in-app help, the website and its classroom materials. All book operations used disposable data under `/tmp`.

| Check | Result |
|---|---|
| Linux development build | Passed with the locked dependencies and default features. |
| Workspace tests | 526 passed. Five were marked ignored. |
| Workspace Clippy | Passed for all targets with warnings treated as errors. |
| Terminal layout | Checked 55×12, 55×16, 80×24, 120×35 and 170×50. Stepped through all 19 theme presets and the Custom entry. |
| Writing tasks | Created a scene, renamed it, moved it in the outline, wrote and saved text, found a match, sent the scene to Trash and undid the deletion. Created Word and EPUB files through the desk. |
| Command-line files | Checked disposable imports, full and scoped exports, ZIP contents, restore behavior, restricted file access and a missing PDF converter. |
| Mobile | Exercised the shipped JavaScript event handlers with an in-memory native file service. Traced the bridge and filesystem paths in Rust. |

The review took place on Linux. Android hardware, macOS, Windows, live sync services, audio playback and native PDF conversion received source review only. The website received a local source review. Runtime observations below say what I measured. Other scenarios describe paths through the cited code.

**Severity.** Critical findings can lose the only copy of a writer’s work or remove files outside the book. Major findings can produce an incomplete manuscript, defeat recovery or block a main task. Minor findings have a narrower impact or a practical workaround.

## Critical findings

### C01 · Quit can discard the only copy of an edit

**Critical · Code**

`src/app.rs:1160` · `src/app.rs:1193` · `src/app.rs:1480`

I opened a scene, denied reads to its file and writes to its recovery folder, then typed a marker. Ctrl-S said the words were kept. One Ctrl-Q closed the app. Neither the scene nor any recovery file contained the marker. The waiting branch ignores the failed recovery write and returns success.

**Recommended fix.** Return a separate outcome for saved, parked, waiting with recovery, and failed. Keep the editor open when no durable copy exists. Give the writer a usable way to save the text elsewhere. Apply the same rule to switching books.

### C02 · A quick scene switch on the phone drops the last edit

**Critical · Code**

`apps/mobile/src/index.html:853` · `apps/mobile/src/index.html:862` · `apps/mobile/src/index.html:897` · `apps/mobile/src/index.html:903`

I exercised the shipped editor handlers with an in-memory file service. I edited scene A, tapped Back, and opened B before the 700 ms timer fired. The only save targeted B. A retained its old text and the screen said “Saved.” The background handler also skips the transition to hidden, when Android can suspend the timer.

**Recommended fix.** Bind each pending draft to its scene, revision, text and stamp at input time. Flush it before leaving the scene and on backgrounding. Keep a durable local draft until the file write succeeds. Serialize saves and ignore stale completions.

### C03 · A cross-volume phone move can delete the last copy of a new file

**Critical · Code**

`crates/grimoire-app/src/lib.rs:560` · `crates/grimoire-app/src/lib.rs:563` · `crates/grimoire-app/src/lib.rs:594`

The mover checks the source tree, then removes the entire source directory recursively when the count of leftovers is zero. A sync client can deliver a new scene between the last check and that removal. The new scene is deleted without ever reaching the destination. The per-file comparison also treats two failed reads as equal.

**Recommended fix.** Publish and verify a complete destination before cleanup. Require two successful reads for each comparison. Remove only verified source files and empty directories. Preserve and report every file that arrives or changes during cleanup.

### C04 · Two writers can both pass the same save check

**Critical · Code**

`crates/grimoire-core/src/sync.rs:131` · `crates/grimoire-core/src/sync.rs:142` · `crates/grimoire-core/src/atomic.rs:37` · `crates/grimoire-core/src/atomic.rs:78`

Two open desks can read the same original fingerprint before either publishes its change. Both then replace the scene. The later replacement removes the earlier edit without creating a conflict copy. Overlapping writes in one process also use the same temporary filename, so one writer can truncate the other writer’s temporary file.

**Recommended fix.** Use an exclusive, unique temporary file per write. Serialize the comparison and publication for cooperating writers. Protect the displaced version when an external editor or sync client can interleave. Test two writers paused between the check and the rename.

### C05 · Moving a phone book can remove files from a linked research folder

**Critical · Code**

`crates/grimoire-app/src/lib.rs:585` · `crates/grimoire-app/src/lib.rs:595` · `crates/grimoire-app/src/lib.rs:608`

On storage that supports directory links, a book can contain a link to shared research. A cross-volume shelf move follows that link in both passes. The cleanup unlinks individual research files through the link. Their original shared folder loses those files even though it sits outside the book being moved.

**Recommended fix.** Read each entry’s own file type. Skip or explicitly preserve symbolic links as links. Require every deletion to remain inside the source book and never follow a directory link during cleanup.

## Major findings

### M01 · A tree refresh can drop a pending draft even while the desk stays open

**Major · Code**

`src/app.rs:1426` · `src/app.rs:3817` · `src/app.rs:3825` · `src/app.rs:3838`

While a chapter directory is unavailable, its edited scene can disappear from the refreshed outline. The code replaces the live project first, then tries to put the unmatched draft in recovery. If that write fails, it drops the old node anyway. The writer can lose the only editable copy without choosing Quit.

**Recommended fix.** Build the new tree separately. Keep every unmatched dirty node in memory until its recovery write succeeds. If the write fails, retain the old editor and show a Save elsewhere action.

### M02 · Renaming a scene can rewrite notes outside its book

**Major · Code**

`crates/grimoire-core/src/project.rs:2148` · `crates/grimoire-core/src/project.rs:3087` · `crates/grimoire-core/src/project.rs:3102`

A writer links a shared reference directory inside a book. Renaming a scene traverses that directory and rewrites matching links in external Markdown files. Even inside the book, the rewrite bypasses the normal version check. A synced paragraph that arrives after the read can be overwritten.

**Recommended fix.** Walk only real book directories. Check the source fingerprint before publishing each link update. Preserve concurrent edits and tell the writer which files still need an update.

### M03 · The phone can overwrite a third version the writer never saw

**Major · Code**

`apps/mobile/src/index.html:906` · `apps/mobile/src/index.html:1077` · `crates/grimoire-app/src/lib.rs:289`

The conflict sheet shows the desktop text from the first failed save. If the desktop edits again while the sheet is open, Keep mine reads the new stamp and immediately uses it to replace that newer version. The writer chose against an earlier version. The phone keeps no history snapshot of the newly displaced text here.

**Recommended fix.** Bind the choice to the exact versions shown. If either changes, refresh the comparison and ask again. Preserve the displaced version before accepting a replacement.

### M04 · The desktop can apply a conflict choice to a newer original

**Major · Code**

`src/app/overlays/conflicts.rs:128` · `crates/grimoire-core/src/project.rs:2793` · `src/app.rs:1331`

The desktop passes the original scene’s current in-memory stamp when the writer confirms Take copy. If sync has already adopted a newer original while the choice was open, this authorizes replacing a version the writer did not compare. A history snapshot exists on this path, but recovery requires finding it.

**Recommended fix.** Keep the stamp for the version actually shown when the comparison opens. If either version changes, refresh the comparison and require a new choice.

### M05 · A failed conflict settlement can already have changed the original

**Major · Code**

`crates/grimoire-core/src/project.rs:2794` · `crates/grimoire-core/src/project.rs:2802` · `src/app/overlays/conflicts.rs:135`

Choose Take copy while the scene is writable and the Trash is unavailable. The original is replaced first. Moving the copy then fails. The dialog says both files stayed as they were and records no undo step for the completed write.

**Recommended fix.** Return the completed steps on failure. Reverse the first step when it remains safe, or refresh the files and record the partial change for undo. Tell the writer where both versions are.

### M06 · A failed phone shelf move cannot safely resume

**Major · Code**

`crates/grimoire-app/src/lib.rs:537` · `crates/grimoire-app/src/lib.rs:559` · `apps/mobile/src-tauri/src/lib.rs:129` · `apps/mobile/src/index.html:1040`

A cross-volume copy writes directly to the final destination. If the storage fills partway, the partial folder remains. A retry skips the folder because it exists. The shelf can then switch to the incomplete copy. An unrelated book of the same name is also skipped without a notice in the UI.

**Recommended fix.** Stage each book in a separate temporary directory. Verify it before publishing it. Return a per-book result with the names of skipped and incomplete books. Keep the old shelf accessible until the writer has a complete destination.

### M07 · A phone shelf can be moved inside one of its own books

**Major · Code**

`crates/grimoire-app/src/lib.rs:536` · `crates/grimoire-app/src/lib.rs:544` · `crates/grimoire-app/src/lib.rs:603`

The folder picker allows a subfolder of a book as the new shelf. The operating system refuses to rename the book into itself. The fallback creates the destination inside the source, then walks into that new copy. It can keep nesting copies until a path or storage limit fails.

**Recommended fix.** Compare canonical source and destination paths before copying. Reject a destination inside any book being moved. Use the copy fallback only for cross-volume moves.

### M08 · A successful backup can omit the latest draft

**Major · Code**

`src/app/overlays/kept.rs:112` · `crates/grimoire-core/src/shelf.rs:119` · `crates/grimoire-core/src/shelf.rs:206`

A waiting edit can have a valid recovery copy while its scene is unavailable. Save a copy accepts the waiting result, then deliberately skips recovery. An online-only scene represented by a provider stub can also enter the ZIP as the stub alone. The file-count check accepts the result. On a different computer the draft or scene content is absent.

**Recommended fix.** Check that every included scene is available and every dirty edit is durable in the archive. Include recoverable drafts with a manifest or stop and name the affected scenes. Validate the archive against the book inventory.

### M09 · Export can silently leave out an entire chapter

**Major · Code**

`crates/grimoire-core/src/project.rs:719` · `crates/grimoire-core/src/project.rs:437` · `crates/grimoire-core/src/project.rs:1210`

I gave both chapters prose and denied directory access to one chapter. Markdown export exited successfully. The output contained the accessible chapter only. The scan marks the folder unavailable. The export check only counts unavailable scene nodes, and the scan created no child nodes for that folder.

**Recommended fix.** Propagate directory and directory-entry read failures into the export plan. Block an export that depends on an unreadable subtree and identify its path. Apply the check to compile and to included front and back matter.

### M10 · Save a copy loses empty chapters and can make a ZIP it refuses to open

**Major · Code**

`crates/grimoire-core/src/shelf.rs:127` · `crates/grimoire-core/src/shelf.rs:273` · `crates/grimoire-core/src/shelf.rs:305`

The ZIP records files only. I removed the last scenes from a copy of the example and kept its manuscript directories. Saving the ZIP succeeded. Opening it reported that it was not a Grimoire book. An empty chapter in a book with other scenes also disappears when restored.

**Recommended fix.** Write directory entries for the book structure. Recognize the manuscript directory during validation and recreate empty directories during extraction. Add a round-trip check for a notes-only book and an empty chapter.

### M11 · Scoped exports silently replace full-book files

**Major · Code**

`crates/grimoire-core/src/export.rs:219` · `crates/grimoire-core/src/export.rs:223` · `crates/grimoire-core/src/export.rs:293`

I exported the whole example to Word, EPUB and Markdown. A later ten-word sample wrote the same EPUB and Markdown filenames and made both files smaller. A writer can send the sample from the filename that previously held the complete novel. The Word naming code already accounts for scope.

**Recommended fix.** Include the selected parts and sample scope in filenames for every format. Keep the whole-book filename for the whole book. Show the scope on the export result.

### M12 · A failed history write is reported as a protected revision

**Major · Code**

`src/app.rs:1142` · `src/app.rs:2234` · `src/app.rs:3337` · `assets/help/11-history-and-recovery.md:11`

Make only the history directory unwritable. Editing, replacing text across the book, or restoring an old version can still overwrite the live scene. The snapshot error is discarded. The first-edit flag is also set before the snapshot succeeds, so that copy is not retried. The recovery screen can promise that the previous version is in history.

**Recommended fix.** Mark a version protected only after a successful snapshot. Require a durable before-copy for bulk replace and restoration. Show a persistent warning for ordinary edits when history cannot be written.

### M13 · Replace across the book reports success when some saves failed

**Major · Code**

`src/app.rs:2238` · `src/app.rs:2244` · `src/app.rs:2252`

Replace a character name across several chapters while one scene cannot be written. The function counts in-memory replacements, ignores the save result, then overwrites the save warning with a success message. The writer can send or reopen a book that still contains the old name.

**Recommended fix.** Keep per-scene outcomes. Count saved replacements separately from pending or parked text. Show the first failed scene and provide a retry that preserves the original undo group.

### M14 · A partially emptied Trash can lose the locations of surviving scenes

**Major · Code**

`src/app.rs:3678` · `src/app.rs:3735` · `crates/grimoire-core/src/project.rs:2248` · `crates/grimoire-core/src/project.rs:2297`

Empty Trash iterates the origin index like a deleted scene. If a protected chapter cannot be removed, the operation can still delete the index. Restoring a surviving item then falls back to the manuscript root. A directory enumeration error can also produce an empty loop and a message that the Trash is empty.

**Recommended fix.** Keep the index until every deletion has an outcome. Update it only for entries actually removed. Refresh the outline after partial success and name the items that remain.

### M15 · Interrupted outline moves can race with recovery on Mac and Windows

**Major · Code**

`crates/grimoire-core/src/project.rs:2988` · `crates/grimoire-core/src/project.rs:3046`

Two desks can open the same local book. If the second scans while the first has staged a move, its check for a live owner always returns false on macOS and Windows. Recovery can rename the first desk’s temporary scene while the move is still in progress.

**Recommended fix.** Protect moves and recovery with a per-book lock that works on all supported systems. Restore a staged move only after confirming that its owner has finished or exited.

### M16 · Restore can change scene metadata without a matching undo

**Major · Code**

`src/app.rs:3337` · `src/app.rs:3342` · `src/app.rs:1514` · `crates/grimoire-core/src/project.rs:448`

A restored version can have a different title, POV or export flag. Restore assigns the old front matter and changes the editor text. It does not rebuild all derived fields. Ctrl-Z reverses only the editor text. A scene restored to an earlier export setting can compile under the stale setting until the book is reloaded.

**Recommended fix.** Apply a whole-file restoration through the same parser used to load a scene. Record the complete before and after versions as one undo step. Verify the on-screen details and export before and after undo.

### M17 · Section reordering can break a valid settings file

**Major · Code**

`crates/grimoire-core/src/project.rs:2716` · `crates/grimoire-core/src/project.rs:2741` · `crates/grimoire-core/src/project.rs:589`

A writer can format the sections array over several lines in novel.toml. Moving a section replaces its opening line with a complete array and leaves the original values and closing bracket. The next load falls back to default book metadata, which can change the displayed title, goals and export settings.

**Recommended fix.** Update the exact top-level TOML key with a format-preserving editor. Parse the proposed result before replacing the file. Test a multiline array, comments and a similarly named key.

### M18 · Markdown scene dividers can hide the opening passage

**Major · Code**

`crates/grimoire-core/src/project.rs:1284` · `crates/grimoire-core/src/project.rs:1296` · `crates/grimoire-core/src/import.rs:206`

I put a Markdown rule on the first line, an ordinary opening paragraph below it, and a second rule before the next paragraph. Export kept only the second paragraph. The scene reader treated the first passage as metadata. The draft importer already checks whether the contents resemble metadata.

**Recommended fix.** Share a conservative front-matter recognizer between import and scene loading. Leave text between rules in the body when it contains ordinary prose. Verify both the editor view and the export.

### M19 · An on-disk scene in an older encoding exports damaged text

**Major · Code**

`crates/grimoire-core/src/project.rs:426` · `crates/grimoire-core/src/project.rs:437` · `crates/grimoire-core/src/export.rs:173`

I replaced a scene in the copied book with Windows-1252 French text. The desktop protected the original bytes from editing, but Markdown export succeeded with three replacement characters. The export preflight treats this lossy preview as readable text.

**Recommended fix.** Detect lossy decoding when building an export. Offer the same encoding support as draft import, or stop and identify the file that needs conversion. Keep the source bytes intact.

### M20 · Draft import silently drops Word footnotes and endnotes

**Major · Code**

`crates/grimoire-core/src/import.rs:805` · `crates/grimoire-core/src/import.rs:765`

I imported a Word fixture with a sentence in the main document and a sentence in a footnote. Import reported success. Only the main sentence appeared in the new book. The importer reads the main document part and ignores note references and note parts.

**Recommended fix.** Read the referenced notes and retain them with the scene or in Notes. Until conversion supports them, report the number and kind of omitted items before declaring the import complete.

### M21 · A partial import can appear on the shelf as a complete book

**Major · Code**

`crates/grimoire-core/src/import.rs:134` · `crates/grimoire-core/src/project.rs:1725` · `crates/grimoire-core/src/project.rs:1734` · `src/app/overlays/shelf.rs:228`

If space runs out halfway through importing a draft, the final directory already contains novel.toml and a manuscript folder. The shelf can recognize it as a book. A retry can create a second directory or reject the first. The original input survives, but the writer can continue in a partial import.

**Recommended fix.** Build the book in a fresh staging directory beside its destination. Verify all expected scenes and notes before publishing it under its final name. Remove only staging files owned by the failed attempt.

### M22 · Atomic saves can broaden access to a private manuscript

**Major · Code**

`crates/grimoire-core/src/atomic.rs:78` · `crates/grimoire-core/src/atomic.rs:91` · `crates/grimoire-core/src/project.rs:1277`

The writer creates a replacement file with the process default permissions. With the usual 022 umask, I updated a mode-0600 project map through the CLI and measured mode 0644 afterward. Scene saves use the same writer. In a shared directory, a file the author restricted can become readable by other users.

**Recommended fix.** Create the temporary file with restrictive permissions and preserve the existing file’s access controls before publication. Test private file modes and the platform-specific equivalents.

### M23 · Large research files can make a saved backup impossible to reopen

**Major · Code**

`crates/grimoire-core/src/shelf.rs:207` · `crates/grimoire-core/src/shelf.rs:253` · `crates/grimoire-core/src/shelf.rs:292` · `crates/grimoire-core/src/shelf.rs:334`

Saving accepts a book with more than 4 GiB of uncompressed research. Opening the resulting ZIP rejects it at the 4 GiB limit. Below that limit, one large file must still fit in a single allocation on both save and restore. A research video can exhaust memory before the operation completes.

**Recommended fix.** Stream archive entries with a bounded buffer. Apply the same supported-size policy to save and open. Report the unsupported size before advertising a restorable backup.

### M24 · Save a copy can replace an archive from another running desk

**Major · Code**

`crates/grimoire-core/src/shelf.rs:83` · `crates/grimoire-core/src/shelf.rs:190` · `crates/grimoire-core/src/shelf.rs:228`

Two processes saving the same title on the same day can select the same unused ZIP name. Each gets a different temporary file. On a system where rename replaces an existing file, the second publication silently replaces the first backup, despite the promise that both will survive.

**Recommended fix.** Publish each completed ZIP with an exclusive, no-replace operation. If another writer took the name, choose the next suffix and retry. Test two concurrent saves.

### M25 · The latest-copy indicator can identify a different book’s ZIP

**Major · Code**

`crates/grimoire-core/src/shelf.rs:239` · `crates/grimoire-core/src/shelf.rs:245` · `src/app/overlays/kept.rs:220`

I saved Seawall and then Seawall Part Two. Asking where Seawall was kept identified the newer sequel archive as its latest copy. Matching a title prefix also cannot distinguish two different projects with the same title. This can give the writer false confidence in a backup.

**Recommended fix.** Record the source book identity in an archive manifest and look it up by that identity. For older files, match the entire dated filename and verify the archive where identity is ambiguous.

### M26 · A backup folder inside the book grows with each new copy

**Major · Code**

`crates/grimoire-core/src/shelf.rs:128` · `crates/grimoire-core/src/shelf.rs:196` · `src/main.rs:194`

I saved two copies into a backup directory inside the test book. The second ZIP contained the first ZIP. Later backups include all preceding copies as well as the manuscript. A routine backup can fill the writer’s disk and prevent scene saves.

**Recommended fix.** Resolve the destination before enumerating the book. Reject a destination inside the book or exclude that complete backup directory. Explain where the copy will go.

### M27 · The phone can resume editing a file outside the selected book

**Major · Code**

`crates/grimoire-app/src/lib.rs:353` · `crates/grimoire-app/src/lib.rs:359` · `crates/grimoire-app/src/lib.rs:370` · `apps/mobile/src-tauri/src/lib.rs:79`

A copied or hand-edited resume record can still refer to another book’s scene. The phone accepts an existing file even when its outline lookup fails. The resume card presents the selected book’s name and the editor can save to the other file.

**Recommended fix.** Resolve the resume target against the selected book. Require membership in its supported outline before offering the card. Apply the same check to native scene reads and writes.

### M28 · Book and scene titles are interpreted as markup by the phone

**Major · Code**

`apps/mobile/src/index.html:775` · `apps/mobile/src/index.html:803` · `apps/mobile/src/index.html:837` · `apps/mobile/src/index.html:970`

The mobile UI interpolates book, scene and folder names into innerHTML. A literal tag-like title from a synced manuscript can disappear or alter the shelf layout. The same rendering pattern treats externally supplied contents as active page markup in a native webview.

**Recommended fix.** Build the fixed spans with DOM methods and assign user-controlled names with textContent. Use the same text renderer for shelf, outline, title bar and folder rows.

### M29 · Phone save errors leave the editor saying “Saving…”

**Major · Polish**

`apps/mobile/src/index.html:895` · `apps/mobile/src/index.html:903` · `apps/mobile/src/index.html:912`

If storage permission is revoked or space runs out, the native save rejects. The editor has no error handler for the rejection, no retry action and no durable draft in that path. A writer can leave the screen thinking the save is still underway.

**Recommended fix.** Catch save failures and retain the draft. Show which scene failed and why. Offer Retry and a way to copy the text. Mark a revision saved only after its own write completes.

### M30 · Crash cleanup can leave the shell using the desk’s terminal modes

**Major · Code**

`src/main.rs:325` · `src/main.rs:339` · `src/main.rs:656` · `src/main.rs:660` · `src/app.rs:1503`

The panic branch leaves the enhanced keyboard mode on terminals that support it. A panic during a synchronized frame can also skip the end-of-frame command. The next shell can receive unexpected key sequences or delay drawing the recovery message. The panic message also promises recovery even if the write failed.

**Recommended fix.** Use one cleanup guard for normal exit, errors and panics. End any active frame, restore the cursor and pop each enabled keyboard mode. Report the actual recovery result after restoring the terminal.

### M31 · The desktop repeatedly recounts a whole novel during sync checks

**Major · Code**

`src/app.rs:1328` · `crates/grimoire-core/src/project.rs:951` · `crates/grimoire-core/src/project.rs:477`

Every disk check calculates the total word count once per tree node, including unchanged scenes and folders. Each total scans every manuscript scene’s prose. An 80,000-word book with 150 nodes incurs about 12 million word visits in one check before counting rendering work. The input loop runs this work on the UI thread.

**Recommended fix.** Cache the count for each scene and the book total. Update them when text or availability changes. A no-change sync pass should need filesystem checks only.

### M32 · Find in the book stores a copy of the paragraph for every match

**Major · Code**

`crates/grimoire-core/src/search.rs:192` · `crates/grimoire-core/src/search.rs:199` · `src/app/overlays/find.rs:131`

A long unbroken paragraph can contain thousands of matches for a common word. Each hit owns a separate copy of the entire line. A 100 KB line with 5,000 matches therefore uses roughly 500 MB of duplicate text before the result list is drawn.

**Recommended fix.** Store a scene identifier, line and character range per hit. Share the source line or derive a short excerpt when drawing a visible row. Bound or page large result lists.

### M33 · Long imported scenes can exhaust memory during ordinary editing

**Major · Code**

`crates/grimoire-core/src/editor.rs:14` · `crates/grimoire-core/src/editor.rs:101` · `crates/grimoire-core/src/editor.rs:132` · `src/app.rs:1097`

Undo stores up to 300 complete copies of each scene. A one-mebibyte draft imported as one scene can retain about 300 MiB after 300 edit groups. Switching to another scene parks this history in memory. Several long chapters can end the writing session on a low-memory computer.

**Recommended fix.** Use edit deltas or shared text storage. Set a book-wide byte budget and keep recent edits undoable across scene changes within that budget.

### M34 · The export command returns success when the requested PDF is missing

**Major · Code**

`src/main.rs:461` · `src/main.rs:484`

I requested a PDF with the office converter unavailable. The command printed “No PDF,” kept a Word file and exited with status 0. A submission script that relies on the exit status can continue with a missing PDF or an older PDF left from a previous run.

**Recommended fix.** Return a nonzero status when an explicitly requested format fails. List the files created by this run and retain the useful Word fallback.

### M35 · The storage panel can claim an offline book is synced

**Major · Polish**

`crates/grimoire-core/src/cloud.rs:35` · `src/app/overlays/kept.rs:212` · `src/app/overlays/kept.rs:214`

The panel infers the provider from paths and marker files. A paused provider still earns “Synced by.” An unrecognized sync setup gets “Only on this computer.” Someone checking their book before leaving a machine can mistake a folder location for a completed transfer.

**Recommended fix.** Describe the detected folder and label the upload status unknown unless the provider confirms it. Show the latest verified local copy separately.

### M36 · The first-run screen can hide the only route to the menu and help

**Major · Intuitiveness**

`src/ui.rs:1304` · `src/ui.rs:1313` · `src/ui.rs:1323`

At 80×24 the example’s startup message ended mid-word after the fixed word count. The Esc and help hints disappeared. The same one-line layout puts long save errors, paths and recovery instructions beyond the right edge. A new writer cannot see how to open the menu or read the rest of the message.

**Recommended fix.** Reserve space for Esc and help. Wrap important status messages or provide a visible key to read them in full. Give save failures and recovery actions priority over the word-count bar.

### M37 · The phone hides New book after the first book exists

**Major · Intuitiveness**

`apps/mobile/src/index.html:503` · `apps/mobile/src/index.html:506` · `apps/mobile/src/index.html:785`

The only creation form is inside the empty-shelf message. After creating a first book, or selecting a shelf with an existing novel, the writer has no New book action on that shelf.

**Recommended fix.** Keep New book visible on every shelf. Show the explanatory text only when the shelf is empty. Show creation errors next to the form.

### M38 · The website blocks keyboard access to page controls

**Major · Intuitiveness**

`site/src/pages/index.astro:586` · `site/src/pages/index.astro:598`

The page cancels Tab and Shift-Tab almost everywhere. Its replacement changes two focus indicators without moving DOM focus. A keyboard-only visitor can switch the drawn pane but cannot normally Tab to its download, lesson and support links.

**Recommended fix.** Keep Tab and Shift-Tab for browser focus traversal. Scope outline movement to the tab list. If a pane shortcut is retained, move real focus and keep the visible indicator in sync.

## Minor findings

### L01 · Find anything can hide the selected command

**Minor · Polish**

`src/app/overlays/command.rs:50` · `src/app/overlays/command.rs:74`

At 55×12 I opened Ctrl-K and pressed Down twelve times. The selection and footer disappeared below the dialog. Enter could run a command whose name I could no longer see.

**Recommended fix.** Derive the result count from the dialog’s inner height. Keep the highlighted row visible. Reserve a row for the action hint when there is room.

### L02 · Long search terms and wide characters can hide the caret

**Minor · Polish**

`src/app/overlays/find.rs:174` · `src/app/overlays/find.rs:263` · `src/app/overlays/line.rs:59`

Both find fields use the full query length as their available width. A long search in a narrow terminal clips the end where the writer is typing. Other text fields count one cell for every Unicode scalar. A Japanese title can exceed the visible width much sooner.

**Recommended fix.** Measure the space left after the field label in terminal cells. Scroll the active field around the caret. Test double-width characters and combining accents in both find modes.

### L03 · Empty and unavailable scenes offer instructions the writer cannot follow

**Minor · Intuitiveness**

`src/ui.rs:928` · `src/ui.rs:1049` · `src/app.rs:1043`

After the last manuscript scene is removed, the empty page asks the writer to select a scene. An empty online-only scene can say “Start writing” even though the first edit is refused. Neither prompt explains the next available action.

**Recommended fix.** When the manuscript has no scenes, name the outline action that creates one. For unavailable scenes, display the reason and the next action in the page itself.

### L04 · Every key omits shortcuts and overstates where others work

**Minor · Intuitiveness**

`assets/help/24-every-key.md:34` · `assets/help/24-every-key.md:49` · `src/app.rs:4387` · `src/main.rs:852` · `src/main.rs:1002` · `src/ui_tests.rs:2258`

Delete sends an outline item to the Trash. Its row lists only d. The page accepts Alt-B, Alt-F and Alt-D, including a forward word deletion. The page-key list omits those letter bindings. F9 appears under Everywhere, yet a modal receives the key before the theme shortcut. The help test compares two maintained lists and accepts any observed change.

**Recommended fix.** Add the aliases and correct the scope in Every key and the relevant topics. Test the expected action in each focus and modal context. Check implemented bindings against the documented set.

### L05 · The text-box help promises editing and paste in boxes that ignore them

**Minor · Intuitiveness**

`assets/help/24-every-key.md:80` · `src/app/overlays/find.rs:83` · `src/app/overlays/command.rs:19` · `src/app/overlays/mod.rs:63` · `src/app/overlays/readers.rs:404`

Home and End in book search select results. In Find anything, Left and Right cannot edit a typo in the middle. The running-header keyword accepts typed letters, but the paste routing omits its dialog. These behaviors contradict the single set of instructions for text boxes.

**Recommended fix.** Use the shared text editor for editable fields. Give list navigation separate keys where needed. Document any intentional exception beside the affected field.

### L06 · Trash help gives the wrong location for a restored scene

**Minor · Intuitiveness**

`assets/help/02-the-outline.md:26` · `assets/help/27-the-menu.md:30` · `crates/grimoire-core/src/project.rs:2301`

The outline help says a missing parent will be recreated. Restore one scene from inside a trashed chapter whose original folder is gone. The implementation places the scene at the top of its section. A writer following the help can look in the wrong chapter.

**Recommended fix.** Explain the two restore cases in both help topics. Give the actual destination in the result and select the restored item.

### L07 · Context help can lose a command search and hide the article

**Minor · Intuitiveness**

`src/app/overlays/help.rs:21` · `src/app/overlays/help.rs:29` · `src/app/overlays/help.rs:270` · `assets/help/24-every-key.md:10`

At 55×16, F1 showed the topic list. Reading the selected article needed another key. If F1 opens from a filtered command palette, closing help also discards that palette and its query.

**Recommended fix.** Open the relevant article directly when only one help pane fits. Save and restore the palette state when help was opened from a search.

### L08 · Books already copied to the standard shelf can be hard to find

**Minor · Intuitiveness**

`src/main.rs:612` · `src/app/overlays/shelf.rs:54` · `assets/help/26-your-books.md:75`

Copy three novels into the standard books folder on a new computer. Startup opens one. Open another book lists only previously opened paths, so the other two require a manually entered path even though Grimoire already knows how to discover them.

**Recommended fix.** Merge books discovered in the standard folder with the recent list. Remove duplicates and show the folder when two titles match.

### L09 · Renaming the first book requires editing a settings file

**Minor · Intuitiveness**

`assets/help/26-your-books.md:86` · `src/app.rs:4383` · `src/app/overlays/shelf.rs:69`

A new writer can rename a scene with r. To change “My First Book” on the manuscript title page, the help sends them outside the app to edit novel.toml. The outline rename command applies to the selected item.

**Recommended fix.** Add Rename book under This book. Show the current title and save the change with the existing settings protections. Make the difference between the title and its folder clear in the dialog.

### L10 · The suggested terminal commands fail for normal book names

**Minor · Intuitiveness**

`src/main.rs:204` · `src/main.rs:230` · `src/main.rs:254` · `src/main.rs:265`

Save a copy printed a command with a quoted tilde before Documents. A shell passes that tilde literally. New and import print paths containing spaces with no quoting. Pasting the suggested command for a title such as The Long Night splits the path into multiple arguments.

**Recommended fix.** Print copyable commands with a correctly quoted absolute path for the active platform. Validate the argument count. Test the printed command with spaces and punctuation.

### L11 · The CLI and desk import a draft into different default folders

**Minor · Intuitiveness**

`src/main.rs:216` · `src/app/overlays/shelf.rs:228` · `assets/help/26-your-books.md:60` · `assets/help/26-your-books.md:71`

I used the CLI to import a draft with no destination. Its book appeared beside the draft. The help describes that command alongside desk import, then says the new book goes into the books folder and opens immediately. A writer can import from Downloads and find no new book on the shelf.

**Recommended fix.** Use the same default shelf for both entry points, or document their different defaults beside the command. Print the exact destination and a working open command.

### L12 · Resume on the phone discards the paragraph it advertises

**Minor · Intuitiveness**

`apps/mobile/src/index.html:797` · `apps/mobile/src/index.html:859` · `apps/mobile/src/index.html:1053` · `apps/mobile/src/index.html:1119`

The card can promise paragraph 42. Tapping it passes the scene path without the saved line or column. The editor sets the text but never navigates to the saved position. Merely reading farther down also does not update the position because it is recorded after a save.

**Recommended fix.** Pass the stored line and column to the editor. Clamp the position to the loaded text and scroll it into view. Record cursor movement on leaving a scene.

### L13 · A slash in a phone book title can make the book disappear from the shelf

**Minor · Code**

`crates/grimoire-app/src/lib.rs:137` · `crates/grimoire-app/src/lib.rs:176` · `crates/grimoire-app/src/lib.rs:179` · `apps/mobile/src/index.html:1110`

A title such as Series/Book becomes a nested directory. Creation returns a usable book object and opens it. On the next visit the shelf inspects direct children only, so the new book is absent.

**Recommended fix.** Validate the folder name as one component or create a safe folder name from the title. Preserve the original display title and report naming errors in the form.

### L14 · The phone shelf counts conflict copies as additional manuscript words

**Minor · Polish**

`crates/grimoire-app/src/lib.rs:155` · `crates/grimoire-app/src/lib.rs:159` · `crates/grimoire-app/src/lib.rs:202`

A 1,000-word scene with a parked 1,000-word copy contributes 2,000 words on the shelf. Opening the same book shows 1,000 words in its outline. The writer has to guess which figure describes the novel.

**Recommended fix.** Use the core manuscript word count on both screens. Expose conflict copies with their own count or badge.

### L15 · The Rainbow theme can make a highlighted command hard to read

**Minor · Polish**

`src/ui.rs:75` · `src/ui.rs:82` · `src/ui.rs:158` · `src/theme.rs:368`

The highlight correction runs before the animation paints the frame. At 240 degrees the animated foreground is #6464F7. Its contrast on the Rainbow selection background #3D3560 is about 2.51 to 1, below the app’s own 3 to 1 threshold. A selected command can fade in and out of legibility.

**Recommended fix.** Check final rendered colors after animation, including animated backgrounds. Exercise the hue cycle with the selected row and button text.

### L16 · A note lookup can open an earlier link on the same line

**Minor · Code**

`crates/grimoire-core/src/codex.rs:168` · `crates/grimoire-core/src/codex.rs:172` · `src/app.rs:2998`

In a line that mentions [[Wren]] and then Mara, Ctrl-O on Mara can open Wren. The code looks backward for an opening bracket without checking that the cursor is inside the link. It also discards folder components when two linked notes share a filename.

**Recommended fix.** Require the cursor to lie inside the complete link. Resolve an explicit relative path before trying a title or alias. Fall back to the name at the cursor when the link has already ended.

### L17 · Renaming a note can leave its title-based links broken

**Minor · Code**

`assets/help/02-the-outline.md:22` · `crates/grimoire-core/src/codex.rs:179` · `crates/grimoire-core/src/project.rs:3127`

A note with the file stem 01-Wren and the title Wren can be opened through [[Wren]]. Rename the note to Finch. The rewrite recognizes the old filename or path only. The previously valid title link is left behind despite the promise that every link follows the rename.

**Recommended fix.** Resolve links against the old note index before moving the note. Rewrite references that identify that note unambiguously. Show a warning for ambiguous links.

### L18 · Scene titles lose their original quotation marks

**Minor · Polish**

`crates/grimoire-core/src/project.rs:1720` · `crates/grimoire-core/src/project.rs:2082` · `crates/grimoire-core/src/project.rs:2185`

Create or rename a scene called `The "Witness"`. The metadata writer changes the two straight quotes into apostrophes. Reopening the book shows a different title. Draft scaffolding uses the same substitution.

**Recommended fix.** Serialize the title as a properly escaped scalar. Share that code across creation, rename and import. Check an exact title round trip.

### L19 · Repeatedly opening a folder leaves child processes unreaped on Unix

**Minor · Code**

`src/app/overlays/about.rs:92` · `src/app/overlays/kept.rs:101` · `src/app/overlays/readers.rs:33`

Each Open folder or website action discards the spawned child handle. On Unix an opener that exits can remain a zombie until the desk closes. A launcher that starts successfully but later exits with an error can also leave the writer with a success message and no folder.

**Recommended fix.** Reap each opener asynchronously or use a platform helper that handles detachment. Report launch failures when the process exits unsuccessfully.

### L20 · The Windows read-aloud view can get stuck on one sentence

**Minor · Code**

`src/voice.rs:507` · `src/voice.rs:548`

If the Windows voice process closes its output mid-sentence, its worker drops the completion sender. The reader treats a disconnected channel like a temporarily empty channel. It keeps the speaking flag set and never advances or reports failure.

**Recommended fix.** Handle channel disconnection explicitly. Collect the process status, clear the reading state and offer a retry from the same sentence.

### L21 · A slow music download prevents the player from handling the next command

**Minor · Code**

`src/library.rs:19` · `src/library.rs:318` · `src/music/mod.rs:531`

The library reads an entire track on the same backend worker that receives playback commands. A slow server can hold it for up to five minutes. Pause and Next queue behind that transfer. The next download also truncates the same scratch file used by the previous decoder.

**Recommended fix.** Make the transfer cancellable. Give each active decoder its own temporary file. Let Stop or Next cancel a pending download immediately.

### L22 · The example manuscript contains unfinished keyboard-test text

**Minor · Polish**

`example/manuscript/01-page-one/01-chapter-one/01-the-archive.md:13` · `README.md:3`

The checked-in opening scene contains profanity mixed with unfinished fragments and repeated keystrokes. A teacher or new writer trying the supplied example sees what looks like leftover typing. Export reproduces it as part of the story.

**Recommended fix.** Replace the test fragments with a complete sample paragraph. Keep scratch input in a disposable test fixture.

### L23 · The README labels the current feature set as unreleased

**Minor · Polish**

`README.md:798` · `CHANGELOG.md:3` · `Cargo.toml:94`

A writer checking whether recovery and export are available reaches a status section labeled v0.2 unreleased. The package and changelog identify version 0.9.1. The two answers make it difficult to tell which instructions apply.

**Recommended fix.** Update the status section from the current package version. Link release-specific changes to the changelog to reduce duplicate maintenance.

### L24 · The browser prototype opens the wrong book from its shelf

**Minor · Code**

`apps/mobile/prototype.html:686` · `apps/mobile/src/index.html:694` · `apps/mobile/src/index.html:698`

The prototype offers The Crossing and Notes on the Ferryman. Both use an outline mock that ignores the selected book and returns The Crossing. A demonstration of switching novels displays the wrong manuscript. Two nearly identical copies of the frontend also need the same fixes.

**Recommended fix.** Use fixtures keyed by book path and share the frontend between the browser demo and the packaged app. Keep the demo file service separate from the UI.

### L25 · An extreme numeric filename can stop creation of a new scene

**Minor · Code**

`crates/grimoire-core/src/project.rs:2067` · `crates/grimoire-core/src/project.rs:3154` · `crates/grimoire-core/src/project.rs:3173`

A manually numbered filename can have a prefix equal to the largest supported unsigned integer. Creating the next scene adds one directly. A checked build panics. A normal optimized build can wrap to zero and put the new scene at the front.

**Recommended fix.** Use checked arithmetic for scene numbering and moves. Report that numbering is exhausted and offer to renumber the folder.

### L26 · A failed move rollback can tell the writer the book is back in the wrong folder

**Minor · Code**

`src/app/overlays/kept.rs:149` · `src/app/overlays/kept.rs:156`

After Move to books folder succeeds, the desk tries to reopen the moved book. If reopen fails and the original location is now unavailable, the reverse rename can fail too. The message still says the book is back at the original path.

**Recommended fix.** Check the rollback result. Inspect both paths and tell the writer where the book is. Offer to open that directory and keep a usable reference to the surviving copy.

## The 10 changes that would help writers most

1. Keep the desktop draft open until the scene or a recovery file holds its latest text. Give the writer a Save elsewhere action. Covers C01 and M01.
2. Bind every phone edit to its scene. Save pending text before navigation or suspension and show a retry when storage fails. Covers C02 and M29.
3. Make shelf moves resumable. Copy into staging, verify the result, and remove only verified files inside the source book. Covers C03, C05, M06 and M07.
4. Protect the exact versions each writer saw. Serialize cooperating saves, preserve displaced text, and refresh a conflict choice when a version changes. Covers C04 and M03–M05.
5. Make Save a copy prove that the latest book can be restored. Check pending drafts, empty folders, size limits, archive identity and destination. Covers M08, M10 and M23–M26.
6. Check the full export inventory before writing. Name samples by scope and return a failure when a requested format is missing. Covers M09, M11, M19 and M34.
7. Require a durable previous version before bulk changes. Report partial writes and make undo restore both prose and metadata. Covers M12–M16.
8. Keep navigation and failures visible at ordinary terminal sizes. Make help describe the active keys and keep the selected command on screen. Covers M36 and L01–L07.
9. Put create, find and rename on the book shelf. Carry the writer back to the promised paragraph on a phone. Covers M37, L08, L09 and L12.
10. Keep typing and search responsive on a long novel. Cache word counts, share search excerpts and limit undo memory by bytes. Covers M31–M33.
