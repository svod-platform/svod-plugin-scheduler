//! Periodic enqueueing only. Jobs PG owns durable interval claims, execution and retries.
use std::{collections::HashSet, sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use svod_kernel::{
    AppState,
    migrations::Migration,
    platform::{Platform, Port},
    plugin::{Plugin, PluginDep, PluginManifest},
    runtime,
};
use svod_plugin_jobs_pg::{PgJobQueue, SCHEDULE_MIGRATIONS, Schedule};

pub struct JobSchedulerPlugin(Arc<[Schedule]>);

impl JobSchedulerPlugin {
    pub fn new(schedules: Vec<Schedule>) -> Self {
        Self(schedules.into())
    }

    fn validate(&self) -> Result<()> {
        ensure!(!self.0.is_empty(), "No schedules configured");
        let mut names = HashSet::new();
        for schedule in self.0.iter() {
            ensure!(
                !schedule.name.trim().is_empty() && !schedule.kind.trim().is_empty(),
                "Empty schedule name or job kind"
            );
            ensure!(
                names.insert(schedule.name),
                "Duplicate schedule: {}",
                schedule.name
            );
            ensure!(
                schedule.every_seconds > 0,
                "Zero interval: {}",
                schedule.name
            );
        }
        Ok(())
    }
}

#[async_trait::async_trait]
impl Plugin for JobSchedulerPlugin {
    fn manifest(&self) -> PluginManifest {
        PluginManifest {
            id: "jobs-scheduler",
            name: "Scheduled jobs",
            version: env!("CARGO_PKG_VERSION"),
            kernel: "0.4",
            default_enabled: true,
            deps: &[PluginDep {
                id: "jobs-pg",
                version: "0.3",
            }],
            requires: &[PgJobQueue::NAME],
            provides: &[],
            features: &["jobs-scheduler"],
        }
    }

    fn migrations(&self) -> &'static [Migration] {
        SCHEDULE_MIGRATIONS
    }

    fn routes(&self) -> axum::Router<AppState> {
        axum::Router::new()
    }

    async fn provide_ports(&self, platform: &mut Platform) -> Result<()> {
        self.validate()?;
        platform
            .get::<PgJobQueue>()
            .context("Register Jobs PG before the scheduler")?;
        Ok(())
    }

    fn wire(&self, state: &AppState) {
        if !runtime::scheduling_enabled() {
            return;
        }
        let weak = Arc::downgrade(state);
        let schedules = self.0.clone();
        tokio::spawn(async move {
            let poll = schedules.iter().fold(5, |n, s| n.min(s.every_seconds));
            let mut tick = tokio::time::interval(Duration::from_secs(u64::from(poll)));
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tokio::select! {
                    _ = runtime::shutdown() => return,
                    _ = tick.tick() => (),
                }
                let Some(queue) = weak.upgrade().and_then(|state| state.get::<PgJobQueue>()) else {
                    return;
                };
                for schedule in schedules.iter() {
                    if let Err(error) = schedule.enqueue_due(&queue).await {
                        tracing::warn!(schedule = schedule.name, %error, "Failed to enqueue scheduled job");
                    }
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_ambiguous_intervals() {
        let schedule = |every_seconds| Schedule {
            name: "daily",
            kind: "sync",
            every_seconds,
            payload: vec![],
        };
        assert!(
            JobSchedulerPlugin::new(vec![schedule(0)])
                .validate()
                .is_err()
        );
        assert!(
            JobSchedulerPlugin::new(vec![schedule(10), schedule(20)])
                .validate()
                .is_err()
        );
    }
}
