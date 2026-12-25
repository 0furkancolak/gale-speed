//! Commands that keep or read results.

use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::Duration;

use super::plan::{PlanFlags, TestPlan};
use super::target::{Target, TargetFlags};
use super::values::{Arguments, parse_within, required};

const DEFAULT_DURATION_SECS: u16 = 3;
const DEFAULT_EVERY_SECS: u64 = 300;
const EVERY_LIMITS_SECS: RangeInclusive<u64> = 1..=86_400;
const DEFAULT_HISTORY_LIMIT: usize = 20;

#[derive(Debug, PartialEq, Eq)]
pub struct MonitorOptions {
    pub target: Target,
    pub plan: TestPlan,
    pub csv: PathBuf,
    /// From the start of one round to the start of the next.
    pub every: Duration,
    /// Goes on until it is stopped when empty.
    pub count: Option<u32>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct HistoryOptions {
    pub limit: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Comparison {
    LastTwo,
    /// Numbers from the history or paths.
    Chosen(String, String),
}

pub fn parse_monitor(mut rest: Arguments) -> Result<MonitorOptions, String> {
    let mut target = TargetFlags::new();
    let mut plan = PlanFlags::new();
    let mut csv = None;
    let mut every_secs = DEFAULT_EVERY_SECS;
    let mut count = None;
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--csv" => csv = Some(required(&argument, rest.next())?.into()),
            "--every" => every_secs = parse_within(&argument, rest.next(), EVERY_LIMITS_SECS)?,
            "--count" => count = Some(parse_within(&argument, rest.next(), 1..=u32::MAX)?),
            _ if plan.accept(&argument, &mut rest)? => {}
            _ => target.accept(argument, &mut rest)?,
        }
    }
    Ok(MonitorOptions {
        target: target.finish()?,
        plan: plan.finish(DEFAULT_DURATION_SECS)?,
        csv: csv.ok_or("monitor needs --csv FILE")?,
        every: Duration::from_secs(every_secs),
        count,
    })
}

pub fn parse_history(mut rest: Arguments) -> Result<HistoryOptions, String> {
    let mut options = HistoryOptions { limit: DEFAULT_HISTORY_LIMIT };
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--limit" => options.limit = parse_within(&argument, rest.next(), 1..=usize::MAX)?,
            _ => return Err(format!("unexpected argument {argument:?}")),
        }
    }
    Ok(options)
}

pub fn parse_comparison(rest: Arguments) -> Result<Comparison, String> {
    let names: Vec<String> = rest.collect();
    if let Some(option) = names.iter().find(|name| name.starts_with('-')) {
        return Err(format!("unknown option {option:?}"));
    }
    match <[String; 2]>::try_from(names) {
        Ok([before, after]) => Ok(Comparison::Chosen(before, after)),
        Err(names) if names.is_empty() => Ok(Comparison::LastTwo),
        Err(_) => Err("compare needs two results, or none for the last two".to_owned()),
    }
}
