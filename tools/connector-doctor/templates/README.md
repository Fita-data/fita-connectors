# {{title}}

{{description}}

## Configuration

<!-- doctor:config-table:start -->
{{config_table}}
<!-- doctor:config-table:end -->

## Permissions

{{permissions}}

## Known limits

{{limits}}

## Running

```sh
cargo run -p {{package}} -- spec
cargo run -p {{package}} -- check --config config.json
cargo run -p {{package}} -- discover --config config.json
cargo run -p {{package}} -- read --config config.json --catalog catalog.json
```

Check it with `cargo run -p connector-doctor -- check {{rel_dir}}`.
