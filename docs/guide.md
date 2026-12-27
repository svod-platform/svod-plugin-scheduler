# Scheduling guide

## Define a schedule

The `Schedule` type comes from `svod-plugin-jobs-pg`. Each declaration contains:

| Field | Meaning |
| --- | --- |
| `name` | Stable, nonempty schedule identifier, unique across the shared database. |
| `kind` | Nonempty ordinary job kind registered in `JobQueue`. |
| `every_seconds` | Positive interval in seconds. |
| `payload` | Bytes delivered to the ordinary handler on each run. |

At least one schedule is required when the plugin is active. Duplicate names in the same list, empty kind/name, and zero intervals are rejected at startup. A missing handler is detected when the scheduler tries to enqueue a due job (and that attempt is logged).

Register the handler during the consumer plugin's `wire` hook:

```rust
use std::sync::Arc;
use svod_kernel::{AppState, jobs::JobQueue};

fn wire(state: &AppState) {
    if let Some(queue) = state.get::<dyn JobQueue>() {
        queue.register("reports.refresh", Arc::new(|_payload| Box::pin(async move {
            // Refresh the report using idempotent application logic.
            Ok(())
        })));
    }
}
```

## Timing and durability

The plugin owns a single `job_schedules` migration, with a record of the last enqueued job ID and enqueue timestamp for each name. The first run is due immediately. Subsequent runs are measured from the preceding enqueue (not completion), and they are due only after the previous row has disappeared from the queue. This means a queued, running, retrying or dead-lettered job prevents another run with the same schedule name. Resolve terminal failures through the queue's administrator API.

The scheduler polls at the shortest configured interval or five seconds, whichever is smaller, and misses are skipped rather than replayed for every missed tick. After downtime it can enqueue a single due run instead of generating a backlog of historical interval occurrences. This is interval scheduling, not cron or calendar/time-zone alignment. Execution time depends on available workers.

The interval claim and job insertion are one PostgreSQL statement. Even when multiple scheduler processes use the same database, the row's unique name and previous job record gate duplicate enqueueing. Use the same schedule definitions on every replica. Renaming a schedule creates a new identity rather than migrating its existing interval; choose stable names. Jobs still have at-least-once execution, so handlers must be idempotent.

## Deployment and configuration

There are no scheduler-specific environment variables. Configure the database and queue described in the [Jobs PG guide](https://github.com/svod-platform/svod-plugin-jobs-pg/blob/main/README.md). Keep a PostgreSQL-backed storage provider; the scheduler manifest requires the concrete `PgJobQueue` port, so it cannot start in database-free mode while enabled.

| Kernel runtime mode (`SVOD_MODE`) | Periodic enqueueing | Execution workers |
| --- | --- | --- |
| `all` (default) | Yes | Yes |
| `scheduler` | Yes | No |
| `worker` | No | Yes |
| `api` | No | No |

A split deployment must include a worker process. The scheduler resolves the queue and looks up the registered handler before enqueueing, so handler registration is needed in scheduler processes too. The scheduling loop exits during kernel shutdown. To disable the plugin, include its ID `jobs-scheduler` in `PLUGINS_DISABLED`; this stops periodic enqueueing in that process but does not remove existing queue entries or schedule records. As with other static modules, enabling requires inclusion in the product's plugin set.

## Tests

`cargo test --all` checks schedule validation. The replica/claim integration test lives in the Jobs PG crate and needs a disposable PostgreSQL database:

```sh
cd ../svod-plugin-jobs-pg
SVOD_TEST_DATABASE_URL=postgres://localhost/svod_test cargo test replicas_share_intervals_and_claims -- --ignored
```

Source: [scheduler plugin](../src/lib.rs), [durable schedule implementation](https://github.com/svod-platform/svod-plugin-jobs-pg/blob/main/src/scheduler.rs).
