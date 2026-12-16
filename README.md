# fita-connectors

[![CI](https://github.com/Fita-data/fita-connectors/actions/workflows/ci.yml/badge.svg)](https://github.com/Fita-data/fita-connectors/actions) [![License](https://img.shields.io/badge/license-Apache--2.0-blue)](LICENSE) [![Docs](https://img.shields.io/badge/docs-fita-243554)](https://docs.gathered.so/)

> **Experimental.** Nothing here is needed to use [fita](https://github.com/Fita-data/fita) 0.1, and nothing here is published. fita 0.1 reads CSV and Excel files and PostgreSQL by itself. This repository is where connectors for later versions are being worked out; expect breaking changes.

Connectors that speak the [Airbyte protocol](https://docs.airbyte.com/understanding-airbyte/airbyte-protocol), so a later fita can run them, and Airbyte and other tools can use them too. Databases and plain files will stay compiled into fita.

## What is here

| Part | State |
| --- | --- |
| `crates/airbyte-protocol` | Message types, serialization and a runner for the four commands, tested against the official protocol schema. |
| `crates/airbyte-testkit` | Helpers to run a connector binary in tests. |
| `connectors/source-excel-multisheet` | Workbooks with several sheets and header offsets. Reads, resumes from its last state, counts records in each state and reports stream status. `connector-doctor` still asks for its README, Dockerfile and metadata.yaml. |
| `tools/connector-doctor` | Checks a connector for Airbyte compatibility, fixes the simple problems and explains the rest. |
| `tools/mock-source` | A connector that breaks rules on demand, to test `connector-doctor`. |

Fixed width files, SAP S/4HANA and the Salesforce and Dynamics extensions are ideas in the [roadmap](docs/ROADMAP.md), not code.

## Running a connector

```sh
cargo run -p source-excel-multisheet -- spec
cargo run -p source-excel-multisheet -- check --config config.json
cargo run -p source-excel-multisheet -- discover --config config.json
cargo run -p source-excel-multisheet -- read --config config.json --catalog catalog.json
```

## Checking a connector

`cargo doctor` is an alias, in `.cargo/config.toml`, for `cargo run --quiet -p connector-doctor --`:

```sh
cargo doctor check connectors/source-excel-multisheet
cargo doctor fix connectors/source-excel-multisheet --apply
cargo doctor list-rules
```

See [tools/connector-doctor/README.md](tools/connector-doctor/README.md) and [docs/CONNECTOR_GUIDE.md](docs/CONNECTOR_GUIDE.md).

## Contributing

Ideas and issues are welcome. Code contributions here will be easier once fita runs connectors, after 0.1; until then, the [packs](https://github.com/Fita-data/fita-packs) and fita itself are better places to start.

## License

Apache License 2.0.
