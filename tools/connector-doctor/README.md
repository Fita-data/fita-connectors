# connector-doctor

Checks that a connector works as a plug and play Airbyte connector. It finds every problem it knows about, fixes the simple ones, and explains the rest so a person can fix them.

```sh
cargo doctor check connectors/source-excel-multisheet
cargo doctor fix connectors/source-excel-multisheet           # shows the diffs
cargo doctor fix connectors/source-excel-multisheet --apply   # writes them
cargo doctor list-rules
cargo doctor explain R009
```

`cargo doctor` is an alias from `.cargo/config.toml` for `cargo run --quiet -p connector-doctor --`.

`check` exits with 1 when an error remains, 0 when only warnings or nothing remain, and 2 when the doctor itself fails. The full report, with evidence and diffs, is written to `target/doctor/<connector>/report.md` and `report.json`, or to `--out <dir>`.

## What it checks

The doctor builds the connector, runs `spec`, `check`, `discover` and `read` with the configs of the connector's `doctor.yml`, and checks the results in eight layers. `list-rules` prints every rule.

| Layer | Checks |
| --- | --- |
| wire | Every stdout line of every run is a JSON object that follows the official protocol, with the payload under the official key and no unknown keys. |
| tolerance | The connector accepts every catalog and state the platform may send: every destination sync mode, null optional fields, fields from newer protocol versions, states with record counts, states of removed streams, the legacy state object. |
| spec | One SPEC message, a valid config schema, secrets marked, titles and descriptions, oneOf discriminators, valid defaults, no local paths the container cannot see. |
| check | Valid configs succeed. Invalid configs report FAILED with a message that names the problem, and do not crash. |
| discover | The catalog checks of Airbyte's standard tests: unique streams, valid schemas, primary keys and cursors that exist, supported types. |
| read | Records match their schema and keys, states and stream statuses come in order with correct record counts, the next sync reads everything again, a resumed attempt continues where it stopped, keys are stable, secrets never appear in the output. |
| packaging | Workspace member, builds, connector layout, tests only in `tests/`, README, Dockerfile and metadata.yaml for Airbyte. |
| data | Test data is synthetic: no real emails, tax ids, IBANs or keys. |

The reference is the official protocol in `schema/airbyte_protocol.json`. The official schema accepts unknown keys and makes almost every field optional, so a message with `connection_status` instead of `connectionStatus` passes it. The doctor uses it strictly for what connectors emit and leniently for what they accept.

## How fixes work

Every finding has one of three fix classes.

- **auto**: the doctor knows the fix. Examples: a serde field that serializes to the wrong key, an enum missing protocol values, a missing Dockerfile, metadata.yaml or README, a stale version or config table, a missing title in the spec.
- **decision**: the fix is mechanical but a person picks the option or writes the text. Examples: whether a field is a secret, the Docker repository, the README sections only a person can write. `fix --apply` asks in the terminal; with `--input never` they stay in the report.
- **manual**: a person has to change the connector. The report says what is wrong, where, why it breaks Airbyte, what was seen, and what to do.

`fix` only shows diffs. `fix --apply` needs a clean git tree (or `--allow-dirty`) and applies one fix at a time:

1. Rust files are edited at the exact place found by parsing them with `syn`, then formatted with rustfmt.
2. Every package with a touched Rust file, and the connector, must pass `cargo test`.
3. The connector is checked again. The finding must be gone and no new finding of the same rule may appear.
4. If any step fails, the files are restored and the finding becomes manual, with the reason.

Renaming a serialized key also updates test code that asserts the old key, because the official protocol decides which one is right. The diff shows those changes.

## doctor.yml

Each connector has a `doctor.yml` next to its `Cargo.toml`. Use synthetic data only.

```yaml
version: 1
setup:
  example: doctor_fixtures        # cargo example that writes fixtures into the dir it gets as argument
configs:                          # configs that must work; the first drives discover and read
  - name: two sheets
    config:
      path: "{fixtures}/book.xlsx"   # {fixtures} is replaced by the fixture directory
invalid_configs:                  # configs check must reject with FAILED
  - name: missing file
    config: {path: "{fixtures}/missing.xlsx"}
    expect_message: missing.xlsx  # text the failure message must contain
read:
  streams: [Customers, Products]  # default: every discovered stream
  expect_records: {Customers: 3, Products: 2500}
  empty_streams: []               # streams allowed to return nothing
  validate_schema: true
env: {}                           # environment variables for the connector process
timeout_seconds: 120
```

`config_file: path.json` can replace `config:` in any entry. `setup` can also be `command: [...]`, run from the connector directory. Without `setup`, the `doctor_fixtures` example runs when the connector has one. Unknown keys are errors, so a typo never switches a check off silently.

