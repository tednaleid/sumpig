# sumpig

Fingerprints directory trees and compares the fingerprints to establish whether two trees are identical.

## Language

**Sync exclusion**:
The sync provider's own decision that an entry stays on this machine and is not synced. It records what the provider did with the entry, which can differ from what the provider's ignore rules say.
_Avoid_: Dropbox ignore, ignore xattr

**Default ignore list**:
sumpig's built-in set of names that are left out of a fingerprint because they are regenerable or machine-specific. It is independent of any **Sync exclusion**.
_Avoid_: Skip list
