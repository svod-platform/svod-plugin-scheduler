# svod-plugin-scheduler

Periodic scheduling for the SVOD PostgreSQL job queue. Declare intervals in your product; the plugin enqueues due jobs and leaves execution, retries and persistence to Jobs PG.

## Features

- Declarative intervals and job payloads.
- Shared schedule state and atomic enqueueing across replicas.
- No overlapping queued/running runs for the same schedule.
- Startup validation for names and nonzero intervals.
- Respect for scheduler-only runtime mode and graceful drain.

## Getting started

Register the PostgreSQL queue and scheduler in your product. Register a matching ordinary job handler during the consumer's `wire` hook.

```rust
use svod_kernel::plugin::Plugin;
use svod_plugin_jobs_pg::{JobsPgPlugin, Schedule};
use svod_plugin_scheduler::JobSchedulerPlugin;

fn plugins() -> Vec<Box<dyn Plugin>> {
    vec![
        Box::new(JobsPgPlugin),
        Box::new(JobSchedulerPlugin::new(vec![Schedule {
            name: "daily-reports",
            kind: "reports.refresh",
            every_seconds: 86_400,
            payload: Vec::new(),
        }])),
    ]
}
```

Requires [svod-plugin-jobs-pg](https://github.com/svod-platform/svod-plugin-jobs-pg) 0.3.x and the PostgreSQL-backed host storage. See the [scheduling guide](docs/guide.md) for handler registration, schedule semantics and deployment.

## Build from source

SVOD crates currently use sibling-directory Cargo path dependencies. Check out compatible source revisions together rather than assuming these modules are distributed as registry packages. This crate uses kernel 0.4.x and Rust edition 2024. The kernel uses svod-tracing 0.1.x.

Install a current stable Rust toolchain (including rustfmt and Clippy), and the native PostgreSQL development library if required by the kernel dependencies. For Debian or Ubuntu: `sudo apt-get install libpq-dev`.

From a new development directory:

```sh
git clone https://github.com/svod-platform/svod-tracing.git
git clone https://github.com/svod-platform/svod-kernel.git
git clone https://github.com/svod-platform/svod-plugin-jobs-pg.git
git clone https://github.com/svod-platform/svod-plugin-scheduler.git
cd svod-plugin-scheduler
cargo test --all
```

For a product checked out as a sibling directory, add these entries to its `Cargo.toml`:

```toml
[dependencies]
svod-kernel = { version = "0.4", path = "../svod-kernel" }
svod-plugin-scheduler = { version = "0.1", path = "../svod-plugin-scheduler" }
svod-plugin-jobs-pg = { version = "0.3", path = "../svod-plugin-jobs-pg" }
```

For development, also run `cargo fmt --all -- --check` and `cargo clippy --all-targets --all-features -- -D warnings`.

See the [SVOD platform overview](https://github.com/svod-platform) for the architecture and complete module list.

See the [SVOD workspace setup and dependency map](https://github.com/svod-platform/.github/blob/main/docs/workspace.md) for the full source checkout.

## License

Licensed under the [Apache License 2.0](LICENSE). See [NOTICE](NOTICE) for attribution.

Applications built on SVOD may optionally include the attribution **Powered by SVOD**.
