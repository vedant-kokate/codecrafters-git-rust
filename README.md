[![progress-banner](https://backend.codecrafters.io/progress/git/0e8452c3-5f9b-4f2d-8a69-13887971a208)](https://app.codecrafters.io/users/vedant-kokate?r=2qF)

# Git in Rust

A small Git written from scratch in Rust, in about 550 lines. It stores objects in the same format as real Git, so the two can read each other's objects. It can also clone a repository from GitHub over HTTP, including unpacking the packfile and rebuilding objects stored as deltas.

It was built for the CodeCrafters [Build Your Own Git](https://codecrafters.io/challenges/git) challenge.

```console
$ echo "hello world" > hello.txt
$ ./your_program.sh hash-object -w hello.txt
3b18e512dba79e4c8300dd08aeb37f8e728b8dad
$ git hash-object hello.txt            # real git agrees
3b18e512dba79e4c8300dd08aeb37f8e728b8dad

$ ./your_program.sh clone https://github.com/codecrafters-io/git-sample-1 out
Initialized git directory
Checking out tree: 0f99f9c5b83b010cfbd67870502df7b293ec0e37
```

## Commands

| Command | What it does |
| --- | --- |
| `init` | Creates `.git/`, `objects/`, `refs/` and a `HEAD` pointing to `main` |
| `cat-file -p <sha>` | Decompresses an object and prints its content |
| `hash-object -w <file>` | Stores a file as a blob and prints its SHA-1 |
| `ls-tree --name-only <sha>` | Lists the names in a tree object |
| `write-tree` | Stores the working directory as tree objects, one per folder, and prints the root tree's SHA |
| `commit-tree <tree> [-p <parent>] -m <msg>` | Creates a commit object |
| `clone <url> <dir>` | Downloads a repository over smart HTTP and checks out the latest commit |

## Code layout

| File | What's in it |
| --- | --- |
| [`src/main.rs`](src/main.rs) | Reads the command name and calls the matching command |
| [`src/commands.rs`](src/commands.rs) | `init`, `cat-file`, `hash-object`, `ls-tree`, `write-tree` and `commit-tree` |
| [`src/object.rs`](src/object.rs) | Loose objects: hashing, zlib compression, and reading from and writing to `.git/objects` |
| [`src/pack.rs`](src/pack.rs) | Packfile parsing: object headers, variable-length sizes and delta instructions |
| [`src/clone.rs`](src/clone.rs) | `clone`: finding the commit, fetching the pack, resolving deltas and checking out files |
| [`src/http.rs`](src/http.rs) | The two HTTP requests used by `clone` |

## Objects

Every object is stored as `"<type> <size>\0" + body`, compressed with zlib, at `.git/objects/ab/cdef...`. The SHA-1 is calculated on the uncompressed bytes.

`write-tree` goes through the directory recursively. It sorts entries by name and stores each child's hash as 20 raw bytes, not as 40 hex characters. For an ordinary directory it produces the same tree hash as `git write-tree`.

`commit-tree` always uses the same author, `John Doe <john@example.com>`, and the same timestamp, `1234567890 +0000`. That makes commit hashes the same on every run, which helps when testing.

## Cloning

`clone` speaks version 0 of Git's smart HTTP protocol, the minimum needed:

1. **Find the commit.** `GET <url>.git/info/refs?service=git-upload-pack` and read the commit SHA from the ref list.
2. **Ask for a packfile.** `POST <url>.git/git-upload-pack` with `want <sha>` and `done`. The request lists no capabilities, and this keeps the parser simple. Without `side-band`, the pack comes back unwrapped, so the code just searches for the `PACK` signature. Without `ofs-delta`, the server has to send every delta as a `REF_DELTA`, which names its base object by SHA. That's the only delta type the code needs to handle.
3. **Unpack.** It reads each object's header: a 3-bit type and a size spread over several bytes. Then it lets zlib decompress until the stream ends. `total_in()` says how many compressed bytes were used, which is where the next object starts.
4. **Rebuild deltas.** Full objects are stored first and remembered by hash. Deltas are then applied in repeated passes. A pass applies every delta whose base object is already known, and passes continue until no deltas are left. This handles deltas that are based on other deltas, whatever order they arrive in. If a pass makes no progress, the clone fails with an error.
5. **Check out.** It reads the commit, finds its root tree, and writes the files out recursively. Files with mode `100755` get the executable bit.

Cloning `git-sample-1` unpacks 332 objects and writes a working copy.

## Limitations

- **Default branch.** `clone` finds the commit by looking for a ref line exactly `0x3f` bytes long. That length only fits a ref name of 17 characters, such as `refs/heads/master`. A repository whose only branch is `main` fails with "No hash found".
- **Only the files.** `clone` writes the working tree but doesn't create branch refs, an index, or a config file.
- **Fan-out folders.** `hash-object`, `write-tree` and `commit-tree` create the two-character folder with `create_dir`, which fails if it already exists. So writing a second object whose hash starts with the same two characters gives an error. (`clone` uses `create_dir_all` and doesn't have this problem.)
- **File modes.** `write-tree` hashes blobs but doesn't store them, and records every file as `100644`. Executable bits and symlinks are lost.
- **Arguments.** They are read by position, so flags must be in the order shown in the table above.

## Running it

Requires Rust 1.96 or newer (edition 2024). `your_program.sh` builds a release binary into `/tmp/codecrafters-build-git-rust` and runs it. Run it in an empty folder, because `init` writes to `.git` in the current folder.

```sh
mkdir /tmp/playground && cd /tmp/playground
/path/to/this/repo/your_program.sh init
```
