//! No generated JS glue or allocator ownership transfer. One request at a
//! time on a dedicated worker. All returned pointers live until the next call.
use std::cell::RefCell;
thread_local! {
    static INPUT: RefCell<Vec<u8>> = const {RefCell::new(Vec::new())};
    static OUTPUT: RefCell<String> = const {RefCell::new(String::new())};
}

#[unsafe(no_mangle)]
pub extern "C" fn prepare(length: usize) -> *mut u8 {
    INPUT.with(|bytes| {
        let mut bytes = bytes.borrow_mut();
        bytes.resize(length.min(8192), 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn run() -> usize {
    let output =
        INPUT.with(|bytes| crate::query(std::str::from_utf8(&bytes.borrow()).unwrap_or("")));
    let len = output.len();
    OUTPUT.with(|text| text.replace(output));
    len
}

#[unsafe(no_mangle)]
pub extern "C" fn result() -> *const u8 {
    OUTPUT.with(|text| text.borrow().as_ptr())
}
