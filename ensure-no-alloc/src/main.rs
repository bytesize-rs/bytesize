#![no_std]
#![no_main]

#[panic_handler]
fn panic(_info: &core::panic::PanicInfo) -> ! {
    loop {}
}

// SAFETY: This binary provides the only definition of the entry point.
#[unsafe(no_mangle)]
pub extern "C" fn _start() -> ! {
    compat_test::check();
    loop {
        core::hint::spin_loop();
    }
}

mod compat_test;
