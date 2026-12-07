# AI TimeMachine

Use **Add folder** to register a local Windows project. Review the protection scope and save additional exclusions before creating a checkpoint. Git is optional. TimeMachine reads the current Git commit when available and captures the actual in-scope files, including uncommitted changes and untracked files.

Select a checkpoint and compare it with another checkpoint or the live project. The file list separates additions, changes, deletions and unchanged files. Text diffs support UTF-8 files up to 131.07 KB and 400 lines per side. Binary and larger files show sizes and hashes.

To restore, select a checkpoint and preview the whole project or selected files from a live comparison. The preview lists every create, replace and delete. New files are preserved by default. Including them as deletions requires a separate confirmation. TimeMachine verifies the target and creates a protective checkpoint before applying changes.

## Storage and scope

The per-user `time-machine` directory under the Tauri local data directory contains the versioned SQLite database and the SHA-256 object store. The writer flushes each new object before committing its metadata. Failed captures roll back metadata and release unreferenced objects. Opening the store cleans abandoned staging data in the object depot. Deleting a checkpoint preserves objects referenced by other checkpoints. The object cap is approximately 2.15 GB with a 67.11 MB free-space reserve. Metadata and directory traversal have separate bounds.

The first release accepts local fixed Windows volumes. It rejects drive roots, user and system locations that are too broad, overlapping projects and the store itself. It skips reparse points and rejects ambiguous or unsafe paths, alternate streams, device names and multi-link files. Built-in exclusions apply even if an ignore rule tries to include them. Nested `.gitignore` files and additional project patterns are supported. Secret exclusion is based on names and paths, so review the scope before using it on a repository with sensitive material. Checkpoints use local filesystem permissions and contain plaintext copies of in-scope file contents.

## Recovery

TimeMachine keeps a durable SQLite restore journal with the target, protective checkpoint and operations attempted. It keeps Windows directory handles open while traversing the protected root. Before moving an existing file, it checks the file hash on the same handle used to rename it. Replacement content is staged in the destination directory and published without replacing a newly appeared file. The journal records the staged file's Windows identity before publication. Rollback uses that identity to distinguish an app-written file from an identical file created concurrently. Older unfinished journals lack this proof, so their ambiguous paths are reported as conflicts. Windows can reject locked or conflicting files. Each path is handled separately, so a project restore is not an atomic filesystem operation.

On partial failure, TimeMachine tries to roll back the completed work. If the journal remains, review **Interrupted restore** and confirm retrying the rollback. Files that no longer match their expected state are preserved and reported as conflicts. A rollback can leave newly created empty directories or reserved staging files after interruption. The protective checkpoint remains available.

## Codex activity

The optional mode is off for each new project. It uses recent task lifecycle records and a local absolute working directory from the existing passive Codex adapter. The directory must match a protected root or its descendants. Task and phase identities are deduplicated in SQLite. A bounded queue and a one-minute per-project cooldown can skip bursts or completion events close to their start. Codex activity may already have changed files when a start record is visible. Use a manual checkpoint before starting an agent when a known baseline is required.

## Passport links

Passport and Handoff select checkpoints from the same registered project. The link opens the TimeMachine history at the selected checkpoint, where users can view its details and compare files. Deleting a checkpoint leaves its Passport link marked unavailable. Creating, editing and reviewing a link does not change the workspace.
