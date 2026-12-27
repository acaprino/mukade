//! Lifetime of a short-lived harness command and its helper processes.
use std::process::{Child, Command};

/// Keep the process tree alive until its caller has observed the leader's exit.
#[cfg(unix)]
pub struct ProcessTree(Child);

#[cfg(unix)]
impl ProcessTree {
    pub fn spawn(mut command: Command) -> anyhow::Result<Self> {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
        Ok(Self(command.spawn()?))
    }

    fn leader(&mut self) -> &mut Child {
        &mut self.0
    }
}

#[cfg(unix)]
impl Drop for ProcessTree {
    fn drop(&mut self) {
        if let Ok(group) = i32::try_from(self.0.id()) {
            // The child is the leader of the private group created by spawn.
            unsafe {
                libc::killpg(group, libc::SIGKILL);
            }
        }
    }
}

#[cfg(windows)]
pub struct ProcessTree(vago_core::windows_job::Job);

#[cfg(windows)]
impl ProcessTree {
    pub fn spawn(command: Command) -> anyhow::Result<Self> {
        Ok(Self(vago_core::windows_job::Job::spawn(command)?))
    }

    fn leader(&mut self) -> &mut Child {
        self.0.leader()
    }
}

impl ProcessTree {
    pub fn try_wait(&mut self) -> std::io::Result<Option<std::process::ExitStatus>> {
        self.leader().try_wait()
    }

    pub fn stop(&mut self) {
        let child = self.leader();
        let _ = child.kill();
        let _ = child.wait();
    }
}
