use std::{collections::VecDeque, sync::Mutex};

#[derive(serde::Serialize)]
pub struct Entry {
    context: &'static str,
    message: String,
}

static ENTRIES: Mutex<VecDeque<Entry>> = Mutex::new(VecDeque::new());

pub fn error(context: &'static str, error: impl std::fmt::Display) {
    let mut entries = ENTRIES.lock().unwrap_or_else(|error| error.into_inner());
    if entries.len() >= 250 {
        entries.pop_front();
    }
    entries.push_back(Entry {
        context,
        message: error.to_string(),
    });
}

#[tauri::command]
pub fn take_native_diagnostics() -> Vec<Entry> {
    ENTRIES
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .drain(..)
        .collect()
}

use std::{fs, io::Write, path::PathBuf, sync::OnceLock};
static TRACE: OnceLock<PathBuf> = OnceLock::new();
static WRITER: Mutex<()> = Mutex::new(());
pub fn start_trace(folder: PathBuf) {
    if fs::create_dir_all(&folder).is_ok() {
        let _ = TRACE.set(folder.join("memory.log"));
        #[cfg(windows)]
        let _ = std::thread::Builder::new()
            .name("memory-monitor".into())
            .spawn(|| loop {
                sample_processes();
                std::thread::sleep(std::time::Duration::from_secs(5));
            });
        trace(&format!(
            "start version={} pid={}",
            env!("CARGO_PKG_VERSION"),
            std::process::id()
        ));
    }
}
pub fn trace(event: &str) {
    let Some(path) = TRACE.get() else { return };
    let Ok(_lock) = WRITER.lock() else { return };
    if fs::metadata(path).is_ok_and(|m| m.len() > 2_000_000) {
        let _ = fs::rename(path, path.with_extension("previous.log"));
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    if let Ok(mut file) = fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{now} {event}");
    }
}
#[tauri::command]
pub async fn memory_sample(event: u8, metrics: [u64; 8]) {
    trace(&format!("event={event} heap={} limit={} visible={} pixels={} revisions={} history={} bytes={} online={}",metrics[0],metrics[1],metrics[2],metrics[3],metrics[4],metrics[5],metrics[6],metrics[7]));
}

// Runs independently of the renderer so stalls and process exits remain observable.
#[cfg(windows)]
fn sample_processes() {
    use std::mem::size_of;
    use windows::Win32::{
        Foundation::CloseHandle,
        System::{Diagnostics::ToolHelp::*, ProcessStatus::*, SystemInformation::*, Threading::*},
    };
    let pid = std::process::id();
    let mut processes = vec![pid];
    let mut children = std::collections::HashMap::<u32, Vec<u32>>::new();
    let mut totals = [0usize; 2];
    let mut largest = 0;
    let mut memory = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: all output buffers have their declared sizes, and handles are closed
    // immediately after the last call that uses them, including on query failure.
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut memory);
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return;
        };
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut next = Process32FirstW(snapshot, &mut entry);
        while next.is_ok() {
            let end = entry
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(entry.szExeFile.len());
            if String::from_utf16_lossy(&entry.szExeFile[..end])
                .eq_ignore_ascii_case("msedgewebview2.exe")
            {
                children
                    .entry(entry.th32ParentProcessID)
                    .or_default()
                    .push(entry.th32ProcessID);
            }
            next = Process32NextW(snapshot, &mut entry);
        }
        let _ = CloseHandle(snapshot);
        let mut index = 0;
        while index < processes.len() {
            let id = processes[index];
            index += 1;
            if let Some(ids) = children.remove(&id) {
                processes.extend(ids);
            }
            let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) else {
                continue;
            };
            let mut counters = PROCESS_MEMORY_COUNTERS_EX::default();
            let size = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            if GetProcessMemoryInfo(handle, (&raw mut counters).cast(), size).is_ok() {
                totals[usize::from(id != pid)] += counters.PrivateUsage;
                if id != pid {
                    largest = largest.max(counters.PrivateUsage);
                }
            }
            let _ = CloseHandle(handle);
        }
    }
    trace(&format!(
        "native={} webview={} largest={} children={} freeRAM={} commitAvailable={}",
        totals[0],
        totals[1],
        largest,
        processes.len() - 1,
        memory.ullAvailPhys,
        memory.ullAvailPageFile
    ));
}
