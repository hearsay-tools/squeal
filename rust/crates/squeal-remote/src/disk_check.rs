//! Connect-time synced write latency (026 D11), measured under the remote's Node.
use crate::{
    provider::{RemotePlaces, SshTarget},
    settings::{DiskCheck, number},
    ssh::{RunOptions, quoted_prefix, shell_quote, ssh_failure, ssh_run},
};
use squeal_worktree::WorktreeEnv;

pub const DISK_WRITES: usize = 20;
pub const DISK_BLOCK: usize = 4096;
pub const DISK_PROBE_MS: u64 = 60_000;

fn disk_script() -> String {
    format!(
        concat!(
            r#"const fs=require("fs"),path=require("path");"#,
            "const dir=process.argv[1];fs.mkdirSync(dir,{{recursive:true}});",
            r#"const file=path.join(dir,".disk-check-"+process.pid+"-"+Date.now());"#,
            r#"const c=fs.constants,dsync=typeof c.O_DSYNC==="number";"#,
            "const flags=c.O_WRONLY|c.O_CREAT|c.O_TRUNC|(dsync?c.O_DSYNC:0);",
            "const block=Buffer.alloc({block},7),ms=[];let fd=-1;",
            "try{{fd=fs.openSync(file,flags,0o600);",
            "for(let i=0;i<{writes};i++){{const t=process.hrtime.bigint();",
            "fs.writeSync(fd,block,0,{block},i*{block});if(!dsync)fs.fdatasyncSync(fd);",
            "ms.push(Number(process.hrtime.bigint()-t)/1e6);}}}}",
            "finally{{if(fd>=0)fs.closeSync(fd);fs.rmSync(file,{{force:true}});}}",
            "process.stdout.write(JSON.stringify(ms));",
        ),
        block = DISK_BLOCK,
        writes = DISK_WRITES
    )
}

#[derive(Debug, PartialEq, Clone)]
pub struct DiskProbe {
    pub median_ms: f64,
    pub samples_ms: Vec<f64>,
}

pub fn median_of(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.;
    }
    let mut sorted = samples.to_vec();
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) / 2.
    } else {
        sorted[mid]
    }
}

pub fn disk_dir(places: &RemotePlaces) -> String {
    format!("{}/squeal", places.cache)
}

fn samples(text: &str) -> Option<Vec<f64>> {
    let value = squeal_json::parse(text).ok()?;
    let samples = value.as_array()?;
    if samples.len() != DISK_WRITES {
        return None;
    }
    samples
        .iter()
        .map(|n| number(n).filter(|ms| ms.is_finite() && *ms >= 0.))
        .collect()
}

pub fn probe_disk(
    env: &WorktreeEnv,
    target: &SshTarget,
    places: &RemotePlaces,
    deadline_ms: u64,
) -> Result<DiskProbe, String> {
    let command = [
        places.node.as_str(),
        "-e",
        &disk_script(),
        &disk_dir(places),
    ]
    .map(shell_quote)
    .join(" ");
    let ran = ssh_run(env, target, &command, RunOptions::new(deadline_ms));
    let what = format!("could not measure the disk of {}", target.destination);
    if ran.code != Some(0) {
        return Err(ssh_failure(&what, &ran));
    }
    let samples_ms = samples(&ran.stdout).ok_or_else(|| {
        format!(
            "{what}: its Node printed {}",
            quoted_prefix(&ran.stdout, 200)
        )
    })?;
    Ok(DiskProbe {
        median_ms: median_of(&samples_ms),
        samples_ms,
    })
}

pub fn degraded_text(median_ms: f64, max_write_ms: f64) -> String {
    fn shown(ms: f64) -> String {
        squeal_json::number(if ms >= 10. {
            ms.round()
        } else {
            (ms * 10.).round() / 10.
        })
    }
    format!(
        "degraded disk: {} ms/sync, limit {} ms",
        shown(median_ms),
        shown(max_write_ms)
    )
}

#[derive(Debug, PartialEq)]
pub enum DiskVerdict {
    Skipped,
    Healthy(DiskProbe),
    Slow { probe: DiskProbe, text: String },
    Unmeasured(String),
}

pub fn judge_disk(
    check: DiskCheck,
    probe: impl FnOnce() -> Result<DiskProbe, String>,
) -> DiskVerdict {
    if !check.enabled {
        return DiskVerdict::Skipped;
    }
    match probe() {
        Err(why) => DiskVerdict::Unmeasured(why),
        Ok(probe) if probe.median_ms <= check.max_write_ms => DiskVerdict::Healthy(probe),
        Ok(probe) => DiskVerdict::Slow {
            text: degraded_text(probe.median_ms, check.max_write_ms),
            probe,
        },
    }
}
