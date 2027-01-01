# sumpig

<p align="center">
  <img src="docs/img/sumpig.png" alt="sumpig logo" width="400">
</p>

Merkle tree directory fingerprinting and comparison. Generates a content fingerprint
of a directory tree using BLAKE3 hashes, then compares fingerprints to find exactly
what differs between two copies of the same tree.

The primary use case is verifying iCloud Drive sync between two Macs, but sumpig works
for any scenario where two directory trees should be identical: backups, rsync copies,
deploy artifacts, etc.

## Install

### Homebrew

```
brew install tednaleid/sumpig/sumpig
```

To upgrade to the latest version:

```
brew update && brew upgrade sumpig
```

### From source

Requires Rust 1.85+ (edition 2024).

```
git clone https://github.com/tednaleid/sumpig.git
cd sumpig
cargo install --path .
```

### From GitHub releases

Download the binary for your platform from the
[releases page](https://github.com/tednaleid/sumpig/releases),
extract it, and put it somewhere on your PATH.

## Usage

### Fingerprint a directory

```
sumpig fingerprint ~/Documents
```

This hashes every file's contents with BLAKE3, computes Merkle directory hashes, and
writes a manifest to `~/Documents/.sumpig-fingerprints/<hostname>.txt`.

Options:

- `--metadata`, `-M` -- use fast metadata-only hashing (size and modification time) instead of content hashing.
- `--depth N` -- control output granularity (default: 10). Does not affect hashing depth.
- `--output FILE` -- write manifest to a specific path instead of the default.
- `--jobs N` -- number of worker threads (default: all cores).
- `--ignore WHAT` -- what to leave out: `default`, `unsynced`, `default,unsynced`, or `none`. See [Choosing what to ignore](#choosing-what-to-ignore).
- `--match-settings FILE`, `-m` -- reuse the depth, mode, and ignore settings recorded in an existing manifest.
- `--quiet` -- suppress progress bars and summary output.
- `--tag [NAME]` -- tag the output file with a name, or a timestamp if no name is given.

If there is nothing to hash, `fingerprint` exits 1 and writes no manifest.

### Choosing what to ignore

| Option | Leaves out |
|---|---|
| `--ignore default` (or no option) | the default ignore list: regenerable or machine-specific names such as `node_modules`, `target`, `.venv`, `.DS_Store` |
| `--ignore unsynced` | only what Dropbox or iCloud does not sync |
| `--ignore default,unsynced` | both |
| `--ignore none` | nothing |

To check that Dropbox synced everything it should have, run this on each machine, on the
Dropbox root or any directory inside it:

```
sumpig fingerprint --ignore unsynced ~/Library/CloudStorage/Dropbox
```

`unsynced` is macOS-only. It uses the sync status macOS reports for each entry instead of
interpreting `rules.dropboxignore`, so a file that matches a rule but was synced before the
rule existed is still hashed. It also leaves out `.DS_Store` and `.sumpig-fingerprints`.
Looking up the status takes under a millisecond per entry, which adds minutes on trees with
hundreds of thousands of entries. Outside a synced folder nothing is unsynced, so everything
else is hashed.

Manifests record these settings (`# ignore: default`), and `compare` warns when they differ
or are missing.

### Tracking changes over time

By default, sumpig overwrites the fingerprint file on each run. Use `--tag` to keep
a history of fingerprints and compare them to see what changed:

```
sumpig fingerprint --tag ~/Documents              # creates <hostname>-2026-03-29T15-30-00Z.txt
sumpig fingerprint --tag before-upgrade ~/Documents  # creates <hostname>-before-upgrade.txt
```

Then compare any two tagged fingerprints:

```
sumpig compare .sumpig-fingerprints/cardinal-before-upgrade.txt \
               .sumpig-fingerprints/cardinal-after-upgrade.txt
```

Without `--tag`, the default `<hostname>.txt` filename is used, which overwrites on each
run. This is useful when comparing the same directory across two machines (each machine
writes its own hostname file into the same iCloud-synced directory).

### Content vs metadata hashing

By default, sumpig reads and hashes every file with BLAKE3. This detects any change to
file contents, including silent corruption that preserves file size and timestamps.
On a ~40K-file tree, this takes ~28 seconds.

For faster routine checks, use `--metadata` (or `-M`) to hash only file metadata (size
and modification time) without reading file contents. This is ~5x faster (~5 seconds on
the same tree) and sufficient for iCloud sync checks, since iCloud preserves modification
times.

```
sumpig fingerprint ~/Documents                # content hashing (default, thorough)
sumpig fingerprint --metadata ~/Documents     # metadata only (fast)
sumpig fingerprint -M ~/Documents             # same, short form
```

Manifests record their mode in the header (`# mode: content` or `# mode: fast`). The
compare command warns if you compare manifests from different modes, since their hashes
are not comparable.

### Compare two fingerprints

```
sumpig compare machine-a.txt machine-b.txt
sumpig compare ~/Documents                   # auto-discovers 2 files in .sumpig-fingerprints/
```

The single-directory form looks for exactly 2 `.txt` files in
`<dir>/.sumpig-fingerprints/` and compares them. This is the common case when two
machines have each written their fingerprint into the same synced directory.

Output uses tab-separated prefix and path on stdout, one entry per line:

```
!	./path/to/changed-file.txt
<	./path/only-in-first.txt
>	./path/only-in-second.txt
```

Directories appear when they are at the manifest depth boundary (where individual
files are not listed). This is designed for piping -- summary and warnings go to
stderr, so `sumpig compare a.txt b.txt | cut -f2` gives you just the paths, and
`sumpig compare a.txt b.txt | grep "^<"` gives you just the missing files.

Uses the Merkle tree property to skip matching subtrees, so comparison is fast
even for large trees.

To leave out directories that one machine intentionally does not have, such as folders
turned off in Dropbox's Selective Sync, use `--exclude` with a path relative to the
fingerprinted directory. Repeat it for more paths:

```
sumpig compare --exclude archives/photos --exclude archives/old ~/Dropbox
```

Exit code 0 then means everything outside the excluded paths matches. The summary on stderr
lists each excluded path and how many entries it hid on each side. An excluded path can be a
file or a directory, but not one deeper than the manifests' `--depth`.

Exit codes: 0 = identical, 1 = differences found, 2 = usage error.

## How it works

sumpig builds a Merkle hash tree where each directory's hash covers all files beneath it.
If two root hashes match, the entire tree is identical. If they differ, sumpig walks
down the tree comparing only the branches that diverge, converging on the exact changed
files in O(changes * depth) comparisons instead of O(total files).

## License

MIT
