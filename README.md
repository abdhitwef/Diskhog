# diskhog 🐷

A small Rust command-line tool that shows which folders and files are eating your disk space. No external dependencies.

## Installation

```sh
cargo install --path .
```

## Usage

```sh
diskhog                # current directory
diskhog ~/Downloads    # specific directory
diskhog . -n 5         # only the 5 largest
```

Sizes are file sizes (not allocated blocks on disk). Symlinks are not followed. Nothing is ever deleted.

## Development

```sh
cargo test
cargo run -- src
```

## License

MIT
