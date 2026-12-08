use sysinfo::{Pid, System};

#[derive(Debug, Clone)]
pub struct ResourceLimits {
    pub max_cpu_percent: f32,
    pub suspend_threshold: f32,
    pub check_interval_secs: u64,
    pub priority_boost_low: bool,
}

impl Default for ResourceLimits {
    fn default() -> Self {
        Self {
            max_cpu_percent: 50.0,
            suspend_threshold: 80.0,
            check_interval_secs: 10,
            priority_boost_low: true,
        }
    }
}

pub struct ResourceMonitor {
    limits: ResourceLimits,
    sys: System,
    suspended: Vec<Pid>,
}

impl ResourceMonitor {
    pub fn new(limits: ResourceLimits) -> Self {
        Self {
            limits,
            sys: System::new_all(),
            suspended: Vec::new(),
        }
    }

    pub fn tick(&mut self, target_names: &[&str]) -> Vec<(String, f32, u64)> {
        self.sys.refresh_all();
        let mut results = Vec::new();

        for (pid, process) in self.sys.processes() {
            let name = process.name().to_string_lossy().to_string();
            let cmd = process.cmd().join(" ");

            let is_ours = target_names.iter().any(|t| cmd.contains(t))
                || name.contains("python") && cmd.contains("bot.main")
                || name.contains("uvicorn");

            if !is_ours {
                continue;
            }

            let cpu = process.cpu_usage();
            let mem = process.memory();
            results.push((name.clone(), cpu, mem));

            if cpu > self.limits.suspend_threshold && !self.suspended.contains(pid) {
                self.suspend_process(pid);
                self.suspended.push(*pid);
            } else if cpu < self.limits.suspend_threshold / 2.0
                && self.suspended.contains(pid)
            {
                self.resume_process(pid);
                self.suspended.retain(|p| p != pid);
            }

            if cpu < 20.0 && self.limits.priority_boost_low {
                self.set_high_priority(pid);
            } else if cpu > 60.0 {
                self.set_normal_priority(pid);
            }
        }

        results
    }

    #[cfg(windows)]
    fn suspend_process(&self, pid: Pid) {
        unsafe {
            use winapi::um::handleapi::CloseHandle;
            use winapi::um::processthreadsapi::{OpenThread, SuspendThread};
            use winapi::um::tlhelp32::{
                CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD,
            };
            use winapi::um::winnt::{THREAD_SUSPEND_RESUME, THREADENTRY32};

            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snapshot.is_null() {
                return;
            }

            let mut entry: THREADENTRY32 = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;

            if Thread32First(snapshot, &mut entry) != 0 {
                loop {
                    if entry.th32OwnerProcessID == pid.as_u32() {
                        let handle = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                        if !handle.is_null() {
                            SuspendThread(handle);
                            CloseHandle(handle);
                        }
                    }
                    if Thread32Next(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
        }
    }

    #[cfg(unix)]
    fn suspend_process(&self, pid: Pid) {
        unsafe {
            libc::kill(pid.as_u32() as i32, libc::SIGSTOP);
        }
    }

    #[cfg(windows)]
    fn resume_process(&self, pid: Pid) {
        unsafe {
            use winapi::um::handleapi::CloseHandle;
            use winapi::um::processthreadsapi::{OpenThread, ResumeThread};
            use winapi::um::tlhelp32::{
                CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD,
            };
            use winapi::um::winnt::{THREAD_SUSPEND_RESUME, THREADENTRY32};

            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
            if snapshot.is_null() {
                return;
            }

            let mut entry: THREADENTRY32 = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<THREADENTRY32>() as u32;

            if Thread32First(snapshot, &mut entry) != 0 {
                loop {
                    if entry.th32OwnerProcessID == pid.as_u32() {
                        let handle = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
                        if !handle.is_null() {
                            ResumeThread(handle);
                            CloseHandle(handle);
                        }
                    }
                    if Thread32Next(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
        }
    }

    #[cfg(unix)]
    fn resume_process(&self, pid: Pid) {
        unsafe {
            libc::kill(pid.as_u32() as i32, libc::SIGCONT);
        }
    }

    #[cfg(windows)]
    fn set_high_priority(&self, pid: Pid) {
        unsafe {
            use winapi::um::handleapi::CloseHandle;
            use winapi::um::processthreadsapi::{OpenProcess, SetPriorityClass};
            use winapi::um::winnt::{HIGH_PRIORITY_CLASS, PROCESS_SET_INFORMATION};

            let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, pid.as_u32());
            if !handle.is_null() {
                SetPriorityClass(handle, HIGH_PRIORITY_CLASS);
                CloseHandle(handle);
            }
        }
    }

    #[cfg(unix)]
    fn set_high_priority(&self, _pid: Pid) {}

    fn set_normal_priority(&self, _pid: Pid) {
        #[cfg(windows)]
        unsafe {
            use winapi::um::handleapi::CloseHandle;
            use winapi::um::processthreadsapi::{OpenProcess, SetPriorityClass};
            use winapi::um::winnt::{NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION};

            let handle = OpenProcess(PROCESS_SET_INFORMATION, 0, _pid.as_u32());
            if !handle.is_null() {
                SetPriorityClass(handle, NORMAL_PRIORITY_CLASS);
                CloseHandle(handle);
            }
        }
    }
}