The doctor also reads Airbyte's `acceptance-test-config.yml`, with exactly the entry keys Airbyte's standard tests accept. We compared both on the Excel connector by planting bugs: doctor.yml caught 4 of 4, the acceptance format 2 of 4, because it cannot state expected error messages or record counts. It also has no place for fixture setup. So connectors use doctor.yml.

## How the code is organised

```
src/
  cli/            command line: arguments, one handler per command, the git check
  execution/      building and running the connector: process, runner, cargo, fixtures, context
  rules/          one Check per layer; each declares its rules next to the code that finds them
    spec/         per-field rules (PropertyRule), oneOf options, local paths, secret names
    read/         records, checkpoints, platform re-runs, secret leaks
    packaging/    one module per file: workspace, layout, README, Dockerfile, metadata, ...
    tolerance/    input variants and the diagnosis of rejections
  fix/            plans, the Fixer strategies (fixers/), transaction, verifier, engine
  rust/           Rust sources: file, text edits, serde case conventions, serde attributes, model
  spec_source/    where the spec is written: JSON file or json! block (SpecSource)
  scenario/       doctor.yml and acceptance-test-config.yml (ScenarioFormat)
  report/         terminal, Markdown and JSON renderers (Renderer)
  finding.rs, project.rs, protocol.rs, prompt.rs, file_edit.rs, templates.rs
```

Things that vary are strategies behind a small trait, picked by a factory or a registry:

| Trait | Implementations | Picked by |
| --- | --- | --- |
| `rules::Check` | one per layer | `rules::registry()` |
| `rules::spec::properties::PropertyRule` | one per field rule | `PROPERTY_RULES` |
| `fix::Fixer` | one per kind of `FixPlan` | `fix::fixer_for(plan)` |
| `rust::case::CaseConvention` | one per serde `rename_all` value | `case_convention(name)` |
| `spec_source::SpecSource` | JSON file, `json!` block | `find_spec_source(project, spec)` |
| `scenario::ScenarioFormat` | `doctor.yml`, `acceptance-test-config.yml` | `scenario::load(path)` |
| `report::Renderer` | terminal, Markdown, JSON | the caller |

### Adding a rule

1. Pick the check of its layer in `src/rules/` and add a `rule!(...)` line to its `RULES`: id, layer, usual fix class, title, and why it matters for Airbyte.
2. Emit a `Finding` with that id from the check. Give it a stable `key`, evidence, and either `.auto(plan)`, `.decide(decision)` or `.manual(text)`.
3. For a rule on single config fields, implement `PropertyRule` in `rules/spec/properties.rs` and add it to `PROPERTY_RULES`.
4. Add a fault to `tools/mock-source` that breaks the rule, and its case to `tests/checks.rs`. The healthy mock must still report nothing.

### Adding a kind of fix

1. Add a variant to `FixPlan` in `src/fix/plan.rs`, with a `describe` text.
2. Implement `Fixer` for it in `src/fix/fixers/` and return it from `fixer_for`. A fixer only computes `FileEdit`s; writing, verifying and rolling back is done for it.
3. Test the fixer in `tests/unit/fix/` and the plan end to end in `tests/engine.rs`.

## Tests

Tests live in `tests/`, never in `src/`; rule P010 enforces the same for connectors.

| File | What it covers |
| --- | --- |
| `tests/unit/` | One binary with a module per source module, through the public API. |
| `tests/checks.rs` | Every rule against `tools/mock-source`, a connector that breaks one rule per fault on demand. The healthy mock must report nothing. |
| `tests/engine.rs` | The fix engine with a fake recheck: fixed, reverted, failed, planned and skipped, for every kind of plan. |
| `tests/fixer.rs` | `fix --apply` on a copy of `tests/fixtures/broken-workspace`, a protocol crate with the bugs the real one had. |
| `tests/packaging.rs` | Packaging and data rules and their fixes, on copies of the same fixture. |
| `tests/cli.rs` | The command line as a process. |

```sh
cargo test -p connector-doctor                 # everything
cargo test -p connector-doctor --test unit     # unit tests only, fast
```

The fixture keeps its tests inside `src/` on purpose: it stands for a connector that does not follow the conventions yet.

## Updating the protocol

`schema/airbyte_protocol.json` is generated from the `airbyte-protocol-models` Python package (MIT license, see `schema/LICENSE-airbyte-protocol-models.txt`). To move to a newer protocol, follow the steps at the top of `schema/generate.py`, then run the tests. `Protocol::from_schema` loads another schema for experiments.

## Not covered yet

Checks that need Docker, like running `spec` inside the built image, and checks against a running Airbyte instance.
