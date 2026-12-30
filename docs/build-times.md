# Engine build times

How long the engine itself takes to compile, for each version. The time of a
game built with it is separate. `tools/build-times.py` writes this file from
[build-times.json](../benchmarks/build-times.json), which also has every run,
the exact commands and the load of the computer. Do not edit it by hand.

Each cell shows a clean build, then a rebuild after touching
`crates/runtime/src/lib.rs`. Both are medians. Dependencies are downloaded
beforehand and compiler caches are off. *Release* and *Dev* build the
command line tools, and *Web* runs `tools/build-web`. An asterisk marks a
measurement taken while the computer was busy. Compare rows of one table only,
because each table is a different computer.

Run this once the commit with the new version exists, then commit both files:

```sh
python3 tools/build-times.py measure
```

The release workflow also measures Linux builds in a separate job and attaches
`rgine-build-times-linux.json` to the GitHub Release when measurements succeed.
The binaries and gallery can publish while this job is running. A normal
version bump does not measure anything.

## Results

### Apple M3 Max, 14 cores, 36 GiB, macOS

| Version | Date | Rust | Release | Dev | Web | CLI size |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 0.4.19 | 2026-12-29 | 1.100.1 | 44.6 s / 27.9 s | 22.0 s / 8.8 s | 28.1 s / 18.4 s | 33.2 MiB |
| 0.4.17 | 2026-12-29 | 1.100.1 | 52.7 s / 31.9 s | 24.3 s / 9.8 s | 30.2 s / 19.5 s | 33.2 MiB |
| 0.4.0 | 2026-12-29 | 1.100.1 | 46.9 s / 28.8 s | 23.1 s / 8.9 s | 28.9 s / 17.8 s | 32.0 MiB |
