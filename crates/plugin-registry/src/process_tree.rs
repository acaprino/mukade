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
pub struct ProcessTree(Box<dyn process_wrap::std::ChildWrapper>);

#[cfg(windows)]
impl ProcessTree {
    pub fn spawn(command: Command) -> anyhow::Result<Self> {
        use process_wrap::std::{CommandWrap, CreationFlags, JobObject, KillOnDrop};
        // JobObject starts suspended and resumes only after attaching the job.
        Ok(Self(
            CommandWrap::from(command)
                .wrap(CreationFlags(0x0800_0000))
                .wrap(JobObject)
                .wrap(KillOnDrop)
                .spawn()?,
        ))
    }

    fn leader(&mut self) -> &mut Child {
        // SAFETY: callers only poll or stop the leader and take its pipes. The child
        // stays in its job and the wrapper retains ownership until teardown.
        unsafe { self.0.try_inner_child_mut() }.expect("JobObject wraps a native child")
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
