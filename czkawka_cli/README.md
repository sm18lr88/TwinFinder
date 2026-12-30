# TwinFinder CLI

CLI frontend that allows you to use TwinFinder from the terminal.

## Requirements

Precompiled binaries should work without any additional dependencies on Linux (glibc 2.17+, so almost every distribution released after 2014), Windows (10+), and macOS (10.15+).

On Linux, it is even possible (with eyra) to avoid libc entirely and use a fully static Rust binary, but alternatively you can use musl for this task.

## Compilation

To compile, you need to have Rust installed via [rustup](https://rustup.rs/). Then, build with:

```shell
cargo run --release --bin twinfinder_cli
```

## How to use

The application includes concise help for each tool, which you can display by running:
```
twinfinder_cli --help
```
You can also get detailed information about the parameters of a specific tool by running, for example:
```
twinfinder_cli dup --help
```


Example usage:
```shell
twinfinder_cli dup -d /home/rafal -e /home/rafal/Obrazy  -m 25 -x 7z rar IMAGE -s hash -f results.txt -D aeo
twinfinder_cli empty-folders -d /home/rafal/rr /home/gateway -f results.txt
twinfinder_cli big -d /home/rafal/ /home/piszczal -e /home/rafal/Roman -n 25 -x VIDEO -f results.txt
twinfinder_cli empty-files -d /home/rafal /home/szczekacz -e /home/rafal/Pulpit -R -f results.txt
twinfinder_cli temp -d /home/rafal/ -E */.git */tmp* *Pulpit -f results.txt -D
twinfinder_cli music -d /home/rafal -e /home/rafal/Pulpit -z "artist,year, ARTISTALBUM, ALBUM___tiTlE"  -f results.txt
twinfinder_cli symlinks -d /home/kicikici/ /home/szczek -e /home/kicikici/jestempsem -x jpg -f results.txt
```

## LICENSE

MIT