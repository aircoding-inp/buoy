//! Writes down when Windows presents and shows pictures (ETW), into a file. PresentMon reads that file afterwards.
//! Letting PresentMon watch live would be simpler, but it opens a handle to the game's process; this does not.
//! Which events are needed, and at which level and keyword, is taken from PresentMon 2.6.1, PresentMonTraceSession.cpp.
use crate::win::Res;
use std::path::Path;
use windows::Win32::System::{Diagnostics::Etw::*, Threading::*};
use windows_core::{w, GUID, PCWSTR};

const NAME: PCWSTR = w!("BuoyFramecheck");
pub const LARGEST_MB: u32 = 8192;
struct Source { id: u128, level: u8, any: u64, all: u64, events: &'static [u16] }
const SOURCES: [Source; 4] = [
    // DxgKrnl: blits, flips, planes, vertical syncs, present history, queue packets; contexts, devices and DMA packets for GPU time.
    // Its Performance keyword (0x4000…) is left out on purpose: PresentMon notes that filtering by it costs speed.
    Source { id: 0x802ec45a_1e99_4b83_9920_87c98277ba9d, level: 4, any: 0x0800_0841, all: 0, events: &[0xab, 0xa6, 0x1f5, 0xa8, 0x10a, 0xfc, 0x17e, 0x111, 0x74, 0x103, 0xb8, 0xac, 0xd7, 0xb2, 0xf4, 0xb4, 0x11, 0x20, 0x1e, 0x1f, 0x1d, 0x1b, 0x1c, 0x1a8, 0x1a6, 0xb1, 0xaf] },
    // Win32k: composition surfaces
    Source { id: 0x8c416c79_d49b_4f01_a467_e56d3aa8234c, level: 4, any: 0x8000_0004_0000_1000, all: 0x8000_0000_0000_1000, events: &[0xc9, 0x12d] },
    // Dwm-Core: what the desktop composes
    Source { id: 0x9e9bba3c_2e38_40cb_99f4_9e8281425164, level: 5, any: 0x8000_0000_0000_0081, all: 0, events: &[0x40, 0x0f, 0xc4, 0x45, 0x46, 0x65] },
    // DXGI: Present
    Source { id: 0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9, level: 0, any: 0x8000_0000_0000_0002, all: 0x8000_0000_0000_0002, events: &[0x2a, 0x2b, 0x37, 0x38] },
];

#[repr(C)]
struct Properties { p: EVENT_TRACE_PROPERTIES, name: [u16; 64], file: [u16; 520] }
fn properties(file: Option<&Path>) -> Box<Properties> {
    let mut b = Box::new(Properties { p: Default::default(), name: [0; 64], file: [0; 520] });
    b.p.Wnode.BufferSize = size_of::<Properties>() as u32;
    b.p.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    b.p.Wnode.ClientContext = 1; // performance counter as clock
    b.p.LoggerNameOffset = std::mem::offset_of!(Properties, name) as u32;
    b.p.LogFileNameOffset = std::mem::offset_of!(Properties, file) as u32;
    if let Some(f) = file {
        use std::os::windows::ffi::OsStrExt;
        for (to, c) in b.file.iter_mut().take(519).zip(f.as_os_str().encode_wide()) { *to = c; }
        b.p.LogFileMode = EVENT_TRACE_FILE_MODE_SEQUENTIAL;
        b.p.MaximumFileSize = LARGEST_MB;
        b.p.BufferSize = 256; // KB
        b.p.MinimumBuffers = 64;
        b.p.MaximumBuffers = 256;
    }
    b
}
/// Ends the recording of this name, whoever started it. Gives the number of events that got lost.
pub fn stop() -> Option<u32> {
    let mut p = properties(None);
    unsafe { ControlTraceW(CONTROLTRACE_HANDLE::default(), NAME, &mut p.p, EVENT_TRACE_CONTROL_STOP) }.is_ok().then_some(p.p.EventsLost + p.p.LogBuffersLost)
}

pub struct Trace;
impl Trace {
    pub fn start(file: &Path) -> Res<Trace> {
        stop(); // one left over from a killed run
        let mut p = properties(Some(file));
        let mut h = CONTROLTRACE_HANDLE::default();
        unsafe { StartTraceW(&mut h, NAME, &mut p.p) }.ok().map_err(|e| format!("开不了事件记录：{}。当前账户要在“性能日志用户”组里", e.message()))?;
        let trace = Trace;
        for s in &SOURCES {
            // EVENT_FILTER_EVENT_ID: FilterIn, Reserved, Count, then the numbers
            let mut ids: Vec<u16> = vec![1, s.events.len() as u16];
            ids.extend(s.events);
            let mut d = EVENT_FILTER_DESCRIPTOR { Ptr: ids.as_ptr() as u64, Size: (ids.len() * 2) as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
            let e = ENABLE_TRACE_PARAMETERS { Version: ENABLE_TRACE_PARAMETERS_VERSION_2, EnableProperty: EVENT_ENABLE_PROPERTY_IGNORE_KEYWORD_0, EnableFilterDesc: &mut d, FilterDescCount: 1, ..Default::default() };
            let id = GUID::from_u128(s.id);
            unsafe { EnableTraceEx2(h, &id, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, s.level, s.any, s.all, 0, Some(&e)) }.ok().map_err(|e| format!("开不了事件记录：{}", e.message()))?;
            // the devices and contexts that exist already
            if s.events.contains(&0x20) { let _ = unsafe { EnableTraceEx2(h, &id, EVENT_CONTROL_CODE_CAPTURE_STATE.0, s.level, 0x840, 0x840, 0, Some(&e)) }; }
        }
        Ok(trace)
    }
}
impl Trace {
    /// Gives the number of events that got lost.
    pub fn end(self) -> Option<u32> { let n = stop(); std::mem::forget(self); n }
}
impl Drop for Trace { fn drop(&mut self) { stop(); } }
/// Is the recording still running? It ends by itself when the file is full.
pub fn alive() -> bool { unsafe { ControlTraceW(CONTROLTRACE_HANDLE::default(), NAME, &mut properties(None).p, EVENT_TRACE_CONTROL_QUERY) }.is_ok() }

/// Closing the console or Ctrl+C must not leave the recording running.
pub fn stop_when_closed() {
    unsafe extern "system" fn ended(_: u32) -> windows_core::BOOL { stop(); ExitProcess(2) }
    unsafe { let _ = windows::Win32::System::Console::SetConsoleCtrlHandler(Some(ended), true); }
}
/// The frames of one process out of a recording, as PresentMon sees them.
pub fn frames(tool: &Path, trace: &Path, pid: u32, out: &Path) -> Res<()> {
    // under another name until it is whole: a file cut short would be taken for the real one next time
    let part = out.with_extension("part");
    let o = std::process::Command::new(tool).arg("--etl_file").arg(trace).args(["--process_id", &pid.to_string(), "--qpc_time", "--no_console_stats", "--stop_existing_session", "--session_name", "BuoyFramecheckRead", "--output_file"]).arg(&part).stdin(std::process::Stdio::null()).output()?;
    if !o.status.success() || !part.exists() { return Err(format!("PresentMon 读不了记录：{}", String::from_utf8_lossy(&o.stderr).trim()).into()); }
    Ok(std::fs::rename(part, out)?)
}
