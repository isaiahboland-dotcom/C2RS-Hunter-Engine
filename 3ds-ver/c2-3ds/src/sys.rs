//! Timing, the text console, memory and floating-point setup.

pub(crate) fn ticks() -> u64 {
    unsafe { ctru_sys::svcGetSystemTick() }
}

/// ARM11 ticks per second (`SYSCLOCK_ARM11`).
pub(crate) const TICKS_PER_SEC: f64 = 268_111_856.0;

/// Milliseconds for `Hunt::prof`.
pub(crate) fn clock_ms() -> f64 {
    ticks() as f64 / TICKS_PER_SEC * 1000.0
}

/// The text console back on the bottom screen, which may be the GPU's.
pub(crate) fn text_console() {
    unsafe {
        ctru_sys::gfxSetDoubleBuffering(ctru_sys::GFX_BOTTOM, false);
        ctru_sys::consoleInit(ctru_sys::GFX_BOTTOM, std::ptr::null_mut());
    }
}

/// Out of memory: say so and wait, instead of the default abort (which the
/// system shows as a crash and restarts the console).
pub(crate) fn out_of_memory(layout: std::alloc::Layout) {
    // Nothing here may allocate.
    text_console();
    // `trf` returns a `String`: split the static template around `{0}`
    // and print the byte count between the halves instead.
    let text = c2_core::text::tr(c2_core::text::Key::OtherOutOfMemory);
    match text.split_once("{0}") {
        Some((before, after)) => println!("{before}{}{after}", layout.size()),
        None => println!("{text}"),
    }
    unsafe {
        loop {
            ctru_sys::hidScanInput();
            if ctru_sys::hidKeysDown() & ctru_sys::KEY_START != 0 {
                break;
            }
            ctru_sys::gspWaitForEvent(ctru_sys::GSPGPU_EVENT_VBlank0, true);
        }
    }
    std::process::exit(1);
}

extern "C" {
    /// libctru: the app heap reserved at start (all the memory left after
    /// the linear heap).
    pub(crate) static __ctru_heap_size: u32;
    /// newlib's allocator statistics.
    pub(crate) fn mallinfo() -> MallInfo;
}

#[repr(C)]
pub(crate) struct MallInfo {
    arena: usize,
    ordblks: usize,
    smblks: usize,
    hblks: usize,
    hblkhd: usize,
    usmblks: usize,
    fsmblks: usize,
    /// Bytes in use.
    pub(crate) uordblks: usize,
    fordblks: usize,
    keepcost: usize,
}

/// FPSCR as the system started the app (shown on the pause screen).
pub(crate) static FPSCR_BOOT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// The VFP status and control register.
pub(crate) fn fpscr() -> u32 {
    let v: u32;
    unsafe { std::arch::asm!("vmrs {}, fpscr", out(reg) v) };
    v
}

/// Flush-to-zero and default-NaN ("RunFast"): the ARM11's VFP otherwise
/// hands every operation on a denormal to slow support code, where a PC
/// pays almost nothing; a decaying value that reaches the denormal range
/// could make a tick many times slower on the 3DS only. Rounding is left
/// as it is. Per thread; the game runs on the main one.
pub(crate) fn run_fast() {
    let v = fpscr() | 1 << 24 | 1 << 25;
    unsafe { std::arch::asm!("vmsr fpscr, {}", in(reg) v) };
}

/// Heap in use / reserved, and free linear (GPU-visible) memory.
pub(crate) fn mem_line() -> String {
    unsafe {
        let used = mallinfo().uordblks as f32 / (1024.0 * 1024.0);
        let heap = __ctru_heap_size as f32 / (1024.0 * 1024.0);
        let lin = ctru_sys::linearSpaceFree() as f32 / (1024.0 * 1024.0);
        format!("heap {used:.1}/{heap:.1}M linear free {lin:.1}M")
    }
}
